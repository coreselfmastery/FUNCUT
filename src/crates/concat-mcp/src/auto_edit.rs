// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `auto_edit`: the window's AUTO EDIT button as one MCP call.
//!
//! The button's fixed spine is [`auto_edit_program`](crate::director_program::auto_edit_program).
//! This module supplies the two things the button adds around it - a
//! sibling copy so the source project is never overwritten, and the take
//! and placement rows the program is written from - then drives the same
//! [`Runner`] through this server's own toolbox. The result is the
//! terminal state the button shows, the report and receipt it writes
//! beside the edit, and the path an agent opens next.
//!
//! The call is a start, not a wait: the tool lays the groundwork - the
//! copy, the brief, the runner - and answers a job id at once, and the
//! walk goes on without the call, on a backend of its own, because a
//! forty-minute edit must not be a forty-minute `tools/call` an agent
//! can neither watch, cancel nor outlive. The watching and the stopping
//! are their own tools (`auto_edit_status`, `job_cancel`), reading the
//! same runner the window's own button reads. The one synchronous door
//! left is [`run`], the command line's, whose process is the wait.
//!
//! The started runs live in one registry for the process, keyed by the
//! ids their starts answered, because the call that watches a run and
//! the call that stops it are never the call that started it. A
//! registry entry holds the runner (the same share the window's own
//! watcher reads, so a status poll and the button's own bar can never
//! disagree), the run's own stop flag, the runner's event feed (drained
//! into every status reply as its bounded batch of recent lines), and
//! the walk's own answer once it ended - the same value the
//! synchronous run returns, kept for the status calls that outlive the
//! run.
//!
//! The Director handoff stays the GUI's: it needs the Forge harness, a
//! model key and a skill installation, none of which belong in a
//! headless server's default call. An agent that wants the Director can
//! still run the harness itself; `auto_edit` is the deterministic edit
//! that always works.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use concat_api::{ApiError, ErrorCode};
use concat_director::{AcceptanceReceipt, AutoEditEvent, AutoEditState, RunOutcome, Runner, Stage};
use serde_json::{Value, json};

use crate::backend::{Backend, Mode};
use crate::director::{BackendToolCaller, LaneOpener};
use crate::director_program::{
    AutoEditProgramSource, auto_edit_program, auto_edit_source_from_view,
};
use crate::tools::{Context, Outcome, Toolbox};

/// Keeps the recorded copy of every take that lives outside the project.
///
/// The repair chain lands its result on the take the timeline plays - it
/// has to, because a project's clip names its media and nothing relinks
/// it - so a take imported by reference from the user's own folder would
/// be rewritten in place. The recorded file is copied into the edit's
/// own folder first, so the take as recorded always survives a repair
/// that lands badly. A take already inside the project needs no copy:
/// the project holds it.
fn keep_recorded_takes(project: &Path, source: &AutoEditProgramSource) -> Result<(), String> {
    for (index, take) in source.takes.iter().enumerate() {
        preserve_recorded_take(project, index, Path::new(&take.take))?;
    }
    Ok(())
}

/// Preserve the current bytes before the repair chain can write back to an
/// externally referenced take. Refresh an earlier snapshot on every run:
/// an old copy is not evidence of the current source. A failed copy stops
/// the edit rather than silently risking the only original.
fn preserve_recorded_take(project: &Path, index: usize, path: &Path) -> Result<(), String> {
    if path.starts_with(project) || !path.is_file() {
        return Ok(());
    }
    let folder = project.join("auto-edit");
    let metadata = match std::fs::symlink_metadata(&folder) {
        Ok(metadata) => Some(metadata),
        // The folder the runner would create has not been created yet: a
        // --no-copy run that preserves a take before any stage walked
        // once read that as a hard error and the run died at its first
        // recorded take. Create it the way the runner does - the same
        // parent the project already owns - and keep going (audit 1,
        // FC-012).
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(&folder).map_err(|error| {
                format!(
                    "could not create the recorded-takes folder {}: {error}",
                    folder.display()
                )
            })?;
            None
        }
        Err(error) => {
            return Err(format!(
                "could not inspect the recorded-takes folder {}: {error}",
                folder.display()
            ));
        }
    };
    if let Some(metadata) = metadata
        && (!metadata.is_dir() || metadata.file_type().is_symlink())
    {
        return Err(format!(
            "the recorded-takes folder {} is not a real directory",
            folder.display()
        ));
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("take.wav");
    let kept = folder.join(format!("recorded-{index:03}-{name}"));
    let mut input = std::fs::File::open(path).map_err(|error| {
        format!(
            "could not open the original take {} before repair: {error}",
            path.display()
        )
    })?;

    // Write beside the destination under an exclusive name, then rename
    // over the old snapshot. On Linux this replaces a stale file or a
    // symlink itself; it never follows a destination symlink and writes
    // through it into an unrelated file.
    let mut reserved = None;
    for attempt in 0..50 {
        let temporary = folder.join(format!(
            ".recorded-{index:03}-{name}.tmp-{}-{attempt}",
            std::process::id()
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(output) => {
                reserved = Some((temporary, output));
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "could not reserve a temporary snapshot for {}: {error}",
                    path.display()
                ));
            }
        }
    }
    let Some((temporary, mut output)) = reserved else {
        return Err(format!(
            "could not reserve a temporary snapshot for {} after 50 attempts",
            path.display()
        ));
    };
    let copied = (|| {
        std::io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        std::fs::rename(&temporary, &kept)?;
        Ok::<(), std::io::Error>(())
    })();
    if let Err(error) = copied {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!(
            "could not preserve the original take {} at {} before repair: {error}",
            path.display(),
            kept.display()
        ));
    }
    Ok(())
}

/// The headless tool has no channel metadata to inspect. Default to the
/// restrictive licensing path; personal/research use must be an explicit
/// opt-out rather than an accidental omission by an unattended caller.
fn monetized_argument(arguments: &Value) -> bool {
    arguments
        .get("monetized")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// The arguments both doors parse the same way - the synchronous command
/// line run and the job a `tools/call` starts - so a caller that spells
/// one can never be read differently by the other.
struct Arguments {
    /// The project folder, as the caller spelled it.
    path: String,
    /// Whether to edit a fresh sibling copy (the default) or the source
    /// folder where it lies.
    copy: bool,
    /// The sibling a prior run edited, when this run resumes it instead
    /// of making a fresh copy.
    resume: Option<String>,
    /// The words the run was started with - everything the program source
    /// is built from that is not the project it reads.
    words: Words,
    /// The author's own creative intent, when the caller carries one.
    brief: Option<Value>,
}

/// The words a run was started with: the authoritative wording, the
/// stock shelf, the frame and the licence word.
struct Words {
    /// The authoritative wording, when the caller carries one.
    script: Option<String>,
    /// The live stock shelf the B-roll plan names.
    stock_provider: String,
    /// The frame the edit is built for: one of the three words, or
    /// nothing at all.
    orientation: Option<String>,
    /// The licence word: true arms the gates, the unattended default.
    monetized: bool,
    /// The voice a script-voiced run speaks with, when the caller picked
    /// one: the engine's own index, spent on every section the speaking
    /// stage generates.
    voice: Option<u32>,
    /// Whether the caller asked for the timeline only: no render, no
    /// waits, the saved project is the deliverable. The default is the
    /// one-click promise the button ships - the finished MP4.
    no_export: bool,
}

/// Read the arguments the way the run always read them: `path` present
/// and spelled, `copy` defaulting true, the orientation one of the three
/// words or nothing at all - never a failure over a pick it cannot read -
/// and the licence word on the safe side. Which folder the run actually
/// needs is [`groundwork`]'s to answer, where the intent says.
fn parse_arguments(arguments: &Value) -> Result<Arguments, ApiError> {
    let path = arguments["path"]
        .as_str()
        .filter(|path| !path.trim().is_empty())
        .ok_or_else(|| ApiError::invalid("missing field `path`: the project folder"))?
        .to_owned();
    let copy = arguments
        .get("copy")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let script = arguments
        .get("script")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let stock_provider = arguments
        .get("stockProvider")
        .and_then(Value::as_str)
        .unwrap_or("pexels")
        .to_owned();
    // The orientation the run was asked to build for: one of the three
    // words, or nothing at all. Anything else is treated as nothing - the
    // run is never failed over a pick it cannot read - and nothing keeps
    // the frame the project already has, exactly as before.
    let orientation = arguments
        .get("orientation")
        .and_then(Value::as_str)
        .map(|word| word.trim().to_owned())
        .filter(|word| matches!(word.as_str(), "horizontal" | "vertical" | "square"));
    // Whether the edit is monetized, threaded into the brief and the bed
    // calls. The unattended default is the licence-safe side: non-commercial
    // beds and the research-only OpenVid shelf stay refused unless a caller
    // explicitly opts into a personal/research edit with `monetized: false`.
    let monetized = monetized_argument(arguments);
    // The voice a script-voiced run speaks with, when the caller picked
    // one: the engine's own index, spent on every section the speaking
    // stage generates. A negative number is no pick at all - the run is
    // never failed over a word it cannot spend.
    let voice = arguments
        .get("voice")
        .and_then(Value::as_i64)
        .and_then(|index| u32::try_from(index).ok());
    // Whether the caller asked for the timeline only: no render, no
    // waits, the saved project is the deliverable. The default is the
    // one-click promise the button ships - the finished MP4.
    let no_export = arguments
        .get("noExport")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // The sibling a prior run edited, when the caller carries one: the
    // run reuses that folder instead of making a fresh copy, and the
    // stages the prior run's receipt says completed are the ones this
    // run skips. A blank spelling is no resume, never a refusal over
    // it.
    let resume = arguments
        .get("resumeFrom")
        .and_then(Value::as_str)
        .map(|from| from.trim().to_owned())
        .filter(|from| !from.is_empty());
    // The author's own creative intent, when the caller carries one: the
    // same `creative-brief.json` every later turn reads, merged field by
    // field over whatever the project already persisted so a second run
    // can change the tone without losing the audience it set last time.
    let mut brief = arguments
        .get("brief")
        .filter(|brief| brief.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    // The two craft words that ride inside the brief rather than beside
    // it - the caption look and the creativity dial - so they survive
    // into every re-run the way every other creative intent does. Only
    // a word the stages actually read is written: anything else a caller
    // typed stays out of the file the run reasons from.
    for (param, field) in [("captionStyle", "captionStyle"), ("creative", "creative")] {
        if let Some(word) = arguments.get(param).and_then(Value::as_str) {
            brief[field] = json!(word);
        }
    }
    let brief = (!brief.as_object().is_some_and(|fields| fields.is_empty())).then_some(brief);
    Ok(Arguments {
        path,
        copy,
        resume,
        words: Words {
            script,
            stock_provider,
            orientation,
            monetized,
            voice,
            no_export,
        },
        brief,
    })
}

/// The half of a run the filesystem alone answers: the folder the run
/// edits - a reserved sibling copy by default, the source itself for
/// `copy: false`, or a prior run's sibling for `resumeFrom` - with the
/// creative brief merged into it, and the runner the walk will drive with
/// its events beside it. The half after this - the open, the program, the
/// walk itself, the writes - is [`walk`]'s, over a backend.
struct Groundwork {
    /// The folder the run edits.
    project: PathBuf,
    /// The project as the caller spelled it: the reply's own word for
    /// where the edit came from.
    source: String,
    /// Whether the run edits a fresh sibling copy.
    copy: bool,
    /// The runner the walk drives.
    runner: Runner,
    /// The runner's events, the caller's to forward or drop: the
    /// synchronous run drains them into its progress reporter (or drops
    /// them when nobody asked to watch), and a job keeps them for its
    /// status replies - taken out of here before the walk, which then
    /// holds none.
    events: Option<mpsc::Receiver<AutoEditEvent>>,
    /// The resume note, when the run reuses a prior run's sibling: the
    /// folder, the stages the prior receipt says landed (the ones this
    /// run skips), and the stages this run will walk again.
    resume: Option<ResumeNote>,
}

/// The resume record a `resumeFrom` run reads back: which stages the
/// prior run's receipt says landed, and which this run will walk again.
struct ResumeNote {
    /// The folder the run reuses, as the caller spelled it.
    from: String,
    /// The stages the prior receipt says landed: skipped by this run
    /// (IDEM), their work already on the timeline the runner reopens.
    completed: Vec<&'static str>,
    /// The stages this run will walk again, in the program's own order.
    re_runs: Vec<&'static str>,
}

impl ResumeNote {
    /// The note as the replies carry it: the folder, the stages skipped
    /// and the stages re-run - the same fields for the start's immediate
    /// answer and the walk's own answer when it ends.
    fn as_json(&self) -> Value {
        json!({
            "resumeFrom": self.from,
            "resumedStages": self.completed,
            "reRuns": self.re_runs,
        })
    }
}

/// Lay the groundwork for one run: validate the folder, make the sibling
/// copy the run edits (or take the source as it lies, or reuse a prior
/// run's sibling when the caller names one), merge the brief into it,
/// and stand the runner up.
fn groundwork(args: &Arguments) -> Result<Groundwork, ApiError> {
    let source = PathBuf::from(&args.path);
    if !source.is_dir() {
        return Err(ApiError::invalid(format!(
            "the project folder {} does not exist",
            args.path
        )));
    }
    // The folder the run edits: a prior run's sibling when the caller
    // names one (its completed stages are the ones this run skips, and
    // its own timeline is the one the runner reopens - a fresh copy
    // would pay for the repair, the transcription and every reading
    // again before discovering the ledger had already answered for
    // them), a fresh sibling copy by default, the source itself for
    // `copy: false`.
    let (project, copy) = if let Some(from) = args.resume.as_deref() {
        let folder = PathBuf::from(from);
        if !folder.is_dir() {
            return Err(ApiError::invalid(format!(
                "the resume folder {from} does not exist"
            )));
        }
        (folder, false)
    } else if args.copy {
        (copy_project(&source)?, true)
    } else {
        // An in-place re-edit is the one shape that eats a reel. The
        // previous run's clips still sit on the timeline the new run
        // re-cuts, so the tighten's ripple sweeps nothing it did not
        // place, an orphaned picture clip is left past the end, and the
        // watch stage re-renders a mostly-black contact sheet - measured
        // at 9 of 12 near-black frames against 2 of 12 for the copy run
        // of the same script on the same machine (KNOWN_ISSUES 21). The
        // receipt is the folder's own statement that a run finished here,
        // so the second in-place run is refused by name - pointing at the
        // copy run and at `resumeFrom` - rather than paid for and
        // rendered.
        if source.join("auto-edit-receipt.json").is_file() {
            return Err(ApiError::invalid(format!(
                "{} already carries a finished edit, so an in-place re-edit would cut over \
                 the clips that edit placed - the stragglers that render a mostly-black \
                 reel. Edit a copy (the default) or continue the finished folder with \
                 `resumeFrom`.",
                args.path
            )));
        }
        (source, false)
    };
    let project_path = project.to_string_lossy().into_owned();
    std::fs::create_dir_all(project.join("auto-edit")).map_err(|error| {
        ApiError::failed(format!(
            "could not make the auto-edit folder in {project_path}: {error}"
        ))
    })?;
    if let Some(brief) = &args.brief {
        let path = project.join("creative-brief.json");
        let mut merged = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        if let Some(fields) = brief.as_object() {
            for (key, value) in fields {
                if !value.is_null() {
                    merged.insert(key.clone(), value.clone());
                }
            }
        }
        let bytes = serde_json::to_vec_pretty(&Value::Object(merged)).map_err(|error| {
            ApiError::failed(format!("could not serialise the creative brief: {error}"))
        })?;
        std::fs::write(&path, bytes).map_err(|error| {
            ApiError::failed(format!(
                "could not write the creative brief to {}: {error}",
                path.display()
            ))
        })?;
    }

    let (runner, events) = Runner::new(project.clone());
    let resume = args
        .resume
        .as_deref()
        .map(|from| seed_resume(&runner, &project, from));
    Ok(Groundwork {
        project,
        source: args.path.clone(),
        copy,
        runner,
        events: Some(events),
        resume,
    })
}

/// Seed the runner's skip record from the prior run's receipt beside the
/// resumed sibling (IDEM): a fresh runner has no memory of the run that
/// came before, and the receipt is the durable word of what that run
/// finished - its landed stages (completed or skipped) are the ones this
/// run skips, their work already on the timeline the runner reopens. A
/// receipt that cannot be read is not a refusal: the run still reuses the
/// folder, with every stage walked again and the durable ledger answering
/// the edits that already stand as the no-ops they are - and the note says
/// which stages will run either way, so the caller knows what it is
/// paying for.
fn seed_resume(runner: &Runner, project: &Path, from: &str) -> ResumeNote {
    let completed: Vec<Stage> = std::fs::read_to_string(project.join("auto-edit-receipt.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<AcceptanceReceipt>(&text).ok())
        .map(|receipt| {
            receipt
                .stages
                .iter()
                .filter(|stage| stage.outcome.landed())
                .map(|stage| stage.stage)
                .collect()
        })
        .unwrap_or_default();
    runner.resume(completed.iter().copied());
    ResumeNote {
        from: from.to_owned(),
        completed: completed.iter().map(|stage| stage.label()).collect(),
        re_runs: Stage::ALL
            .iter()
            .copied()
            .filter(|stage| !completed.contains(stage))
            .map(Stage::label)
            .collect(),
    }
}

/// One whole run over one backend: the open, the read, the program
/// source, the walk itself with its lanes, the report and receipt
/// beside the edit, and the close that hands the project back - every
/// step after [`groundwork`]. The caller's own reporter rides the run's
/// tool calls and its stage lines when it asked for one; a job passes
/// none, its status replies read the runner instead. Answers the reply
/// value and whether the run's end is an error a caller must not read
/// as a landed edit.
fn walk(
    toolbox: &Toolbox,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    progress: Option<&(dyn Fn(f64, f64, String) + Sync)>,
    ground: Groundwork,
    words: Words,
) -> Result<(Value, bool), ApiError> {
    let Groundwork {
        project,
        source,
        copy,
        runner,
        events,
        resume,
    } = ground;
    let Words {
        script,
        stock_provider,
        orientation,
        monetized,
        voice,
        no_export,
    } = words;
    let project_path = project.to_string_lossy().into_owned();
    call_json(
        toolbox,
        backend,
        cancelled,
        "project_open",
        json!({ "path": project_path }),
    )?;
    // Every refusal from here to the close below closes what this call
    // opened first: the open took the session's claim on the project,
    // and a claim that outlives its failed run leaves the window's own
    // open refused - the project is open in another process - until the
    // server exits. A failed run must hand the project back, not hold
    // it.
    let view = match call_json(
        toolbox,
        backend,
        cancelled,
        "timeline_read",
        json!({ "path": project_path }),
    ) {
        Ok(view) => view,
        Err(error) => {
            let _ = close_project(toolbox, backend, cancelled, &project_path);
            return Err(error);
        }
    };
    let program_source = match auto_edit_source_from_view(
        &project_path,
        &view,
        script,
        stock_provider,
        orientation,
        monetized,
        voice,
        no_export,
    ) {
        Ok(source) => source,
        Err(error) => {
            let _ = close_project(toolbox, backend, cancelled, &project_path);
            return Err(ApiError::invalid(error));
        }
    };
    if let Err(error) = keep_recorded_takes(&project, &program_source) {
        let close_error = close_project(toolbox, backend, cancelled, &project_path).err();
        return Err(ApiError::failed(match close_error {
            Some(close) => format!("{error}; additionally, {close}"),
            None => error,
        }));
    }
    let mut program = auto_edit_program(&program_source);
    // The mode is read before the caller takes the backend: the lanes
    // open the way this run's own backend was opened, so a run served by
    // the window's server gets more connections to it and a headless
    // run gets APIs of this process.
    let lane_mode = backend.mode();
    // The caller's own reporter rides the run's tool calls too, so the
    // export's own percent lines reach the same stream as the stages.
    let mut caller = BackendToolCaller::new(toolbox, backend, cancelled).with_progress(progress);
    // The fan stages - the per-take repair, transcription and voice
    // reads - run side by side here the way the window's own run runs
    // them: every lane its own backend over a toolbox built for the
    // run, stopped by one flag. The client's cancellation is a borrow
    // the lanes cannot hold, so a scoped bridge carries it to their
    // flag: a fan left running after its caller hung up is minutes of
    // machine spent on an answer nobody will read.
    let lane_cancel = Arc::new(AtomicBool::new(false));
    let run_over = Arc::new(AtomicBool::new(false));
    let outcome = std::thread::scope(|scope| {
        watch_client_cancellation(scope, cancelled, &lane_cancel, &run_over, &runner);
        // The guard covers the run's own frame: a panic between the
        // calls the runner's per-call guards already catch must still
        // end the watch, or the join below never returns.
        let _run_ends = RunOverOnDrop(Arc::clone(&run_over));
        // The stage lines, drained while the run emits them: the loop
        // ends with the run (the flag the guard above sets), so the
        // join the scope makes waits for the last line before the
        // run's answer is read. The runner's event feed is the
        // stage-line stream a caller that asked for progress gets: the
        // receiver is drained while the run emits, so nothing buffers,
        // and every line names the stage it walked with the stage's
        // number over the program's total. A caller that asked for
        // none - or a job, whose events live in its registry - leaves
        // the receiver dropped (or never handed over) on purpose: a
        // receiver held and never drained buffers every progress event
        // the run emits in memory for the whole run; dropped, the
        // runner's sends fail and discard, the contract its own "a
        // receiver nobody reads is fine" note names.
        let _stage_lines = match (progress, events) {
            (Some(report), Some(events)) => {
                Some(scope.spawn(move || stage_lines(events, report, &run_over)))
            }
            // No watcher asked: the receiver drops right here, and the
            // runner's sends fail and discard - nothing buffers for a
            // run nobody is watching.
            _ => None,
        };
        let lanes = LaneOpener::new(
            lane_mode,
            Arc::new(Toolbox::new()),
            Arc::clone(&lane_cancel),
        );
        let outcome =
            runner.run_with_lanes_and_cancellation(&mut program, &mut caller, &lanes, cancelled);
        drop(_run_ends);
        outcome
    });
    let state = runner.state();
    let state_value = serde_json::to_value(&state).unwrap_or_else(|_| json!({}));
    // The report and the receipt are written beside the edit whatever the
    // run's standing; a write that cannot land is named in the answer
    // rather than silently answered as one that did.
    let mut write_errors: Vec<String> = Vec::new();
    let report = match write_report(&project, &state_value) {
        Ok(path) => Some(path),
        Err(error) => {
            write_errors.push(error);
            None
        }
    };
    let receipt = match write_receipt(&project, &state) {
        Ok(path) => path,
        Err(error) => {
            write_errors.push(error);
            None
        }
    };
    // The craft journal the next run learns from belongs to the source:
    // a copied run writes its passes into the copy, so carry them home.
    if copy && project.as_path() != Path::new(&source) {
        let from = project.join("craft-history.json");
        if from.is_file() {
            let _ = std::fs::copy(&from, Path::new(&source).join("craft-history.json"));
        }
    }
    // Leave the project closed: a headless server holds its locks until
    // it exits, and the next call may be the window opening this edit.
    // The close saves what the run left - though the run's own edits
    // autosaved as they were applied - and a save that cannot land (a
    // read-only copy, a full disk) falls back to closing without one
    // rather than leaving the claim standing behind a refused save. A
    // close that still cannot land is named in the answer, not
    // answered as if it had.
    if let Err(error) = close_project(toolbox, backend, cancelled, &project_path) {
        write_errors.push(error);
    }
    let mut value = json!({
        "project": project_path,
        "source": source,
        "copy": copy,
        "outcome": outcome_label(&outcome),
        "state": state_value,
        "report": report,
        "receipt": receipt,
    });
    if !write_errors.is_empty() {
        value["writeErrors"] = json!(write_errors);
    }
    // The resume note a started run answered at once is the same note
    // its end answers again, so a caller that read the start's answer
    // and one that read the end's never disagree about what ran.
    if let Some(note) = &resume {
        for (key, field) in note.as_json().as_object().into_iter().flatten() {
            value[key] = field.clone();
        }
    }
    // The outcome is the truth the state also carries, and the two can
    // disagree in exactly one place a fresh runner never reaches: a run
    // refused before it began ("another run is already going") answers
    // Failed with no state to show for it. The error flag must follow
    // the outcome, or a caller reads "failed" in the reply and still
    // has to parse the JSON to learn it.
    let failed = matches!(
        state,
        AutoEditState::Failed { .. } | AutoEditState::Cancelled { .. }
    ) || matches!(outcome, RunOutcome::Failed(_) | RunOutcome::Cancelled);
    Ok((value, failed))
}

/// Run the fixed AUTO EDIT spine over `path`, or over a sibling copy of
/// it, and wait. The command line's door, whose process is the wait: a
/// command whose whole purpose is the edit keeps the synchronous shape
/// it always had - its stage lines on the reporter it was handed, its
/// answer when the walk ends. The call the protocol serves never waits
/// here; it starts the run ([`start`]) and watches it from its own calls
/// ([`status`], [`cancel`]). The terminal state is returned whether the
/// run completed, warned, failed or was cancelled; a failed or cancelled
/// run is marked as an error outcome so an agent does not mistake it for
/// a finished edit.
pub fn run(toolbox: &Toolbox, arguments: Value, context: Context<'_>) -> Result<Outcome, ApiError> {
    let Context {
        backend,
        cancelled,
        progress,
    } = context;
    let args = parse_arguments(&arguments)?;
    let ground = groundwork(&args)?;
    let (mut value, failed) = walk(
        toolbox,
        // The reborrow, not the move: the walk takes the backend for the
        // run and the park below takes it back the moment the run ends.
        &mut *backend,
        cancelled,
        progress,
        ground,
        args.words,
    )?;
    // The run is over: hand the backend what it can release - the headless
    // backend parks the whisper and the voice the run loaded - and the
    // same park the started run's own thread makes beside it: a walk
    // whose process stays alive holds no claim on the critic's server
    // either, and this door - the command line's - is the one whose
    // process ends with the answer, where an unparked server is pure
    // residue.
    let parked_models = backend.idle();
    let mut parked_line = park_vision_critic();
    if !parked_models.is_empty() {
        parked_line = format!(
            "{parked_line}; the loaded models parked: {}",
            parked_models.join(", ")
        );
    }
    if let Some(object) = value.as_object_mut() {
        object.insert("parked".to_owned(), json!(parked_line));
    }
    let mut result = Outcome::json(value);
    if failed {
        result.is_error = true;
    }
    Ok(result)
}

/// One started run: the runner its status reads, the stop its cancel
/// sets, and the walk's own answer once it ended - everything the calls
/// that outlive the run that started it need.
struct Job {
    /// The runner the walk drives - the same share the window's own
    /// watcher reads, so a status poll and the button's own bar can
    /// never disagree about one run.
    runner: Runner,
    /// The job's own stop flag: [`cancel`] sets it, and the walk's own
    /// watch thread carries the rise to the lanes and the runner the
    /// way the client's hang-up bridge does for a synchronous run - the
    /// flag of a call that has already returned is no flag at all, so
    /// the job carries its own.
    stop: Arc<AtomicBool>,
    /// The folder the run edits.
    project: String,
    /// The project as the caller spelled it.
    source: String,
    /// Whether the run edits a fresh sibling copy.
    copy: bool,
    /// Whether the walk is still going: raised before the walk's thread
    /// starts and lowered when its answer lands, because a runner
    /// between its first stage and its first event answers `idle`, and
    /// a status read must never mistake that for a run that already
    /// ended.
    walking: AtomicBool,
    /// The runner's event feed, kept for the status replies: drained
    /// into every status read as its bounded batch of recent lines, the
    /// way the window's own drain thread batches them into its log.
    events: Mutex<Option<mpsc::Receiver<AutoEditEvent>>>,
    /// The walk's own answer when it ended - the same value and error
    /// flag the synchronous run returns - kept for the status calls
    /// that outlive it.
    answer: Mutex<Option<(Value, bool)>>,
}

/// The started runs, by the ids their starts answered. One registry for
/// the process, because the call that watches a run and the call that
/// stops it are never the call that started it.
fn jobs() -> &'static Mutex<HashMap<String, Arc<Job>>> {
    static JOBS: OnceLock<Mutex<HashMap<String, Arc<Job>>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The next started run's id, counted from one: a plain number, because
/// the only callers that need to know it are the ones the start's own
/// answer told.
fn next_job_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed).to_string()
}

/// The job its arguments name, or the refusal that names the id no run
/// answers. The id is spelled, so a misspelled one is a refusal naming
/// it, not a silent empty reply.
fn find_job(arguments: &Value) -> Result<(String, Arc<Job>), ApiError> {
    let id = arguments["job"]
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| ApiError::invalid("missing field `job`: the started run's id"))?
        .to_owned();
    let job = jobs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&id)
        .cloned()
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::NotFound,
                format!("no job {id}: no auto edit this server started answers it"),
            )
        })?;
    Ok((id, job))
}

/// How many of the run's event lines one status reply carries: a
/// bounded batch, so a watcher that polls sees the run's story and a
/// reply never grows with the run.
const RECENT_LINES: usize = 32;

/// The lines that arrived since the last look, drained from the run's
/// own event feed: each line names the stage it walked with the stage's
/// own detail, the way the stage-line stream a watching synchronous run
/// prints. More lines than the batch carries keep the most recent ones,
/// so a reply is bounded without losing the end of the story.
fn recent_lines(events: &mut Option<mpsc::Receiver<AutoEditEvent>>) -> Vec<String> {
    let Some(events) = events else {
        return Vec::new();
    };
    let mut lines: Vec<String> = Vec::new();
    while let Ok(event) = events.try_recv() {
        let reading = event.progress;
        lines.push(format!("{}: {}", reading.stage.label(), reading.detail));
    }
    if lines.len() > RECENT_LINES {
        lines.drain(..lines.len() - RECENT_LINES);
    }
    lines
}

/// `auto_edit` over the protocol: the start, not the wait. The call lays
/// the groundwork - the sibling copy, the brief, the runner - and
/// answers the job id, the project path and what happens next; the walk
/// itself goes on in a thread of its own, on a backend of its own
/// opened the way this call's backend was opened, because a
/// forty-minute edit must not be a forty-minute `tools/call` an agent
/// can neither watch, cancel nor outlive. Watching is
/// `auto_edit_status`'s, stopping is `job_cancel`'s, and the reply's
/// `project` is the `resumeFrom` a later run can reuse.
pub fn start(arguments: Value, context: Context<'_>) -> Result<Outcome, ApiError> {
    // The mode is read before the thread takes over: the borrow of this
    // call's backend cannot cross threads, but its mode can - the walk
    // opens its own backend the way this call's backend was opened, so
    // a run served by the window's server keeps serving through it and
    // a headless one keeps its APIs in this process.
    let mode = context.backend.mode();
    let args = parse_arguments(&arguments)?;
    let mut ground = groundwork(&args)?;
    // The runner's event feed is the job's: the walk hands none of it to
    // a reporter (nobody asked for one), and the registry's receiver is
    // the one place the run's lines are kept - drained, bounded, at
    // every status read.
    let events = ground.events.take();
    let (project, source, copy) = (
        ground.project.to_string_lossy().into_owned(),
        ground.source.clone(),
        ground.copy,
    );
    // The resume note rides both answers - the start's own and the
    // walk's when it ends - so a caller that starts a resumed run
    // knows which stages it is paying for again before it waits.
    let resume = ground.resume.as_ref().map(ResumeNote::as_json);
    let job = Arc::new(Job {
        runner: ground.runner.clone(),
        stop: Arc::new(AtomicBool::new(false)),
        project: project.clone(),
        source: source.clone(),
        copy,
        walking: AtomicBool::new(true),
        events: Mutex::new(events),
        answer: Mutex::new(None),
    });
    let id = next_job_id();
    jobs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(id.clone(), Arc::clone(&job));
    spawn_walk(mode, ground, args.words, Arc::clone(&job));
    let mut value = json!({
        "job": id,
        "project": project,
        "source": source,
        "copy": copy,
        "outcome": "started",
    });
    if let Some(note) = resume {
        for (key, field) in note.as_object().into_iter().flatten() {
            value[key] = field.clone();
        }
    }
    // What happens next, with the job's own id in the calls: an answer
    // that names its own watch and stop is one an agent can follow
    // without reading a manual.
    value["next"] = json!(format!(
        "the run goes on without this call: auto_edit_status {{\"job\": \"{id}\"}} watches it, \
         job_cancel {{\"job\": \"{id}\"}} stops it at the next stage boundary"
    ));
    Ok(Outcome::json(value))
}

/// Park the local vision critic's llama.cpp server, best-effort, and
/// say the line it answered. The watch gate's critique started a server
/// nothing ever stopped - it outlived every process that could have
/// named it, and half a gigabyte of RAM a finished run no longer needed
/// stayed resident on a machine whose next export needed it more. The
/// park stops only the loopback server this app itself started (never
/// an endpoint someone configured); a run that wants the critic again
/// starts it again.
fn park_vision_critic() -> String {
    crate::sense::local_vlm(json!({ "action": "park" }))
        .ok()
        .and_then(|outcome| outcome.structured.clone())
        .and_then(|value| value.get("parked").cloned())
        .map(|parked| {
            if parked.get("stopped") == Some(&json!(true)) {
                "the vision critic's server is parked"
            } else {
                "the vision critic's server stays as it was"
            }
            .to_owned()
        })
        .unwrap_or_else(|| "the vision critic's server stays as it was".to_owned())
}

/// Send one started run on its walk, in a thread of its own. A toolbox
/// of its own - the same one the protocol serves, so a call the runner
/// makes means exactly what the same call from an agent would - and a
/// backend of its own, both built under catch_unwind so a build-time
/// inconsistency or an unreachable backend is a failed answer with a
/// sentence, not a thread that dies quietly and leaves the job saying
/// "running" forever. Whatever the walk answers - value, refusal or
/// panic - is the job's recorded answer, and the walking flag comes
/// down with it, so a watching call never reads a run as still going
/// after its end.
fn spawn_walk(mode: Mode, ground: Groundwork, words: Words, job: Arc<Job>) {
    // The stop flag is shared by borrow and by Arc: the walk reads it
    // through its own reference, and the job below still owns it for
    // the cancel that comes after the thread has moved on.
    let stop = Arc::clone(&job.stop);
    std::thread::spawn(move || {
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let toolbox = Toolbox::new();
            let mut backend = crate::backend::open(mode).map_err(ApiError::failed)?;
            let walked = walk(&toolbox, backend.as_mut(), &stop, None, ground, words);
            // The run is over, on every ending it can have - the answer
            // or the refusal: the backend releases what the run loaded,
            // the headless backend parking the whisper and the voice a
            // finished run has no further claim on. The names ride the
            // walk's own answer; a refusal is parked just as fully, with
            // no answer to carry the line.
            let parked_models = backend.idle();
            walked.map(|(mut value, failed)| {
                if !parked_models.is_empty()
                    && let Some(object) = value.as_object_mut()
                {
                    object.insert(
                        "parked".to_owned(),
                        json!(format!(
                            "the loaded models parked: {}",
                            parked_models.join(", ")
                        )),
                    );
                }
                (value, failed)
            })
        }));
        // Park the local vision critic's llama.cpp server: the started
        // run outlives its walk, and the machine gets its half
        // gigabyte back the moment the answer lands. [`park_vision_critic`]
        // names what it did, and the line rides the answer below.
        let parked_line = park_vision_critic();
        let (mut value, failed) = match made {
            Ok(Ok(answer)) => answer,
            Ok(Err(error)) => (
                json!({
                    "project": job.project,
                    "source": job.source,
                    "copy": job.copy,
                    "outcome": "failed",
                    "error": { "message": error.to_string() },
                }),
                true,
            ),
            Err(panic) => {
                let what = if let Some(text) = panic.downcast_ref::<&str>() {
                    (*text).to_owned()
                } else if let Some(text) = panic.downcast_ref::<String>() {
                    text.clone()
                } else {
                    "the walk ended without a sentence".to_owned()
                };
                (
                    json!({
                        "project": job.project,
                        "source": job.source,
                        "copy": job.copy,
                        "outcome": "failed",
                        "error": { "message": format!("the auto edit panicked: {what}") },
                    }),
                    true,
                )
            }
        };
        // The park's own line rides the answer, so a watcher that reads
        // the run's end sees the RAM handed back named - and a park that
        // could not happen says so, instead of silence either way. A
        // walk that already parked its models said so in the same field:
        // the two lines join, and nothing the run handed back goes
        // unnamed.
        if let Some(object) = value.as_object_mut() {
            let earlier = object
                .get("parked")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let line = if earlier.is_empty() {
                parked_line
            } else {
                format!("{earlier}; {parked_line}")
            };
            object.insert("parked".to_owned(), json!(line));
        }
        *job.answer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((value, failed));
        job.walking.store(false, Ordering::Relaxed);
    });
}

/// `auto_edit_status`: one started run's standing, read the way the
/// window reads it - the runner's own state, its latest progress
/// reading, and the lines that arrived since the last look - with the
/// walk's whole answer (its outcome, report and receipt) once it ended.
/// The reply is bounded: the state and the progress are the runner's
/// own single source of truth, and the lines are a bounded batch, so a
/// watcher that polls once a minute and one that polls once a second
/// both see where the run stands without either growing the answer.
/// A failed or cancelled run answers as an error outcome, the way the
/// synchronous run's own answer does, so a watching agent's client
/// surfaces the failure instead of filing it as one more reading.
pub fn status(arguments: &Value) -> Result<Outcome, ApiError> {
    let (id, job) = find_job(arguments)?;
    let state = job.runner.state();
    let mut value = json!({
        "job": id,
        "project": job.project,
        "source": job.source,
        "copy": job.copy,
        "running": job.walking.load(Ordering::Relaxed),
        "state": serde_json::to_value(&state).unwrap_or_else(|_| json!({})),
        "progress": job
            .runner
            .progress()
            .and_then(|reading| serde_json::to_value(&reading).ok())
            .unwrap_or(Value::Null),
        "recent": recent_lines(&mut job
            .events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())),
    });
    // The walk's own answer, when it ended: the same fields the
    // synchronous run returns - outcome, report, receipt, write errors,
    // the resume note - ride the status reply, so a caller that watched
    // the run loses nothing by the asynchronous door.
    let answered = job
        .answer
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let failed = matches!(
        state,
        AutoEditState::Failed { .. } | AutoEditState::Cancelled { .. }
    ) || answered.as_ref().is_some_and(|(_, failed)| *failed);
    if let Some((answer, _)) = answered {
        for (key, field) in answer.as_object().into_iter().flatten() {
            value[key] = field.clone();
        }
    }
    let mut result = Outcome::json(value);
    if failed {
        result.is_error = true;
    }
    Ok(result)
}

/// `job_cancel`: ask a started run to stop at the next stage boundary.
/// The ask goes to both halves of the run the way a synchronous
/// client's hang-up does - the lanes' own flag (so the in-flight calls
/// of the fan stages come back) and the runner's cancel (so the joined
/// failure is a cancellation with rollback rather than an ordinary
/// failed stage) - because the job's stop flag is the walk's client
/// flag. A run that already ended is not refused: there is nothing to
/// stop, the reply says so, and the id is still the one the start
/// answered.
pub fn cancel(arguments: &Value) -> Result<Outcome, ApiError> {
    let (id, job) = find_job(arguments)?;
    let stopping = job.walking.load(Ordering::Relaxed);
    job.stop.store(true, Ordering::SeqCst);
    job.runner.cancel();
    Ok(Outcome::json(json!({
        "job": id,
        "stopping": stopping,
    })))
}

/// Close the project a run opened, saving what it left. The first close
/// saves; when the save itself is what refuses, the fallback closes
/// without one - the run's edits autosaved as they were applied, so the
/// save is a courtesy, while the claim the close releases is the thing
/// the window's next open needs gone. The sentence is the close's own
/// failure, for the caller to name in its answer.
fn close_project(
    toolbox: &Toolbox,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    path: &str,
) -> Result<(), String> {
    let saved = call_json(
        toolbox,
        backend,
        cancelled,
        "project_close",
        json!({ "path": path, "save": true }),
    );
    match saved {
        Ok(_) => Ok(()),
        Err(save_error) => {
            match call_json(
                toolbox,
                backend,
                cancelled,
                "project_close",
                json!({ "path": path, "save": false }),
            ) {
                Ok(_) => Err(format!(
                    "the run's project was closed without a save ({save_error})"
                )),
                Err(close_error) => Err(format!(
                    "the run's project could not be closed (saving said: {save_error}; \
                     closing without a save said: {close_error})"
                )),
            }
        }
    }
}

fn call_json(
    toolbox: &Toolbox,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    name: &str,
    arguments: Value,
) -> Result<Value, ApiError> {
    let outcome = toolbox
        .call(
            name,
            arguments,
            Context {
                backend,
                cancelled,
                progress: None,
            },
        )
        .ok_or_else(|| ApiError::failed(format!("the {name} tool is not on this server")))?;
    if outcome.is_error {
        let sentence = outcome
            .content
            .first()
            .and_then(|block| block["text"].as_str())
            .unwrap_or("the call was refused")
            .to_owned();
        return Err(ApiError::failed(sentence));
    }
    outcome
        .structured
        .ok_or_else(|| ApiError::failed(format!("the {name} tool answered without a result")))
}

fn outcome_label(outcome: &RunOutcome) -> &'static str {
    match outcome {
        RunOutcome::Completed => "completed",
        RunOutcome::CompletedWithWarnings => "completed-with-warnings",
        RunOutcome::Failed(_) => "failed",
        RunOutcome::Cancelled => "cancelled",
    }
}

/// Write the run's report beside the edit. The path is the answer on
/// success; the sentence is the failure the caller surfaces, so a report
/// that could not be written is named rather than answered as one that
/// was.
fn write_report(project: &Path, state_value: &Value) -> Result<String, String> {
    let report = json!({
        "schema": "funcut.auto-edit-report/1",
        "state": state_value,
        "director": {
            "used": false,
            "why": "the fixed spine ran over MCP; the Director is the GUI handoff",
        },
    });
    let path = project.join("auto-edit-report.json");
    let bytes = serde_json::to_vec_pretty(&report)
        .map_err(|error| format!("could not encode the auto-edit report: {error}"))?;
    std::fs::write(&path, bytes)
        .map(|_| path.to_string_lossy().into_owned())
        .map_err(|error| format!("could not write {}: {error}", path.display()))
}

/// Write the run's receipt beside the edit, whatever its standing: a
/// completed run's receipt and a failed or cancelled run's partial one
/// (the stages that had completed, the gates their answers had measured)
/// are both evidence the caller keeps. A state with no receipt to write
/// is `Ok(None)`, not a failure: only a receipt that existed and could
/// not be written answers `Err`.
fn write_receipt(project: &Path, state: &AutoEditState) -> Result<Option<String>, String> {
    let receipt = match state {
        AutoEditState::Completed { receipt, .. }
        | AutoEditState::CompletedWithWarnings { receipt, .. }
        | AutoEditState::Failed { receipt, .. }
        | AutoEditState::Cancelled { receipt, .. } => receipt.as_deref(),
        _ => None,
    };
    let Some(receipt) = receipt else {
        return Ok(None);
    };
    let path = project.join("auto-edit-receipt.json");
    let bytes = serde_json::to_vec_pretty(&receipt.to_json())
        .map_err(|error| format!("could not encode the auto-edit receipt: {error}"))?;
    std::fs::write(&path, bytes)
        .map(|_| path.to_string_lossy().into_owned())
        .map(Some)
        .map_err(|error| format!("could not write {}: {error}", path.display()))
}

/// The sibling folder a copy-mode run edits: `<name> edit`, then
/// `edit 2`, `edit 3`, ... so a second run never overwrites the first.
///
/// A source the caller spelled as `.` (or any path whose literal parent
/// is the empty path) has its parent and its name read from the
/// filesystem: the literal parent of `.` is `""`, and a sibling joined
/// onto `""` is created inside the project it copies.
fn sibling_path(source: &Path) -> PathBuf {
    let real = source.canonicalize().ok();
    let parent = match source.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => real
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| Path::new(".").to_path_buf()),
    };
    let stem = source
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .or_else(|| {
            real.as_deref()
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
        })
        .unwrap_or("funcut");
    for attempt in 0..50 {
        let name = if attempt == 0 {
            format!("{stem} edit")
        } else {
            format!("{stem} edit {}", attempt + 1)
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{stem} edit {}", std::process::id()))
}

fn copy_project(source: &Path) -> Result<PathBuf, ApiError> {
    let destination = reserve_sibling(source).map_err(ApiError::failed)?;
    copy_tree(source, &destination).map_err(|error| {
        ApiError::failed(format!(
            "could not copy {} to {}: {error}",
            source.display(),
            destination.display()
        ))
    })?;
    rewrite_media_paths(&destination, source)?;
    Ok(destination)
}

/// The sibling a copy-mode run edits, reserved on the filesystem the
/// moment it is chosen. `sibling_path` names the first name that does not
/// stand, and the reservation is an exclusive create, so two concurrent
/// runs that both read the same free name cannot both copy into it - the
/// second takes `edit 2` instead of writing over the first's edits. The
/// reservation is the copy's first act, so a run that fails after
/// reserving leaves an empty folder behind, not a second run's edits
/// overwritten. Fifty names taken is not a name to fall back on - an
/// unreserved folder is a folder another run can take mid-copy - it is
/// the run's own refusal, said out loud.
fn reserve_sibling(source: &Path) -> Result<PathBuf, String> {
    for _ in 0..50 {
        let candidate = sibling_path(source);
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            // Taken, whatever took it - another run's reservation or a
            // folder that predates the run: the next name is asked for.
            Err(_) => continue,
        }
    }
    Err(format!(
        "could not reserve an edit sibling beside {} after 50 attempts; \
         the folder's names are taken",
        source.display()
    ))
}

/// What a copy never carries from the source project's own root: the
/// previous run's auto-edit evidence - the report, the receipt and the
/// `auto-edit/` folder of intermediates. A second run over an earlier
/// edit would otherwise inherit the first run's artifacts as if this
/// run had written them: a run that fails before rewriting them leaves
/// the old receipt beside the new edit, and the old intermediates ship
/// in the copy as though they were this run's. The names are skipped at
/// the project's root only - a user folder that shares a reserved name
/// deeper in the tree is the user's, not the run's.
const NOT_COPIED: &[&str] = &[
    "auto-edit",
    "auto-edit-report.json",
    "auto-edit-receipt.json",
];

fn copy_tree(source: &Path, destination: &Path) -> std::io::Result<()> {
    copy_contents(source, destination, true)
}

/// [`copy_tree`]'s walk: `root` says whether `source` is the project's
/// own folder, so the reserved names above are skipped exactly where the
/// run writes them.
fn copy_contents(source: &Path, destination: &Path, root: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "concat.lock" || (root && NOT_COPIED.contains(&name.as_str())) {
            continue;
        }
        let kind = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if kind.is_dir() {
            copy_contents(&entry.path(), &target, false)?;
        } else if kind.is_file() || kind.is_symlink() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// The copy's `concat.json` names its own media, never the source's: a
/// file already inside the project is the copied one, and a file from
/// outside is copied into the sibling's `media/` folder. A missing file
/// stops the run before any edit rather than becoming a silent black
/// span. Inside and outside are decided on canonical paths, so a stored
/// `..` or a symlinked spelling cannot strip as "inside" while the
/// target the rewrite joins escapes the sibling.
fn rewrite_media_paths(destination: &Path, source: &Path) -> Result<(), ApiError> {
    let document_path = destination.join("concat.json");
    let text = std::fs::read_to_string(&document_path).map_err(|error| {
        ApiError::failed(format!(
            "could not read the copied project {}: {error}",
            document_path.display()
        ))
    })?;
    let mut document: Value = serde_json::from_str(&text).map_err(|error| {
        ApiError::failed(format!(
            "could not parse the copied project {}: {error}",
            document_path.display()
        ))
    })?;
    let media = match document.get_mut("media").and_then(Value::as_array_mut) {
        Some(media) => media,
        // A fresh project's manifest carries no media array yet - the
        // session's first save is what writes it, and a project born a
        // moment before the run has nothing in its bin. Nothing to
        // rewrite, nothing to fail over: the sibling is exactly as
        // empty as its source, and the spine's own edits write the
        // full document from their first change.
        None => return Ok(()),
    };
    // The containment test is made on real paths: `strip_prefix` matches
    // components literally, so the target it decides must not be joined
    // from a stored spelling that still carries `..` or a symlink.
    let source_root = source
        .canonicalize()
        .unwrap_or_else(|_| source.to_path_buf());
    for (index, item) in media.iter_mut().enumerate() {
        let Some(path) = item.get("path").and_then(Value::as_str) else {
            continue;
        };
        if path.trim().is_empty() {
            continue;
        }
        let original = PathBuf::from(path);
        let resolved = if original.is_absolute() {
            original
        } else {
            source.join(&original)
        };
        if !resolved.is_file() {
            return Err(ApiError::failed(format!(
                "the project's media file {} is missing; auto_edit will not edit a project \
                 whose footage cannot be opened",
                resolved.display()
            )));
        }
        let resolved = resolved.canonicalize().map_err(|error| {
            ApiError::failed(format!(
                "the project's media file {} could not be resolved: {error}",
                resolved.display()
            ))
        })?;
        let target = match resolved.strip_prefix(&source_root) {
            Ok(relative) => destination.join(relative),
            Err(_) => {
                let folder = destination.join("media");
                std::fs::create_dir_all(&folder).map_err(|error| {
                    ApiError::failed(format!(
                        "could not make the media folder {}: {error}",
                        folder.display()
                    ))
                })?;
                let name = resolved
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("media");
                let target = folder.join(format!("{index:03}-{name}"));
                std::fs::copy(&resolved, &target).map_err(|error| {
                    ApiError::failed(format!(
                        "could not copy the project's media {}: {error}",
                        resolved.display()
                    ))
                })?;
                target
            }
        };
        item["path"] = json!(target.to_string_lossy());
    }
    let bytes = serde_json::to_vec_pretty(&document).map_err(|error| {
        ApiError::failed(format!("could not write the copied project: {error}"))
    })?;
    std::fs::write(&document_path, bytes).map_err(|error| {
        ApiError::failed(format!(
            "could not write the copied project {}: {error}",
            document_path.display()
        ))
    })
}

/// Watches the client's cancellation for as long as the run goes, and
/// carries a rise to the lanes' own flag: the context's flag is a
/// borrow the lanes cannot hold, so a scoped thread does the holding.
/// `run_over` is the run's own end - the watch leaves with it, so a
/// finished run never keeps a thread parked on its caller's flag.
fn watch_client_cancellation<'env>(
    scope: &'env std::thread::Scope<'env, '_>,
    client: &'env AtomicBool,
    lanes: &Arc<AtomicBool>,
    run_over: &Arc<AtomicBool>,
    runner: &Runner,
) {
    let lanes = Arc::clone(lanes);
    let run_over = Arc::clone(run_over);
    let runner = runner.clone();
    scope.spawn(move || {
        while !run_over.load(Ordering::Relaxed) {
            if client.load(Ordering::Relaxed) {
                // Stop both sides of the fan: the backend flag releases
                // in-flight lane calls, and the runner flag makes the
                // joined failure a cancellation with rollback rather
                // than an ordinary failed/warned stage.
                lanes.store(true, Ordering::Relaxed);
                runner.cancel();
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

/// Sets the run-over flag when it drops, however the run ends: a panic
/// unwinds through the scope without running the statement that sets
/// the flag, and the watch must leave with the run or the scope's own
/// join hangs on it.
struct RunOverOnDrop(Arc<AtomicBool>);

impl Drop for RunOverOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// The stage lines a watcher asked for: the run's own events, drained
/// while they are emitted and handed to the caller's reporter with the
/// stage's number over the program's total and the stage's own label on
/// the line. The drain never waits behind the run - it polls, prints
/// what arrived, and looks again - so nothing buffers however long the
/// run stands in one stage. The loop ends with the run itself (the
/// `run_over` flag the run's guard sets), and one last pass after the
/// flag makes sure the final state's own line is printed before the
/// thread the scope joins waits on it.
fn stage_lines(
    events: std::sync::mpsc::Receiver<AutoEditEvent>,
    report: &(dyn Fn(f64, f64, String) + Sync),
    run_over: &AtomicBool,
) {
    let line = |event: AutoEditEvent| {
        let reading = event.progress;
        report(
            reading.stage_index as f64 + 1.0,
            reading.total_stages as f64,
            format!("{}: {}", reading.stage.label(), reading.detail),
        );
    };
    loop {
        while let Ok(event) = events.try_recv() {
            line(event);
        }
        if run_over.load(Ordering::Relaxed) {
            // The run is over; whatever raced the flag is still drained,
            // so the last line - the terminal state's own - is said.
            while let Ok(event) = events.try_recv() {
                line(event);
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // The record the resume tests replay: a lib build never touches it,
    // so it lives here with the only code that reads it.
    use concat_director::StageRecord;

    #[test]
    fn a_client_that_hangs_up_is_carried_to_the_runner_and_lanes() {
        let client = AtomicBool::new(false);
        let lanes = Arc::new(AtomicBool::new(false));
        let run_over = Arc::new(AtomicBool::new(false));
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        std::thread::scope(|scope| {
            // Ensure the watcher is released even if the assertion below
            // fails: a failing test must not hang the scoped join.
            let _run_ends = RunOverOnDrop(Arc::clone(&run_over));
            watch_client_cancellation(scope, &client, &lanes, &run_over, &runner);
            // The client hangs up mid-run: the watch carries the rise to
            // the lanes within its poll budget.
            client.store(true, Ordering::Relaxed);
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while !lanes.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(
                lanes.load(Ordering::Relaxed),
                "the lanes were never told the client hung up"
            );
            assert!(
                runner.cancelled(),
                "the runner was not told to cancel and roll back"
            );
        });
    }

    #[test]
    fn the_watch_leaves_with_the_run() {
        let client = AtomicBool::new(false);
        let lanes = Arc::new(AtomicBool::new(false));
        // The run is already over: the watch must leave at once rather
        // than park on the caller's flag - a returned scope is the proof.
        let run_over = Arc::new(AtomicBool::new(true));
        let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
        std::thread::scope(|scope| {
            watch_client_cancellation(scope, &client, &lanes, &run_over, &runner);
        });
        assert!(!lanes.load(Ordering::Relaxed));
        assert!(!runner.cancelled());
    }

    /// A backend that only names its mode: the start reads the mode and
    /// hands the walk a backend of its own, so a test's backend answers
    /// headless and the walk's thread opens the real one.
    struct ModeOnly;

    impl crate::backend::Backend for ModeOnly {
        fn call(&mut self, _request: concat_api::Request) -> Result<Value, ApiError> {
            unreachable!("the start reads a backend's mode, never its calls")
        }

        fn describe(&self) -> Value {
            json!({ "mode": "test" })
        }
    }

    /// One started job in the registry, standing in for a walk the test
    /// never runs: the doors the tests exercise are the registry's own
    /// reads and signals, which need no run behind them.
    fn a_standing_job(project: &Path, running: bool) -> (String, Arc<Job>) {
        let (runner, events) = Runner::new(project.to_path_buf());
        let job = Arc::new(Job {
            runner,
            stop: Arc::new(AtomicBool::new(false)),
            project: project.to_string_lossy().into_owned(),
            source: project
                .parent()
                .unwrap_or(Path::new("."))
                .join("Reel")
                .to_string_lossy()
                .into_owned(),
            copy: true,
            walking: AtomicBool::new(running),
            events: Mutex::new(Some(events)),
            answer: Mutex::new(None),
        });
        let id = next_job_id();
        jobs()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(id.clone(), Arc::clone(&job));
        (id, job)
    }

    #[test]
    fn a_status_read_answers_a_started_job() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Reel edit");
        std::fs::create_dir_all(&project).unwrap();
        let (id, job) = a_standing_job(&project, true);
        // A watching read before the first stage: the job says it is
        // going while the runner says it has not begun - both the truth,
        // neither mistaken for the other.
        let read = status(&json!({ "job": id })).expect("the status answers");
        let said = read.structured.expect("the status is JSON");
        assert_eq!(said["job"].as_str().map(str::to_owned), Some(id.clone()));
        assert_eq!(said["running"], json!(true));
        assert_eq!(said["state"]["state"], json!("idle"));
        assert!(said["progress"].is_null(), "no reading before a stage");
        assert_eq!(
            said["recent"].as_array().map(Vec::len),
            Some(0),
            "no lines before a stage"
        );
        assert!(!read.is_error, "a run that has not begun is no failure");
        // The walk's own answer, once it lands, rides the reply: the
        // watcher that outlives the run reads the same outcome the
        // synchronous door would have answered.
        *job.answer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((
            json!({ "outcome": "completed", "report": "auto-edit-report.json" }),
            false,
        ));
        job.walking.store(false, Ordering::Relaxed);
        let read = status(&json!({ "job": id })).expect("the status answers");
        let said = read.structured.expect("the status is JSON");
        assert_eq!(said["running"], json!(false));
        assert_eq!(said["outcome"], json!("completed"));
        assert_eq!(said["report"], json!("auto-edit-report.json"));
        assert!(!read.is_error, "a completed run is no failure");
        // A failed walk's answer is an error outcome, the way the
        // synchronous door answers it, so a watching client surfaces the
        // failure instead of filing it as one more reading.
        *job.answer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((
            json!({ "outcome": "failed", "error": { "message": "the stage refused" } }),
            true,
        ));
        let read = status(&json!({ "job": id })).expect("the status answers");
        assert!(read.is_error, "the failed run is the error it ended as");
        assert_eq!(
            read.structured.expect("the status is JSON")["error"]["message"],
            json!("the stage refused")
        );
    }

    #[test]
    fn a_cancel_reaches_the_runner_and_the_lanes_flag() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Reel edit");
        std::fs::create_dir_all(&project).unwrap();
        let (id, job) = a_standing_job(&project, true);
        let read = cancel(&json!({ "job": id })).expect("the cancel answers");
        let said = read.structured.expect("the cancel is JSON");
        assert_eq!(said["stopping"], json!(true));
        assert!(
            job.stop.load(Ordering::Relaxed),
            "the lanes hear the ask too: it is the walk's client flag"
        );
        assert!(
            job.runner.cancelled(),
            "the runner was asked to stop and roll back"
        );
        // A run that already ended is not refused: there is nothing to
        // stop, and the reply says so rather than pretending the ask
        // landed on a walk.
        job.walking.store(false, Ordering::Relaxed);
        let read = cancel(&json!({ "job": id })).expect("the cancel answers");
        assert_eq!(
            read.structured.expect("the cancel is JSON")["stopping"],
            json!(false)
        );
    }

    #[test]
    fn a_job_this_server_never_started_is_refused_by_name() {
        let error = status(&json!({ "job": "424242" })).expect_err("no such job");
        assert!(error.to_string().contains("424242"), "{error}");
        let error = cancel(&json!({ "job": "nonsense" })).expect_err("no such job");
        assert!(error.to_string().contains("nonsense"), "{error}");
        // An absent id is the missing-field refusal, the same words the
        // other tools answer: the door's own checker says it first.
        let error = status(&json!({})).expect_err("a blank id is no id");
        assert!(error.to_string().contains("job"), "{error}");
    }

    #[test]
    fn a_started_job_answers_its_id_and_the_walk_records_its_refusal() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(
            source.join("concat.json"),
            serde_json::to_vec(&json!({ "media": [] })).unwrap(),
        )
        .unwrap();
        let path_text = source.to_string_lossy().into_owned();
        let mut backend = ModeOnly;
        let cancelled = AtomicBool::new(false);
        let started = start(
            json!({ "path": path_text, "copy": true }),
            Context {
                backend: &mut backend,
                cancelled: &cancelled,
                progress: None,
            },
        )
        .expect("the start answers");
        assert!(!started.is_error, "the start itself succeeded");
        let said = started.structured.expect("the start is JSON");
        let id = said["job"]
            .as_str()
            .expect("the job id is spelled")
            .to_owned();
        assert!(!id.is_empty());
        let project = PathBuf::from(said["project"].as_str().expect("the project path"));
        assert!(
            project.is_dir(),
            "the sibling copy exists: {}",
            project.display()
        );
        assert_eq!(
            project.file_name().and_then(|name| name.to_str()),
            Some("Reel edit"),
            "the copy is the reserved sibling"
        );
        assert_eq!(said["source"], json!(path_text));
        assert_eq!(said["outcome"], json!("started"));
        let next = said["next"].as_str().expect("what happens next");
        assert!(next.contains("auto_edit_status"), "{next}");
        assert!(next.contains("job_cancel"), "{next}");
        assert!(next.contains(&id), "the id rides the next call: {next}");
        // The walk goes on without the call, and this project gives it
        // nothing to walk: no narration take, no script. Poll the job
        // the way a watching agent would, until its answer lands - a
        // refusal with a sentence, not a run that pays for models first.
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        let ended = loop {
            let read = status(&json!({ "job": id })).expect("the status answers");
            let said = read.structured.as_ref().expect("the status is JSON");
            if said["running"] == json!(false) {
                break read;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the started job never answered; last reading: {said}"
            );
            std::thread::sleep(Duration::from_millis(100));
        };
        let said = ended.structured.as_ref().expect("the status is JSON");
        assert_eq!(said["outcome"], json!("failed"));
        assert!(
            ended.is_error,
            "the refused run is the error outcome, the way the synchronous door answers it"
        );
        let message = said["error"]["message"]
            .as_str()
            .or_else(|| said["state"]["error"]["message"].as_str())
            .unwrap_or_default();
        assert!(
            !message.is_empty(),
            "the refusal carries its sentence: {said}"
        );
    }

    #[test]
    fn a_resume_reuses_the_prior_siblings_folder_and_skips_its_landed_stages() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(&source).unwrap();
        let sibling = dir.path().join("Reel edit");
        std::fs::create_dir_all(sibling.join("auto-edit")).unwrap();
        // The prior run's receipt: the preflight and the transcription
        // landed, the script-voice stage was one a prior resume skipped -
        // landed too - and nothing else ever ran.
        let receipt = AcceptanceReceipt::new(
            sibling.to_string_lossy(),
            "export/auto-edit.mp4",
            vec![
                StageRecord::completed(Stage::Preflight, vec!["models_list".to_owned()]),
                StageRecord::skipped(Stage::ScriptVoice),
                StageRecord::completed(Stage::Transcribe, vec![]),
            ],
            vec![],
            vec![],
        );
        std::fs::write(
            sibling.join("auto-edit-receipt.json"),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .unwrap();
        let args = parse_arguments(&json!({
            "path": source.to_string_lossy(),
            "resumeFrom": sibling.to_string_lossy(),
        }))
        .expect("the arguments read");
        let ground = groundwork(&args).expect("the groundwork answers");
        // The folder is the prior run's own sibling, not a fresh copy:
        // the sibling's name is taken and no second one is reserved.
        assert_eq!(ground.project, sibling);
        assert!(!ground.copy, "a resume edits the sibling where it lies");
        assert!(
            !dir.path().join("Reel edit 2").exists(),
            "no fresh sibling is reserved for a resume"
        );
        // The skip record is the receipt's own landed stages (IDEM), in
        // the register's order, and the note says which stages run
        // again - the rest, in the register's order too.
        assert_eq!(
            ground.runner.completed(),
            vec![Stage::Preflight, Stage::ScriptVoice, Stage::Transcribe]
        );
        let note = ground.resume.expect("the resume is noted");
        assert_eq!(
            note.completed,
            vec!["preflight", "script-voice", "transcribe"]
        );
        assert!(!note.re_runs.contains(&"preflight"));
        assert!(!note.re_runs.contains(&"transcribe"));
        assert!(note.re_runs.contains(&"plan"));
        assert_eq!(note.re_runs.len(), Stage::ALL.len() - 3);
    }

    #[test]
    fn a_resume_without_a_receipt_walks_every_stage_again() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(&source).unwrap();
        let sibling = dir.path().join("Reel edit");
        std::fs::create_dir_all(&sibling).unwrap();
        let args = parse_arguments(&json!({
            "path": source.to_string_lossy(),
            "resumeFrom": sibling.to_string_lossy(),
        }))
        .expect("the arguments read");
        let ground = groundwork(&args).expect("the groundwork answers");
        assert_eq!(ground.project, sibling);
        let note = ground.resume.expect("the resume is noted");
        assert!(
            note.completed.is_empty(),
            "no receipt, no landed stages to skip"
        );
        assert_eq!(
            note.re_runs.len(),
            Stage::ALL.len(),
            "every stage is walked again"
        );
        assert!(ground.runner.completed().is_empty());
        // A blank spelling is no resume at all - never a refusal over
        // it, never a resume of nothing - and a folder a prior run
        // never made is a refusal by its own name, not a quiet
        // fallback to a fresh copy.
        let blank = parse_arguments(&json!({
            "path": source.to_string_lossy(),
            "resumeFrom": "  ",
        }))
        .expect("a blank spelling is no refusal");
        assert!(blank.resume.is_none());
        let error = groundwork(
            &parse_arguments(&json!({
                "path": source.to_string_lossy(),
                "resumeFrom": dir.path().join("nowhere").to_string_lossy(),
            }))
            .expect("the arguments read"),
        )
        .err()
        .expect("the resume folder is named and refused");
        assert!(error.to_string().contains("resume folder"), "{error}");
        assert!(error.to_string().contains("nowhere"), "{error}");
    }

    #[test]
    fn a_recorded_take_snapshot_is_refreshed_before_each_repair() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Reel");
        std::fs::create_dir_all(project.join("auto-edit")).unwrap();
        let source = dir.path().join("take.wav");
        let kept = project.join("auto-edit").join("recorded-000-take.wav");

        std::fs::write(&source, b"first take").unwrap();
        preserve_recorded_take(&project, 0, &source).unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"first take");

        // copy=false can revisit a project with an earlier snapshot. It
        // must refresh that file before the next repair, not trust stale bytes.
        std::fs::write(&source, b"new take").unwrap();
        preserve_recorded_take(&project, 0, &source).unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"new take");
    }

    #[cfg(unix)]
    #[test]
    fn a_recorded_take_snapshot_replaces_a_symlink_without_writing_through_it() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Reel");
        std::fs::create_dir_all(project.join("auto-edit")).unwrap();
        let source = dir.path().join("take.wav");
        let protected = dir.path().join("protected.bin");
        let kept = project.join("auto-edit").join("recorded-000-take.wav");
        std::fs::write(&source, b"new original").unwrap();
        std::fs::write(&protected, b"do not overwrite").unwrap();
        symlink(&protected, &kept).unwrap();

        preserve_recorded_take(&project, 0, &source).unwrap();

        assert_eq!(std::fs::read(&protected).unwrap(), b"do not overwrite");
        assert!(
            !std::fs::symlink_metadata(&kept)
                .unwrap()
                .file_type()
                .is_symlink(),
            "the snapshot replaces the link itself"
        );
        assert_eq!(std::fs::read(&kept).unwrap(), b"new original");
    }

    #[test]
    fn a_failed_recorded_take_snapshot_is_not_silently_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Reel");
        std::fs::create_dir_all(project.join("auto-edit").join("recorded-000-take.wav")).unwrap();
        let source = dir.path().join("take.wav");
        std::fs::write(&source, b"original").unwrap();

        let error = preserve_recorded_take(&project, 0, &source).unwrap_err();
        assert!(
            error.contains("could not preserve the original take"),
            "{error}"
        );
    }

    #[test]
    fn an_omitted_monetized_flag_defaults_to_the_licence_safe_path() {
        assert!(monetized_argument(&json!({})));
        assert!(monetized_argument(&json!({"monetized": true})));
        assert!(!monetized_argument(&json!({"monetized": false})));
        assert!(
            monetized_argument(&json!({"monetized": "false"})),
            "a malformed flag must not loosen the licensing gate"
        );
    }

    #[test]
    fn a_sibling_name_never_overwrites_an_earlier_edit() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(&source).unwrap();
        assert_eq!(sibling_path(&source), dir.path().join("Reel edit"));
        std::fs::create_dir_all(dir.path().join("Reel edit")).unwrap();
        assert_eq!(sibling_path(&source), dir.path().join("Reel edit 2"));
    }

    #[test]
    fn a_reserved_sibling_is_held_not_just_named() {
        // The reservation is the copy's first act: an exclusive create,
        // so two concurrent runs that both read the same free name
        // cannot both copy into it - the second takes `edit 2` instead
        // of writing over the first's edits.
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(&source).unwrap();
        let first = reserve_sibling(&source).unwrap();
        assert_eq!(first, dir.path().join("Reel edit"));
        assert!(first.is_dir(), "the reservation is a folder, not a plan");
        let second = reserve_sibling(&source).unwrap();
        assert_eq!(second, dir.path().join("Reel edit 2"));
    }

    #[test]
    fn a_sibling_that_cannot_be_reserved_is_refused_not_faked() {
        // All fifty names taken, and the process-id fallback taken with
        // them: the run refuses to copy rather than handing back an
        // unreserved folder another run could take mid-copy.
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(dir.path().join("Reel edit")).unwrap();
        for attempt in 2..=50 {
            std::fs::create_dir_all(dir.path().join(format!("Reel edit {attempt}"))).unwrap();
        }
        std::fs::create_dir_all(dir.path().join(format!("Reel edit {}", std::process::id())))
            .unwrap();
        assert!(reserve_sibling(&source).is_err());
    }

    #[test]
    fn a_current_directory_source_names_a_real_sibling() {
        // `.` has no literal parent (`Path::parent` answers the empty
        // path) and no file name; the sibling used to be joined onto
        // `""`, creating the copy inside the project it copies.
        let sibling = sibling_path(Path::new("."));
        assert!(
            sibling.is_absolute(),
            "the sibling is a real folder beside the project: {}",
            sibling.display()
        );
        let stem = sibling
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        assert!(
            stem.ends_with("edit"),
            "named from the real project: {stem}"
        );
    }

    #[test]
    fn a_copy_rewrites_media_paths_inside_and_outside_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(source.join("media")).unwrap();
        let inside = source.join("media").join("take.wav");
        let outside = dir.path().join("outside.wav");
        std::fs::write(&inside, b"inside").unwrap();
        std::fs::write(&outside, b"outside").unwrap();
        std::fs::write(source.join("concat.lock"), b"held").unwrap();
        std::fs::write(
            source.join("concat.json"),
            serde_json::to_vec(&json!({
                "media": [
                    { "id": "m1", "path": inside.to_string_lossy() },
                    { "id": "m2", "path": outside.to_string_lossy() },
                ]
            }))
            .unwrap(),
        )
        .unwrap();
        let copy = copy_project(&source).unwrap();
        let document: Value =
            serde_json::from_str(&std::fs::read_to_string(copy.join("concat.json")).unwrap())
                .unwrap();
        let paths: Vec<&str> = document["media"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["path"].as_str())
            .collect();
        assert!(paths[0].starts_with(copy.to_string_lossy().as_ref()));
        assert!(paths[0].ends_with("media/take.wav"));
        assert!(paths[1].starts_with(copy.to_string_lossy().as_ref()));
        assert!(paths[1].ends_with("media/001-outside.wav"));
        assert!(Path::new(paths[0]).is_file());
        assert!(Path::new(paths[1]).is_file());
        assert!(
            !copy.join("concat.lock").exists(),
            "a source lock is not the copy's"
        );
    }

    #[test]
    fn a_dot_dot_media_path_cannot_escape_the_copy() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(source.join("media")).unwrap();
        std::fs::write(source.join("media").join("take.wav"), b"inside").unwrap();
        let outside = dir.path().join("outside.wav");
        std::fs::write(&outside, b"outside").unwrap();
        std::fs::write(
            source.join("concat.json"),
            serde_json::to_vec(&json!({
                "media": [
                    { "id": "m1", "path": "media/take.wav" },
                    { "id": "m2", "path": "../outside.wav" },
                ]
            }))
            .unwrap(),
        )
        .unwrap();
        let copy = copy_project(&source).unwrap();
        let document: Value =
            serde_json::from_str(&std::fs::read_to_string(copy.join("concat.json")).unwrap())
                .unwrap();
        let paths: Vec<PathBuf> = document["media"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| PathBuf::from(item["path"].as_str().unwrap()))
            .collect();
        for path in &paths {
            assert!(
                !path
                    .components()
                    .any(|part| matches!(part, std::path::Component::ParentDir)),
                "a stored path carries no `..`: {}",
                path.display()
            );
            assert!(
                path.starts_with(&copy),
                "the copy names its own: {}",
                path.display()
            );
            assert!(
                path.is_file(),
                "the copy carries the file: {}",
                path.display()
            );
        }
        assert!(
            paths[1].starts_with(copy.join("media")),
            "the outside file is copied in, not referenced where it lies"
        );
    }

    #[test]
    fn a_copy_of_an_earlier_edit_carries_none_of_its_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Reel");
        std::fs::create_dir_all(source.join("auto-edit")).unwrap();
        std::fs::write(
            source.join("auto-edit").join("enhanced-000-a.wav"),
            b"stale",
        )
        .unwrap();
        std::fs::write(source.join("auto-edit-report.json"), b"stale").unwrap();
        std::fs::write(source.join("auto-edit-receipt.json"), b"stale").unwrap();
        std::fs::create_dir_all(source.join("footage").join("auto-edit")).unwrap();
        std::fs::write(
            source.join("footage").join("auto-edit").join("clip.mp4"),
            b"user",
        )
        .unwrap();
        std::fs::write(
            source.join("concat.json"),
            serde_json::to_vec(&json!({ "media": [] })).unwrap(),
        )
        .unwrap();
        let copy = copy_project(&source).unwrap();
        assert!(
            !copy.join("auto-edit").exists(),
            "the intermediates folder is this run's, recreated empty - not the last run's"
        );
        assert!(!copy.join("auto-edit-report.json").exists());
        assert!(!copy.join("auto-edit-receipt.json").exists());
        assert!(
            copy.join("footage")
                .join("auto-edit")
                .join("clip.mp4")
                .is_file(),
            "a user folder that shares the reserved name deeper in the tree is the user's"
        );
    }

    #[test]
    fn a_report_write_failure_is_surfaced_not_silent() {
        let dir = tempfile::tempdir().unwrap();
        // A directory squatting on the report's name: the write cannot
        // land, and the failure is answered rather than swallowed.
        std::fs::create_dir_all(dir.path().join("auto-edit-report.json")).unwrap();
        let report = write_report(dir.path(), &json!({}));
        assert!(report.is_err());
        assert!(report.unwrap_err().contains("auto-edit-report.json"));
    }

    #[test]
    fn a_fresh_manifest_with_no_media_array_rewrites_nothing_and_fails_nothing() {
        // A project born a moment before the run carries settings only:
        // the session's first save is what writes the media array, and a
        // manifest without one is an empty bin, not a broken copy. The
        // rewrite used to refuse it - the whole one-click flow on a
        // freshly created project died before its first stage.
        let source = tempfile::tempdir().unwrap();
        let sibling = tempfile::tempdir().unwrap();
        std::fs::write(
            source.path().join("concat.json"),
            json!({
                "concat": "0.2.8",
                "name": "Reel",
                "video": { "width": 1080, "height": 1920, "rateNum": 30, "rateDen": 1 }
            })
            .to_string(),
        )
        .unwrap();
        std::fs::copy(
            source.path().join("concat.json"),
            sibling.path().join("concat.json"),
        )
        .unwrap();
        assert!(rewrite_media_paths(sibling.path(), source.path()).is_ok());
        // The manifest is untouched: there were no paths to rewrite.
        let document: Value = serde_json::from_str(
            &std::fs::read_to_string(sibling.path().join("concat.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(document.get("media"), None);
        assert_eq!(document["name"], json!("Reel"));
    }
}
