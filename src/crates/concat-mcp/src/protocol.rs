// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Model Context Protocol over a pair of streams: newline-delimited
//! JSON-RPC 2.0, one message a line, as the stdio transport has it.
//!
//! Both eras of the protocol are served, since clients of both are in
//! use. A *legacy* client (protocol 2025-11-25 and earlier) opens with
//! `initialize`, is answered with the version it asked for when this
//! server speaks it, and sends `notifications/initialized`. A *modern*
//! one (2026-07-28) sends no handshake: every request carries its
//! protocol version in `params._meta`, `server/discover` says what this
//! server is, and a version this server does not speak is refused with
//! `UnsupportedProtocolVersion` naming the ones it does. Nothing here is
//! kept per connection either way - the protocol version of a legacy
//! client is only remembered to answer `initialize` - so the two can mix.
//!
//! Tool calls run one at a time, in order, on an answering thread that
//! owns the backend; a reader thread takes lines in meanwhile, so `ping`
//! is answered and `notifications/cancelled` is heard while a long call
//! - `export_wait` - is in progress. A cancelled call sends nothing more,
//! as the protocol requires. The requests that need no backend are
//! answered on the serving thread at once, and a call that outlives its
//! tool's own limit is answered for at that limit: the serving thread
//! never stands inside a call, so one stuck tool cannot hold every
//! queued request behind it.

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::backend::Backend;
use crate::tools::{Context, Toolbox};

/// The newest protocol, served without a handshake.
pub const MODERN: &str = "2026-07-28";
/// The handshake-era protocols served, newest first.
pub const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// The `_meta` keys a modern request carries.
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";
/// The longest line read: a tool call's arguments are small.
const MAX_LINE: u64 = 16 * 1024 * 1024;
/// How many cancellations of requests not yet begun are remembered.
const EARLY_CANCELS: usize = 1024;

/// JSON-RPC's and MCP's error numbers.
mod code {
    pub const PARSE: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL: i64 = -32603;
    pub const UNSUPPORTED_VERSION: i64 = -32022;
}

/// What the agent is told about this server, once, when it connects.
const INSTRUCTIONS: &str = "Concat is a video editor; these tools edit its projects. A project is a folder: open one (project_open) or make one (project_create), then pass its folder as `path` to every other tool. Read timeline_read for the ids of lanes (tracks), clips and media. Times and durations are seconds on the timeline; positions within a clip (keyframes) are fractions from 0 to 1; sizes and offsets of titles and pictures are fractions of the frame. Every edit is one undoable step (edit_undo); edit_apply with a batch command makes several into one. Edits autosave as they happen - the document is written after every applied edit - so work survives without project_save, which now only writes under a new name. To render, export_start then export_wait. preview_frame shows the frame at a time; timeline_seek scrubs the open window's playhead so the user can watch while you edit (window mode only - headless refuses it).
CREATIVE LOOP (use it, do not skip it): start with creative_brief to fix audience, thesis, curiosityGap, payoff and emotionalArc; then write your own per-sentence direction into the same brief - `director.treatments`, one row per sentence that deserves better than the measured default ({start, end, kind, words?, query?, note?}; kinds: stat, count, chart, map, timeline, scene3d, quote, chapter, chip, sting, cta, question, lower-third, minimal, headline, compare, leaderboard, device, terminal, broll; a broll row's query steers that span's stock search), and `aspects: [\"9:16\", \"1:1\"]` for companion exports the one-click run ships beside the master; `emotion` (action extract) on the voiceover's transcript to learn what every line FEELS like - its emotion, act, easing curve, colour temperature, duck depth and stock vocabulary - and let that drive the plan, the B-roll (gate candidates with action gate), the motion easing and the mix; plan_validate the structure; stock_contact_sheet to SEE B-roll before choosing it; motion_frame to SEE graphics before baking; export, then watch_render to SEE the whole cut as a contact sheet; craft_critique for an honest six-axis score and concrete revisions; emotion (action verify) with the re-transcribed export to prove nothing was lost; fix what it names and watch_render again at least once. local_vlm sets up a tiny local vision critic (no system install). On a cold machine, run the setup preflight before any of that: models_download with kind \"all\" downloads every registry model in one job (wait on it with analysis_wait, models already on disk are skipped) - the vision critic's default profile rides that job, and local_vlm with action setup afterwards starts its server, the one model craft_critique silently falls back from when it is missing. A path to a PNG is not a picture you can see - only the inline image content blocks from these tools are. If you cannot see images, say so and lean on the computed rankings, craft_critique's measured facts and local_vlm instead of guessing at pictures.";

/// The server's name and version, as `serverInfo`.
fn server_info() -> Value {
    json!({
        "name": "concat",
        "title": "Concat",
        "version": env!("CARGO_PKG_VERSION"),
    })
}

/// The capabilities this server has: tools, and nothing else.
fn capabilities() -> Value {
    json!({ "tools": { "listChanged": false } })
}

/// Every version this server speaks, newest first.
fn supported() -> Vec<&'static str> {
    std::iter::once(MODERN).chain(LEGACY).collect()
}

/// The one writer of the output stream: a line and a flush, under a lock,
/// so a progress notification from a tool never lands inside a reply.
#[derive(Clone)]
struct Output(Arc<Mutex<Box<dyn Write + Send>>>);

impl Output {
    fn send(&self, message: &Value) {
        if let Ok(mut out) = self.0.lock() {
            // A line, never more: serde_json escapes the newlines a string
            // holds, and the compact form has none of its own.
            let _ = writeln!(out, "{message}");
            let _ = out.flush();
        }
    }
}

/// Which requests were cancelled: the one running, by its flag, and ones
/// not yet begun, by id.
#[derive(Default)]
struct Cancels {
    running: Option<(String, Arc<AtomicBool>)>,
    early: HashSet<String>,
}

/// A request handed from the reader to the worker.
struct Incoming {
    id: Value,
    method: String,
    params: Value,
}

/// How this server is served: the safety net around its own tools.
///
/// Three switches, all off by default so the server an agent has always
/// had is the server it still gets:
///
/// - **Read-only** refuses every tool that changes something, which is
///   the mode a harness or a stranger gets. `motion_reel` keeps its
///   look-before-you-render halves (`plan`, `frame`) and loses only its
///   render; `watch_render` keeps its whole self, because the sheet it
///   answers is the only way to SEE the cut - the file it writes is a
///   cache under the project's own folder, not a change to the project
///   or to anything outside it.
/// - **The allowlist** names the only tools this server serves, in
///   `tools/list` and at `tools/call` alike: a tool not on the list is
///   neither shown nor called, as if it were not there. The surface is
///   what the operator said, not what the build happens to carry. An
///   operator who sets no list gets the director's default (see
///   [`DIRECTOR_ALLOWLIST`]); `CONCAT_MCP_ALLOW=all` (or `--mcp-allow
///   all`, or `--full-tools`) serves everything the build carries.
/// - **Per-tool timeouts** answer for a call that outlives its tool's
///   own limit (see [`crate::tools::Tool::timeout_secs`]): the reply
///   goes out at the deadline with the limit in it, and the cancel flag
///   every patient tool already polls is set, so the work itself stops
///   where it can. A sidecar render is bounded a second time, per call,
///   by the Geneva guard.
#[derive(Clone, Debug, Default)]
pub struct Serving {
    /// Refuse every tool that changes something.
    pub read_only: bool,
    /// The only tools served, by name; `None` serves them all.
    pub allowed: Option<Vec<String>>,
    /// A fraction of each tool's own deadline, read once when the server
    /// is configured rather than on every request: a test that shrinks
    /// the clock cannot race another test's `tools/list`.
    pub timeout_scale: Option<f64>,
}

/// The tools a director's agent needs: the creative loop the funcut-director
/// skill documents (measure, plan, edit, verify, export), plus the remedies
/// its own refusals point at (the library prepares, the model downloads)
/// and the eight sense family doors. This is the default surface an agent
/// meets when an operator names no list: small enough to hold in context,
/// whole enough to direct a cut. Everything else the build carries (the
/// farm, the specialist motion reads, the debugging aids) is one
/// `CONCAT_MCP_ALLOW=all` away.
pub(crate) const DIRECTOR_ALLOWLIST: &[&str] = &[
    // Identity and projects.
    "concat_version",
    "project_list",
    "project_create",
    "project_open",
    "project_get",
    "project_save",
    "project_set_video",
    // The A/B variant beside an open project: a bake-off edits the copy
    // while the source stays the one the session holds.
    "project_duplicate",
    // Reading the timeline and validating the plan.
    "timeline_read",
    "collision_check",
    "plan_validate",
    // The one-click edit, callable headlessly.
    "auto_edit",
    // The one-click edit's own runs, listed: which one is still going.
    "jobs_list",
    // Scrubbing the window the agent edits beside, when there is one.
    "timeline_seek",
    // Media in.
    "media_probe",
    "media_import",
    // The voice and the readings.
    "transcribe",
    "tts_generate",
    "models_list",
    "models_download",
    "voice_signals",
    "emotion",
    "creative_brief",
    "sense_discourse",
    "sense_voice_quality",
    "sense_prosody_style",
    "sense_audio_repair",
    "sense_captions",
    "sense_sound",
    "sense_sound_model",
    "sense_visual",
    // The analysis senses.
    "analyze_silence",
    "analyze_beats",
    "analyze_scenes",
    "analysis_wait",
    // Stock, sounds and music, with their prepares.
    "openvid_status",
    "openvid_prepare",
    "openvid_search",
    "openvid_search_batch",
    "openvid_rank_for_slot",
    "openvid_get",
    "openvid_fetch",
    "openvid_import",
    "stock_search",
    "stock_fetch",
    "stock_import",
    "footage_continuity",
    "footage_plan_suggest",
    "stock_contact_sheet",
    "sounds_search",
    "sounds_add",
    "bgm_status",
    "bgm_prepare",
    "bgm_search",
    "bgm_fetch",
    "bgm_import",
    "magick_status",
    "magick_prepare",
    "magick_search",
    "magick_fetch",
    "magick_add",
    // Editing.
    "edit_apply",
    "edit_undo",
    "edit_redo",
    "clip_add",
    "clips_add_sequence",
    "clip_trim",
    "clips_split",
    "clip_cut_spans",
    "clips_move",
    "clips_remove",
    "clip_update",
    "clip_mask",
    "clip_stabilize",
    "clip_frame",
    "clip_transform",
    "clip_speed",
    "clip_audio_levels_db",
    "timeline_background",
    "timeline_linkage",
    "track_add",
    "track_subject",
    "keyframe_set",
    "keyframe_clear",
    "effect_layer_add",
    "effect_key_set",
    "effects_list",
    // Text and templates.
    "title_add",
    "title_style_words",
    "title_clear_word_styles",
    "captions_add",
    "captions_animate",
    "template_list",
    "template_instantiate",
    // Motion comps.
    "motion_presets",
    "motion_inspect",
    "motion_frame",
    "motion_bake",
    "motion_reel",
    "motion_overlay",
    // What a file IS, as the engine's reader sees it: the one call that
    // proves an export is a readable video rather than a path that
    // happens to exist.
    "motion_probe",
    // Motion made elsewhere, read here: the Lottie and GSAP doors.
    "motion_import",
    // Verify and export.
    "preview_frame",
    "watch_render",
    "craft_critique",
    "measure_loudness",
    "suggest_cuts",
    "local_vlm",
    "export_start",
    "export_status",
    "export_wait",
    // Stopping a bad export is part of starting one: an agent that
    // starts a render it cannot wait out must be able to cancel it by
    // name rather than burn the session's one export slot on it.
    "export_cancel",
];

/// The tools an AUTO EDIT cannot finish without, and therefore the ones a
/// run must be refused before it starts when the surface does not carry
/// them. These include the creative brief and inspected stock selection,
/// plus every post-export proof the Director promises. A surface missing
/// one must refuse the handover before the agent has changed the project.
pub const DIRECTOR_REQUIRED: &[&str] = &[
    "project_open",
    "timeline_read",
    "transcribe",
    "analysis_wait",
    "voice_signals",
    "emotion",
    "creative_brief",
    "plan_validate",
    "edit_apply",
    "stock_search",
    "stock_fetch",
    "stock_contact_sheet",
    "stock_import",
    "captions_add",
    "motion_frame",
    "motion_bake",
    "measure_loudness",
    "motion_probe",
    "watch_render",
    "craft_critique",
    "local_vlm",
    "tts_generate",
    "export_start",
    "export_wait",
    "export_status",
];

/// The names in `required` that the surface this process would serve does
/// not carry, so a caller can refuse a run rather than let it walk into a
/// refusal mid-edit. Empty means every one of them is served.
pub fn unserved(required: &[&str]) -> Vec<String> {
    let serving = Serving::from_environment();
    required
        .iter()
        .filter(|name| !serving.serves(name))
        .map(|name| (*name).to_owned())
        .collect()
}

impl Serving {
    /// Whether this surface carries `tool` at all: the allowlist's answer,
    /// before any argument is looked at.
    pub fn serves(&self, tool: &str) -> bool {
        self.allowed
            .as_ref()
            .is_none_or(|allowed| allowed.iter().any(|name| name == tool))
    }

    /// The switches from the environment the app's own `concat --mcp`
    /// reads, so a server started by the window has the same safety net
    /// as one started by hand: `CONCAT_MCP_READ_ONLY=1`,
    /// `CONCAT_MCP_ALLOW=a,b,c` and the test-only
    /// `CONCAT_MCP_TIMEOUT_SCALE`. A list of exactly `all` serves
    /// everything; no list at all serves the director's default.
    pub fn from_environment() -> Serving {
        Serving {
            read_only: std::env::var("CONCAT_MCP_READ_ONLY")
                .is_ok_and(|value| value != "0" && !value.is_empty()),
            allowed: std::env::var("CONCAT_MCP_ALLOW").ok().and_then(|value| {
                if value.trim().eq_ignore_ascii_case("all") {
                    return None;
                }
                let names: Vec<String> = value
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect();
                if names.is_empty() {
                    // An empty list named nothing, and the old answer was
                    // `None` - the whole catalogue, `project_close` and
                    // `export_cancel` included, served silently because a
                    // set-but-empty variable looked like "the operator
                    // spoke". It is the director's default surface or
                    // nothing.
                    return Some(
                        DIRECTOR_ALLOWLIST
                            .iter()
                            .map(|name| (*name).to_owned())
                            .collect(),
                    );
                }
                Some(names)
            }),
            timeout_scale: std::env::var("CONCAT_MCP_TIMEOUT_SCALE")
                .ok()
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|scale| scale.is_finite() && *scale > 0.0 && *scale <= 1.0),
        }
        .with_director_default()
    }

    /// The director's default where nothing else was said. A list the
    /// operator named (or `all`, already `None`) stands; a server with
    /// no switches meets the surface the director's own skill walks.
    fn with_director_default(self) -> Serving {
        match self.allowed {
            Some(_) => self,
            None if std::env::var("CONCAT_MCP_ALLOW").is_ok() => self,
            None => Serving {
                read_only: self.read_only,
                allowed: Some(
                    DIRECTOR_ALLOWLIST
                        .iter()
                        .map(|name| (*name).to_owned())
                        .collect(),
                ),
                timeout_scale: self.timeout_scale,
            },
        }
    }

    /// Whether `tool` may be called with these `arguments`, and the
    /// refusal when it may not.
    fn permits(&self, tool: &crate::tools::Tool, arguments: &Value) -> Result<(), String> {
        if let Some(allowed) = &self.allowed
            && !allowed.iter().any(|name| name == tool.name)
        {
            return Err(format!(
                "{} is not on this server's allowlist; the tools it serves are: {}",
                tool.name,
                allowed.join(", ")
            ));
        }
        if self.read_only && !tool.read_only {
            // The exceptions that keep the creative loop whole: a
            // read-only agent may still LOOK. motion_reel's plan, frame
            // and sheet halves change nothing outside the project's
            // cache, and refusing them takes away the only way to see a
            // design before committing to it. watch_render's whole self
            // is the same shape: it renders frames FOR READING - the
            // contact sheet it answers is how an agent sees the cut -
            // and the only file it writes is that sheet, a cache under
            // the project's own folder; the project's document and
            // everything outside it are untouched. A read-only server
            // that cannot see the cut cannot run the see-don't-guess
            // loop at all.
            let looks = tool.name == "motion_reel"
                && (arguments.get("plan").and_then(Value::as_bool) == Some(true)
                    || arguments.get("frame").and_then(Value::as_f64).is_some()
                    || arguments.get("sheet").and_then(Value::as_bool) == Some(true))
                || tool.name == "watch_render";
            if !looks {
                return Err(format!(
                    "{} changes the project, and this server is read-only \
                     (CONCAT_MCP_READ_ONLY / --mcp-read-only)",
                    tool.name
                ));
            }
        }
        Ok(())
    }
}

/// A `tools/call` handed from the serving thread to the answering
/// thread: the request's id and params, the cancel flag the client's
/// notifications set, and the one-use channel the answer travels back
/// on. A fresh channel per call is what keeps a late answer - a stuck
/// tool that finally gives up after its deadline was answered for - from
/// ever being read as the next call's.
struct BackendCall {
    id: Value,
    params: Value,
    cancelled: Arc<AtomicBool>,
    reply: mpsc::Sender<Value>,
}

/// Serves MCP on `input` and `output` until `input` ends, with `backend`
/// behind every tool. Returns once the last request has been answered and
/// the backend has finished.
pub fn serve(
    input: impl BufRead + Send + 'static,
    output: impl Write + Send + 'static,
    backend: Box<dyn Backend>,
) {
    serve_with(input, output, backend, Serving::default());
}

/// [`serve`], with the safety net: the serving switches, the per-tool
/// timeouts, and everything else the plain form assumes.
pub fn serve_with(
    input: impl BufRead + Send + 'static,
    output: impl Write + Send + 'static,
    backend: Box<dyn Backend>,
    serving: Serving,
) {
    let output = Output(Arc::new(Mutex::new(Box::new(output))));
    let cancels: Arc<Mutex<Cancels>> = Arc::default();
    let (requests, queue) = mpsc::channel::<Incoming>();
    let reader = {
        let output = output.clone();
        let cancels = Arc::clone(&cancels);
        std::thread::Builder::new()
            .name("concat mcp read".to_owned())
            .spawn(move || read(input, &output, &cancels, &requests))
    };
    if reader.is_err() {
        eprintln!("concat mcp: could not start the reader");
        return;
    }
    // The answering thread: it owns the backend, so the calls that need
    // it run one at a time, in order, on one thread - the order the client
    // sent them - while the serving thread below never stands inside a
    // call. A call that outlives its own limit is answered for at the
    // deadline BY the serving thread, which then serves the next request
    // at once: one stuck tool can no longer hold every queued request
    // behind it, because the thread serving the queue is never the
    // thread running the tool.
    let toolbox = Arc::new(Toolbox::new());
    let (calls, call_queue) = mpsc::channel::<BackendCall>();
    let answerer = {
        let toolbox = Arc::clone(&toolbox);
        let output = output.clone();
        let cancels = Arc::clone(&cancels);
        let serving = serving.clone();
        std::thread::Builder::new()
            .name("concat mcp answer".to_owned())
            .spawn(move || {
                let mut backend = backend;
                let mut server = Server {
                    toolbox,
                    output,
                    cancels,
                    serving,
                };
                for call in call_queue {
                    server.answer_backend(call, backend.as_mut());
                }
                // The session is over: stop what is running, and wait
                // for it - the plain `serve` contract, kept.
                backend.finish();
            })
    };
    let mut server = Server {
        toolbox,
        output,
        cancels,
        serving,
    };
    for incoming in queue {
        server.handle(incoming, &calls);
    }
    // The queue is drained: let the answering thread see it, so it can
    // finish the backend, and wait for both of them to end.
    drop(calls);
    let _ = answerer.join();
}

/// Reads lines until the input ends: answers what needs no backend at
/// once, and queues the rest.
fn read(
    input: impl BufRead,
    output: &Output,
    cancels: &Mutex<Cancels>,
    requests: &mpsc::Sender<Incoming>,
) {
    let mut input = input;
    loop {
        let mut bytes = Vec::new();
        match std::io::Read::take(&mut input, MAX_LINE).read_until(b'\n', &mut bytes) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        // A line longer than the cap arrives as a chunk without its
        // newline: answering it as a message would answer the same
        // over-long line many times over, once per chunk, each a parse
        // error about bytes that were never a message at all. It is
        // answered once, named, and the rest of the line is discarded
        // up to the newline that ends it - the session resynchronises
        // instead of drowning.
        if !bytes.ends_with(b"\n") {
            // The answer goes out before the discard: a client that
            // streams the over-long line and holds it open must not
            // hold the answer hostage with it.
            output.send(&failure(
                Value::Null,
                code::PARSE,
                &format!(
                    "not JSON: the line is longer than the {} MiB the protocol carries \
                     and was discarded",
                    MAX_LINE / (1024 * 1024)
                ),
                None,
            ));
            // Discard the rest in bounded pieces, consuming exactly
            // through the newline: the reader never allocates what the
            // client streams, and a chunk that carries the newline's
            // own line behind it leaves that line for the next read
            // rather than eating it.
            loop {
                let held = match input.fill_buf() {
                    Ok(held) => held,
                    Err(_) => return,
                };
                if held.is_empty() {
                    break;
                }
                match held.iter().position(|byte| *byte == b'\n') {
                    Some(at) => {
                        input.consume(at + 1);
                        break;
                    }
                    None => {
                        let length = held.len();
                        input.consume(length);
                    }
                }
            }
            continue;
        }
        // JSON is UTF-8. A line that is not is that line's mistake, not the
        // end of the session: `read_line` would fail the read itself and
        // stop the server here without a word.
        let Ok(line) = String::from_utf8(bytes) else {
            output.send(&failure(
                Value::Null,
                code::PARSE,
                "not JSON: the line is not UTF-8",
                None,
            ));
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        let message = match serde_json::from_str::<Value>(&line) {
            Ok(message) => message,
            Err(error) => {
                output.send(&failure(
                    Value::Null,
                    code::PARSE,
                    &format!("not JSON: {error}"),
                    None,
                ));
                continue;
            }
        };
        let Value::Object(mut message) = message else {
            // A batch, or a bare value: neither is a message since
            // 2025-06-18.
            output.send(&failure(
                Value::Null,
                code::INVALID_REQUEST,
                "a message is one JSON-RPC object; batches are not supported",
                None,
            ));
            continue;
        };
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let id = message.remove("id");
        let params = message.remove("params").unwrap_or(Value::Null);
        match (method, id) {
            // A response from the client: this server sends no requests.
            (None, _) => {}
            (Some(method), None) => notification(&method, &params, cancels),
            (Some(_), Some(id)) if !(id.is_string() || id.is_i64() || id.is_u64()) => {
                output.send(&failure(
                    Value::Null,
                    code::INVALID_REQUEST,
                    "a request's id is a string or an integer",
                    None,
                ));
            }
            (Some(method), Some(id)) if method == "ping" => {
                output.send(&success(&id, json!({}), &params));
            }
            (Some(method), Some(id)) => {
                if requests.send(Incoming { id, method, params }).is_err() {
                    return;
                }
            }
        }
    }
}

/// A notification: a cancellation is acted on; the rest need nothing.
fn notification(method: &str, params: &Value, cancels: &Mutex<Cancels>) {
    if method != "notifications/cancelled" {
        return;
    }
    let Some(id) = params.get("requestId") else {
        return;
    };
    let key = id.to_string();
    let Ok(mut cancels) = cancels.lock() else {
        return;
    };
    match &cancels.running {
        Some((running, flag)) if *running == key => flag.store(true, Ordering::Relaxed),
        _ => {
            if cancels.early.len() < EARLY_CANCELS {
                cancels.early.insert(key);
            }
        }
    }
}

/// A result, with the modern era's additions when the request was modern.
fn success(id: &Value, mut result: Value, params: &Value) -> Value {
    if modern_version(params).is_some()
        && let Some(object) = result.as_object_mut()
    {
        object.insert("resultType".to_owned(), json!("complete"));
        let meta = object
            .entry("_meta")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(meta) = meta.as_object_mut() {
            meta.insert(META_SERVER.to_owned(), server_info());
        }
    }
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// The caching hints 2026-07-28 requires on these results.
fn cacheable(mut reply: Value) -> Value {
    if let Some(result) = reply.get_mut("result").and_then(Value::as_object_mut)
        && result.get("resultType") == Some(&json!("complete"))
    {
        result.insert("ttlMs".to_owned(), json!(0));
        result.insert("cacheScope".to_owned(), json!("public"));
    }
    reply
}

fn failure(id: Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": error })
}

/// The protocol version a request names in its `_meta`, if it names one.
fn modern_version(params: &Value) -> Option<&str> {
    params
        .get("_meta")
        .and_then(|meta| meta.get(META_VERSION))
        .and_then(Value::as_str)
}

/// The version gate every request walks before anything else: a modern
/// request names its protocol version in `_meta`, a version this server
/// does not speak is refused with the names of the ones it does, and a
/// modern request must carry its client capabilities.
fn modern_gate(id: &Value, params: &Value) -> Option<Value> {
    let version = modern_version(params)?;
    if !supported().contains(&version) {
        return Some(failure(
            id.clone(),
            code::UNSUPPORTED_VERSION,
            "Unsupported protocol version",
            Some(json!({ "supported": supported(), "requested": version })),
        ));
    }
    if version == MODERN
        && params
            .pointer(&format!("/_meta/{}", META_CAPABILITIES.replace('/', "~1")))
            .is_none()
    {
        return Some(failure(
            id.clone(),
            code::INVALID_PARAMS,
            &format!("a {MODERN} request carries {META_CAPABILITIES} in _meta"),
            None,
        ));
    }
    None
}

struct Server {
    toolbox: Arc<Toolbox>,
    output: Output,
    cancels: Arc<Mutex<Cancels>>,
    serving: Serving,
}

impl Server {
    /// One queued request. The ones that need no backend are answered
    /// here, at once; a `tools/call` is handed to the answering thread,
    /// and this thread waits for its answer no longer than the tool's
    /// own limit - so the queue is never held behind one stuck call.
    /// A client cancellation of a request not yet begun is checked here,
    /// between every pair of queued requests, so it is honoured even
    /// while the answering thread is busy.
    fn handle(&mut self, incoming: Incoming, calls: &mpsc::Sender<BackendCall>) {
        let Incoming { id, method, params } = incoming;
        let key = id.to_string();
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut cancels) = self.cancels.lock() {
            if cancels.early.remove(&key) {
                // A client cancellation of a request not yet begun: the
                // request is never answered, as the protocol requires.
                return;
            }
            cancels.running = Some((key.clone(), Arc::clone(&flag)));
        }
        let (reply, sent) = match self.answer_here(&id, &method, &params) {
            Some(reply) => {
                // Answered here, at once: the running entry this handle
                // set is this handle's to clear. A forwarded call's entry
                // stays standing past its deadline - so a late
                // cancellation can still set the stuck tool's own flag -
                // and is cleared by the answering thread when the call
                // truly ends.
                if let Ok(mut cancels) = self.cancels.lock() {
                    cancels.running = None;
                }
                (reply, false)
            }
            None => self.answer_within_limit(&id, &params, &flag, calls),
        };
        // A client cancellation drops the reply, as the protocol
        // requires; a bounded deadline answer was already sent when it
        // was made.
        if !sent && !flag.load(Ordering::Relaxed) {
            self.output.send(&reply);
        }
    }

    /// A `tools/call`, handed to the answering thread and waited for no
    /// longer than the tool's own limit - the per-tool deadline: a call
    /// that outlives it is answered for at the deadline, with the limit
    /// in the message, and the cancel flag every patient tool already
    /// polls is set, so the work itself stops where it can. The serving
    /// thread then moves on to the next request rather than standing
    /// inside the call: the late answer, when a stuck tool finally gives
    /// up, is dropped on the floor - the agent has been told, and no
    /// other request waited. A test scales the table down through
    /// CONCAT_MCP_TIMEOUT_SCALE (a fraction of a second per second);
    /// production never sets it.
    fn answer_within_limit(
        &mut self,
        id: &Value,
        params: &Value,
        flag: &Arc<AtomicBool>,
        calls: &mpsc::Sender<BackendCall>,
    ) -> (Value, bool) {
        let tool = params.get("name").and_then(Value::as_str);
        let limit = tool
            .and_then(|name| self.toolbox.find(name).map(|(tool, _)| tool.timeout_secs()))
            .unwrap_or(60);
        let scale = self.serving.timeout_scale.unwrap_or(1.0);
        let deadline = Duration::from_millis((limit as f64 * scale * 1000.0) as u64);
        let (reply_tx, reply_rx) = mpsc::channel::<Value>();
        let call = BackendCall {
            id: id.clone(),
            params: params.clone(),
            cancelled: Arc::clone(flag),
            reply: reply_tx,
        };
        let stuck = failure(
            id.clone(),
            code::INTERNAL,
            &format!(
                "the {} tool did not answer within its {limit} s limit and was cancelled",
                tool.unwrap_or("unknown")
            ),
            None,
        );
        if calls.send(call).is_err() {
            return (
                failure(
                    id.clone(),
                    code::INTERNAL,
                    "the answering thread has ended",
                    None,
                ),
                false,
            );
        }
        match reply_rx.recv_timeout(deadline) {
            Ok(reply) => (reply, false),
            Err(mpsc::RecvTimeoutError::Disconnected) => (
                failure(
                    id.clone(),
                    code::INTERNAL,
                    "the answering thread has ended",
                    None,
                ),
                false,
            ),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // The tool did not answer in time: cancel it - the
                // patient tools poll this flag and stop - and answer for
                // it NOW, at the deadline, named and bounded.
                flag.store(true, Ordering::Relaxed);
                self.output.send(&stuck);
                (stuck, true)
            }
        }
    }

    /// One `tools/call` answered with the backend: the answering
    /// thread's half of the work. The reply travels back on the channel
    /// the serving thread waits on - which has either taken it within
    /// the tool's own limit or already answered for the call at that
    /// limit, in which case this send lands on a dropped receiver and
    /// the late answer is discarded: the agent has been told, and the
    /// queue has moved on.
    fn answer_backend(&mut self, call: BackendCall, backend: &mut dyn Backend) {
        let BackendCall {
            id,
            params,
            cancelled,
            reply,
        } = call;
        let answered = match modern_gate(&id, &params) {
            Some(refused) => refused,
            None => self.call(&id, &params, backend, &cancelled),
        };
        let _ = reply.send(answered);
        // The call is over, however it ended: its entry in the running
        // set goes only when the key is still this call's - a later
        // request's entry must survive the stuck call behind it.
        let key = id.to_string();
        if let Ok(mut cancels) = self.cancels.lock()
            && matches!(&cancels.running, Some((running, _)) if *running == key)
        {
            cancels.running = None;
        }
    }

    /// The requests that need no backend - `initialize`,
    /// `server/discover`, `tools/list`, and the method-not-found
    /// refusal - answered on the serving thread, at once: none of them
    /// has any business waiting behind a tool call. `None` when the
    /// request is a `tools/call`, the answering thread's business with
    /// the backend.
    fn answer_here(&mut self, id: &Value, method: &str, params: &Value) -> Option<Value> {
        if let Some(refused) = modern_gate(id, params) {
            return Some(refused);
        }
        match method {
            "initialize" => {
                let asked = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                // The version asked for when it is one this server speaks
                // - legacy or modern, whatever era it names. A version it
                // does not speak is refused by name, with the ones it
                // does in the answer, rather than silently negotiated
                // down to the legacy era the client never asked for: a
                // modern client that tries the handshake first must not
                // land in an era whose replies carry none of the modern
                // additions. A client that named no version at all
                // gets the handshake era's newest, as it always did.
                let version = if asked.is_empty() {
                    LEGACY[0]
                } else if supported().contains(&asked) {
                    asked
                } else {
                    return Some(failure(
                        id.clone(),
                        code::UNSUPPORTED_VERSION,
                        "Unsupported protocol version",
                        Some(json!({ "supported": supported(), "requested": asked })),
                    ));
                };
                Some(success(
                    id,
                    json!({
                        "protocolVersion": version,
                        "capabilities": capabilities(),
                        "serverInfo": server_info(),
                        "instructions": INSTRUCTIONS,
                    }),
                    params,
                ))
            }
            "server/discover" => {
                let mut result = json!({
                    "supportedVersions": supported(),
                    "capabilities": capabilities(),
                    "instructions": INSTRUCTIONS,
                });
                let mut meta = Map::new();
                meta.insert(META_SERVER.to_owned(), server_info());
                result["_meta"] = Value::Object(meta);
                let mut reply = success(id, result, params);
                reply["result"]["resultType"] = json!("complete");
                Some(cacheable(reply))
            }
            "tools/list" => {
                // The list is the surface: what an operator allowed is
                // what an agent is shown. A tool off the list is neither
                // listed nor callable - listing a tool this server would
                // refuse is a lie told to the agent's context.
                let tools: Vec<Value> = self
                    .toolbox
                    .list()
                    .into_iter()
                    .filter(|tool| {
                        self.serving.allowed.as_ref().is_none_or(|allowed| {
                            tool["name"]
                                .as_str()
                                .is_some_and(|name| allowed.iter().any(|allowed| allowed == name))
                        })
                    })
                    .collect();
                Some(cacheable(success(id, json!({ "tools": tools }), params)))
            }
            // A tool call needs the backend: the answering thread's
            // half, handed over by `handle`.
            "tools/call" => None,
            other => Some(failure(
                id.clone(),
                code::METHOD_NOT_FOUND,
                &format!("Method not found: {other}"),
                None,
            )),
        }
    }

    fn call(
        &mut self,
        id: &Value,
        params: &Value,
        backend: &mut dyn Backend,
        cancelled: &AtomicBool,
    ) -> Value {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return failure(
                id.clone(),
                code::INVALID_PARAMS,
                "tools/call names a tool",
                None,
            );
        };
        let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
        if !(arguments.is_object() || arguments.is_null()) {
            return failure(
                id.clone(),
                code::INVALID_PARAMS,
                "a tool's arguments are an object",
                None,
            );
        }
        let token = params
            .pointer("/_meta/progressToken")
            .filter(|token| token.is_string() || token.is_i64() || token.is_u64())
            .cloned();
        let output = self.output.clone();
        let report = move |progress: f64, total: f64, message: String| {
            if let Some(token) = &token {
                output.send(&json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/progress",
                    "params": {
                        "progressToken": token,
                        "progress": progress,
                        "total": total,
                        "message": message,
                    },
                }));
            }
        };
        let wants_progress = params.pointer("/_meta/progressToken").is_some();
        let context = Context {
            backend,
            cancelled,
            progress: wants_progress.then_some(&report as &(dyn Fn(f64, f64, String) + Sync)),
        };
        // The safety net first: a tool this server does not serve, or a
        // change a read-only server refuses, is answered before anything
        // runs - with the tool's own name in the message and the list it
        // is not on, when there is one.
        if let Some((tool, _)) = self.toolbox.find(name)
            && let Err(why) = self.serving.permits(tool, &arguments)
        {
            let mut result = json!({ "isError": true, "content": [{
                "type": "text",
                "text": format!("refused: {why}"),
            }]});
            if let Some(object) = result.as_object_mut() {
                object.insert(
                    "structuredContent".to_owned(),
                    json!({ "error": { "message": why } }),
                );
            }
            return success(id, result, params);
        }
        // A panic in a tool is that call's failure, not the server's end.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.toolbox.call(name, arguments, context)
        }));
        match outcome {
            Ok(Some(outcome)) => {
                let mut result = json!({ "content": outcome.content, "isError": outcome.is_error });
                if let Some(structured) = outcome.structured {
                    result["structuredContent"] = structured;
                }
                success(id, result, params)
            }
            Ok(None) => failure(
                id.clone(),
                code::INVALID_PARAMS,
                &format!("Unknown tool: {name}"),
                None,
            ),
            Err(_) => failure(
                id.clone(),
                code::INTERNAL,
                &format!("the {name} tool failed inside the server"),
                None,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_api::{ApiError, Request};
    use std::io::Cursor;

    /// The one at a time for tests that read and write the environment:
    /// `Serving::from_environment` reads the process's variables, so
    /// two tests setting them at once would read each other's. Held
    /// across the set, the read and the remove, by every test that
    /// touches them.
    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A backend that answers every request with an empty object.
    struct Idle;

    impl Backend for Idle {
        fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
            Ok(json!({}))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "test" })
        }
    }

    /// A writer whose bytes the test can read after `serve` has returned.
    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lock").extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Serves `input` to its end and returns every line written.
    fn serve_bytes(input: &[u8]) -> Vec<Value> {
        let written = Shared::default();
        serve(Cursor::new(input.to_vec()), written.clone(), Box::new(Idle));
        let bytes = written.0.lock().expect("lock").clone();
        String::from_utf8(bytes)
            .expect("the server writes UTF-8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect()
    }

    #[test]
    fn initialize_answers_the_version_asked_and_refuses_one_it_does_not_speak() {
        // The handshake must not downgrade: a client that opens with the
        // modern version is answered with it, not negotiated down to the
        // legacy era whose replies carry none of the modern additions;
        // a legacy version is answered with itself, as it always was;
        // and a version this server does not speak is refused by name
        // with the ones it does, not silently answered with another.
        let initialize = |version: &str| {
            format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\
                 \"params\":{{\"protocolVersion\":\"{version}\"}}}}\n"
            )
        };
        let modern = serve_bytes(initialize(MODERN).as_bytes());
        assert_eq!(
            modern[0]["result"]["protocolVersion"],
            json!(MODERN),
            "a modern handshake is answered with the modern version"
        );
        let legacy = serve_bytes(initialize("2025-06-18").as_bytes());
        assert_eq!(
            legacy[0]["result"]["protocolVersion"],
            json!("2025-06-18"),
            "a legacy handshake is answered with the version asked"
        );
        let silent = serve_bytes(
            b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
        );
        assert_eq!(
            silent[0]["result"]["protocolVersion"],
            json!(LEGACY[0]),
            "a client that named no version gets the handshake era's newest"
        );
        let refused = serve_bytes(initialize("2099-01-01").as_bytes());
        assert_eq!(refused[0]["error"]["code"], code::UNSUPPORTED_VERSION);
        assert_eq!(
            refused[0]["error"]["data"]["requested"],
            json!("2099-01-01")
        );
        assert_eq!(
            refused[0]["error"]["data"]["supported"],
            json!(supported()),
            "the refusal names the versions this server speaks"
        );
    }

    #[test]
    fn a_line_that_is_not_utf8_is_refused_and_the_session_goes_on() {
        let mut input = b"\xff\xfe not text\n".to_vec();
        input.extend_from_slice(br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
        input.push(b'\n');
        let replies = serve_bytes(&input);
        assert_eq!(replies.len(), 2, "{replies:?}");
        assert_eq!(replies[0]["error"]["code"], code::PARSE);
        assert_eq!(replies[0]["id"], Value::Null);
        assert_eq!(replies[1]["id"], 1);
        assert!(replies[1]["result"].is_object());
    }

    #[test]
    fn an_over_long_line_is_answered_once_and_the_session_resynchronises() {
        // One line past the cap, its newline, and a well-formed line behind
        // it: the over-long line is answered exactly once (not once per
        // chunk), the discard eats through its own newline only, and the
        // ping behind it is answered.
        let mut input = vec![b'x'; usize::try_from(MAX_LINE).expect("usize") + 8];
        input.push(b'\n');
        input.extend_from_slice(br#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#);
        input.push(b'\n');
        let replies = serve_bytes(&input);
        assert_eq!(replies.len(), 2, "{replies:?}");
        assert_eq!(replies[0]["error"]["code"], code::PARSE);
        assert_eq!(replies[0]["id"], Value::Null);
        assert_eq!(replies[1]["id"], 7);
        assert!(replies[1]["result"].is_object());
    }

    /// The safety net, driven through the protocol itself: read-only
    /// refusals, one per blocked tool; the allowlist; and the per-tool
    /// deadline, scaled down through CONCAT_MCP_TIMEOUT_SCALE so the
    /// test does not wait a minute.
    fn serve_safety(input: &[u8], serving: Serving) -> Vec<Value> {
        let written = Shared::default();
        serve_with(
            Cursor::new(input.to_vec()),
            written.clone(),
            Box::new(Idle),
            serving,
        );
        let bytes = written.0.lock().expect("lock").clone();
        String::from_utf8(bytes)
            .expect("the server writes UTF-8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect()
    }

    fn call(name: &str, arguments: Value) -> String {
        format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"{name}\",\"arguments\":{}}}}}\n",
            serde_json::to_string(&arguments).unwrap_or_default()
        )
    }

    fn refused(reply: &Value) -> bool {
        reply.pointer("/result/isError") == Some(&json!(true))
            && reply
                .pointer("/result/content/0/text")
                .and_then(Value::as_str)
                .is_some_and(|text| text.starts_with("refused:"))
    }

    #[test]
    fn director_required_tools_include_the_creative_and_acceptance_contract() {
        for tool in DIRECTOR_REQUIRED {
            assert!(
                DIRECTOR_ALLOWLIST.contains(tool),
                "required tool {tool} is not on the Director surface"
            );
        }
        for tool in [
            "creative_brief",
            "stock_contact_sheet",
            "captions_add",
            "motion_frame",
            "motion_bake",
            "watch_render",
            "craft_critique",
        ] {
            assert!(
                DIRECTOR_REQUIRED.contains(&tool),
                "{tool} must be checked before the Director edits"
            );
        }
    }

    #[test]
    fn read_only_refuses_the_tools_that_change_something() {
        let serving = Serving {
            read_only: true,
            allowed: None,
            ..Serving::default()
        };
        // One per blocked tool, the ones the net names: an edit, an
        // export, a stock import, and the reel's render half.
        for tool in [
            "clip_add",
            "export_start",
            "openvid_import",
            "project_create",
        ] {
            let replies = serve_safety(call(tool, json!({})).as_bytes(), serving.clone());
            assert_eq!(replies.len(), 1, "{tool}: {replies:?}");
            assert!(refused(&replies[0]), "{tool}: {replies:?}");
            let text = replies[0]
                .pointer("/result/content/0/text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            assert!(text.contains(tool), "{text}");
            assert!(text.contains("read-only"), "{text}");
        }
    }

    #[test]
    fn read_only_keeps_the_reads_and_the_reels_look_halves() {
        let serving = Serving {
            read_only: true,
            allowed: None,
            ..Serving::default()
        };
        // A read is served: the timeline is the agent's map.
        let replies = serve_safety(
            call("timeline_read", json!({ "path": "/tmp/p" })).as_bytes(),
            serving.clone(),
        );
        assert!(!refused(&replies[0]), "{replies:?}");
        // The reel's look halves are served - plan changes nothing
        // outside the cache - and its render half is refused.
        let plan = serve_safety(
            call(
                "motion_reel",
                json!({ "project": "/tmp/p", "storyboard": { "scenes": [] }, "plan": true }),
            )
            .as_bytes(),
            serving.clone(),
        );
        assert!(!refused(&plan[0]), "plan is a look: {plan:?}");
        let frame = serve_safety(
            call(
                "motion_reel",
                json!({ "project": "/tmp/p", "storyboard": { "scenes": [] }, "frame": 1.0 }),
            )
            .as_bytes(),
            serving.clone(),
        );
        assert!(!refused(&frame[0]), "frame is a look: {frame:?}");
        let render = serve_safety(
            call(
                "motion_reel",
                json!({ "project": "/tmp/p", "storyboard": { "scenes": [] } }),
            )
            .as_bytes(),
            serving.clone(),
        );
        assert!(refused(&render[0]), "the render is a change: {render:?}");
        // The watch is a look too: the only file it writes is the sheet
        // itself, a cache under the project's own folder - a read-only
        // agent must be able to SEE the cut, or the see-don't-guess
        // loop cannot run at all.
        let watch = serve_safety(
            call("watch_render", json!({ "project": "/tmp/p", "samples": 8 })).as_bytes(),
            serving.clone(),
        );
        assert!(!refused(&watch[0]), "watch_render is a look: {watch:?}");
        // And the watches' neighbour that DOES change something - a
        // grade, an edit - keeps its refusal, so the exception stays an
        // exception.
        let edit = serve_safety(
            call(
                "edit_apply",
                json!({ "path": "/tmp/p", "command": { "op": "addTrack" } }),
            )
            .as_bytes(),
            serving,
        );
        assert!(refused(&edit[0]), "an edit is a change, still: {edit:?}");
    }

    #[test]
    fn an_allowlist_serves_only_what_it_names() {
        let serving = Serving {
            read_only: false,
            allowed: Some(vec![
                "timeline_read".to_owned(),
                "concat_version".to_owned(),
            ]),
            ..Serving::default()
        };
        let served = serve_safety(
            call("timeline_read", json!({ "path": "/tmp/p" })).as_bytes(),
            serving.clone(),
        );
        assert!(!refused(&served[0]), "{served:?}");
        let reply = serve_safety(call("clip_add", json!({})).as_bytes(), serving.clone());
        assert!(refused(&reply[0]), "{reply:?}");
        let text = reply[0]
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        // The refusal names the tool and the list it is not on.
        assert!(text.contains("clip_add"), "{text}");
        assert!(text.contains("timeline_read"), "{text}");
        assert!(text.contains("allowlist"), "{text}");
    }

    #[test]
    fn a_tool_the_forge_allowlist_leaves_off_is_refused_on_the_default_path() {
        // The repo's own .forge/mcp.toml starts this server with
        // CONCAT_MCP_ALLOW set, so the default path an agent meets is
        // the allowlist, not the whole catalogue. This reads that very
        // line, builds the serving the way the environment builds it,
        // and proves the two the list leaves off are refused by name -
        // on the list the repository actually ships, not a stand-in.
        let mut dir = std::env::current_dir().expect("the working directory");
        let root = loop {
            if dir.join(".forge").join("mcp.toml").is_file() {
                break Some(dir);
            }
            if !dir.pop() {
                break None;
            }
        };
        let Some(root) = root else {
            // Not a checkout: no declaration to hold. CI and every
            // clone carry the marker file.
            return;
        };
        let forge = std::fs::read_to_string(root.join(".forge/mcp.toml"))
            .unwrap_or_else(|why| panic!("reading .forge/mcp.toml: {why}"));
        let active = forge
            .lines()
            .find(|line| line.starts_with("CONCAT_MCP_ALLOW"))
            .expect("the env table carries the active CONCAT_MCP_ALLOW");
        let list = active
            .split_once('"')
            .and_then(|(_, rest)| rest.split_once('"'))
            .expect("the active list is one quoted value")
            .0;

        // The environment the server starts in, read the way the server
        // reads it, under the lock the environment's tests hold so two
        // of them cannot read each other's switches. Edition 2024
        // makes the environment's mutators unsafe: the set and the read
        // sit between the remove, which is what the unsafe blocks say
        // (as in `the_environment_switches_are_read`).
        let _held = ENV.lock().expect("the environment's lock");
        // SAFETY: the test holds `ENV`, so no other test reads or writes
        // the process environment across these two calls.
        unsafe {
            std::env::set_var("CONCAT_MCP_ALLOW", list);
        }
        let serving = Serving::from_environment();
        // SAFETY: the same `ENV` guard is still held.
        unsafe {
            std::env::remove_var("CONCAT_MCP_ALLOW");
        }
        let names: Vec<&str> = crate::tools::catalogue()
            .iter()
            .map(|tool| tool.name)
            .collect();
        let served = serving.allowed.as_ref().expect("the file's list was read");
        assert_eq!(
            served.len(),
            list.split(',').count(),
            "the environment read the list the file declares"
        );
        for name in served {
            assert!(
                names.contains(&name.as_str()),
                "the Forge list names {name}, which the catalogue does not carry"
            );
        }

        // A tool the list leaves off is refused as if it were not there
        // - project_close - and so is a specialist tool the director's
        // default does not name; a tool it names is served, and
        // export_cancel is now one of them: the agent that starts a bad
        // export must be able to stop it.
        for tool in ["project_close", "motion_farm_cloud"] {
            let replies = serve_safety(call(tool, json!({})).as_bytes(), serving.clone());
            assert_eq!(replies.len(), 1, "{tool}: {replies:?}");
            assert!(refused(&replies[0]), "{tool}: {replies:?}");
            let text = replies[0]
                .pointer("/result/content/0/text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            assert!(text.contains(tool), "{text}");
            assert!(text.contains("allowlist"), "{text}");
        }
        let served = serve_safety(
            call("timeline_read", json!({ "path": "/tmp/p" })).as_bytes(),
            serving,
        );
        assert!(!refused(&served[0]), "{served:?}");
    }

    #[test]
    fn everything_a_run_cannot_finish_without_is_on_the_default_surface() {
        // The preflight refuses a run whose surface lacks a required tool,
        // so a required tool the director's own default leaves off would
        // make the button refuse every run it starts. The two lists answer
        // to each other: `DIRECTOR_REQUIRED` is a subset of
        // `DIRECTOR_ALLOWLIST`.
        let missing: Vec<&&str> = DIRECTOR_REQUIRED
            .iter()
            .filter(|name| !DIRECTOR_ALLOWLIST.contains(name))
            .collect();
        assert!(
            missing.is_empty(),
            "required but not served by default: {missing:?}"
        );
    }

    #[test]
    fn the_list_without_a_switch_is_the_directors_surface() {
        // No list named: the agent meets the director's default, not the
        // whole catalogue - the surface the funcut-director skill walks,
        // small enough to hold in context. `all` takes the whole
        // catalogue back.
        let _held = ENV.lock().expect("the environment's lock");
        // SAFETY: the test holds `ENV` for the whole switch.
        unsafe {
            std::env::remove_var("CONCAT_MCP_ALLOW");
        }
        let serving = Serving::from_environment();
        let names: Vec<String> = DIRECTOR_ALLOWLIST
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        assert_eq!(serving.allowed, Some(names));
        // SAFETY: the same `ENV` guard is still held.
        unsafe {
            std::env::set_var("CONCAT_MCP_ALLOW", "all");
        }
        let serving = Serving::from_environment();
        assert_eq!(serving.allowed, None, "`all` serves everything");
        // SAFETY: the same `ENV` guard is still held.
        unsafe {
            std::env::remove_var("CONCAT_MCP_ALLOW");
        }
    }

    #[test]
    fn tools_list_shows_only_what_the_allowlist_serves() {
        // The list IS the surface: an allowlisted server shows the tools
        // it serves and hides the ones it would refuse, and `all` shows
        // the whole catalogue.
        let list = br#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}
"#;
        let serving = Serving {
            read_only: false,
            allowed: Some(vec!["timeline_read".to_owned(), "plan_validate".to_owned()]),
            ..Serving::default()
        };
        let replies = serve_safety(list, serving);
        let tools = replies[0]["result"]["tools"]
            .as_array()
            .expect("a tools array");
        let shown: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert_eq!(shown, ["timeline_read", "plan_validate"], "{shown:?}");
        let replies = serve_safety(list, Serving::default());
        let tools = replies[0]["result"]["tools"]
            .as_array()
            .expect("a tools array");
        assert_eq!(tools.len(), crate::tools::catalogue().len());
    }

    #[test]
    fn the_default_serving_changes_nothing() {
        // No switches: every tool is served as it always was, which is
        // the server a direct `serve` caller (and only that caller -
        // the app's own door reads the environment) hands an agent.
        let serving = Serving::default();
        assert!(!serving.read_only);
        assert_eq!(serving.allowed, None);
        let replies = serve_safety(call("concat_version", json!({})).as_bytes(), serving);
        assert!(!refused(&replies[0]), "{replies:?}");
    }

    #[test]
    fn the_environment_switches_are_read() {
        // The app's own server reads the same switches from the
        // environment; the test sets them and takes them back.
        // Edition 2024 makes the environment's mutators unsafe: the
        // tests are single-threaded through the runner's own guarantees
        // around these lines, which is what the unsafe blocks say.
        let _held = ENV.lock().expect("the environment's lock");
        // SAFETY: the test holds `ENV`, so no other test reads or writes
        // the process environment across these calls.
        unsafe {
            std::env::set_var("CONCAT_MCP_READ_ONLY", "1");
            std::env::set_var("CONCAT_MCP_ALLOW", "timeline_read");
        }
        let serving = Serving::from_environment();
        // SAFETY: the same `ENV` guard is still held.
        unsafe {
            std::env::remove_var("CONCAT_MCP_READ_ONLY");
            std::env::remove_var("CONCAT_MCP_ALLOW");
        }
        assert!(serving.read_only);
        assert_eq!(serving.allowed, Some(vec!["timeline_read".to_owned()]));
    }

    #[test]
    fn a_tool_that_outlives_its_limit_is_answered_for_at_the_deadline() {
        // A hanging tool under a scaled-down deadline: the reply is the
        // timeout's, named and bounded, not the 900-second client
        // timeout's silence. The hang is a backend whose call for
        // timeline_read spins until cancelled - the shape of every
        // patient tool.
        struct Hangs;

        impl Backend for Hangs {
            fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
                // A tool that honours nothing and stops for nothing:
                // five seconds is a hundred times the scaled deadline,
                // so the reply the agent reads can only be the
                // watcher's. The session itself keeps going - the reply
                // is not the return - which is the whole design.
                std::thread::sleep(Duration::from_secs(5));
                Ok(json!({}))
            }

            fn describe(&self) -> Value {
                json!({ "mode": "hangs" })
            }
        }

        let written = Shared::default();
        let started = std::time::Instant::now();
        serve_with(
            Cursor::new(call("timeline_read", json!({ "path": "/tmp/p" })).into_bytes()),
            written.clone(),
            Box::new(Hangs),
            Serving {
                timeout_scale: Some(0.001),
                ..Serving::default()
            },
        );
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_secs(30),
            "the session did not go on past the hung call: {elapsed:?}"
        );
        let bytes = written.0.lock().expect("lock").clone();
        let reply: Value = serde_json::from_str(
            String::from_utf8(bytes)
                .expect("UTF-8")
                .lines()
                .next()
                .expect("a reply"),
        )
        .expect("JSON");
        let message = reply
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(
            message.contains("timeline_read") && message.contains("limit"),
            "{message}"
        );
    }

    #[test]
    fn a_stuck_call_does_not_block_the_requests_behind_it() {
        // The head-of-line rule: a tool call that outlives its own limit is
        // answered for at the deadline, and the requests queued BEHIND it
        // are served at once - the serving thread never stands inside a
        // call. The hang is the same shape the deadline test uses; the
        // proof is the second reply's arrival while the first call still
        // hangs: with the old design, `tools/list` waited inside
        // `answer()` behind the hung call and nothing arrived until the
        // hang gave up.
        struct Hangs;

        impl Backend for Hangs {
            fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
                // Two seconds is thirty times the scaled deadline, and the
                // one-second window the test waits is half the hang: a
                // reply within the window can only have been served past
                // the stuck call, not after it.
                std::thread::sleep(Duration::from_secs(2));
                Ok(json!({}))
            }

            fn describe(&self) -> Value {
                json!({ "mode": "hangs" })
            }
        }

        let written = Shared::default();
        let watched = written.clone();
        let mut input = call("timeline_read", json!({ "path": "/tmp/p" })).into_bytes();
        input.extend_from_slice(br#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#);
        input.push(b'\n');
        let serving = std::thread::spawn(move || {
            serve_with(
                Cursor::new(input),
                watched,
                Box::new(Hangs),
                Serving {
                    timeout_scale: Some(0.001),
                    ..Serving::default()
                },
            );
        });
        // Both replies - the deadline's bounded failure for the hung
        // call, and `tools/list` - must land within a window half the
        // hang's length: the queue moved past the stuck call.
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        let lines = loop {
            let bytes = written.0.lock().expect("lock").clone();
            let count = String::from_utf8(bytes)
                .expect("UTF-8")
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count();
            if count >= 2 {
                break 2;
            }
            if std::time::Instant::now() > deadline {
                break count;
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        assert!(
            lines >= 2,
            "the queued tools/list was never answered while the hung call's 2 s window was open"
        );
        let _ = serving.join();
    }

    #[test]
    fn the_timeout_table_gives_each_tool_its_own_limit() {
        use crate::tools::catalogue;
        let limit = |name: &str| {
            catalogue()
                .into_iter()
                .find(|tool| tool.name == name)
                .unwrap_or_else(|| panic!("no tool {name}"))
                .timeout_secs()
        };
        assert_eq!(limit("transcribe"), 900);
        assert_eq!(limit("analysis_wait"), 900);
        assert_eq!(limit("export_start"), 600);
        assert_eq!(limit("export_wait"), 600);
        // A reel render sits with the deep calls, not the render ones: its
        // own ceiling (genevaTimeoutSecs, 1140 at most) has to stay under
        // the tool's outer bound, or a caller asking for the documented
        // maximum is cancelled by the net rather than named by the
        // deadline - the reason it moved out of the 300 s bucket.
        assert_eq!(limit("motion_reel"), 1200);
        assert_eq!(limit("openvid_search"), 600);
        // A duplicate is a whole-tree copy - media and all - into the
        // variant beside the source: the same copy class an import is in.
        assert_eq!(limit("project_duplicate"), 600);
        assert_eq!(limit("motion_bake"), 300);
        assert_eq!(limit("watch_render"), 300);
        assert_eq!(limit("timeline_read"), 60);
        assert_eq!(limit("clip_add"), 60);
        // The whole spine in one call sits in a class of its own: a real
        // run - downloads, transcription, bakes, critiques, the export
        // render and its verify - measures past the twenty minutes the
        // deep bucket allows, and the cap cut healthy runs at exactly
        // 1200 s to answer the agent with an empty result while the
        // edit kept going without it.
        assert_eq!(limit("auto_edit"), 3600);
    }
}
