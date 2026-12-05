// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The runner: an auto-edit's walk over its program, and everything the
//! walk owes the caller around it - progress events, cancellation with
//! rollback, retries, and the terminal state.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::error::{AutoEditError, ToolCall, ToolError};
use crate::receipt::{
    AcceptanceReceipt, StageOutcome, StageRecord, derive_gates_with_stages, provenance_of,
};
use crate::stage::{EditProgram, ErrorPolicy, ProgramStep, ReplyGate, Stage};
use crate::state::{AutoEditEvent, AutoEditProgress, AutoEditState, RunOutcome, timestamp};

/// The tool that applies one edit. Every `edit_apply` a run makes is one
/// entry on the project's own undo history, which is what the rollback
/// steps back through.
pub const EDIT_APPLY: &str = "edit_apply";

/// The schema word the durable key-epochs file speaks; see
/// [`Runner::key_epochs_file`]. A file that speaks another schema is a
/// fresh start for a reader, and a writer never regresses the epochs a
/// same-schema file already carries.
const KEY_EPOCHS_SCHEMA: &str = "funcut.auto-edit-key-epochs/1";

/// The tool that steps the history back one edit. One `edit_undo` per
/// applied `edit_apply` - the same one-at-a-time step the window's undo
/// takes.
pub const EDIT_UNDO: &str = "edit_undo";

/// How many attempts a retryable call gets: the watcher's own three -
/// the first try, and two more.
const ATTEMPTS: u32 = 3;

/// What one driven queue of calls answers with: its failure, with the
/// attempt that failed, and every reply the queue drew.
type DriveResult = (Option<(AutoEditError, u32)>, Vec<(ToolCall, Value)>);

/// The pause before the first retry. It doubles with each attempt - two
/// seconds, then four - the watcher's own cadence.
const FIRST_PAUSE: Duration = Duration::from_secs(2);

/// The longest a retry pause may run, whatever the error asked for. A
/// tool's own `retry_after` is a hint from the far side, and a hint of
/// hours is still just a hint: the runner waits it out capped, rather
/// than wedging the run - and the runner's own cancel - behind an
/// uninterruptible sleep on the strength of a number a backend sent.
const MAX_RETRY_PAUSE: Duration = Duration::from_secs(30);

/// What one lane of a fan is budgeted to stand in memory: a take's
/// survey is PySceneDetect and OpenCV over a 1080p file with the Python
/// interpreter and its numpy arenas beside them, measured at about a
/// gigabyte and a half on the machines this fork is for. The number is a
/// floor on honesty, not a ceiling on truth - a heavier lane still runs,
/// one fewer at a time.
const LANE_BYTES: u64 = 1536 * 1024 * 1024;

/// How many lanes a fan may run at once, on this machine, for this many
/// groups: the kernel's own MemAvailable line spent one lane per
/// [`LANE_BYTES`], the CPU count spent one lane per thread, and the
/// group count is the ceiling - never fewer than one lane, so a fan
/// always runs, and never a lane the machine cannot pay for, so a
/// twenty-take script no longer answers with twenty concurrent
/// analysis workers and the OOM killer.
fn lane_budget(groups: usize) -> usize {
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
    lane_budget_pure(groups, available_memory(), threads)
}

/// [`lane_budget`], pure for the tests: the machine's answers passed in,
/// so the shelves can be proven without a machine.
fn lane_budget_pure(groups: usize, available: Option<u64>, threads: usize) -> usize {
    if groups == 0 {
        return 0;
    }
    // No answer from the kernel (no procfs - not a Linux this fork
    // ships for): a lane per two threads, capped at four, the middle
    // shelf between serialising a fan the machine could run and
    // answering a fan nobody sized.
    let by_memory = available.map_or_else(
        || (threads / 2).clamp(1, 4),
        |bytes| ((bytes / LANE_BYTES) as usize).max(1),
    );
    groups.min(by_memory).min(threads.max(1))
}

/// The memory the kernel says is available, `MemAvailable` in kB from
/// `/proc/meminfo` - what is free plus what could be reclaimed without a
/// fight, the honest ceiling on a machine that is also running a desktop
/// and a browser. Read fresh at each fan: the pressure a run's own
/// sidecars put on the machine is pressure the next fan should feel.
/// `None` where the platform will not say.
fn available_memory() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info
        .lines()
        .find(|line| line.starts_with("MemAvailable:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib.saturating_mul(1024))
}

/// A panicked lane's message, the way the per-group spawn always said
/// it: the words a panic carried, or the honest "without a message".
fn panic_words(caught: &Result<(), Box<dyn std::any::Any + Send>>) -> String {
    let Some(panic) = caught.as_ref().err() else {
        return "without a message".to_owned();
    };
    if let Some(text) = panic.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = panic.downcast_ref::<String>() {
        text.clone()
    } else {
        "without a message".to_owned()
    }
}

/// The slice a capped pause sleeps at a time, so a cancel lands inside
/// a pause instead of after it: the pause between retries was a plain
/// `sleep`, which never wakes for anything, and a stop asked for during
/// it was only ever seen by the next error - if there was one.
const RETRY_PAUSE_SLICE: Duration = Duration::from_millis(100);

/// The idempotency key an [`EDIT_APPLY`] call carries (IDEM): derived
/// from the stage's key epoch, the stage and the call's own arguments -
/// the same edit, in a re-run of the same program under the same epoch,
/// asks under the same key, and the server answers with the batch it
/// already applied instead of a second copy. The epochs are per stage
/// and move only when a rollback took THAT stage's edits back off the
/// timeline: the ledger's answer to an undone key is a no-op replay,
/// so a retry after a rollback must ask under a key it has never used,
/// or it would ship the un-edited timeline while reporting the run
/// complete - while a stage whose edits still stand must keep asking
/// under its old key, or a partial rollback's retry would place a
/// second copy of an edit the undo never took. The epochs are durable
/// in the project's own auto-edit folder, so the retry a NEW runner
/// makes - the button pressed again, a second call against the same
/// server, a restarted process - inherits them; see
/// [`Runner::key_epochs_file`].
/// A caller that named its own key is left alone: its name is the
/// contract, not the runner's.
fn idempotency_key(epoch: u64, stage: Stage, call: &ToolCall) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    epoch.hash(&mut hasher);
    stage.label().hash(&mut hasher);
    call.tool.hash(&mut hasher);
    call.arguments.to_string().hash(&mut hasher);
    format!("{}-{:016x}", stage.label(), hasher.finish())
}

/// Add one explicit tool degradation to the run's warning list.
fn push_reply_warning(warnings: &mut Vec<String>, source: &str, message: &str) -> bool {
    let message = message.trim();
    if message.is_empty() {
        return false;
    }
    let line = format!("{source}: {message}");
    if !warnings.contains(&line) {
        warnings.push(line);
    }
    true
}

/// Preserve explicit soft failures and measured degradations in the run's
/// warning list even when the program deliberately handles the reply and
/// continues. A successful transport is not proof that the tool produced
/// a complete measurement.
fn record_reply_warnings(stage: Stage, call: &ToolCall, reply: &Value, warnings: &mut Vec<String>) {
    let action = call.arguments.get("action").and_then(Value::as_str);
    let source = match action {
        Some(action) => format!("{} / {} ({action})", stage.label(), call.tool),
        None => format!("{} / {}", stage.label(), call.tool),
    };
    let mut has_detail = false;

    for field in ["degradations", "warnings"] {
        match reply.get(field) {
            Some(Value::Array(rows)) => {
                for row in rows {
                    if let Some(message) = row.as_str() {
                        has_detail |= push_reply_warning(warnings, &source, message);
                    }
                }
            }
            Some(Value::String(message)) => {
                has_detail |= push_reply_warning(warnings, &source, message);
            }
            _ => {}
        }
    }

    if reply.get("ok").and_then(Value::as_bool) == Some(false) {
        let reason = ["error", "warning", "note"]
            .iter()
            .find_map(|field| reply.get(*field).and_then(Value::as_str))
            .unwrap_or("returned ok:false");
        has_detail |= push_reply_warning(warnings, &source, reason);
    }

    // The sound generators' own honest refusal: `ok:true` with
    // `generated:false` and a `reason` - a licence this project's
    // monetized word refuses, a set not downloaded, a memory the machine
    // could not give. The call landed, the run goes on, but the accent
    // or bed it wanted is not there, and a receipt that says only
    // "completed" hides a cut the run itself knows is missing a layer.
    // The reason is named, exactly as the reply said it.
    if reply.get("generated").and_then(Value::as_bool) == Some(false)
        && !has_detail
        && let Some(reason) = reply.get("reason").and_then(Value::as_str)
    {
        has_detail |= push_reply_warning(warnings, &source, reason);
    }

    if reply.get("status").and_then(Value::as_str) == Some("degraded") && !has_detail {
        push_reply_warning(
            warnings,
            &source,
            "returned degraded status without a detail",
        );
    }
}

/// The rendered file the run shipped, when it shipped one: the export
/// wait that settled done names the file in its own `output` - the
/// job's word for what it wrote, not a path reconstructed from the
/// ask. The spine's deliverable word is "timeline" (the editable
/// project is what the user keeps), so a receipt whose only export
/// field said "timeline" left its reader parsing stage evidence to
/// find the MP4; this reading is that path, derived from the evidence,
/// absent when no render ever settled - the completed run's receipt
/// and the partial one a stopped run ships read it the same way, so
/// the one run that actually rendered is never the one receipt whose
/// reader has to go hunting.
fn rendered_export_of(observed: &[(ToolCall, Value)]) -> Option<String> {
    observed
        .iter()
        .rev()
        .find(|(call, reply)| {
            call.tool == "export_wait"
                && reply.get("state").and_then(Value::as_str) == Some("done")
                && reply
                    .get("output")
                    .and_then(Value::as_str)
                    .is_some_and(|path| !path.is_empty())
        })
        .and_then(|(_, reply)| {
            reply
                .get("output")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
}

/// The one-call form of the IDEM stamping the fan and the reactive queue
/// share with the static path: an `edit_apply` without its own key gets
/// the key the epoch, the stage and the call derive.
fn stamp(epoch: u64, stage: Stage) -> impl FnMut(ToolCall) -> ToolCall {
    move |mut call| {
        if call.tool == EDIT_APPLY && call.arguments.get("idempotencyKey").is_none() {
            let key = idempotency_key(epoch, stage, &call);
            if let Some(fields) = call.arguments.as_object_mut() {
                fields.insert("idempotencyKey".to_owned(), json!(key));
            }
        }
        call
    }
}

/// Reads the durable per-stage key epochs (IDEM) from the project's
/// auto-edit folder, as [`Runner::key_epochs_file`] names them. A file
/// that is absent, unreadable, malformed or speaks a schema this runner
/// does not know is a fresh start - every stage at epoch 1 - never a
/// refusal to run; a label this runner's register does not carry (a
/// stage a newer build added) is skipped, and the stages it does carry
/// keep their epochs.
fn load_key_epochs(project: &Path) -> BTreeMap<Stage, u64> {
    let mut epochs = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(Runner::key_epochs_file(project)) else {
        return epochs;
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
        return epochs;
    };
    // The schema the file must speak, the way the doc above promises:
    // a newer build's /2, whose epochs may mean something else, is a
    // fresh start rather than a misread - the epochs are the guard
    // against a "completed" run over an un-edited timeline, and a
    // guard misread is worse than a guard absent.
    if parsed.get("schema").and_then(Value::as_str) != Some(KEY_EPOCHS_SCHEMA) {
        return epochs;
    }
    let Some(rows) = parsed.get("epochs").and_then(Value::as_object) else {
        return epochs;
    };
    for (label, value) in rows {
        let Some(epoch) = value.as_u64().filter(|epoch| *epoch >= 1) else {
            continue;
        };
        if let Some(stage) = Stage::ALL.iter().find(|stage| stage.label() == label) {
            epochs.insert(*stage, epoch);
        }
    }
    epochs
}

/// Writes the durable per-stage key epochs (IDEM) beside the edits they
/// name, the same staged-rename way every other durable write in the
/// project lands. Best-effort and quiet: this crate has no logger, and
/// a write that cannot be made has already had its rollback - the lost
/// epoch is a slower retry, not a wrong edit.
fn store_key_epochs(project: &Path, epochs: &BTreeMap<Stage, u64>) {
    // Read-merge-write, label by label at the max: a runner that began
    // before another's rollback holds a stale view of the epochs, and
    // its own later write must not regress the bump the other runner
    // already made durable - the retry after that would mint keys the
    // ledger already answered and ship the un-edited timeline as
    // complete. Labels this build does not know (a newer runner's
    // stages) are carried across untouched, the way a read keeps them.
    let mut rows: BTreeMap<String, u64> = epochs
        .iter()
        .map(|(stage, epoch)| (stage.label().to_owned(), *epoch))
        .collect();
    if let Ok(text) = std::fs::read_to_string(Runner::key_epochs_file(project))
        && let Ok(parsed) = serde_json::from_str::<Value>(&text)
        && parsed.get("schema").and_then(Value::as_str) == Some(KEY_EPOCHS_SCHEMA)
        && let Some(standing) = parsed.get("epochs").and_then(Value::as_object)
    {
        for (label, value) in standing {
            if let Some(epoch) = value.as_u64() {
                let entry = rows.entry(label.clone()).or_insert(0);
                *entry = (*entry).max(epoch);
            }
        }
    }
    let file = Runner::key_epochs_file(project);
    let staged = file.with_extension("json.saving");
    let write = || -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(&json!({
            "schema": KEY_EPOCHS_SCHEMA,
            "epochs": rows,
        }))
        .map_err(|error| error.to_string())?;
        std::fs::create_dir_all(project.join("auto-edit")).map_err(|error| error.to_string())?;
        std::fs::write(&staged, bytes).map_err(|error| error.to_string())?;
        std::fs::rename(&staged, &file).map_err(|error| error.to_string())
    };
    let _ = write();
    let _ = std::fs::remove_file(&staged);
}

/// What the runner drives: one tool call at a time, answered as the JSON
/// the tool replies with.
///
/// This port exists because the `Backend` that will stand behind it
/// lives in `concat-mcp`, and `concat-mcp` is the crate that will depend
/// on this one for its wiring - the runner cannot name a type in the
/// crate that sits above it. The adapter from `Backend` to `ToolCaller`
/// is the same name-to-`Request` translation `concat-mcp`'s protocol
/// performs for `tools/call`, and it lands with the AUTO EDIT tool that
/// stands on this runner.
pub trait ToolCaller: Send {
    /// Runs one call, or refuses it the way the tool would.
    fn call(&mut self, call: &ToolCall) -> Result<Value, ToolError>;
}

/// Mints one caller per lane of a fan step: its own connection to the
/// same server, so a lane's wait never queues behind another lane's.
/// The factory a pane hands the runner is `open` away from a second
/// backend - the window's server takes as many connections as the run
/// asks for, and a headless lane is an in-process `Api` of its own.
///
/// A lane that cannot be minted is that lane's failure, said as a
/// sentence - not the run's: one connection refused while five lanes
/// run is one lane to retry, not a run to stop.
pub trait LaneFactory: Send + Sync {
    /// A fresh caller for one lane of a fan step.
    fn lane(&self) -> Result<Box<dyn ToolCaller>, String>;
}

/// An auto-edit's runner: the loop over an [`EditProgram`], and the
/// handle a progress reader or a cancel button holds while it runs.
///
/// A runner is cheap to clone - every clone sees the same run - and runs
/// one run at a time: a second [`run`](Runner::run) asked while the
/// first is going fails at once, without touching the running run's
/// state or events, the way a double-pressed button must.
#[derive(Clone)]
pub struct Runner {
    shared: Arc<Shared>,
}

/// What the clones share: the project, the cancel flag, the state, the
/// event channel, the last event (the one source of truth
/// [`progress`](Runner::progress) reads), the one-run latch, the stages
/// a prior run on this runner completed with the replies that proved
/// them (IDEM's resume record), the idempotency key epoch, and the
/// pause before a retry.
struct Shared {
    project: PathBuf,
    cancel: Arc<AtomicBool>,
    state: Arc<Mutex<AutoEditState>>,
    events: Mutex<mpsc::Sender<AutoEditEvent>>,
    last: Mutex<Option<AutoEditEvent>>,
    running: AtomicBool,
    /// The resume record: a completed stage and the calls and replies
    /// that completed it - completed WHOLE: a stage the program carries
    /// in more than one step joins the record only when its last step
    /// succeeded, so a run whose earlier step landed and later step
    /// failed leaves nothing skippable - the retry re-runs the stage
    /// from its first step rather than skipping past the step that
    /// never landed. The replies ride along because a resumed
    /// run's derived stages derive from the log - a skip that replays
    /// nothing starves them, and the tighten would silently no-op on a
    /// timeline the prior run had already measured.
    completed: Mutex<BTreeMap<Stage, Vec<(ToolCall, Value)>>>,
    /// The per-stage idempotency key epochs, durable in the project's
    /// auto-edit folder; see [`idempotency_key`] and
    /// [`Runner::key_epochs_file`].
    key_epochs: Mutex<BTreeMap<Stage, u64>>,
    pause: Mutex<Duration>,
}

/// Clears the one-run latch when a run ends, however it ends - a return,
/// or a panic in the runner's own frame. (A panicking tool is caught
/// where it happens; a panic between calls would be the runner's own
/// bug, and even then the runner must not answer "still running"
/// forever.)
struct RunGuard<'a>(&'a AtomicBool);

impl Drop for RunGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Runner {
    /// A runner for the project at `project`, with its event channel:
    /// the receiver end is whoever is watching - a tool answering
    /// progress asks, a log, a UI. A receiver nobody reads is fine; the
    /// state and the last event are kept whatever happens to the
    /// channel.
    pub fn new(project: PathBuf) -> (Runner, mpsc::Receiver<AutoEditEvent>) {
        let (sender, receiver) = mpsc::channel();
        // The durable key epochs (IDEM) read here, before the project
        // moves into the share: see [`Runner::key_epochs_file`].
        let key_epochs = load_key_epochs(&project);
        (
            Runner {
                shared: Arc::new(Shared {
                    project,
                    cancel: Arc::new(AtomicBool::new(false)),
                    state: Arc::new(Mutex::new(AutoEditState::Idle)),
                    events: Mutex::new(sender),
                    last: Mutex::new(None),
                    running: AtomicBool::new(false),
                    completed: Mutex::new(BTreeMap::new()),
                    key_epochs: Mutex::new(key_epochs),
                    pause: Mutex::new(FIRST_PAUSE),
                }),
            },
            receiver,
        )
    }

    /// The project folder - the one every rollback's `edit_undo` names.
    pub fn project(&self) -> &Path {
        &self.shared.project
    }

    /// The durable home of the per-stage key epochs (IDEM):
    /// `<project>/auto-edit/key-epochs.json`. A rollback that undid a
    /// stage's edits bumps that stage's epoch and writes the file, so
    /// the retry a NEW runner makes - the button pressed again, a
    /// second call against the same long-lived server, a process that
    /// restarted between the cancel and the retry - mints keys the
    /// ledger has never answered for exactly the stages whose edits
    /// were undone. Without it the epoch lived and died with the runner
    /// that rolled back, and the retry's fresh epoch-1 keys were
    /// answered by the durable ledger as already-applied no-ops: the
    /// re-run "completed" over the un-edited timeline and shipped it.
    /// Best-effort and quiet: a file that cannot be read or written
    /// costs the run its epoch memory, never its edits - the epochs
    /// fall back to the fresh runner's 1, which is exactly the
    /// behaviour a project without the file always had.
    fn key_epochs_file(project: &Path) -> std::path::PathBuf {
        project.join("auto-edit").join("key-epochs.json")
    }

    /// Where the run stands right now.
    pub fn state(&self) -> AutoEditState {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The run's latest progress reading - the last event's own progress,
    /// the single source of truth: a poller and a watcher of the same
    /// run can never disagree. `None` before the first event.
    pub fn progress(&self) -> Option<AutoEditProgress> {
        self.shared
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .map(|event| event.progress.clone())
    }

    /// Asks the run to stop at the next stage boundary. A stage that has
    /// begun finishes what it is doing first - an edit half-applied is
    /// worse than an edit wasted - and the edits the run applied are
    /// rolled back with `edit_undo`, one per applied `edit_apply`, the
    /// history stepping back the way the window's undo steps it.
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::SeqCst);
    }

    /// Whether a stop has been asked for. The ask and the stop are two
    /// moments: this says the first, the [`Cancelled`](AutoEditState::Cancelled)
    /// state says the second.
    pub fn cancelled(&self) -> bool {
        self.shared.cancel.load(Ordering::SeqCst)
    }

    /// The pause before the first retry, for a caller whose clock runs
    /// faster than a run's own - a test. It still doubles with each
    /// attempt.
    pub fn set_pause(&self, pause: Duration) {
        *self
            .shared
            .pause
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = pause;
    }

    /// The stages a run on this runner completed, in the register's own
    /// order (IDEM): what a caller can hand back to [`Runner::resume`]
    /// after a restart, and what a re-run on the same runner will skip.
    /// The record lives with the runner, so a failed run's finished stages
    /// are exactly where the next run picks up.
    pub fn completed(&self) -> Vec<Stage> {
        let completed = self
            .shared
            .completed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Stage::ALL
            .iter()
            .copied()
            .filter(|stage| completed.contains_key(stage))
            .collect()
    }

    /// Seeds the resume record: the stages a prior run already
    /// completed are skipped by the next [`run`](Runner::run) on this
    /// runner. A caller that read a run's own record - the watcher's
    /// state file, a report - resumes where that run stopped. The
    /// stages carry no replies of their own here (the caller read the
    /// names alone), so a skip of one replays nothing - the same
    /// contract a restart always had.
    pub fn resume(&self, completed: impl IntoIterator<Item = Stage>) {
        let mut set = self
            .shared
            .completed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for stage in completed {
            set.entry(stage).or_default();
        }
    }

    /// A genuinely new edit: the resume record stands down, and the
    /// next [`run`](Runner::run) walks the whole program again.
    pub fn fresh(&self) {
        self.shared
            .completed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }

    /// The pause before the attempt after the one that just failed -
    /// counted from one, doubling each time.
    fn pause_for(&self, attempt: u32) -> Duration {
        let base = *self
            .shared
            .pause
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        base * (1u32 << (attempt - 1).min(30))
    }

    /// The pause before a retry, waited out: capped at
    /// [`MAX_RETRY_PAUSE`] whatever the error asked for, and slept a
    /// [`RETRY_PAUSE_SLICE`] at a time so a cancel is seen inside it
    /// rather than after it. Returns whether the whole pause was served -
    /// `false` means the run was stopped while waiting, and the retry it
    /// was pacing never happens.
    fn wait_pause(&self, pause: Duration) -> bool {
        let mut left = pause.min(MAX_RETRY_PAUSE);
        while left > Duration::ZERO {
            if self.cancelled() {
                return false;
            }
            let slice = left.min(RETRY_PAUSE_SLICE);
            std::thread::sleep(slice);
            left -= slice;
        }
        !self.cancelled()
    }

    /// A panic in mid-edit leaves the history for a person to read.
    pub fn run(&self, program: &mut EditProgram, caller: &mut dyn ToolCaller) -> RunOutcome {
        self.walk(program, caller, None, None)
    }

    /// The same walk, with lanes for the fan steps: each group of a fan
    /// runs on its own caller, minted fresh, so the groups measure at the
    /// same time instead of one after another. A run without fan steps
    /// runs exactly as [`run`](Runner::run) - the factory is never asked.
    pub fn run_with_lanes(
        &self,
        program: &mut EditProgram,
        caller: &mut dyn ToolCaller,
        lanes: &dyn LaneFactory,
    ) -> RunOutcome {
        self.walk(program, caller, Some(lanes), None)
    }

    /// Runs with the MCP client's cancellation flag bridged into the
    /// runner after its per-run reset. The adapter also cancels the lanes'
    /// backends, so in-flight calls return and this runner can roll back.
    pub fn run_with_lanes_and_cancellation(
        &self,
        program: &mut EditProgram,
        caller: &mut dyn ToolCaller,
        lanes: &dyn LaneFactory,
        client_cancelled: &AtomicBool,
    ) -> RunOutcome {
        self.walk(program, caller, Some(lanes), Some(client_cancelled))
    }

    /// One whole walk over the program: the run's public doors above
    /// stand on.
    fn walk(
        &self,
        program: &mut EditProgram,
        caller: &mut dyn ToolCaller,
        lanes: Option<&dyn LaneFactory>,
        client_cancelled: Option<&AtomicBool>,
    ) -> RunOutcome {
        if self.shared.running.swap(true, Ordering::SeqCst) {
            return RunOutcome::Failed(AutoEditError::new(
                Stage::Plan,
                None,
                ToolError {
                    message: "another run is already going on this runner".to_owned(),
                    retryable: Some(false),
                    retry_after: None,
                    code: None,
                },
            ));
        }
        let _still_running = RunGuard(&self.shared.running);
        // A new run is a new intent: a cancel left over from the run
        // before (the retry that reuses this runner) does not stop the
        // run that was just asked for.
        self.shared.cancel.store(false, Ordering::SeqCst);
        // The client may have cancelled before the run entered this
        // method. The per-run reset must not erase that earlier ask.
        if client_cancelled.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
            self.cancel();
        }
        // A new run has no last event yet: the run before (the retry
        // that reuses this runner) must not lend this run its own
        // terminal reading. A progress reader that polls before the
        // first stage speaks would otherwise pin itself to the failed
        // run's boundary - the pane's fraction only ever rises, so a
        // retry pinned at the cancel point stays there while the run
        // redoes everything.
        *self
            .shared
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        // The durable epochs as this run finds them: a long-lived
        // runner (the pane's, kept across runs) holds the epochs it
        // was born with, and a rollback another runner made against
        // the same project in between (the MCP tool's own runner,
        // served by the same process) bumped them on disk. Reload and
        // take the max, the same truth the store writes: the run that
        // follows a foreign rollback mints the keys that rollback
        // paid for, never the stale ones the ledger already answered.
        {
            let mut live = self
                .shared
                .key_epochs
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for (stage, epoch) in load_key_epochs(self.project()) {
                let entry = live.entry(stage).or_insert(1);
                *entry = (*entry).max(epoch);
            }
        }

        let run_started = Instant::now();
        let started = timestamp();
        let total = program.steps.len();
        // The key epochs this run's edit stamps derive from, read once:
        // a rollback moves them between runs, never inside one. Per
        // stage, so a partial rollback's retry keeps the standing
        // stages' keys and mints fresh ones only for the undone stages.
        let epochs: BTreeMap<Stage, u64> = self
            .shared
            .key_epochs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        // The resume record as this run found it: the stages a prior run
        // completed. The skip check reads this snapshot, not the live
        // record - a program with two steps of one stage would otherwise
        // skip its own second step the moment the first completed.
        let resumed: BTreeSet<Stage> = self
            .shared
            .completed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .keys()
            .copied()
            .collect();
        // Which stages this run has already replayed the evidence of:
        // a program that carries one stage in two steps (the words
        // stage's fan and its small-model re-hear) must not replay the
        // same record twice - the second copy is evidence counted
        // twice, not evidence twice, and the receipt said so.
        let mut replayed: BTreeSet<Stage> = BTreeSet::new();
        if total == 0 {
            let error = AutoEditError::new(
                Stage::Plan,
                None,
                ToolError {
                    message: "the program has no stages to run".to_owned(),
                    retryable: Some(false),
                    retry_after: None,
                    code: None,
                },
            );
            self.emit(
                AutoEditState::Failed {
                    stage: Stage::Plan,
                    error: error.clone(),
                    attempt: 1,
                    // No receipt: the program never walked a stage, so
                    // there is no evidence a receipt could name.
                    receipt: None,
                },
                AutoEditProgress::new(
                    Stage::Plan,
                    0,
                    0,
                    Duration::ZERO,
                    Duration::ZERO,
                    "the program has no stages to run",
                ),
            );
            return RunOutcome::Failed(error);
        }

        // Every stage that applied an edit, in the order the edits
        // landed. Cancel rolls their back one `edit_undo` each; an
        // `edit_undo` a stage made itself comes off the list too.
        let mut applied: Vec<Stage> = Vec::new();
        // The stages one of whose own steps warned: a warned step is
        // never skippable, so the stage carries no resume record even
        // when a later step of its own lands clean - see the completion
        // arm below.
        let mut stage_warned: BTreeSet<Stage> = BTreeSet::new();
        // The job the run's `export_start` reply named: the stop owes
        // that render a cancellation, and the job is the one handle
        // `export_cancel` takes. `None` until a start drew a reply that
        // named one - a render never started, or a start that answered
        // without its job, is not one the stop can name.
        let mut export_job: Option<String> = None;
        // When the last stage began: the terminal event's own stage clock
        // reads from here, not from the whole run's start.
        let mut last_stage_started = run_started;
        let mut warnings: Vec<String> = Vec::new();
        let mut verification = Value::Null;
        // Every successful reply the run has drawn, in call order: what
        // a derived step derives from, and the only memory a program's
        // later stages have of its earlier ones.
        let mut log: Vec<Value> = Vec::new();
        // The evidence a multi-step stage is still accumulating: the
        // stage's steps land one at a time, and its resume record is
        // written only from the last one - see the completion arm below.
        let mut stage_evidence: BTreeMap<Stage, Vec<(ToolCall, Value)>> = BTreeMap::new();
        // Every tool call that answered, with the call itself: the
        // evidence the acceptance receipt's gates are read from, the
        // capability coverage it reports, and the asset provenance the
        // licensed imports leave behind. Kept apart from `log`, which the
        // derives read by position and must not change shape.
        let mut observed: Vec<(ToolCall, Value)> = Vec::new();
        // The receipt's stage lines, in the program's order. A stage
        // whose outcome is not yet known carries `NotReached` until the
        // walk says otherwise.
        let mut records: Vec<StageRecord> = program
            .steps
            .iter()
            .map(|step| StageRecord {
                stage: step.stage(),
                outcome: StageOutcome::NotReached,
                calls: Vec::new(),
                failure: None,
                elapsed_ms: None,
            })
            .collect();

        // The index is the one handle both the program (borrowed mutably
        // by the derived steps) and the receipt's stage records are read
        // and written through, in lockstep.
        #[allow(clippy::needless_range_loop)]
        for index in 0..program.steps.len() {
            let stage = program.steps[index].stage();
            let policy = program.steps[index].policy();
            let gates: Vec<ReplyGate> = program.steps[index].gates().to_vec();
            // This step's stage's epoch, from the run-start snapshot:
            // every step the stage carries stamps under the same one.
            let epoch = epochs.get(&stage).copied().unwrap_or(1);
            if self.cancelled() {
                return self.cancel_run(
                    caller,
                    &applied,
                    export_job.as_deref(),
                    AutoEditProgress::new(
                        stage,
                        index,
                        total,
                        run_started.elapsed(),
                        Duration::ZERO,
                        "cancel asked for before the stage began",
                    ),
                    self.partial_receipt(program, &records, &observed, &warnings),
                );
            }
            // IDEM: a stage a prior run on this runner completed is
            // skipped whole - its work is already on the timeline, and
            // re-running it would duplicate every placement. The skip
            // replays the replies that completed the stage into this
            // run's own log and evidence: the derived stages that come
            // after derive from the log, and a skip that starved them
            // would tighten nothing, caption nothing and verify against
            // placements the run never read.
            if resumed.contains(&stage)
                && let Some(prior) = self
                    .shared
                    .completed
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .get(&stage)
                    .cloned()
            {
                self.emit(
                    AutoEditState::Running {
                        stage,
                        started: started.clone(),
                    },
                    AutoEditProgress::new(
                        stage,
                        index,
                        total,
                        run_started.elapsed(),
                        Duration::ZERO,
                        "skipped: the stage completed in a prior run",
                    ),
                );
                records[index].outcome = StageOutcome::Skipped;
                records[index].elapsed_ms = Some(0);
                // The evidence replays once per stage, however many
                // steps carry it: the first skip puts the replies in
                // the log and the receipt's evidence, and a second step
                // of the same stage (the words stage's fan and its
                // small-model re-hear) reads them where they already
                // are - replaying the record a second time was evidence
                // counted twice, not evidence twice.
                if replayed.insert(stage) {
                    for (call, reply) in &prior {
                        log.push(reply.clone());
                        observed.push((call.clone(), reply.clone()));
                        // The replay carries the prior run's warnings too:
                        // the record_reply_warnings pass the live walk runs
                        // is the one a skip used to skip, so a resumed run's
                        // receipt dropped every ok:false and degraded state
                        // the first run had shipped - the same evidence,
                        // replayed, must mean the same receipt.
                        record_reply_warnings(stage, call, reply, &mut warnings);
                        if !records[index].calls.contains(&call.tool) {
                            records[index].calls.push(call.tool.clone());
                        }
                        // The skip replays the stage's whole evidence, and
                        // the terminal states are part of it: a resumed run
                        // that skipped its Verify step used to complete with
                        // no verification at all (the report read empty),
                        // and a render the prior run started was not one
                        // this run could cancel - the replay carries both
                        // exactly as the run that drew them carried them.
                        // The capture follows the call (an emotion verify,
                        // whichever stage drew it) with the same stage-label
                        // fallback the live walk keeps.
                        if call.tool == "emotion"
                            && call.arguments.get("action").and_then(Value::as_str)
                                == Some("verify")
                        {
                            verification = reply.clone();
                        }
                        if stage == Stage::Verify
                            && (call.tool == "emotion" || verification.is_null())
                        {
                            verification = reply.clone();
                        }
                        if call.tool == "export_start" {
                            // The job the start's own reply named: the
                            // cancel the stop owes this render is
                            // `export_cancel`'s, and it takes the job.
                            if let Some(job) = reply.get("job").and_then(Value::as_str) {
                                export_job = Some(job.to_owned());
                            }
                        }
                    }
                }
                continue;
            }
            let stage_started = Instant::now();
            last_stage_started = stage_started;
            let running = AutoEditState::Running {
                stage,
                started: started.clone(),
            };
            self.emit(
                running.clone(),
                AutoEditProgress::new(
                    stage,
                    index,
                    total,
                    run_started.elapsed(),
                    Duration::ZERO,
                    "the stage began",
                ),
            );

            let mut failure: Option<AutoEditError> = None;
            let mut failed_attempt = 1;
            // Whether the failure, when there is one, came from a gate:
            // the warn-tools policy warns a tool's own failure but
            // holds its gates hard, so the two must arrive at the
            // policy decision separately.
            let mut gate_failure = false;
            // The gate evidence: every reply this stage's calls drew, kept
            // for the gates below and dropped with them - only the Verify
            // stage's last answer travels on in `verification`.
            let mut replies: Vec<(ToolCall, Value)> = Vec::new();
            // The stage's last call, for a gate failure to name: the call
            // whose reply the gate read, whatever kind of step drew it.
            #[allow(unused_assignments)]
            let mut last_call: Option<ToolCall> = None;

            // A fan step runs its groups concurrently, one lane each;
            // everything else is one queue of calls on the one caller.
            if let ProgramStep::Fanned(fan) = &program.steps[index] {
                last_call = fan.groups.iter().flatten().last().cloned();
                // Edits do not ride a fan: the rollback order of
                // concurrent edits is not a promise the runner can keep,
                // so the program that tries is refused here rather than
                // rolled back wrongly later.
                if let Some(call) = fan
                    .groups
                    .iter()
                    .flatten()
                    .find(|call| call.tool == EDIT_APPLY || call.tool == EDIT_UNDO)
                {
                    failure = Some(AutoEditError::new(
                        stage,
                        Some(call.clone()),
                        ToolError {
                            message: "edits do not ride a fan: placements stay sequential"
                                .to_owned(),
                            retryable: Some(false),
                            retry_after: None,
                            code: None,
                        },
                    ));
                } else {
                    // Stamp every lane's calls the way the sequential
                    // path stamps its own (IDEM).
                    let groups: Vec<Vec<ToolCall>> = fan
                        .groups
                        .iter()
                        .map(|group| group.iter().cloned().map(stamp(epoch, stage)).collect())
                        .collect();
                    let groups_len = groups.len();
                    let lane_results: Vec<DriveResult> = match lanes {
                        Some(lanes) => {
                            // The lane budget: a fan's lane is a whole
                            // worker, its calls' Python sidecars and ffmpeg
                            // grandchildren included, and a take's survey or
                            // repair stands a gigabyte and a half tall on a
                            // 1080p take. One lane per take was the
                            // unbounded shape: a twenty-take script answered
                            // with twenty concurrent PySceneDetect and
                            // repair processes, and the machine - eight
                            // gigabytes is a lot of machine until twenty
                            // workers each take their gigabyte - answered
                            // with the OOM killer. The budget spends the
                            // kernel's own MemAvailable line and the CPU
                            // count, never fewer than one lane nor more than
                            // one per 1.5 GiB and per thread; every group
                            // still runs, only fewer at a time.
                            let budget = lane_budget(groups_len);
                            let next = std::sync::atomic::AtomicUsize::new(0);
                            let mut ordered: Vec<Option<DriveResult>> =
                                (0..groups_len).map(|_| None).collect();
                            std::thread::scope(|scope| {
                                let handles: Vec<_> = (0..budget)
                                    .map(|_| {
                                        scope.spawn(|| {
                                            let mut landed: Vec<(usize, DriveResult)> =
                                                Vec::new();
                                            let mut taken: Option<usize> = None;
                                            let caught = std::panic::catch_unwind(
                                                std::panic::AssertUnwindSafe(|| loop {
                                                    let group_at =
                                                        next.fetch_add(1, Ordering::AcqRel);
                                                    if group_at >= groups_len {
                                                        return;
                                                    }
                                                    taken = Some(group_at);
                                                    let group = groups[group_at].clone();
                                                    let result = match lanes.lane() {
                                                        Ok(mut lane) => self.drive_lane(
                                                            stage,
                                                            index,
                                                            total,
                                                            run_started,
                                                            running.clone(),
                                                            group_at,
                                                            groups_len,
                                                            group,
                                                            &mut lane,
                                                        ),
                                                        Err(sentence) => (
                                                            Some((
                                                                AutoEditError::new(
                                                                    stage,
                                                                    group.first().cloned(),
                                                                    ToolError {
                                                                        message: format!(
                                                            "the lane could not open: {sentence}"
                                                        ),
                                                                        retryable: Some(true),
                                                                        retry_after: None,
                                                                        code: None,
                                                                    },
                                                                ),
                                                                1,
                                                            )),
                                                            Vec::new(),
                                                        ),
                                                    };
                                                    landed.push((group_at, result));
                                                }),
                                            );
                                            // A worker that panicked names the
                                            // group it was on the way the
                                            // per-group spawn always did; the
                                            // groups it never reached stay for
                                            // the other workers to take.
                                            if caught.is_err()
                                                && let Some(group_at) = taken
                                            {
                                                let what = panic_words(&caught);
                                                landed.push((
                                                    group_at,
                                                    (
                                                        Some((
                                                            AutoEditError::new(
                                                                stage,
                                                                groups[group_at]
                                                                    .first()
                                                                    .cloned(),
                                                                ToolError {
                                                                    message: format!(
                                                                        "the lane panicked: {what}"
                                                                    ),
                                                                    retryable: Some(false),
                                                                    retry_after: None,
                                                                    code: None,
                                                                },
                                                            ),
                                                            1,
                                                        )),
                                                        Vec::new(),
                                                    ),
                                                ));
                                            }
                                            landed
                                        })
                                    })
                                    .collect();
                                for handle in handles {
                                    if let Ok(landed) = handle.join() {
                                        for (group_at, result) in landed {
                                            ordered[group_at] = Some(result);
                                        }
                                    }
                                }
                            });
                            // Back in group order - the order the log merge
                            // below has always read - and a group no worker
                            // ever reached (only possible when every worker
                            // died before the counter ran out) is named as
                            // that group's own failure, not a missing reply.
                            ordered
                                .into_iter()
                                .enumerate()
                                .map(|(group_at, result)| {
                                    result.unwrap_or_else(|| {
                                        (
                                            Some((
                                                AutoEditError::new(
                                                    stage,
                                                    groups[group_at].first().cloned(),
                                                    ToolError {
                                                        message: format!(
                                                            "the lane never ran: all {} \
                                                             workers of the fan died",
                                                            budget
                                                        ),
                                                        retryable: Some(true),
                                                        retry_after: None,
                                                        code: None,
                                                    },
                                                ),
                                                1,
                                            )),
                                            Vec::new(),
                                        )
                                    })
                                })
                                .collect()
                        }
                        // No lanes: the groups still run, one after
                        // another on the one caller - correct, only
                        // slower. The drive draws against a scratch log,
                        // because the merge below is the log's single
                        // write point for a fan's replies, lanes or
                        // not: a drive that pushed into the caller's
                        // log and a merge that extended it with the same
                        // replies would leave every fan reply in the
                        // log twice for a caller of the plain `run`, and
                        // the log is the memory every later derived step
                        // reads - a doubled reply is a doubled
                        // caption, a doubled cut.
                        None => groups
                            .into_iter()
                            .map(|group| {
                                let mut scratch = Vec::new();
                                self.drive_calls(
                                    stage,
                                    index,
                                    total,
                                    run_started,
                                    &running,
                                    &mut scratch,
                                    &mut applied,
                                    group,
                                    caller,
                                )
                            })
                            .collect(),
                    };
                    // The results arrive one per group, in group order -
                    // the order the no-lanes path below draws them in -
                    // so the log the merge keeps is the same log both
                    // paths leave behind.
                    for (lane_failure, lane_replies) in lane_results {
                        if let Some((error, attempt)) = lane_failure {
                            // The first lane's failure is the stage's own
                            // error - the one the terminal state names -
                            // but a fan is N lanes, and a repair where
                            // three takes failed is three failures, not
                            // one the other two never surface. Every
                            // further lane failure rides as its own
                            // warning, so the report the run ships names
                            // each lane that did not make it.
                            if failure.is_some() {
                                warnings.push(error.line());
                            } else {
                                failure = Some(error);
                            }
                            failed_attempt = failed_attempt.max(attempt);
                        }
                        // The log is the memory every later derived
                        // step reads: `drive_calls` pushes each reply
                        // into it as it is drawn, and a lane's replies
                        // must land there too, in group order, or the
                        // stages after a fan step see nothing the fan
                        // measured. This was the difference between
                        // lanes and no lanes: a run whose per-take
                        // transcribes and voice signals rode lanes
                        // produced an edit with no captions, no B-roll
                        // and no accents, because the readers those
                        // stages spend looked at a log the lanes never
                        // wrote.
                        log.extend(lane_replies.iter().map(|(_, reply)| reply.clone()));
                        replies.extend(lane_replies);
                    }
                }
            } else {
                // IDEM: every edit this run applies carries an
                // idempotency key derived from the stage and the call
                // itself, so the same edit re-made by a run that never
                // heard the reply asks under the same key - and the
                // server answers with the batch it already applied, not
                // a second copy.
                match &mut program.steps[index] {
                    ProgramStep::Static(step) => {
                        let calls: Vec<ToolCall> = step
                            .calls
                            .clone()
                            .into_iter()
                            .map(stamp(epoch, stage))
                            .collect();
                        last_call = calls.last().cloned();
                        let (walk_failure, walk_replies) = self.drive_calls(
                            stage,
                            index,
                            total,
                            run_started,
                            &running,
                            &mut log,
                            &mut applied,
                            calls,
                            caller,
                        );
                        if let Some((error, attempt)) = walk_failure {
                            failure = Some(error);
                            failed_attempt = attempt;
                        }
                        replies = walk_replies;
                    }
                    // The reactive queue: asked for its next call with the
                    // log the run has drawn so far - its own replies
                    // included - until it answers None. Each call is
                    // stamped and driven exactly as a static one is.
                    // The queue is bounded: a closure that answered a call
                    // forever would spin the runner without one, and the
                    // bound turns that into the stage's own failure
                    // under its policy instead of a run that never ends.
                    //
                    // One respite per failed call: a derive whose call
                    // hard-fails (a dead stock key, a flaky network after
                    // the retries) is handed the failure as a synthetic
                    // soft refusal in its own log - `{ok: false, error}` -
                    // and asked again, so a shopping stage can skip the
                    // slot whose ask failed and shop the next instead of
                    // losing every remaining slot to one refusal. The
                    // respite is earned, not granted: a closure that
                    // answers the IDENTICAL call again has not moved on,
                    // and the failure lands the way it always did. The
                    // refusal rides the run's warning list by call name,
                    // so the receipt says which ask died - and a cancel is
                    // never absorbed by a respite.
                    ProgramStep::Derived(derived) => {
                        let mut derived_calls = 0usize;
                        // The call the last respite was spent on: the
                        // identical call again is a closure that did not
                        // read the refusal it was shown.
                        let mut respite_for: Option<ToolCall> = None;
                        loop {
                            derived_calls += 1;
                            if derived_calls > 10_000 {
                                failure.get_or_insert(AutoEditError::new(
                                    stage,
                                    last_call.clone(),
                                    ToolError {
                                        message: "the derived step never ran out of calls"
                                            .to_owned(),
                                        retryable: Some(false),
                                        retry_after: None,
                                        code: None,
                                    },
                                ));
                                failed_attempt = 1;
                                break;
                            }
                            let next = match (derived.next)(&log) {
                                Ok(next) => next,
                                Err(error) => {
                                    failure =
                                        Some(AutoEditError::new(stage, last_call.clone(), error));
                                    failed_attempt = 1;
                                    break;
                                }
                            };
                            let Some(next) = next else {
                                break;
                            };
                            let call = stamp(epoch, stage)(next);
                            last_call = Some(call.clone());
                            let (walk_failure, walk_replies) = self.drive_calls(
                                stage,
                                index,
                                total,
                                run_started,
                                &running,
                                &mut log,
                                &mut applied,
                                vec![call],
                                caller,
                            );
                            replies.extend(walk_replies);
                            if let Some((error, attempt)) = walk_failure {
                                // A stop asked for while the failing call
                                // was in flight is the stop arriving: the
                                // failure lands, whatever the respite
                                // would have done with it.
                                if self.cancelled() {
                                    failure = Some(error);
                                    failed_attempt = attempt;
                                    break;
                                }
                                // The call the refusal names: the
                                // failure's own - a walk failure always
                                // carries the call that died - and the
                                // impossible case (no call to name) lands
                                // the failure rather than a nameless
                                // swallow.
                                let Some(refused_call) =
                                    error.tool_call.as_ref().or(last_call.as_ref())
                                else {
                                    failure = Some(error);
                                    failed_attempt = attempt;
                                    break;
                                };
                                // A closure still asking the call its own
                                // respite just refused has not moved on:
                                // the respite is spent and the failure
                                // lands, exactly the way it always did.
                                if respite_for.as_ref() == Some(refused_call) {
                                    failure = Some(error);
                                    failed_attempt = attempt;
                                    break;
                                }
                                // The respite: the failure becomes the
                                // soft refusal the closure reads - the
                                // same shape `record_reply_warnings`
                                // already names for a tool that answered
                                // ok:false - so the stage's own state
                                // machine (a slot to skip, a queue to
                                // advance) decides what the failure cost,
                                // not the walk's first refusal.
                                let refusal = json!({
                                    "ok": false,
                                    "error": error.message.clone(),
                                });
                                log.push(refusal.clone());
                                record_reply_warnings(stage, refused_call, &refusal, &mut warnings);
                                respite_for = Some(refused_call.clone());
                                continue;
                            }
                            // A call that landed clears the marker: a
                            // later failure is a later respite's to spend.
                            respite_for = None;
                        }
                    }
                    ProgramStep::Fanned(_) => unreachable!("the fan ran above"),
                }
            }
            for (call, reply) in &replies {
                // The words comparison is the verification the run's
                // terminal states carry - not the last reply the
                // stage happened to make (the motion probe), which
                // used to overwrite the verdict, matchRate and drift
                // the report is read for.
                //
                // The capture follows the CALL, not the stage label:
                // a program's own verify ask rides whichever stage
                // drew it (the spine's emotion verify rides its Export
                // stage, against the re-transcribed export), and a
                // capture keyed to a Verify stage that never made the
                // call shipped a report whose verification was
                // whatever else happened to land first. The verify
                // itself - an emotion call with action "verify" - is
                // captured wherever it runs; the Verify-stage fallback
                // below keeps the first answer for programs whose own
                // stage made no such call, and a later emotion verify
                // replaces either, because the verify is the one the
                // report is read for.
                if call.tool == "emotion"
                    && call.arguments.get("action").and_then(Value::as_str) == Some("verify")
                {
                    verification = reply.clone();
                }
                if stage == Stage::Verify && (call.tool == "emotion" || verification.is_null()) {
                    verification = reply.clone();
                }
                if call.tool == "export_start" {
                    // The job the start's own reply named: the cancel
                    // the stop owes this render is `export_cancel`'s,
                    // and it takes the job - a path it would refuse.
                    if let Some(job) = reply.get("job").and_then(Value::as_str) {
                        export_job = Some(job.to_owned());
                    }
                }
                record_reply_warnings(stage, call, reply, &mut warnings);
                observed.push((call.clone(), reply.clone()));
                if !records[index].calls.contains(&call.tool) {
                    records[index].calls.push(call.tool.clone());
                }
            }

            // The silent-success gates: a stage whose calls all landed
            // has still not finished until its replies said what the
            // program demands of them. A gate no reply answered is the
            // stage's own failure - a verify nobody ran is not a verify -
            // and a reply that failed it names the value it saw. The
            // failure lands under the stage's own policy, like any call's.
            // A stage whose tools failed before its proof could land is
            // NOT judged here: the warn-tools policy is exactly for the
            // soft tools a cold machine refuses (a shelf it never
            // reached, a bed it could not fetch - the warned, recorded
            // absence KNOWN_ISSUES documents), and a soft failure that
            // ends the walk early must stay a warning the run ships,
            // not a gate failure it cannot recover from. A stage whose
            // proof must never be soft - the preflight's downloads - is
            // built strict by its program instead, and its own tool
            // failures fail the run the ordinary way.
            if failure.is_none() && !gates.is_empty() {
                for gate in &gates {
                    let mut answered = false;
                    let mut failed = None;
                    // Repeated identical calls are polls of one job: an
                    // earlier poll's "still running" is progress, not the
                    // job's answer, so only the LAST reply of each distinct
                    // call is judged - a lane's two chained waits cover a
                    // budget the first wait alone cannot, and the first
                    // wait's "running" was failing the whole stage after
                    // the work was already paid for. Distinct calls - one
                    // per fan lane, one per question - are each judged by
                    // their own final answer, so a lane that never
                    // finished still fails its gate.
                    let mut last_of_call: Vec<(String, &Value)> = Vec::new();
                    for (call, reply) in &replies {
                        let key = format!("{}\u{1}{}", call.tool, call.arguments);
                        match last_of_call.iter_mut().find(|(k, _)| *k == key) {
                            Some(slot) => slot.1 = reply,
                            None => last_of_call.push((key, reply)),
                        }
                    }
                    for reply in last_of_call.iter().map(|(_, reply)| *reply) {
                        if let Some(answer) = gate.checked_by(reply) {
                            answered = true;
                            if let Err(sentence) = answer {
                                failed.get_or_insert(sentence);
                                break;
                            }
                        }
                    }
                    if !answered {
                        failed.get_or_insert(format!(
                            "the stage's replies never answered the {} gate: \
                             the call that proves it did not run or did not say",
                            gate.field()
                        ));
                    }
                    if let Some(sentence) = failed {
                        gate_failure = true;
                        failure = Some(AutoEditError::new(
                            stage,
                            last_call.clone(),
                            ToolError {
                                message: sentence,
                                retryable: Some(false),
                                retry_after: None,
                                code: None,
                            },
                        ));
                        failed_attempt = 1;
                        break;
                    }
                }
            }

            let stage_elapsed_ms = stage_started.elapsed().as_millis() as u64;
            match failure {
                None => {
                    // The step's calls all landed: its evidence joins the
                    // stage's accumulation, and the stage joins the resume
                    // record - with the WHOLE stage's evidence - only when
                    // this step is the stage's last, so a later run on
                    // this runner skips it (IDEM) and replays its
                    // evidence into its own log. A stage the program
                    // carries in more than one step must complete every
                    // step before any of them is skippable: a record
                    // written by the first step alone made the retry skip
                    // past a step that never ran, and the record's
                    // evidence was only the last step's, never the
                    // stage's whole story. And a stage one of whose own
                    // EARLIER steps warned is never skippable either,
                    // however cleanly its last step landed: the warned
                    // step's own calls are not in the evidence the
                    // record would carry, and a skip past them is a
                    // step the retry never runs - the same hole the
                    // last-step warn already closes, shut on the middle
                    // steps too.
                    records[index].outcome = StageOutcome::Completed;
                    records[index].elapsed_ms = Some(stage_elapsed_ms);
                    let evidence = stage_evidence.entry(stage).or_default();
                    evidence.extend(replies.iter().cloned());
                    let stage_has_later_steps = program.steps[index + 1..]
                        .iter()
                        .any(|step| step.stage() == stage);
                    if !stage_has_later_steps && !stage_warned.contains(&stage) {
                        self.shared
                            .completed
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .insert(stage, evidence.clone());
                    }
                }
                // A stop asked for while the failing call was in flight:
                // the run lands cancelled, with its rollback, whatever
                // policy the stage carried - a cancel is not a warning to
                // be shipped past.
                Some(_) if self.cancelled() => {
                    return self.cancel_run(
                        caller,
                        &applied,
                        export_job.as_deref(),
                        AutoEditProgress::new(
                            stage,
                            index,
                            total,
                            run_started.elapsed(),
                            stage_started.elapsed(),
                            "the stage stopped: a cancel was asked for",
                        ),
                        self.partial_receipt(program, &records, &observed, &warnings),
                    );
                }
                // The warn policy warns the failure, whichever side of
                // the stage it came from. The warn-tools policy warns
                // the stage's TOOL failures - a cold shelf, a missing
                // model - and holds its GATES hard: a gate the program
                // named is the one thing the run cannot run without,
                // and a stage that proved it absent stops the run
                // rather than shipping past its own proof.
                Some(error)
                    if policy == ErrorPolicy::Warn
                        || (policy == ErrorPolicy::WarnTools && !gate_failure) =>
                {
                    records[index].outcome = StageOutcome::Warned;
                    records[index].elapsed_ms = Some(stage_elapsed_ms);
                    records[index].failure = Some(error.line());
                    warnings.push(error.line());
                    // The stage the warned step belongs to is never
                    // skippable after this, even when a later step of
                    // its own lands clean: see the completion arm.
                    stage_warned.insert(stage);
                }
                Some(error) => {
                    records[index].outcome = StageOutcome::Failed;
                    records[index].elapsed_ms = Some(stage_elapsed_ms);
                    records[index].failure = Some(error.line());
                    let receipt = self.partial_receipt(program, &records, &observed, &warnings);
                    self.emit(
                        AutoEditState::Failed {
                            stage,
                            error: error.clone(),
                            attempt: failed_attempt,
                            receipt: Some(receipt),
                        },
                        AutoEditProgress::new(
                            stage,
                            index,
                            total,
                            run_started.elapsed(),
                            stage_started.elapsed(),
                            "the stage failed",
                        ),
                    );
                    return RunOutcome::Failed(error);
                }
            }
        }

        let duration = run_started.elapsed();
        let stage_duration = last_stage_started.elapsed();
        let last = program.steps.last().expect("the program has stages");
        // The acceptance receipt: the run's own evidence, read from the
        // replies its calls drew. A stage that never got its turn stays
        // `NotReached`, and a gate whose measurement never landed is
        // `Skipped` - never a pass the run did not earn.
        let gates = derive_gates_with_stages(&observed, &records);
        let receipt = AcceptanceReceipt::new(
            self.project().display().to_string(),
            program.export.display().to_string(),
            records,
            gates,
            warnings.clone(),
        )
        .with_assets(provenance_of(&observed))
        // The rendered file the run shipped, when it shipped one: the
        // same reading the partial receipt makes of the same evidence -
        // the completed run is the one that actually rendered, and its
        // receipt is the one a reader parses first. A receipt whose
        // only export field said "timeline" left its reader hunting
        // the MP4 through the stage evidence; see
        // [`partial_receipt`](Self::partial_receipt).
        .with_rendered_export(rendered_export_of(&observed));
        // A completed stage sequence is not an accepted edit. Keep its
        // editable project or explicit export for inspection, but force
        // the warning terminal state whenever any required quality gate
        // is rejected or unmeasured. The receipt keeps stage warnings
        // alone; this sentence is the receipt's verdict, not a warning it
        // recorded.
        if program.enforce_acceptance && receipt.verdict != crate::receipt::Verdict::Accepted {
            warnings.push(format!(
                "quality acceptance {}: {}",
                receipt.verdict.label(),
                receipt.summary()
            ));
        }
        let timeline_delivery = program.export.as_path() == std::path::Path::new("timeline");
        let detail = match (timeline_delivery, warnings.is_empty()) {
            (true, true) => "the editable timeline is ready",
            (true, false) => "the editable timeline is ready, with warnings",
            (false, true) => "the export is complete",
            (false, false) => "the export is complete, with warnings",
        };
        let progress = AutoEditProgress::new(
            last.stage(),
            total - 1,
            total,
            duration,
            stage_duration,
            detail,
        );
        if warnings.is_empty() {
            self.emit(
                AutoEditState::Completed {
                    export: program.export.clone(),
                    duration,
                    verification: verification.clone(),
                    receipt: Some(Box::new(receipt)),
                },
                progress,
            );
            RunOutcome::Completed
        } else {
            self.emit(
                AutoEditState::CompletedWithWarnings {
                    export: program.export.clone(),
                    duration,
                    warnings,
                    verification,
                    receipt: Some(Box::new(receipt)),
                },
                progress,
            );
            RunOutcome::CompletedWithWarnings
        }
    }

    /// Drives one queue of calls on one caller: the retry loop, the
    /// panic catch, the applied-edits stack and the reply log, shared by
    /// the sequential stages and a fan without lanes. The replies come
    /// back for the gates; the log grows in place.
    fn drive_calls(
        &self,
        stage: Stage,
        index: usize,
        total: usize,
        run_started: Instant,
        running: &AutoEditState,
        log: &mut Vec<Value>,
        applied: &mut Vec<Stage>,
        calls: Vec<ToolCall>,
        caller: &mut dyn ToolCaller,
    ) -> DriveResult {
        let mut failure: Option<AutoEditError> = None;
        let mut failed_attempt = 1;
        let mut replies: Vec<(ToolCall, Value)> = Vec::new();
        'calls: for call in &calls {
            self.emit(
                running.clone(),
                AutoEditProgress::new(
                    stage,
                    index,
                    total,
                    run_started.elapsed(),
                    Duration::ZERO,
                    call.tool.as_str(),
                ),
            );
            let mut attempt = 1;
            loop {
                // A panicking tool must not wedge the state machine.
                // The window's own hub catches around each API call
                // for the same reason; here the run fails, recorded
                // as plainly as any refusal.
                let made =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| caller.call(call)));
                let made = match made {
                    Ok(made) => made,
                    Err(panic) => {
                        let what = if let Some(text) = panic.downcast_ref::<&str>() {
                            (*text).to_owned()
                        } else if let Some(text) = panic.downcast_ref::<String>() {
                            text.clone()
                        } else {
                            "without a message".to_owned()
                        };
                        failure = Some(AutoEditError::new(
                            stage,
                            Some(call.clone()),
                            ToolError {
                                message: format!("the tool panicked: {what}"),
                                retryable: Some(false),
                                retry_after: None,
                                code: None,
                            },
                        ));
                        failed_attempt = attempt;
                        break 'calls;
                    }
                };
                match made {
                    Ok(reply) => {
                        if call.tool == EDIT_APPLY {
                            applied.push(stage);
                        } else if call.tool == EDIT_UNDO {
                            applied.pop();
                        }
                        replies.push((call.clone(), reply.clone()));
                        log.push(reply);
                        break;
                    }
                    Err(error) => {
                        let mut error = AutoEditError::new(stage, Some(call.clone()), error);
                        // A stop asked for while the call was being
                        // made, waited on or retried is the stop
                        // arriving: no more retries - not even the one
                        // the pause was being waited out for - and the
                        // run lands cancelled below rather than failed.
                        if self.cancelled() {
                            failed_attempt = attempt;
                            failure = Some(error);
                            break 'calls;
                        }
                        if error.retryable && attempt < ATTEMPTS {
                            let pause =
                                error.retry_after.unwrap_or_else(|| self.pause_for(attempt));
                            if !self.wait_pause(pause) {
                                // A stop that landed inside the pause is the
                                // stop arriving: the retry it was waiting for
                                // never happens.
                                failed_attempt = attempt;
                                failure = Some(error);
                                break 'calls;
                            }
                            attempt += 1;
                            continue;
                        }
                        if error.retryable {
                            // The pause a fresh attempt would wait.
                            error.retry_after = Some(self.pause_for(attempt));
                        }
                        failed_attempt = attempt;
                        failure = Some(error);
                        break 'calls;
                    }
                }
            }
        }
        (failure.map(|error| (error, failed_attempt)), replies)
    }

    /// Drives one lane of a fan: its own caller, its own replies, the
    /// same retry loop - but no applied-edits stack, because a fan's
    /// calls are reads and waits (the runner refuses the edits before
    /// any lane starts).
    fn drive_lane(
        &self,
        stage: Stage,
        index: usize,
        total: usize,
        run_started: Instant,
        running: AutoEditState,
        group_at: usize,
        groups_len: usize,
        calls: Vec<ToolCall>,
        caller: &mut Box<dyn ToolCaller>,
    ) -> DriveResult {
        let mut failure: Option<AutoEditError> = None;
        let mut failed_attempt = 1;
        let mut replies: Vec<(ToolCall, Value)> = Vec::new();
        'calls: for call in &calls {
            // A stop asked for between a lane's calls is the stop
            // arriving AS a failure, not a silent break: a lane that
            // merely stopped would let its stage join the resume record
            // half-measured, and the next run would skip the reads it
            // never made.
            if self.cancelled() {
                failure = Some(AutoEditError::new(
                    stage,
                    Some(call.clone()),
                    ToolError {
                        message: "the lane stopped: a cancel was asked for".to_owned(),
                        retryable: Some(false),
                        retry_after: None,
                        code: None,
                    },
                ));
                break 'calls;
            }
            // The lane's own identity rides the detail, because a fan
            // is N lanes answering at once: without it, a five-take fan
            // reads as five interleaved "transcribe" lines no reader
            // can tell apart, and the window cannot say which take a
            // reading belongs to.
            let detail = format!("lane {}/{}: {}", group_at + 1, groups_len, call.tool);
            self.emit(
                running.clone(),
                AutoEditProgress::new(
                    stage,
                    index,
                    total,
                    run_started.elapsed(),
                    Duration::ZERO,
                    detail,
                ),
            );
            let mut attempt = 1;
            loop {
                let made =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| caller.call(call)));
                let made = match made {
                    Ok(made) => made,
                    Err(panic) => {
                        let what = if let Some(text) = panic.downcast_ref::<&str>() {
                            (*text).to_owned()
                        } else if let Some(text) = panic.downcast_ref::<String>() {
                            text.clone()
                        } else {
                            "without a message".to_owned()
                        };
                        failure = Some(AutoEditError::new(
                            stage,
                            Some(call.clone()),
                            ToolError {
                                message: format!("the tool panicked: {what}"),
                                retryable: Some(false),
                                retry_after: None,
                                code: None,
                            },
                        ));
                        failed_attempt = attempt;
                        break 'calls;
                    }
                };
                match made {
                    Ok(reply) => {
                        replies.push((call.clone(), reply));
                        break;
                    }
                    Err(error) => {
                        let mut error = AutoEditError::new(stage, Some(call.clone()), error);
                        if self.cancelled() {
                            failed_attempt = attempt;
                            failure = Some(error);
                            break 'calls;
                        }
                        if error.retryable && attempt < ATTEMPTS {
                            let pause =
                                error.retry_after.unwrap_or_else(|| self.pause_for(attempt));
                            if !self.wait_pause(pause) {
                                // A stop that landed inside the pause is the
                                // stop arriving: the retry it was waiting for
                                // never happens.
                                failed_attempt = attempt;
                                failure = Some(error);
                                break 'calls;
                            }
                            attempt += 1;
                            continue;
                        }
                        if error.retryable {
                            error.retry_after = Some(self.pause_for(attempt));
                        }
                        failed_attempt = attempt;
                        failure = Some(error);
                        break 'calls;
                    }
                }
            }
        }
        (failure.map(|error| (error, failed_attempt)), replies)
    }

    /// The cancelled end: roll the applied edits back, one `edit_undo`
    /// each, then land [`Cancelled`](AutoEditState::Cancelled). An undo
    /// that cannot be made stops the rollback and says so - a rollback
    /// that lied about reaching the end would be worse than one that
    /// stopped halfway and admitted it.
    ///
    /// When the run had started its render, the render is cancelled
    /// first, best-effort, by the JOB the export's own start reply
    /// named - `export_cancel` takes a job, not a path, and a cancel
    /// that named a path the schema refuses was a call that never
    /// landed: the render burned on past the stop and held the export
    /// slot the retry's own `export_start` needs. A render that was
    /// never started, or whose start reply carried no job, is not
    /// asked.
    fn cancel_run(
        &self,
        caller: &mut dyn ToolCaller,
        applied: &[Stage],
        export_job: Option<&str>,
        boundary: AutoEditProgress,
        mut receipt: Box<crate::receipt::AcceptanceReceipt>,
    ) -> RunOutcome {
        let running = self.state();
        let mut rolled_back = true;
        let mut undone_to = None;
        if let Some(job) = export_job {
            // Best-effort: a refusal here (the render already ended, the
            // tool unserved) is not the stop's failure to report - the
            // render ends on its own and the retry's own export_start
            // names a slot it cannot have.
            let _ = caller.call(&ToolCall {
                tool: "export_cancel".to_owned(),
                arguments: json!({ "job": job }),
            });
        }
        // The entry index of the oldest undo that succeeded: the undo
        // walks newest-first, so the entries it completed are exactly
        // the tail from that index. The label alone names a BLOCK, and
        // a block the undo died inside is not a block it finished -
        // the truth the eviction below keeps is the index, not the
        // label the last undo happened to carry.
        let mut oldest_undone_at: Option<usize> = None;
        for (at, stage) in applied.iter().enumerate().rev() {
            let undo = ToolCall {
                tool: EDIT_UNDO.to_owned(),
                arguments: json!({ "path": self.project().display().to_string() }),
            };
            let mut note = boundary.clone();
            note.detail = format!("cancelling: {} rolled back with edit_undo", stage.label());
            self.emit(running.clone(), note);
            match caller.call(&undo) {
                Ok(_) => {
                    undone_to = Some(*stage);
                    oldest_undone_at = Some(at);
                }
                Err(_) => {
                    rolled_back = false;
                    break;
                }
            }
        }
        // The resume record owes the rollback its truth: a stage whose
        // edits were just stepped back is not a stage the next run may
        // skip, or the resume would ship a timeline the rollback took
        // apart - and the flip side below holds just as hard, that a
        // stage whose edits still stand is never handed a fresh epoch.
        // A partial rollback stops short of the older stages - their
        // edits still stand on the timeline - so they STAY on the
        // record and the next run skips them.
        let evict: Vec<Stage> = {
            // The entry index the undo reached: everything from here
            // newest-ward was stepped back. The label the boundary
            // reports is the oldest undo's own stage; the INDEX is the
            // truth the record keeps, because a stage that issued many
            // edits is many entries, and an undo that died inside its
            // block did not finish the block.
            let from = if rolled_back {
                0
            } else {
                oldest_undone_at.unwrap_or(applied.len())
            };
            // A stage comes off the record only when the undo undid
            // EVERY entry the run's record carries for it: a stage
            // whose block straddles the boundary - some of its edits
            // stepped back, some still standing - keeps its record and
            // its epoch, and the boundary's own word (rolled_back
            // false, the stage named) is the honest report of the
            // edits the undo could not reach. Evicting the straddling
            // stage wholesale bumped its epoch, and the retry - which
            // re-derives the stage's every edit under keys the ledger
            // never answered, while the ledger never forgets a key an
            // undo undid - placed the standing edits a second time:
            // the duplicate the partial rollback was supposed to
            // repair, paid double instead.
            applied[from..]
                .iter()
                .copied()
                .collect::<BTreeSet<Stage>>()
                .into_iter()
                .filter(|stage| !applied[..from].contains(stage))
                .collect()
        };
        if !evict.is_empty() {
            // The key epochs move with the same truth, and only for the
            // stages whose edits were undone: the ledger's answer to an
            // undone key is a no-op replay, so the re-run of an undone
            // stage must mint its keys from an epoch the ledger has
            // never seen - or it would "resume" a stage whose edits the
            // rollback just removed, and the export would ship the
            // un-edited timeline as complete. A stage that stays on the
            // record never re-issues its edits, and even a fresh
            // runner's re-run of it re-issues the SAME key - its edits
            // still stand, and the ledger's no-op is the truth. The
            // epochs are written beside the edits they name, durably,
            // because the runner that rolled back is not always the
            // runner that retries: see [`Runner::key_epochs_file`].
            let mut epochs = self
                .shared
                .key_epochs
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for stage in &evict {
                *epochs.entry(*stage).or_insert(1) += 1;
            }
            store_key_epochs(self.project(), &epochs);
            let mut completed = self
                .shared
                .completed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for stage in &evict {
                completed.remove(stage);
            }
        }
        // A stage whose block the boundary cut through keeps its record,
        // and the receipt is the one record that can say so: the retry
        // skips the half-undone stage and replays its evidence as if it
        // had run whole, while its newer edits are stepped back and its
        // older ones still stand on the timeline. The standing warning
        // names the stage so the report the retry reads never shows a
        // half-undone stage as one that simply completed (A1-17).
        if !rolled_back {
            let oldest = oldest_undone_at.unwrap_or(applied.len());
            let mut stepped_back: BTreeSet<Stage> = applied[oldest..].iter().copied().collect();
            stepped_back.retain(|stage| applied[..oldest].contains(stage));
            for stage in stepped_back {
                receipt.warnings.push(format!(
                    "the {} stage is half-undone: a cancelled run's rollback stepped \
                     back its newer edits while its record and older edits still stand",
                    stage.label()
                ));
            }
        }
        let mut note = boundary;
        note.detail = "cancelled".to_owned();
        self.emit(
            AutoEditState::Cancelled {
                at: timestamp(),
                rolled_back,
                undone_to,
                receipt: Some(receipt),
            },
            note,
        );
        RunOutcome::Cancelled
    }

    /// The receipt a run that stopped early still owes its caller: the
    /// same evidence a completed run ships beside its edit - the
    /// stages, the gates, the warnings, the assets - read from whatever
    /// the run had done when it stopped. A stage that never got its
    /// turn stays `NotReached` and a gate whose measurement never
    /// landed is `Skipped`, never a pass the run did not earn: a failed
    /// or cancelled run's terminal state carries no `Completed` receipt
    /// of its own, so this partial one is the evidence the report
    /// beside the edit writes and the retry reads.
    fn partial_receipt(
        &self,
        program: &EditProgram,
        records: &[StageRecord],
        observed: &[(ToolCall, Value)],
        warnings: &[String],
    ) -> Box<crate::receipt::AcceptanceReceipt> {
        Box::new(
            AcceptanceReceipt::new(
                self.project().display().to_string(),
                program.export.display().to_string(),
                records.to_vec(),
                derive_gates_with_stages(observed, records),
                warnings.to_vec(),
            )
            .with_assets(provenance_of(observed))
            .with_rendered_export(rendered_export_of(observed)),
        )
    }

    /// One event: the state and the last event move together, so a
    /// poller and a watcher can never disagree, and the channel is
    /// best-effort - a receiver nobody reads is fine, the records are
    /// kept whatever happens to it.
    fn emit(&self, state: AutoEditState, progress: AutoEditProgress) {
        let event = AutoEditEvent {
            state: state.clone(),
            progress: progress.clone(),
        };
        *self
            .shared
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(event.clone());
        *self
            .shared
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = state;
        let _ = self
            .shared
            .events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .send(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::{DerivedStep, FanStep, ReplyGate, StageStep};
    use std::collections::VecDeque;

    /// A caller that answers from a script, one reply per call, and
    /// records every call it took.
    struct Scripted {
        replies: VecDeque<Result<Value, ToolError>>,
        calls: Vec<ToolCall>,
    }

    impl Scripted {
        fn new(replies: Vec<Result<Value, ToolError>>) -> Scripted {
            Scripted {
                replies: replies.into_iter().collect(),
                calls: Vec::new(),
            }
        }
    }

    impl ToolCaller for Scripted {
        fn call(&mut self, call: &ToolCall) -> Result<Value, ToolError> {
            self.calls.push(call.clone());
            self.replies.pop_front().unwrap_or(Ok(Value::Null))
        }
    }

    /// A caller that asks the run to stop while it is answering the one
    /// tool `when` names - the way a cancel lands mid-stage.
    struct Cancelling {
        runner: Runner,
        when: &'static str,
        replies: VecDeque<Result<Value, ToolError>>,
        calls: Vec<ToolCall>,
    }

    impl ToolCaller for Cancelling {
        fn call(&mut self, call: &ToolCall) -> Result<Value, ToolError> {
            self.calls.push(call.clone());
            if call.tool == self.when {
                self.runner.cancel();
            }
            self.replies.pop_front().unwrap_or(Ok(Value::Null))
        }
    }

    /// A caller that stands still until released - a run to race
    /// against.
    struct Gated {
        gate: mpsc::Receiver<()>,
    }

    impl ToolCaller for Gated {
        fn call(&mut self, _call: &ToolCall) -> Result<Value, ToolError> {
            self.gate.recv().expect("the gate is released");
            Ok(json!({ "valid": true }))
        }
    }

    /// A caller that refuses with the message, and nothing else.
    fn refused(message: &str) -> Result<Value, ToolError> {
        Err(ToolError {
            message: message.to_owned(),
            retryable: None,
            retry_after: None,
            code: None,
        })
    }

    fn call(tool: &str) -> ToolCall {
        ToolCall {
            tool: tool.to_owned(),
            arguments: json!({ "path": "/edits/Reel" }),
        }
    }

    fn call_with(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            tool: tool.to_owned(),
            arguments,
        }
    }

    fn program(steps: Vec<StageStep>) -> EditProgram {
        EditProgram::new(PathBuf::from("/edits/Reel/export.mp4"), steps)
    }

    #[test]
    fn a_client_cancelled_before_the_walk_is_not_erased_by_the_run_reset() {
        struct UnusedLanes;
        impl LaneFactory for UnusedLanes {
            fn lane(&self) -> Result<Box<dyn ToolCaller>, String> {
                Err("no fan was expected".to_owned())
            }
        }

        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let cancelled = AtomicBool::new(true);
        let mut caller = Scripted::new(vec![]);
        let mut program = program(vec![StageStep::run(
            Stage::Plan,
            vec![call("must_not_run")],
        )]);

        let outcome = runner.run_with_lanes_and_cancellation(
            &mut program,
            &mut caller,
            &UnusedLanes,
            &cancelled,
        );
        assert_eq!(outcome, RunOutcome::Cancelled);
        assert!(caller.calls.is_empty(), "a cancelled run made a tool call");
        // The stop still ships its receipt: the evidence of a run that
        // never walked a stage - every stage `NotReached`, no gate a
        // pass it did not earn - is still evidence, not nothing.
        let AutoEditState::Cancelled {
            receipt: Some(receipt),
            ..
        } = runner.state()
        else {
            panic!("a cancelled run shipped no receipt");
        };
        assert_eq!(receipt.stages.len(), 1);
        assert_eq!(receipt.stages[0].outcome, StageOutcome::NotReached);
    }

    /// A derive whose call hard-fails is handed the failure as a soft
    /// refusal in its own log and asked again: a shopping stage reads the
    /// refusal the way it reads an empty page - the slot is skipped, the
    /// failure a named warning - and the next slot is shopped, so one dead
    /// stock key never deletes every remaining slot. The stage completes
    /// with the warning the receipt carries.
    #[test]
    fn a_derived_step_skips_the_slot_whose_call_failed_and_shops_the_next() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            refused("the pexels key is missing"),
            Ok(json!({ "hits": [] })),
        ]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                DerivedStep::react(
                    Stage::Gather,
                    Box::new({
                        // Two slots: the first dies to the dead key, and
                        // the closure reads the runner's respite the way
                        // the gather reads an empty page - next slot.
                        let mut slot = 0usize;
                        move |log| {
                            if slot == 0 {
                                if log.last().is_some_and(|reply| {
                                    reply.get("ok").and_then(Value::as_bool) == Some(false)
                                }) {
                                    slot = 1;
                                } else {
                                    return Some(call_with("stock_search", json!({ "slot": 0 })));
                                }
                            }
                            if slot == 1 {
                                slot = 2;
                                return Some(call_with("stock_search", json!({ "slot": 1 })));
                            }
                            None
                        }
                    }),
                )
                .warn()
                .into(),
            ],
        );

        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::CompletedWithWarnings);
        let AutoEditState::CompletedWithWarnings { warnings, .. } = runner.state() else {
            panic!("a gathered-with-one-dead-slot run must complete with its warnings");
        };
        assert!(
            warnings
                .iter()
                .any(|line| line.contains("stock_search") && line.contains("pexels key")),
            "the dead slot's refusal is named: {warnings:?}"
        );
        assert_eq!(caller.calls.len(), 2, "both slots were shopped");
        assert_eq!(
            caller.calls[1].arguments["slot"], 1,
            "the second slot was next"
        );
    }

    /// The respite is earned, not granted: a closure that answers the
    /// identical call its respite just refused has not moved on, and the
    /// failure lands the way it always did - the stage fails under its
    /// own policy instead of spinning until the call bound.
    #[test]
    fn a_derived_step_that_re_asks_the_call_its_respite_refused_fails_the_stage() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            refused("the shelf is down"),
            refused("the shelf is down"),
        ]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                DerivedStep::react(
                    Stage::ScriptVoice,
                    // A closure that never reads the log: the same call,
                    // forever, whatever the runner shows it.
                    // The parameter is typed at the closure, so the
                    // signature stays higher-ranked over the log's
                    // lifetime - an inferred `|_|` narrows to one
                    // lifetime and the coercion to the boxed trait
                    // object cannot generalise it back.
                    Box::new(|_: &[Value]| Some(call_with("stock_search", json!({ "slot": 0 }))))
                        as Box<dyn FnMut(&[Value]) -> Option<ToolCall> + Send>,
                )
                .into(),
            ],
        );

        let outcome = runner.run(&mut program, &mut caller);
        // The stage's fail policy lands the spent respite: the identical
        // re-ask is a closure that would not move on, and the failure is
        // the stage's own, named by the call that would not end.
        assert!(matches!(
            outcome,
            RunOutcome::Failed(ref error) if error.message.contains("the shelf is down")
        ));
        assert_eq!(
            caller.calls.len(),
            2,
            "the respite bought exactly one re-ask"
        );
    }

    /// A derive whose own closure refuses (a plan that found nothing) is
    /// still a stage failure, never a fabricated tool call.
    #[test]
    fn a_derived_step_can_fail_without_fabricating_another_tool_call() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                DerivedStep::try_react(
                    Stage::ScriptVoice,
                    Box::new(|_| {
                        Err(ToolError {
                            message: "the media probe did not report a positive duration"
                                .to_owned(),
                            retryable: Some(false),
                            retry_after: None,
                            code: None,
                        })
                    }),
                )
                .into(),
            ],
        );

        let outcome = runner.run(&mut program, &mut caller);
        assert!(matches!(
            outcome,
            RunOutcome::Failed(ref error) if error.message.contains("positive duration")
        ));
        let AutoEditState::Failed { stage, error, .. } = runner.state() else {
            panic!("a failed derive was reported as a completed stage");
        };
        assert_eq!(stage, Stage::ScriptVoice);
        assert!(error.message.contains("positive duration"));
        assert!(
            caller.calls.is_empty(),
            "a derive failure made a fake tool call"
        );
    }

    #[test]
    fn a_failed_run_ships_the_partial_receipt_it_earned() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "valid": true })),
            refused("the read is refused"),
        ]);
        let mut program = program(vec![
            StageStep::run(Stage::Plan, vec![call("plan")]),
            StageStep::run(Stage::Timeline, vec![call("timeline_read")]),
            StageStep::run(Stage::Watch, vec![call("watch")]),
        ]);

        let outcome = runner.run(&mut program, &mut caller);
        assert!(matches!(outcome, RunOutcome::Failed(_)));
        let AutoEditState::Failed {
            receipt: Some(receipt),
            ..
        } = runner.state()
        else {
            panic!("a failed run shipped no receipt");
        };
        // The stages exactly as far as the run walked them: the plan
        // completed, the timeline failed, and the watch stage - the
        // one the run never reached - stays `NotReached` rather than
        // borrowing a verdict it did not earn.
        assert_eq!(receipt.stages[0].outcome, StageOutcome::Completed);
        assert_eq!(receipt.stages[0].calls, vec!["plan"]);
        assert_eq!(receipt.stages[1].outcome, StageOutcome::Failed);
        // The failure's own line: the stage, the tool, the sentence.
        assert_eq!(
            receipt.stages[1].failure.as_deref(),
            Some("timeline timeline_read: the read is refused")
        );
        assert_eq!(receipt.stages[2].outcome, StageOutcome::NotReached);
        // The receipt names the run it belonged to: the project and the
        // export the program had promised, whether or not it landed.
        assert_eq!(receipt.project, "/edits/Reel");
        assert_eq!(receipt.export, "/edits/Reel/export.mp4");
    }

    #[test]
    fn a_run_cancelled_mid_stage_ships_the_receipt_of_what_had_landed() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        // The plan answers, then the timeline's call asks for the stop
        // as it fails - the way a cancel lands mid-stage: a stop asked
        // while a call was in flight lands cancelled, not failed.
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "timeline_read",
            replies: vec![
                Ok(json!({ "valid": true })),
                refused("the read stopped: the run was asked to stop"),
            ]
            .into_iter()
            .collect(),
            calls: Vec::new(),
        };
        let mut program = program(vec![
            StageStep::run(Stage::Plan, vec![call("plan")]),
            StageStep::run(Stage::Timeline, vec![call("timeline_read")]),
        ]);

        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::Cancelled);
        let AutoEditState::Cancelled {
            receipt: Some(receipt),
            ..
        } = runner.state()
        else {
            panic!("a cancelled run shipped no receipt");
        };
        // What had landed before the stop: the plan completed, and the
        // stage the stop landed in never finished, so it stays
        // `NotReached` - the receipt claims no completed work the
        // rollback took back off the timeline.
        assert_eq!(receipt.stages[0].outcome, StageOutcome::Completed);
        assert_eq!(receipt.stages[1].outcome, StageOutcome::NotReached);
    }

    #[test]
    fn a_derived_step_derives_its_calls_from_the_earlier_replies() {
        // The tighten that reads the voiceSignals reply: the second stage
        // builds its calls from what the first one measured, and the run
        // drives them exactly as it drives the static ones.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "pauses": [
                { "start": 4.0, "end": 7.0, "class": "dead_air", "keep": false },
            ]})),
            Ok(json!({ "cut": 1 })),
        ]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(Stage::VoiceSignals, vec![call("voice_signals")]).into(),
                DerivedStep::react(
                    Stage::Timeline,
                    Box::new({
                        let mut issued = 0;
                        move |log| {
                            let mut cuts = Vec::new();
                            for reply in log {
                                if let Some(pauses) = reply.get("pauses").and_then(Value::as_array)
                                {
                                    for pause in pauses {
                                        if pause.get("class") == Some(&json!("dead_air")) {
                                            cuts.push(call_with(
                                                "clip_cut_spans",
                                                json!({ "spans": [[
                                                    pause["start"], pause["end"]
                                                ]]}),
                                            ));
                                        }
                                    }
                                }
                            }
                            let next = issued < cuts.len();
                            issued += 1;
                            next.then(|| cuts[issued - 1].clone())
                        }
                    }),
                )
                .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::Completed);
        // The derived call names the measured span, not a guess.
        assert_eq!(caller.calls.len(), 2);
        assert_eq!(caller.calls[1].tool, "clip_cut_spans");
        assert_eq!(
            caller.calls[1].arguments["spans"][0],
            json!([4.0, 7.0]),
            "the derived call carries the reply's own numbers"
        );
        // Both stages joined the resume record.
        let AutoEditState::Completed { .. } = runner.state() else {
            panic!("the run completed");
        };
    }

    #[test]
    fn a_derived_step_that_finds_nothing_completes_the_stage() {
        // No dead air is a tighten that succeeded, not one that failed.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Ok(json!({ "pauses": [] }))]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(Stage::VoiceSignals, vec![call("voice_signals")]).into(),
                DerivedStep::react(
                    Stage::Timeline,
                    Box::new(|log| {
                        let dead_air = log
                            .iter()
                            .filter_map(|reply| reply.get("pauses").and_then(Value::as_array))
                            .flatten()
                            .any(|pause| pause.get("class") == Some(&json!("dead_air")));
                        dead_air.then(|| call("clip_cut_spans"))
                    }),
                )
                .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::Completed);
        assert_eq!(caller.calls.len(), 1, "the derived stage made no calls");
    }

    #[test]
    fn a_degraded_measurement_is_preserved_as_a_run_and_receipt_warning() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Ok(json!({
            "ok": true,
            "status": "degraded",
            "degradations": ["voice-signals binary absent: prosody/forensics/speakers/NER missing"],
        }))]);
        let mut program = program(vec![StageStep::run(
            Stage::VoiceSignals,
            vec![call("voice_signals")],
        )]);

        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::CompletedWithWarnings);
        let AutoEditState::CompletedWithWarnings {
            warnings, receipt, ..
        } = runner.state()
        else {
            panic!("a degraded measurement must finish with its warning visible");
        };
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("voice-signals / voice_signals"));
        assert!(warnings[0].contains("prosody/forensics/speakers/NER missing"));
        let receipt = receipt.expect("the acceptance receipt is present");
        assert_eq!(receipt.warnings, warnings);
        assert_eq!(receipt.stages[0].outcome, StageOutcome::Completed);
    }

    #[test]
    fn a_handled_soft_tool_failure_is_preserved_as_a_run_warning() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Ok(json!({
            "ok": false,
            "error": "could not inspect the placed SFX file",
        }))]);
        let mut program = program(vec![StageStep::run(
            Stage::Sfx,
            vec![call_with(
                "sense_sound",
                json!({ "action": "check_placement", "path": "/sounds/hit.wav" }),
            )],
        )]);

        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::CompletedWithWarnings);
        let AutoEditState::CompletedWithWarnings {
            warnings, receipt, ..
        } = runner.state()
        else {
            panic!("a handled soft failure must remain visible in the run");
        };
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("sfx / sense_sound (check_placement)"));
        assert!(warnings[0].contains("could not inspect the placed SFX file"));
        assert_eq!(
            receipt.expect("the acceptance receipt is present").warnings,
            warnings
        );
    }

    #[test]
    fn the_lane_budget_spends_the_machine_and_not_the_take_count() {
        const GIB: u64 = 1024 * 1024 * 1024;
        // The 4 GiB laptop (two threads, a twenty-take script): the RAM
        // buys two lanes and never twenty - the OOM shape this budget
        // exists to refuse.
        assert_eq!(lane_budget_pure(20, Some(4 * GIB), 2), 2);
        // Eight gigabytes is a lot of machine until twenty workers each
        // take their gigabyte and a half: five lanes, not twenty.
        assert_eq!(lane_budget_pure(20, Some(8 * GIB), 8), 5);
        // The threads are a ceiling too: RAM to spare, four cores.
        assert_eq!(lane_budget_pure(20, Some(8 * GIB), 4), 4);
        // A workstation takes its whole fan.
        assert_eq!(lane_budget_pure(20, Some(16 * GIB), 8), 8);
        // A short fan never serialises: two groups, two lanes.
        assert_eq!(lane_budget_pure(2, Some(4 * GIB), 2), 2);
        // One group is one lane, on anything.
        assert_eq!(lane_budget_pure(1, Some(1 * GIB), 2), 1);
        // No answer from the kernel: the middle shelf, half the threads
        // capped at four - never the whole take count unsized.
        assert_eq!(lane_budget_pure(20, None, 4), 2);
        assert_eq!(lane_budget_pure(20, None, 32), 4);
        // Nothing to run: no lanes at all.
        assert_eq!(lane_budget_pure(0, Some(8 * GIB), 4), 0);
    }

    #[test]
    fn the_lane_budget_reads_the_kernel_not_a_guess() {
        // A Linux answers, and the answer is bytes the budget can spend.
        let read = available_memory();
        if read.is_some() {
            assert!(
                read.expect("checked above") >= 256 * 1024 * 1024,
                "{read:?}"
            );
            // The budget on this machine is at most the machine's own
            // lanes, whatever the group count.
            assert!(lane_budget(1_000) >= 1);
            assert!(lane_budget(1_000) <= 64);
        }
    }

    #[test]
    fn panicked_lane_words_name_the_panic() {
        let words: Result<(), Box<dyn std::any::Any + Send>> = Err(Box::new("lane broke"));
        assert_eq!(panic_words(&words), "lane broke");
        let words: Result<(), Box<dyn std::any::Any + Send>> =
            Err(Box::new("a longer one".to_owned()));
        assert_eq!(panic_words(&words), "a longer one");
        let quiet: Result<(), Box<dyn std::any::Any + Send>> = Err(Box::new(7usize));
        assert_eq!(panic_words(&quiet), "without a message");
        let fine: Result<(), Box<dyn std::any::Any + Send>> = Ok(());
        assert_eq!(panic_words(&fine), "without a message");
    }

    #[test]
    fn a_fan_step_runs_its_groups_and_merges_the_replies() {
        // Two takes, two lanes: both groups run, and the replies of both
        // reach the gate check together.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(Vec::new());
        let lanes = FanLanes::default();
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                FanStep::fan(
                    Stage::Transcribe,
                    vec![
                        vec![call_with("transcribe", json!({ "path": "/takes/one.wav" }))],
                        vec![call_with("transcribe", json!({ "path": "/takes/two.wav" }))],
                    ],
                )
                .gate(ReplyGate::AtLeast {
                    field: "segmentCount",
                    minimum: 1.0,
                    what: "a lane transcribed nothing",
                })
                .into(),
            ],
        );
        lanes.seed(vec![
            vec![Ok(json!({ "segments": [{}], "segmentCount": 1 }))],
            vec![Ok(json!({ "segments": [{}, {}], "segmentCount": 2 }))],
        ]);
        let outcome = runner.run_with_lanes(&mut program, &mut caller, &lanes);
        assert_eq!(outcome, RunOutcome::Completed);
        assert_eq!(lanes.asked(), 2, "one lane per group was minted");
        // The one caller was never asked: the lanes did the work.
        assert_eq!(caller.calls.len(), 0);
    }

    #[test]
    fn a_fan_step_without_lanes_still_runs_on_the_one_caller() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "segments": [{}] })),
            Ok(json!({ "segments": [{}, {}] })),
        ]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                FanStep::fan(
                    Stage::Transcribe,
                    vec![
                        vec![call_with("transcribe", json!({ "path": "/takes/one.wav" }))],
                        vec![call_with("transcribe", json!({ "path": "/takes/two.wav" }))],
                    ],
                )
                .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::Completed);
        assert_eq!(caller.calls.len(), 2, "both groups ran, in order");
        assert_eq!(caller.calls[0].arguments["path"], "/takes/one.wav");
        assert_eq!(caller.calls[1].arguments["path"], "/takes/two.wav");
    }

    #[test]
    fn a_fan_step_without_lanes_leaves_each_reply_once() {
        // The regression this test holds: a fan step run on the one
        // caller - no lanes - used to leave every group reply in the log
        // TWICE. The drive pushed each reply into the log as it drew it,
        // and the merge afterwards extended the same log with the same
        // replies again, so a caller of the plain `run` handed every
        // later derived step a doubled memory - and the log is what a
        // later derived step reads: a doubled reply is a doubled
        // caption, a doubled cut. The merge is the log's single write
        // point for a fan's replies now, lanes or not.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "take": "one" })),
            Ok(json!({ "take": "two" })),
        ]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                FanStep::fan(
                    Stage::Transcribe,
                    vec![
                        vec![call_with("transcribe", json!({ "path": "one" }))],
                        vec![call_with("transcribe", json!({ "path": "two" }))],
                    ],
                )
                .into(),
                // A reader that answers with one call per reply the log
                // actually carries, in group order: a doubled log would
                // draw doubled calls, in the log's own doubled order.
                DerivedStep::react(
                    Stage::Timeline,
                    Box::new({
                        let mut issued = 0;
                        move |log| {
                            let takes: Vec<&str> = log
                                .iter()
                                .filter_map(|reply| reply.get("take").and_then(Value::as_str))
                                .collect();
                            let next = issued < takes.len();
                            issued += 1;
                            next.then(|| {
                                call_with("clip_cut_spans", json!({ "take": takes[issued - 1] }))
                            })
                        }
                    }),
                )
                .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::Completed);
        // The fan's own two calls, then one reader call per reply the
        // log carried: a doubled log would have drawn four.
        assert_eq!(caller.calls.len(), 4, "each fan reply reached the log once");
        assert_eq!(caller.calls[2].arguments["take"], "one");
        assert_eq!(caller.calls[3].arguments["take"], "two");
    }

    #[test]
    fn a_warn_tools_stage_warns_its_tools_and_holds_its_gate() {
        // The plan stage's own stance, held as a runner law: a call that
        // fails is a warning the run ships - a cold shelf, a network the
        // beat analysis never reached - while the stage's gate stays
        // hard, and a reply that fails it stops the run rather than
        // letting an edit the program cannot justify ship as one more
        // warning.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));

        // A tool's failure is warned, and the run completes.
        let mut caller = Scripted::new(vec![
            Err(ToolError {
                message: "the shelf is cold".to_owned(),
                retryable: Some(false),
                retry_after: None,
                code: None,
            }),
            Ok(json!({ "valid": true })),
        ]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(Stage::Plan, vec![call_with("plan_validate", json!({}))])
                    .warn_tools()
                    .gate(ReplyGate::True {
                        field: "valid",
                        what: "the plan the run wrote did not validate",
                    })
                    .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(
            outcome,
            RunOutcome::CompletedWithWarnings,
            "a warn-tools stage warns its tool's own failure"
        );

        // The same stage, the same warning tools, a gate that refuses:
        // the run fails, because the gate is the one thing the run
        // cannot run without.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Ok(json!({ "valid": false }))]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(Stage::Plan, vec![call_with("plan_validate", json!({}))])
                    .warn_tools()
                    .gate(ReplyGate::True {
                        field: "valid",
                        what: "the plan the run wrote did not validate",
                    })
                    .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert!(
            matches!(outcome, RunOutcome::Failed(_)),
            "a warn-tools stage holds its gate hard: {outcome:?}"
        );
    }

    #[test]
    fn a_strict_stage_whose_proof_call_failed_fails_the_run() {
        // The preflight's download step is built strict (the soft VLM
        // eye is its own warned step beside it): the wait that failed -
        // the job ended failed, and the wait tool says so as its own
        // refusal - fails the stage under the ordinary policy, so the
        // run stops HERE, named and early, rather than shipping a
        // warning past a model the next stages need and dying where
        // they spend it. The warn-tools stage beside it keeps the
        // cold-machine contract a soft refusal ships.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Err(ToolError {
            message: "the job analysis_wait waited on ended failed: disk".to_owned(),
            retryable: Some(false),
            retry_after: None,
            code: None,
        })]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(
                    Stage::Preflight,
                    vec![call_with("analysis_wait", json!({ "job": "j1" }))],
                )
                .gate(ReplyGate::Word {
                    field: "state",
                    equals: "done",
                    what: "a model the run's preflight waited for did not arrive",
                })
                .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert!(
            matches!(outcome, RunOutcome::Failed(_)),
            "a failed download is a failed preflight, not a warning to ship past: {outcome:?}"
        );
        // The failure keeps the tool's own words - the model that died
        // is named in the run's answer, not the gate's abstract sentence.
        if let RunOutcome::Failed(error) = outcome {
            assert!(
                error.line().contains("ended failed"),
                "the tool's own sentence is the failure: {}",
                error.line()
            );
        }
    }

    #[test]
    fn a_warn_tools_stage_whose_tool_failed_but_gate_landed_passes_warned() {
        // The other half of the same law: the soft tool's refusal is
        // shipped as a warning when the gate's own proof did land and
        // passed - the local VLM setup that refused while every model
        // download settled done. The gate is judged on what arrived,
        // never on what failed around it.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "state": "done", "job": "j1" })),
            Err(ToolError {
                message: "the local VLM setup refused: no network".to_owned(),
                retryable: Some(false),
                retry_after: None,
                code: None,
            }),
        ]);
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(
                    Stage::Preflight,
                    vec![
                        call_with("analysis_wait", json!({ "job": "j1" })),
                        call_with("local_vlm", json!({ "action": "setup" })),
                    ],
                )
                .warn_tools()
                .gate(ReplyGate::Word {
                    field: "state",
                    equals: "done",
                    what: "a model the run's preflight waited for did not arrive",
                })
                .into(),
            ],
        );
        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(
            outcome,
            RunOutcome::CompletedWithWarnings,
            "a soft tool's failure warns while the gate's proof stands: {outcome:?}"
        );
    }

    #[test]
    fn a_fan_step_on_lanes_leaves_its_replies_in_the_log() {
        // The regression this test holds: a fan stage's lane replies must
        // reach the log, in group order, the way the one-caller path's
        // replies do - because every later derived step reads the log,
        // not the gate evidence. A run whose per-take transcribes rode
        // lanes used to hand the caption stage an empty log, and the
        // button shipped a video with no captions, no B-roll and no
        // accents while the same program without lanes edited fully.
        //
        // The lane answers from the call it was handed - not from a
        // pre-seeded script - because which lane serves which group is
        // the scheduler's choice, and the log's order must be provable
        // whatever it chooses.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(Vec::new());
        let lanes = EchoLanes;
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                FanStep::fan(
                    Stage::Transcribe,
                    vec![
                        vec![call_with("transcribe", json!({ "path": "one" }))],
                        vec![call_with("transcribe", json!({ "path": "two" }))],
                    ],
                )
                .into(),
                // A reader of the fan's own output: one call per take the
                // lanes transcribed, in group order, each carrying its
                // take's own marker so the order is provable.
                DerivedStep::react(
                    Stage::Timeline,
                    Box::new({
                        let mut issued = 0;
                        move |log| {
                            let takes: Vec<&str> = log
                                .iter()
                                .filter_map(|reply| reply.get("take").and_then(Value::as_str))
                                .collect();
                            let next = issued < takes.len();
                            issued += 1;
                            next.then(|| {
                                call_with("clip_cut_spans", json!({ "take": takes[issued - 1] }))
                            })
                        }
                    }),
                )
                .into(),
            ],
        );
        let outcome = runner.run_with_lanes(&mut program, &mut caller, &lanes);
        assert_eq!(outcome, RunOutcome::Completed);
        // The derived stage read BOTH lane replies - not only the first,
        // and none of them is invisible either.
        assert_eq!(caller.calls.len(), 2, "both takes reached the reader");
        assert_eq!(
            caller.calls[0].arguments["take"], "one",
            "group order is the log order"
        );
        assert_eq!(caller.calls[1].arguments["take"], "two");
    }

    #[test]
    fn edits_do_not_ride_a_fan() {
        // The rollback order of concurrent edits is not a promise the
        // runner can keep: the program that tries is refused.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(Vec::new());
        let lanes = FanLanes::default();
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![FanStep::fan(Stage::Timeline, vec![vec![call("edit_apply")]]).into()],
        );
        let RunOutcome::Failed(error) = runner.run_with_lanes(&mut program, &mut caller, &lanes)
        else {
            panic!("the run failed");
        };
        assert_eq!(error.stage, Stage::Timeline);
        assert!(
            error.message.contains("edits do not ride a fan"),
            "the refusal names the law: {}",
            error.message
        );
    }

    #[test]
    fn a_lane_that_cannot_open_is_the_lanes_failure() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(Vec::new());
        let lanes = RefusingLanes;
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![FanStep::fan(Stage::Transcribe, vec![vec![call("transcribe")]]).into()],
        );
        let RunOutcome::Failed(error) = runner.run_with_lanes(&mut program, &mut caller, &lanes)
        else {
            panic!("the run failed");
        };
        assert!(
            error.message.contains("the lane could not open"),
            "the failure names the lane: {}",
            error.message
        );
    }

    /// A lane factory whose scripts are seeded per lane before the run;
    /// each minted lane drains its own script.
    #[derive(Default)]
    struct FanLanes {
        scripts: Mutex<std::collections::VecDeque<Vec<Result<Value, ToolError>>>>,
        minted: std::sync::atomic::AtomicUsize,
    }

    /// A lane factory whose caller answers from the call it was handed,
    /// echoing the call's own `path` back as `take`. Which lane serves
    /// which group is the scheduler's choice, so a test that needs each
    /// group's own answer in the log cannot pre-seed scripts: the answer
    /// must derive from the call, as the real server's replies do.
    struct EchoLanes;

    impl LaneFactory for EchoLanes {
        fn lane(&self) -> Result<Box<dyn ToolCaller>, String> {
            Ok(Box::new(Echoing))
        }
    }

    /// The caller `EchoLanes` mints: every call is answered with its own
    /// `path`, so a group's reply is identifiable no matter which lane
    /// drew it.
    struct Echoing;

    impl ToolCaller for Echoing {
        fn call(&mut self, call: &ToolCall) -> Result<Value, ToolError> {
            Ok(json!({
                "take": call.arguments.get("path").cloned().unwrap_or(Value::Null),
                "segments": [{}],
            }))
        }
    }

    impl FanLanes {
        fn seed(&self, scripts: Vec<Vec<Result<Value, ToolError>>>) {
            *self.scripts.lock().unwrap() = scripts.into_iter().collect();
        }
        fn asked(&self) -> usize {
            self.minted.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    impl LaneFactory for FanLanes {
        fn lane(&self) -> Result<Box<dyn ToolCaller>, String> {
            self.minted
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let script = self
                .scripts
                .lock()
                .unwrap()
                .pop_front()
                .ok_or("no script left")?;
            Ok(Box::new(Draining::new(script)))
        }
    }

    /// A caller that drains a fixed script and then answers nulls.
    struct Draining {
        replies: std::collections::VecDeque<Result<Value, ToolError>>,
    }

    impl Draining {
        fn new(replies: Vec<Result<Value, ToolError>>) -> Draining {
            Draining {
                replies: replies.into_iter().collect(),
            }
        }
    }

    impl ToolCaller for Draining {
        fn call(&mut self, _call: &ToolCall) -> Result<Value, ToolError> {
            self.replies.pop_front().unwrap_or(Ok(Value::Null))
        }
    }

    /// A lane factory that cannot mint anything.
    struct RefusingLanes;

    impl LaneFactory for RefusingLanes {
        fn lane(&self) -> Result<Box<dyn ToolCaller>, String> {
            Err("the connection refused".to_owned())
        }
    }

    #[test]
    fn a_run_completes_and_reports_its_export() {
        let (runner, events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "valid": true })),
            Ok(json!({ "job": "e1" })),
            Ok(json!({ "path": "/edits/Reel/export.mp4" })),
            Ok(json!({ "overlaps": 0, "gaps": 0 })),
        ]);
        let mut program = program(vec![
            StageStep::run(Stage::Plan, vec![call("plan_validate")]),
            StageStep::run(
                Stage::Export,
                vec![call("export_start"), call("export_wait")],
            ),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Completed);
        let AutoEditState::Completed {
            export,
            duration,
            verification,
            receipt,
        } = runner.state()
        else {
            panic!("the run completed");
        };
        assert_eq!(export, PathBuf::from("/edits/Reel/export.mp4"));
        assert_eq!(verification, json!({ "overlaps": 0, "gaps": 0 }));
        assert!(duration >= Duration::ZERO);
        // The receipt is written from the run's own replies: the
        // timeline read is the only measurement, so the gates that read
        // a plan, a mix or the file are skipped, not passed.
        let receipt = receipt.expect("a completed run carries its receipt");
        assert_eq!(receipt.schema, crate::receipt::SCHEMA);
        assert_eq!(receipt.stages.len(), 3);
        assert!(receipt.stages.iter().all(|stage| stage.outcome.landed()));
        assert!(
            receipt
                .stages
                .iter()
                .all(|stage| stage.elapsed_ms.is_some()),
            "every stage that ran reports its wall-clock time"
        );
        assert!(receipt.capabilities.iter().any(|area| area.consumed));

        let received: Vec<AutoEditEvent> = events.try_iter().collect();
        // One event per stage began, one per call, one terminal.
        assert_eq!(received.len(), 8);
        let AutoEditState::Running { stage, .. } = &received[0].state else {
            panic!("the run began running");
        };
        assert_eq!(*stage, Stage::Plan);
        let last = received.last().expect("the terminal event came");
        assert!(matches!(last.state, AutoEditState::Completed { .. }));
        assert_eq!(last.progress.stage, Stage::Verify);
        assert_eq!(last.progress.stage_index, 2);
        assert_eq!(last.progress.total_stages, 3);
        assert_eq!(last.progress.detail, "the export is complete");
        // progress() reads the last event: the one source of truth.
        assert_eq!(runner.progress(), Some(last.progress.clone()));
    }

    #[test]
    fn an_acceptance_claiming_program_cannot_report_a_clean_completion() {
        // The auto-edit spine claims the whole edit, so a receipt with a
        // required gate left unmeasured is a warned completion, not a
        // clean one. A partial program records the same receipt without
        // changing its outcome - the tests above depend on that.
        let (runner, events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Ok(json!({ "valid": true }))]);
        let mut program = program(vec![StageStep::run(
            Stage::Plan,
            vec![call("plan_validate")],
        )])
        .enforcing_acceptance();
        assert_eq!(
            runner.run(&mut program, &mut caller),
            RunOutcome::CompletedWithWarnings
        );
        let AutoEditState::CompletedWithWarnings { warnings, .. } = runner.state() else {
            panic!("the run completed with warnings");
        };
        assert!(
            warnings.iter().any(|warning| {
                warning.starts_with("quality acceptance ")
                    && warning.contains("required gate(s) unmeasured")
            }),
            "{warnings:?}"
        );
        // The progress line the window shows says the same thing as the
        // state: the acceptance warning is not bolted on after the
        // terminal event was written.
        let last = events.try_iter().last().expect("the terminal event came");
        assert_eq!(
            last.progress.detail,
            "the export is complete, with warnings"
        );
    }

    #[test]
    fn a_refusal_that_is_not_the_networks_stops_at_once() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![refused("the lane is missing")]);
        let mut program = program(vec![StageStep::run(
            Stage::Timeline,
            vec![call("clip_add")],
        )]);
        let RunOutcome::Failed(error) = runner.run(&mut program, &mut caller) else {
            panic!("the run failed");
        };
        assert!(!error.retryable);
        assert_eq!(error.stage, Stage::Timeline);
        let AutoEditState::Failed { stage, attempt, .. } = runner.state() else {
            panic!("the run failed");
        };
        assert_eq!(stage, Stage::Timeline);
        assert_eq!(attempt, 1);
        assert_eq!(caller.calls.len(), 1);
    }

    #[test]
    fn a_retryable_refusal_is_tried_again() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        runner.set_pause(Duration::ZERO);
        let mut caller = Scripted::new(vec![
            refused("the connection was reset"),
            Ok(json!({ "repaired": "/tmp/take.wav" })),
        ]);
        // The wire's own name, the door: the repair action rides inside
        // the arguments (`sense_audio_repair` with an `action` of
        // `enhance_speech`), and the retry table answers the door the
        // call actually names.
        let mut program = program(vec![StageStep::run(
            Stage::AudioRepair,
            vec![call("sense_audio_repair")],
        )]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Completed);
        // The same call, made twice: the first refused, the second
        // landed. The call names the door the repair stage actually
        // spends (the action rides inside its arguments), the door the
        // rebuilt retry table knows.
        assert_eq!(caller.calls.len(), 2);
        assert!(
            caller
                .calls
                .iter()
                .all(|call| call.tool == "sense_audio_repair")
        );
    }

    #[test]
    fn a_retryable_refusal_gives_up_after_three_attempts() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        runner.set_pause(Duration::ZERO);
        let mut caller = Scripted::new(vec![
            refused("the index is temporarily unreachable"),
            refused("the index is temporarily unreachable"),
            refused("the index is temporarily unreachable"),
        ]);
        let mut program = program(vec![StageStep::run(
            Stage::Plan,
            vec![call("plan_validate")],
        )]);
        let RunOutcome::Failed(error) = runner.run(&mut program, &mut caller) else {
            panic!("the run failed");
        };
        assert!(error.retryable);
        // Three attempts, and the record says how long a fourth would
        // wait: the next step of the runner's own pause schedule, which
        // this test set to zero to make the retries instant.
        assert_eq!(caller.calls.len(), 3);
        let AutoEditState::Failed { attempt, .. } = runner.state() else {
            panic!("the run failed");
        };
        assert_eq!(attempt, 3);
        assert_eq!(error.retry_after, Some(Duration::ZERO));
    }

    #[test]
    fn the_pause_doubles_with_each_attempt_from_two_seconds() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        // The watcher's own cadence: two seconds, then four, then eight.
        assert_eq!(runner.pause_for(1), Duration::from_secs(2));
        assert_eq!(runner.pause_for(2), Duration::from_secs(4));
        assert_eq!(runner.pause_for(3), Duration::from_secs(8));
    }

    #[test]
    fn a_watched_stage_can_warn_instead_of_fail() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "job": "e1" })),
            Ok(json!({ "path": "/edits/Reel/export.mp4" })),
            refused("the contact sheet is blank"),
        ]);
        let mut program = program(vec![
            StageStep::run(
                Stage::Export,
                vec![call("export_start"), call("export_wait")],
            ),
            StageStep::run(Stage::Watch, vec![call("craft_critique")]).warn(),
        ]);
        assert_eq!(
            runner.run(&mut program, &mut caller),
            RunOutcome::CompletedWithWarnings
        );
        let AutoEditState::CompletedWithWarnings {
            export,
            warnings,
            verification,
            ..
        } = runner.state()
        else {
            panic!("the run completed with warnings");
        };
        assert_eq!(export, PathBuf::from("/edits/Reel/export.mp4"));
        assert_eq!(
            warnings,
            vec!["watch craft_critique: the contact sheet is blank".to_owned()]
        );
        // No Verify stage ran: the verification record stays empty.
        assert_eq!(verification, Value::Null);
    }

    #[test]
    fn a_failed_gate_fails_the_stage_that_answered_it() {
        // The silent-success shape: every call landed, and the reply the
        // stage drew said the edit failed its own measurement - a
        // loudness reading that missed the platform target.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Ok(json!({
            "integratedLufs": -19.4, "lufsError": -5.4,
            "platformTargetMet": false,
        }))]);
        let mut program = program(vec![
            StageStep::run(Stage::Verify, vec![call("measure_loudness")]).gate(
                crate::stage::ReplyGate::True {
                    field: "platformTargetMet",
                    what: "the mix missed the platform loudness target",
                },
            ),
        ]);
        let RunOutcome::Failed(error) = runner.run(&mut program, &mut caller) else {
            panic!("the run failed");
        };
        assert_eq!(error.stage, Stage::Verify);
        assert_eq!(
            error.tool_call.as_ref().map(|call| call.tool.as_str()),
            Some("measure_loudness")
        );
        assert!(!error.retryable);
        assert_eq!(
            error.message,
            "the mix missed the platform loudness target: the reply said \
             platformTargetMet=false, not true"
        );
        // The call was made once; a gate reads a landed answer, it does
        // not re-ask for a better one.
        assert_eq!(caller.calls.len(), 1);
        let AutoEditState::Failed { stage, attempt, .. } = runner.state() else {
            panic!("the run failed");
        };
        assert_eq!(stage, Stage::Verify);
        assert_eq!(attempt, 1);
    }

    #[test]
    fn a_gate_no_reply_answered_fails_the_stage() {
        // A verify nobody ran is not a verify: the call that would prove
        // the gate either did not run or did not say.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![Ok(json!({ "job": "e1" }))]);
        let mut program = program(vec![
            StageStep::run(Stage::Verify, vec![call("measure_loudness")]).gate(
                crate::stage::ReplyGate::True {
                    field: "platformTargetMet",
                    what: "the mix missed the platform loudness target",
                },
            ),
        ]);
        let RunOutcome::Failed(error) = runner.run(&mut program, &mut caller) else {
            panic!("the run failed");
        };
        assert_eq!(error.stage, Stage::Verify);
        assert!(
            error
                .message
                .contains("never answered the platformTargetMet gate")
        );
    }

    #[test]
    fn a_gate_under_the_warn_policy_ships_warned() {
        // The craft bar: a low score is a flaw the edit ships with,
        // recorded - the yellow toast - not a run thrown away.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "job": "e1" })),
            Ok(json!({ "path": "/edits/Reel/export.mp4" })),
            Ok(json!({ "pngPath": "/tmp/sheet.png" })),
            Ok(json!({ "engine": "heuristic", "overall": 6.0 })),
        ]);
        let mut program = program(vec![
            StageStep::run(
                Stage::Export,
                vec![call("export_start"), call("export_wait")],
            ),
            StageStep::run(
                Stage::Watch,
                vec![call("watch_render"), call("craft_critique")],
            )
            .warn()
            .gate(crate::stage::ReplyGate::AtLeast {
                field: "overall",
                minimum: 7.0,
                what: "the cut scored under the craft bar",
            }),
        ]);
        assert_eq!(
            runner.run(&mut program, &mut caller),
            RunOutcome::CompletedWithWarnings
        );
        let AutoEditState::CompletedWithWarnings { warnings, .. } = runner.state() else {
            panic!("the run completed with warnings");
        };
        assert_eq!(
            warnings,
            vec![
                "watch craft_critique: the cut scored under the craft bar: the \
                 reply said overall=6, under the 7 bar"
                    .to_owned()
            ]
        );
    }

    #[test]
    fn a_satisfied_gate_stays_silent() {
        // The same program, a score over the bar: the gate is not a
        // flavour the reply must carry, it is a demand it must meet.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "pngPath": "/tmp/sheet.png" })),
            Ok(json!({ "engine": "local-vlm", "overall": 8.5 })),
        ]);
        let mut program = program(vec![
            StageStep::run(
                Stage::Watch,
                vec![call("watch_render"), call("craft_critique")],
            )
            .warn()
            .gate(crate::stage::ReplyGate::AtLeast {
                field: "overall",
                minimum: 7.0,
                what: "the cut scored under the craft bar",
            }),
        ]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Completed);
    }

    #[test]
    fn a_cancel_stops_at_the_boundary_and_rolls_edits_back() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "captions_add",
            replies: vec![
                Ok(json!({ "applied": true })),
                Ok(json!({ "placed": 12 })),
                Ok(json!({ "undone": true })),
            ]
            .into_iter()
            .collect(),
            calls: Vec::new(),
        };
        let mut program = program(vec![
            StageStep::run(Stage::Timeline, vec![call(EDIT_APPLY)]),
            StageStep::run(Stage::Captions, vec![call("captions_add")]),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Cancelled);
        let AutoEditState::Cancelled {
            rolled_back,
            undone_to,
            ..
        } = runner.state()
        else {
            panic!("the run was cancelled");
        };
        assert!(rolled_back);
        assert_eq!(undone_to, Some(Stage::Timeline));
        // The rollback named the project, and the run never reached
        // Verify.
        assert!(caller.calls.iter().any(|call| {
            call.tool == EDIT_UNDO && call.arguments == json!({ "path": "/edits/Reel" })
        }));
        assert!(!caller.calls.iter().any(|call| call.tool == "timeline_read"));
    }

    #[test]
    fn a_cancel_with_nothing_applied_has_nothing_to_undo() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "plan_validate",
            replies: vec![Ok(json!({ "valid": true })), Ok(json!({ "job": "e1" }))]
                .into_iter()
                .collect(),
            calls: Vec::new(),
        };
        let mut program = program(vec![
            StageStep::run(Stage::Plan, vec![call("plan_validate")]),
            StageStep::run(Stage::Export, vec![call("export_start")]),
        ]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Cancelled);
        let AutoEditState::Cancelled {
            rolled_back,
            undone_to,
            ..
        } = runner.state()
        else {
            panic!("the run was cancelled");
        };
        assert!(rolled_back);
        assert_eq!(undone_to, None);
        assert!(!caller.calls.iter().any(|call| call.tool == EDIT_UNDO));
    }

    #[test]
    fn a_rollback_that_cannot_undo_says_so() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "captions_add",
            replies: vec![
                Ok(json!({ "applied": true })),
                Ok(json!({ "placed": 12 })),
                refused("the project is not open"),
            ]
            .into_iter()
            .collect(),
            calls: Vec::new(),
        };
        let mut program = program(vec![
            StageStep::run(Stage::Timeline, vec![call(EDIT_APPLY)]),
            StageStep::run(Stage::Captions, vec![call("captions_add")]),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Cancelled);
        let AutoEditState::Cancelled {
            rolled_back,
            undone_to,
            ..
        } = runner.state()
        else {
            panic!("the run was cancelled");
        };
        assert!(!rolled_back);
        assert_eq!(undone_to, None);
    }

    #[test]
    fn a_cancel_cancels_the_running_render_by_the_job_it_named() {
        // The render the run started is stopped by the job its own start
        // reply named - the schema of export_cancel is a job, and a stop
        // that named a path instead was a call the schema refused and
        // the `let _` swallowed: the render burned on past the stop.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "export_wait",
            replies: vec![
                Ok(json!({ "job": "j7", "path": "/edits/Reel" })),
                Ok(json!({ "state": "running", "job": "j7" })),
                Ok(json!({ "cancelled": true })),
            ]
            .into_iter()
            .collect(),
            calls: Vec::new(),
        };
        let mut program = program(vec![
            StageStep::run(
                Stage::Export,
                vec![call("export_start"), call("export_wait")],
            ),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Cancelled);
        let cancel = caller
            .calls
            .iter()
            .find(|call| call.tool == "export_cancel")
            .expect("the stop cancels the render it started");
        assert_eq!(
            cancel.arguments.get("job").and_then(Value::as_str),
            Some("j7"),
            "the cancel names the job, the one handle the tool takes: {cancel:?}"
        );
        assert!(
            cancel.arguments.get("path").is_none(),
            "a path the schema would refuse: {cancel:?}"
        );
    }

    #[test]
    fn a_completed_run_receipt_names_the_mp4_it_rendered() {
        // The completed run is the one that actually rendered, and its
        // receipt is the one a reader parses first: the rendered export
        // is read from the same evidence the partial receipt reads, not
        // left for the reader to hunt through the stage lines.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "job": "j1", "path": "/edits/Reel" })),
            Ok(json!({ "state": "done", "output": "/edits/Reel/export/auto-edit.mp4" })),
        ]);
        let mut program = program(vec![StageStep::run(
            Stage::Export,
            vec![call("export_start"), call("export_wait")],
        )]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Completed);
        let AutoEditState::Completed { receipt, .. } = runner.state() else {
            panic!("the run completed");
        };
        let receipt = receipt.expect("the completed run carries its receipt");
        assert_eq!(
            receipt.rendered_export.as_deref(),
            Some("/edits/Reel/export/auto-edit.mp4"),
            "the receipt names the file the render wrote"
        );
    }

    #[test]
    fn a_stage_whose_second_step_warned_is_not_skipped_by_the_retry() {
        // The resume record is the STAGE's, not the step's: a stage whose
        // first step landed and second step warned must leave nothing
        // skippable, or the retry would skip past the step that never
        // landed - and the record's evidence would be only the first
        // step's, never the stage's whole story.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut first = Scripted::new(vec![
            Ok(json!({ "words": 12 })),
            refused("the better ear is not on disk"),
        ]);
        let steps = vec![
            StageStep::run(Stage::Transcribe, vec![call("transcribe")]),
            StageStep::run(Stage::Transcribe, vec![call("analysis_wait")]).warn(),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ];
        let mut walked = program(steps.clone());
        assert_eq!(
            runner.run(&mut walked, &mut first),
            RunOutcome::CompletedWithWarnings
        );
        // The retry: the same program, a caller that answers everything.
        let mut second = Scripted::new(vec![
            Ok(json!({ "words": 12 })),
            Ok(json!({ "state": "done" })),
            Ok(json!({ "timeline": {} })),
        ]);
        let mut again = program(steps);
        assert_eq!(runner.run(&mut again, &mut second), RunOutcome::Completed);
        assert!(
            second.calls.iter().any(|call| call.tool == "transcribe"),
            "the first step ran again, not skipped on the second's word"
        );
        assert!(
            second.calls.iter().any(|call| call.tool == "analysis_wait"),
            "the warned step itself is retried"
        );
    }

    #[test]
    fn a_rollback_moves_only_the_undone_stages_epochs_and_the_file_carries_them() {
        // The key epochs are per stage and durable: a partial rollback
        // bumps only the stage whose edits were undone, writes the file
        // the next runner reads, and the retry a NEW runner makes mints
        // a key the ledger never answered for the undone stage while
        // keeping the standing stage's key - no duplicate edit, no
        // "completed" run over an un-edited timeline.
        let project = std::env::temp_dir().join(format!("funcut-epochs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        std::fs::create_dir_all(&project).expect("the scratch project folder");
        let steps = vec![
            StageStep::run(Stage::Timeline, vec![call(EDIT_APPLY)]),
            StageStep::run(Stage::Motion, vec![call(EDIT_APPLY)]),
            StageStep::run(Stage::Captions, vec![call("captions_add")]),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ];
        // Run one: cancelled mid-captions, and the undo of the OLDER
        // stage refuses - a partial rollback that undoes only Motion.
        let (runner, _events) = Runner::new(project.clone());
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "captions_add",
            replies: vec![
                Ok(json!({ "applied": true })),
                Ok(json!({ "applied": true })),
                Ok(json!({ "placed": 12 })),
                Ok(json!({ "undone": true })),
                refused("the project is not open"),
            ]
            .into_iter()
            .collect(),
            calls: Vec::new(),
        };
        let mut walked = program(steps.clone());
        assert_eq!(runner.run(&mut walked, &mut caller), RunOutcome::Cancelled);
        // The durable file carries exactly the undone stage, bumped once.
        let file = Runner::key_epochs_file(&project);
        let text = std::fs::read_to_string(&file).expect("the epochs file was written");
        let epochs = serde_json::from_str::<Value>(&text).expect("the epochs file parses");
        assert_eq!(
            epochs.get("epochs"),
            Some(&json!({ "motion": 2 })),
            "only the undone stage's epoch moved: {text}"
        );
        // The retry a NEW runner makes: the standing stage re-issues its
        // old key, the undone stage a fresh one.
        let key_of = |calls: &[ToolCall], stage: &str| {
            calls
                .iter()
                .find(|call| {
                    call.tool == EDIT_APPLY
                        && call
                            .arguments
                            .get("idempotencyKey")
                            .and_then(Value::as_str)
                            .is_some_and(|key| key.starts_with(stage))
                })
                .and_then(|call| {
                    call.arguments
                        .get("idempotencyKey")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
        };
        let standing_before = key_of(&caller.calls, "timeline");
        let undone_before = key_of(&caller.calls, "motion");
        assert!(
            standing_before.is_some(),
            "run one stamped the standing edit"
        );
        assert!(undone_before.is_some(), "run one stamped the undone edit");
        let (retry, _events) = Runner::new(project.clone());
        let mut second = Scripted::new(vec![
            Ok(json!({ "applied": true })),
            Ok(json!({ "applied": true })),
            Ok(json!({ "placed": 12 })),
            Ok(json!({ "timeline": {} })),
        ]);
        let mut again = program(steps);
        assert_eq!(retry.run(&mut again, &mut second), RunOutcome::Completed);
        let standing_after = key_of(&second.calls, "timeline");
        let undone_after = key_of(&second.calls, "motion");
        assert_eq!(
            standing_after.as_deref(),
            standing_before.as_deref(),
            "the standing stage re-issues the key the ledger answered"
        );
        assert_ne!(
            undone_after.as_deref(),
            undone_before.as_deref(),
            "the undone stage mints a key the ledger never answered"
        );
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn a_straddling_rollback_keeps_the_half_undone_stage_on_the_record() {
        // A stage that issued two edits is two entries, and an undo
        // that dies inside its block undid only the newer one. The
        // stage keeps its record and its epoch: evicting it wholesale
        // bumped the epoch, and the retry re-issued BOTH edits under
        // keys the ledger never answered - placing the still-standing
        // edit a second time, the duplicate the rollback was supposed
        // to repair, paid double. The fully-undone stage (Motion, whose
        // one entry the undo reached) is the one that re-runs.
        let project = std::env::temp_dir().join(format!("funcut-straddle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        std::fs::create_dir_all(&project).expect("the scratch project folder");
        let steps = vec![
            StageStep::run(Stage::Timeline, vec![call(EDIT_APPLY), call(EDIT_APPLY)]),
            StageStep::run(Stage::Motion, vec![call(EDIT_APPLY)]),
            StageStep::run(Stage::Captions, vec![call("captions_add")]),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ];
        let (runner, _events) = Runner::new(project.clone());
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "captions_add",
            replies: vec![
                Ok(json!({ "applied": true })),
                Ok(json!({ "applied": true })),
                Ok(json!({ "applied": true })),
                Ok(json!({ "placed": 12 })),
                // The undos, newest-first: motion's one entry undone,
                // the timeline block's newer edit undone, the older
                // one refused - a rollback that dies INSIDE the
                // timeline block, with motion fully behind it.
                Ok(json!({ "undone": true })),
                Ok(json!({ "undone": true })),
                refused("the project is not open"),
            ]
            .into_iter()
            .collect(),
            calls: Vec::new(),
        };
        let mut walked = program(steps.clone());
        assert_eq!(runner.run(&mut walked, &mut caller), RunOutcome::Cancelled);
        // The epochs file: only the fully-undone stage's epoch moved -
        // the straddling stage's epoch stays where the ledger's answered
        // keys left it.
        let file = Runner::key_epochs_file(&project);
        let text = std::fs::read_to_string(&file).expect("the epochs file was written");
        let epochs = serde_json::from_str::<Value>(&text).expect("the epochs file parses");
        assert_eq!(
            epochs.get("epochs"),
            Some(&json!({ "motion": 2 })),
            "the half-undone stage keeps its epoch: {text}"
        );
        // The retry on the SAME runner: the straddling stage is still on
        // the record, so its edits are not re-issued - only the fully
        // undone stage re-runs, under the fresh epoch its rollback paid
        // for - never a second copy of the edit that still stands.
        //
        // And the cancelled run's own receipt names the straddling
        // stage as half-undone: a record that says only "completed"
        // would hand the retry a stage it never has to question, when
        // half its edits were stepped back and half still stand.
        let AutoEditState::Cancelled {
            receipt: Some(receipt),
            ..
        } = runner.state()
        else {
            panic!("a cancelled run shipped no receipt");
        };
        assert!(
            receipt
                .warnings
                .iter()
                .any(|line| line.contains("the timeline stage is half-undone")),
            "the standing warning names the straddling stage: {warnings:?}",
            warnings = receipt.warnings
        );
        let mut second = Scripted::new(vec![
            Ok(json!({ "applied": true })),
            Ok(json!({ "timeline": {} })),
        ]);
        let mut again = program(steps);
        assert_eq!(runner.run(&mut again, &mut second), RunOutcome::Completed);
        let re_issued: Vec<&ToolCall> = second
            .calls
            .iter()
            .filter(|call| call.tool == EDIT_APPLY)
            .collect();
        assert_eq!(
            re_issued.len(),
            1,
            "only the fully-undone stage's edit is re-issued: {re_issued:?}"
        );
        assert!(
            re_issued[0]
                .arguments
                .get("idempotencyKey")
                .and_then(Value::as_str)
                .is_some_and(|key| key.starts_with("motion-")),
            "the re-issued edit is the undone stage's, under its fresh key: {re_issued:?}"
        );
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn an_epochs_file_from_a_schema_the_runner_does_not_know_is_a_fresh_start() {
        // The schema word is the file's own contract: a /2 whose epochs
        // may mean something else must not be read as this /1, the way
        // the reader's doc promises - and the schema this runner writes
        // is the one it reads.
        let project =
            std::env::temp_dir().join(format!("funcut-epochs-schema-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        std::fs::create_dir_all(project.join("auto-edit")).expect("the scratch folder");
        std::fs::write(
            Runner::key_epochs_file(&project),
            json!({ "schema": "funcut.auto-edit-key-epochs/2", "epochs": { "motion": 9 } })
                .to_string(),
        )
        .expect("the unknown schema is written");
        assert!(
            load_key_epochs(&project).is_empty(),
            "a file the runner does not know is a fresh start"
        );
        std::fs::write(
            Runner::key_epochs_file(&project),
            json!({ "schema": KEY_EPOCHS_SCHEMA, "epochs": { "motion": 4 } }).to_string(),
        )
        .expect("the known schema is written");
        assert_eq!(
            load_key_epochs(&project).get(&Stage::Motion),
            Some(&4),
            "the schema this runner speaks is the one it reads"
        );
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn a_store_does_not_regress_an_epoch_another_runner_bumped() {
        // Read-merge-write: a runner that began before another's
        // rollback holds a stale view, and its own later write must not
        // regress the bump the other already made durable - and a label
        // this build does not know is carried across untouched.
        let project =
            std::env::temp_dir().join(format!("funcut-epochs-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        std::fs::create_dir_all(project.join("auto-edit")).expect("the scratch folder");
        std::fs::write(
            Runner::key_epochs_file(&project),
            json!({
                "schema": KEY_EPOCHS_SCHEMA,
                "epochs": { "motion": 5, "a-stage-this-build-never-knew": 3 }
            })
            .to_string(),
        )
        .expect("the standing file is written");
        let mut ours = BTreeMap::new();
        ours.insert(Stage::Motion, 2u64);
        store_key_epochs(&project, &ours);
        let text = std::fs::read_to_string(Runner::key_epochs_file(&project)).expect("reread");
        let parsed: Value = serde_json::from_str(&text).expect("the file parses");
        assert_eq!(
            parsed["epochs"]["motion"],
            json!(5),
            "the durable bump survives a stale view's write: {text}"
        );
        assert_eq!(
            parsed["epochs"]["a-stage-this-build-never-knew"],
            json!(3),
            "a newer build's stage is carried across: {text}"
        );
        // A higher own view still wins the max.
        ours.insert(Stage::Motion, 7u64);
        store_key_epochs(&project, &ours);
        let text = std::fs::read_to_string(Runner::key_epochs_file(&project)).expect("reread");
        let parsed: Value = serde_json::from_str(&text).expect("the file parses");
        assert_eq!(parsed["epochs"]["motion"], json!(7), "the max wins: {text}");
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn a_stage_whose_middle_step_warned_is_not_skipped_by_the_retry() {
        // Three steps of one stage: the middle one warns, the last
        // lands clean - the stage carries no resume record, or the
        // retry would skip past the middle step that never truly ran,
        // with a record whose evidence never carried the warned step's
        // own calls.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut first = Scripted::new(vec![
            Ok(json!({ "words": 12 })),
            refused("the better ear is not on disk"),
            Ok(json!({ "sealed": true })),
            Ok(json!({ "timeline": {} })),
        ]);
        let steps = vec![
            StageStep::run(Stage::Transcribe, vec![call("transcribe")]),
            StageStep::run(Stage::Transcribe, vec![call("analysis_wait")]).warn(),
            StageStep::run(Stage::Transcribe, vec![call("captions_seal")]),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ];
        let mut walked = program(steps.clone());
        assert_eq!(
            runner.run(&mut walked, &mut first),
            RunOutcome::CompletedWithWarnings
        );
        // The retry: the same program, a caller that answers everything.
        let mut second = Scripted::new(vec![
            Ok(json!({ "words": 12 })),
            Ok(json!({ "state": "done" })),
            Ok(json!({ "sealed": true })),
            Ok(json!({ "timeline": {} })),
        ]);
        let mut again = program(steps);
        assert_eq!(runner.run(&mut again, &mut second), RunOutcome::Completed);
        assert!(
            second.calls.iter().any(|call| call.tool == "transcribe"),
            "the stage re-runs from its first step: the warned middle step is never skipped past"
        );
    }

    /// A stop asked for while a call is in flight - the wait a cancel
    /// aborts mid-call, `export_wait` giving up on the stop flag - lands
    /// the run cancelled, not failed: the refusal is the stop's own work,
    /// and it wins over the warn policy too, because a cancel is not a
    /// warning to be shipped past.
    #[test]
    fn a_stop_asked_mid_call_lands_cancelled_not_failed() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "export_wait",
            replies: vec![refused("stopped waiting; the export goes on")]
                .into_iter()
                .collect(),
            calls: Vec::new(),
        };
        let mut program = program(vec![
            StageStep::run(Stage::Export, vec![call("export_wait")]).warn(),
            StageStep::run(Stage::Verify, vec![call("timeline_read")]),
        ]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Cancelled);
        assert!(matches!(runner.state(), AutoEditState::Cancelled { .. }));
        // The run never reached the stage after the one it stopped in.
        assert!(!caller.calls.iter().any(|call| call.tool == "timeline_read"));
    }

    #[test]
    fn a_runner_runs_one_run_at_a_time() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let (release, gate) = mpsc::channel::<()>();
        let mut gated = Gated { gate };
        let mut on_thread = program(vec![StageStep::run(
            Stage::Plan,
            vec![call("plan_validate")],
        )]);
        let racing = runner.clone();
        let first = std::thread::spawn(move || racing.run(&mut on_thread, &mut gated));
        // The first run reaches its call and stands in the gate.
        std::thread::sleep(Duration::from_millis(100));
        let second = runner.run(
            &mut program(vec![StageStep::run(
                Stage::Plan,
                vec![call("plan_validate")],
            )]),
            &mut Scripted::new(Vec::new()),
        );
        let RunOutcome::Failed(error) = second else {
            panic!("the second run was refused");
        };
        assert!(error.message.contains("another run is already going"));
        // And the refusal touched neither the first run's state nor its
        // events: the first run is still running.
        assert!(matches!(runner.state(), AutoEditState::Running { .. }));
        release.send(()).expect("the gate opens");
        assert_eq!(
            first.join().expect("the first run finishes"),
            RunOutcome::Completed
        );
        assert!(matches!(runner.state(), AutoEditState::Completed { .. }));
    }

    #[test]
    fn a_program_without_stages_fails_at_once() {
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut program = EditProgram::new(PathBuf::from("/edits/Reel/export.mp4"), Vec::new());
        let RunOutcome::Failed(error) = runner.run(&mut program, &mut Scripted::new(Vec::new()))
        else {
            panic!("the run failed");
        };
        assert_eq!(error.message, "the program has no stages to run");
        assert!(matches!(runner.state(), AutoEditState::Failed { .. }));
    }

    #[test]
    fn a_tool_that_panics_fails_the_run_rather_than_wedging_it() {
        struct Panicking;
        impl ToolCaller for Panicking {
            fn call(&mut self, _call: &ToolCall) -> Result<Value, ToolError> {
                panic!("the sense layer lost its mind");
            }
        }
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut program = program(vec![StageStep::run(
            Stage::Plan,
            vec![call("plan_validate")],
        )]);
        let mut panicking = Panicking;
        let RunOutcome::Failed(error) = runner.run(&mut program, &mut panicking) else {
            panic!("the run failed");
        };
        assert!(error.message.contains("the sense layer lost its mind"));
        assert!(!error.retryable);
        // And the runner is not wedged: the next run runs.
        assert_eq!(
            runner.run(
                &mut program,
                &mut Scripted::new(vec![Ok(json!({ "valid": true }))])
            ),
            RunOutcome::Completed
        );
    }

    #[test]
    fn a_cancelled_runs_rolled_back_stages_leave_the_resume_record() {
        // A cancel rolls the applied edits back; a stage whose work was
        // just undone must not be a stage the next run skips, or the
        // resume ships a timeline the rollback took apart. The read-only
        // stages stay on the record - their work lives in the analysis
        // registry, not on the timeline.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        // The first stage edits; the second is cancelled mid-call.
        let mut program = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(Stage::Timeline, vec![call("edit_apply")]).into(),
                StageStep::run(Stage::Export, vec![call("export_start")]).into(),
                StageStep::run(Stage::Watch, vec![call("watch_render")]).into(),
            ],
        );
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "export_start",
            replies: vec![
                Ok(json!({ "applied": true })),
                Ok(json!({ "job": "e1" })),
                Ok(json!({ "sheet": true })),
            ]
            .into(),
            calls: Vec::new(),
        };
        let outcome = runner.run(&mut program, &mut caller);
        assert_eq!(outcome, RunOutcome::Cancelled);
        // The run's rollback undid the edit: the Timeline stage is off
        // the resume record, so the next run makes it again.
        let mut again = EditProgram::mixed(
            PathBuf::from("/edits/Reel/export.mp4"),
            vec![
                StageStep::run(Stage::Timeline, vec![call("edit_apply")]).into(),
                StageStep::run(Stage::Export, vec![call("export_start")]).into(),
                StageStep::run(Stage::Watch, vec![call("watch_render")]).into(),
            ],
        );
        let mut scripted = Scripted::new(vec![
            Ok(json!({ "applied": true })),
            Ok(json!({ "job": "e1" })),
            Ok(json!({ "sheet": true })),
        ]);
        let outcome = runner.run(&mut again, &mut scripted);
        assert_eq!(outcome, RunOutcome::Completed);
        // The edit was re-made - the first call of the second run is an
        // edit_apply, not an export_start the stale record would have
        // skipped to.
        assert_eq!(scripted.calls[0].tool, "edit_apply");
    }

    #[test]
    fn a_rollback_that_stopped_short_leaves_the_standing_edits_skippable() {
        // The other half of the rollback's truth: the undo refused at
        // the first attempt, so NOTHING was undone and the Timeline
        // stage's edits still stand. The retry must skip that stage
        // (IDEM) instead of re-running it - the old law evicted every
        // applied stage however far the undo got, and the retry's fresh
        // epoch then placed the still-standing edits a second time on a
        // timeline that already carried them.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        // Three stages, like the test this one mirrors: the cancel is
        // asked for mid-Export and lands at the boundary before Watch.
        let build = || {
            EditProgram::mixed(
                PathBuf::from("/edits/Reel/export.mp4"),
                vec![
                    StageStep::run(Stage::Timeline, vec![call("edit_apply")]).into(),
                    StageStep::run(Stage::Export, vec![call("export_start")]).into(),
                    StageStep::run(Stage::Watch, vec![call("watch_render")]).into(),
                ],
            )
        };
        let mut caller = Cancelling {
            runner: runner.clone(),
            when: "export_start",
            replies: vec![
                Ok(json!({ "applied": true })),
                Ok(json!({ "job": "e1" })),
                // The export's own best-effort cancel, answered kindly.
                Ok(json!({})),
                // The rollback's own undo: refused, so nothing was
                // undone and the edit stands.
                refused("the project is not open"),
            ]
            .into_iter()
            .collect(),
            calls: Vec::new(),
        };
        assert_eq!(runner.run(&mut build(), &mut caller), RunOutcome::Cancelled);
        let AutoEditState::Cancelled { rolled_back, .. } = runner.state() else {
            panic!("the run was cancelled");
        };
        assert!(!rolled_back, "the undo was refused");
        // The retry skips the standing edit AND its completed export:
        // its first call is the Watch the record skipped to, never a
        // second edit_apply on the timeline that still carries it.
        let mut scripted = Scripted::new(vec![Ok(json!({ "sheet": true }))]);
        let outcome = runner.run(&mut build(), &mut scripted);
        assert_eq!(outcome, RunOutcome::Completed);
        assert_eq!(
            scripted.calls[0].tool, "watch_render",
            "the standing edit and its export are skipped, not placed twice"
        );
    }

    #[test]
    fn a_completed_stage_is_skipped_by_the_next_run_on_the_same_runner() {
        // IDEM: the second run over the same program makes no calls -
        // every stage completed in the first - and a fresh() runner
        // walks the program again.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut program = program(vec![
            StageStep::run(Stage::Plan, vec![call("plan_validate")]),
            StageStep::run(Stage::Export, vec![call("export_start")]),
        ]);
        let mut first = Scripted::new(vec![
            Ok(json!({ "valid": true })),
            Ok(json!({ "job": "e1" })),
        ]);
        assert_eq!(runner.run(&mut program, &mut first), RunOutcome::Completed);
        assert_eq!(first.calls.len(), 2);
        assert_eq!(runner.completed(), vec![Stage::Plan, Stage::Export]);

        // The re-run: no calls at all, still completed.
        let mut second = Scripted::new(Vec::new());
        assert_eq!(runner.run(&mut program, &mut second), RunOutcome::Completed);
        assert!(
            second.calls.is_empty(),
            "a completed stage re-ran: {:?}",
            second.calls
        );

        // A genuinely new edit walks the program again.
        runner.fresh();
        assert!(runner.completed().is_empty());
        let mut third = Scripted::new(vec![
            Ok(json!({ "valid": true })),
            Ok(json!({ "job": "e2" })),
        ]);
        assert_eq!(runner.run(&mut program, &mut third), RunOutcome::Completed);
        assert_eq!(third.calls.len(), 2);
    }

    #[test]
    fn a_failed_run_resumes_after_its_completed_stages() {
        // IDEM: the run that fails at its second stage leaves the first
        // in the resume record; the next run takes only the failed
        // stage's calls. A caller that read the record elsewhere seeds
        // it with resume() to the same effect.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut program = program(vec![
            StageStep::run(Stage::Plan, vec![call("plan_validate")]),
            StageStep::run(Stage::Timeline, vec![call("edit_apply")]),
        ]);
        let mut first = Scripted::new(vec![
            Ok(json!({ "valid": true })),
            refused("the lane is missing"),
        ]);
        let RunOutcome::Failed(error) = runner.run(&mut program, &mut first) else {
            panic!("the run failed");
        };
        assert_eq!(error.stage, Stage::Timeline);
        assert_eq!(runner.completed(), vec![Stage::Plan]);

        let mut second = Scripted::new(vec![Ok(json!({ "applied": 3 }))]);
        assert_eq!(runner.run(&mut program, &mut second), RunOutcome::Completed);
        assert_eq!(second.calls.len(), 1, "the completed stage re-ran");
        assert_eq!(second.calls[0].tool, "edit_apply");
        assert_eq!(runner.completed(), vec![Stage::Plan, Stage::Timeline]);

        // A fresh runner seeded by resume() skips the same way.
        let (other, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        other.resume([Stage::Plan]);
        let mut seeded = Scripted::new(vec![Ok(json!({ "applied": 3 }))]);
        assert_eq!(other.run(&mut program, &mut seeded), RunOutcome::Completed);
        assert_eq!(seeded.calls.len(), 1);
        assert_eq!(seeded.calls[0].tool, "edit_apply");
    }

    #[test]
    fn every_edit_apply_carries_an_idempotency_key_the_caller_did_not_name() {
        // IDEM: the runner names each edit for the server's dedupe - a
        // deterministic key over the stage and the call - and leaves a
        // caller's own name alone.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let named = ToolCall {
            tool: EDIT_APPLY.to_owned(),
            arguments: json!({ "path": "/edits/Reel", "idempotencyKey": "mine" }),
        };
        let mut program = program(vec![StageStep::run(
            Stage::Timeline,
            vec![call(EDIT_APPLY), named],
        )]);
        let mut caller = Scripted::new(vec![Ok(json!({})), Ok(json!({}))]);
        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Completed);
        assert_eq!(caller.calls.len(), 2);
        let stamped = caller.calls[0]
            .arguments
            .get("idempotencyKey")
            .and_then(Value::as_str)
            .expect("the runner named the edit");
        assert!(
            stamped.starts_with("timeline-"),
            "the key names its stage: {stamped}"
        );
        let again = idempotency_key(
            1,
            Stage::Timeline,
            &ToolCall {
                tool: EDIT_APPLY.to_owned(),
                arguments: json!({ "path": "/edits/Reel" }),
            },
        );
        assert_eq!(stamped, again, "the key is derived, not minted");
        assert_eq!(
            caller.calls[1].arguments.get("idempotencyKey"),
            Some(&json!("mine")),
            "a caller's own key is the contract, not the runner's"
        );
    }

    #[test]
    fn the_verify_stage_keeps_the_emotion_reply_over_later_probes() {
        // The verify's answer is the emotion read - the words the export
        // says, checked against the plan. A probe that runs after it
        // (the render watch, a frame count) is not a verification, and
        // must not replace the one the report is read for.
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        let mut caller = Scripted::new(vec![
            Ok(json!({ "valid": true })),
            Ok(json!({ "job": "e1" })),
            Ok(json!({ "path": "/edits/Reel/export.mp4" })),
            Ok(json!({ "overlaps": 0, "gaps": 0 })),
            Ok(json!({ "emotion": "verified", "matchRate": 1.0 })),
            Ok(json!({ "frames": 1 })),
        ]);
        let mut program = program(vec![
            StageStep::run(Stage::Plan, vec![call("plan_validate")]),
            StageStep::run(
                Stage::Export,
                vec![call("export_start"), call("export_wait")],
            ),
            StageStep::run(
                Stage::Verify,
                vec![call("timeline_read"), call("emotion"), call("watch_render")],
            ),
        ]);

        assert_eq!(runner.run(&mut program, &mut caller), RunOutcome::Completed);
        let AutoEditState::Completed { verification, .. } = runner.state() else {
            panic!("the run completed");
        };
        assert_eq!(
            verification,
            json!({ "emotion": "verified", "matchRate": 1.0 }),
            "the later render probe must not replace the emotion verification"
        );
    }
}
