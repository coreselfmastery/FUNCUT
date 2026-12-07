// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Where a tool's request goes: the window's server, or an API of this
//! process's own.
//!
//! Both take a [`Request`] and give back its result as JSON, so a tool
//! cannot tell them apart and the meaning of every request stays the
//! API's. A third backend - the window's own open project, once the
//! window can be asked to edit it ("live mode", #337) - is one more
//! implementation of [`Backend`], with nothing above it changing.
//!
//! - [`Window`]: a JSON-RPC connection to the server the Automation page
//!   runs. Found through the listing the window writes
//!   (`concat_server::discovery`) or named by `CONCAT_API_ADDRESS` and
//!   `CONCAT_API_TOKEN`. Goes through the window's register of open
//!   projects, so the project on screen cannot be opened here and saved
//!   over, and through its one export slot.
//! - [`Headless`]: an [`Api`] in this process, writing under the user's
//!   home (or `CONCAT_MCP_ROOTS`). Nothing to start first, and nothing
//!   shared with a window: a project open in the window can be opened here
//!   too, which is why the window's server is preferred when it is there.
//! - [`SharedHeadless`]: the same one API for every headless caller of
//!   this process - the session's own backend and every lane a run's fan
//!   opens - behind one mutex. Until 30 November 2026 each headless lane
//!   minted an `Api` of its own, and the one run's job register was as
//!   many registers as there were lanes: a transcribe a lane booked was
//!   invisible to the session's own caller, and the export's words
//!   verify died on words transcribed minutes before. The window never
//!   had the problem - every connection it takes is a caller of ONE
//!   server - and this is that shape, for a process.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use concat_api::{Api, ApiError, AppDirs, Request, Response, Stopper};
use concat_server::client::Client;
use concat_server::discovery;
use serde_json::Value;

/// How long a connection to the window's server may take to open.
const PATIENCE: Duration = Duration::from_secs(3);

/// What a tool's request is handed to.
pub trait Backend: Send {
    /// Runs one request; its result as the JSON the API replies with.
    fn call(&mut self, request: Request) -> Result<Value, ApiError>;

    /// What this backend is, for the agent and the log: "window" or
    /// "headless", and where.
    fn describe(&self) -> Value;

    /// Where this backend's API allows writes, so tools that write files of
    /// their own - the sense layer's contact sheets and encodes, a motion
    /// bake - can hold an agent to the same line the API already draws for
    /// its own writes. Empty when the backend cannot know: the window's
    /// server holds its own list, and its refusal happens there.
    fn roots(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    /// The mode this backend was opened in, so a run that fans its work
    /// across lanes can open every lane the same way the run's own
    /// backend was opened: a window backend's lanes are more connections
    /// to the same server, a headless backend's lanes are APIs of this
    /// process. A backend that is not one of the two real ones - a
    /// test's - answers headless, the mode that needs no window.
    fn mode(&self) -> Mode {
        Mode::Headless
    }

    /// The run that held this backend has ended: release what it loaded
    /// and an idle process need not hold. The headless backend parks the
    /// models the run left loaded - a whisper and a voice a finished run
    /// has no further claim on, a gigabyte back to a small machine before
    /// its next call - and names nothing when there was nothing to park.
    /// The window's own models are the window's business and its answer is
    /// the default: nothing done.
    fn idle(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// The session is over: stop what is running, and wait for it.
    fn finish(&mut self) {}
}

/// Which backend `concat --mcp` uses.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// The window's server when it can be reached, this process otherwise.
    #[default]
    Auto,
    /// The window's server, or an error saying how to turn it on.
    Window,
    /// This process, whatever else is running.
    Headless,
}

impl Mode {
    /// The mode a word names: "auto", "window" or "headless".
    pub fn parse(word: &str) -> Option<Mode> {
        match word.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Mode::Auto),
            "window" => Some(Mode::Window),
            "headless" => Some(Mode::Headless),
            _ => None,
        }
    }
}

/// The backend `mode` asks for, with the reason for whatever was not
/// chosen written to standard error, where an MCP client shows a server's
/// log.
pub fn open(mode: Mode) -> Result<Box<dyn Backend>, String> {
    match mode {
        Mode::Headless => Ok(Box::new(SharedHeadless::the_process_api()?)),
        Mode::Window => Ok(Box::new(Window::find()?)),
        Mode::Auto => match Window::find() {
            Ok(window) => Ok(Box::new(window)),
            Err(why) => {
                eprintln!("concat mcp: working headless: {why}");
                Ok(Box::new(SharedHeadless::the_process_api()?))
            }
        },
    }
}

/// The headless backend with the write roots the caller names, in
/// addition to the ones the environment and the process's own folder
/// already gave. A command that names its project anywhere on the disk -
/// the CLI's auto edit - needs the project's folder and its parent among
/// the roots, or the run it drives is refused at its first write after
/// paying for everything before it. The one API is widened, not replaced:
/// the session and every lane still share it.
pub fn open_headless_under(extra_roots: Vec<PathBuf>) -> Result<Box<dyn Backend>, String> {
    let shared = SharedHeadless::the_process_api()?;
    shared.write_under(extra_roots);
    Ok(Box::new(shared))
}

/// Where the window's server is, and its token: the environment's if it
/// names them, the window's listing otherwise.
fn locate() -> Result<(SocketAddr, String), String> {
    let address = std::env::var("CONCAT_API_ADDRESS")
        .ok()
        .filter(|text| !text.is_empty());
    let token = std::env::var("CONCAT_API_TOKEN")
        .ok()
        .filter(|text| !text.is_empty());
    if let (Some(address), Some(token)) = (&address, &token) {
        let address = address.parse().map_err(|_| {
            format!("CONCAT_API_ADDRESS {address:?} is not an address like 127.0.0.1:7420")
        })?;
        return Ok((address, token.clone()));
    }
    if address.is_some() != token.is_some() {
        return Err("CONCAT_API_ADDRESS and CONCAT_API_TOKEN go together".to_owned());
    }
    let dirs = AppDirs::locate()?;
    let path = discovery::path_in(&dirs.config);
    match discovery::read(&path)? {
        Some(listing) => Ok((listing.address, listing.token)),
        None => Err(
            "the Concat window is not serving the API: automation is off by \
             default on a fresh install - open Concat, then Settings > \
             Automation, and turn on Scripts and apps"
                .to_owned(),
        ),
    }
}

/// The window's server, over a connection that is reopened if it drops.
pub struct Window {
    client: Client,
    target: Target,
}

/// How a window connection is found again after it drops.
enum Target {
    Discovery,
    Fixed { address: SocketAddr, token: String },
}

impl Target {
    fn connect(&self) -> Result<Client, String> {
        match self {
            Self::Discovery => {
                let (address, token) = locate()?;
                Client::connect(address, &token, PATIENCE)
            }
            Self::Fixed { address, token } => Client::connect(*address, token, PATIENCE),
        }
    }
}

impl Window {
    /// Connects to the window's server.
    pub fn find() -> Result<Window, String> {
        let target = Target::Discovery;
        let client = target
            .connect()
            .map_err(|error| format!("{error} (if the window has closed, its listing is stale)"))?;
        Ok(Window { client, target })
    }

    /// Connects to the server at `address` with `token`.
    pub fn connect(address: SocketAddr, token: &str) -> Result<Window, String> {
        let target = Target::Fixed {
            address,
            token: token.to_owned(),
        };
        Ok(Window {
            client: target.connect()?,
            target,
        })
    }
}

impl Backend for Window {
    fn call(&mut self, request: Request) -> Result<Value, ApiError> {
        match self.client.call(&request) {
            Err(error)
                if error
                    .message
                    .starts_with("the connection to the Concat server") =>
            {
                self.client = self.target.connect().map_err(|why| {
                    ApiError::failed(format!(
                        "{}; the request's outcome is unknown, and reconnecting failed: {why}",
                        error.message
                    ))
                })?;
                Err(ApiError::failed(format!(
                    "{}; the request's outcome is unknown. The connection was restored; inspect the project before retrying.",
                    error.message
                )))
            }
            outcome => outcome,
        }
    }

    fn describe(&self) -> Value {
        serde_json::json!({ "mode": "window", "address": self.client.address().to_string() })
    }

    fn mode(&self) -> Mode {
        Mode::Window
    }
}

/// Asks the window's server to close its session on a project folder, so
/// the window itself can open what a run edited there.
///
/// The server holds every session an agent opened until it is closed this
/// way - a connection ending is not a project closing, and the next caller
/// of the same folder is served from the session that is already there -
/// while the window's claim on the same folder is refused for as long as
/// it stands ("the project is open through a remote connection"). A
/// finished AUTO EDIT lands by the window opening the project the run
/// edited, so the hand-off asks the server to let go first. Nothing is
/// lost: every applied edit autosaves, so the document on disk is the
/// whole edit, and a folder the server does not hold - the run was
/// headless, or never got as far as opening it - is released already,
/// which is the answer, not an error.
pub fn release_window_session(path: &str) -> Result<(), String> {
    release_on(Window::find()?, path)
}

/// The release over a connection the caller already holds: the same ask,
/// without the discovery - the window's own pane hands the connection it
/// found the server by, and a test hands one it made on purpose.
fn release_on(mut window: Window, path: &str) -> Result<(), String> {
    match window.call(concat_api::Request::ProjectClose {
        path: path.to_owned(),
        save: false,
    }) {
        Ok(_) => Ok(()),
        Err(error) if error.code == concat_api::ErrorCode::NotOpen => Ok(()),
        Err(error) => Err(error.message),
    }
}

/// An API in this process.
pub struct Headless {
    api: Api,
    stopper: Stopper,
}

impl Headless {
    /// An API over this machine's app directories, writing under the
    /// roots `CONCAT_MCP_ROOTS` names (the platform's path-list syntax),
    /// or the directory the server was started in.
    pub fn start() -> Result<Headless, String> {
        Ok(Headless::with_api(Api::new(Arc::new(|_| {}))?))
    }

    /// An API over this machine's app directories, writing under the
    /// roots the environment and the process's own folder gave, plus the
    /// ones the caller adds: a command that names its project anywhere
    /// on the disk joins that project's neighbourhood to the roots here,
    /// before anything is opened on it.
    pub fn start_under(extra_roots: Vec<PathBuf>) -> Result<Headless, String> {
        let mut roots = session_roots();
        for root in extra_roots {
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        Ok(Headless::with_api_and_roots(
            Api::new(Arc::new(|_| {}))?,
            roots,
        ))
    }

    /// An API made by the caller - a test's, over a scratch folder.
    pub fn with_api(api: Api) -> Headless {
        let roots = session_roots();
        Headless::finish_with(api, roots)
    }

    /// An API made by the caller, writing under the roots named: the
    /// embedder that owns its own disk layout.
    fn with_api_and_roots(api: Api, roots: Vec<PathBuf>) -> Headless {
        Headless::finish_with(api, roots)
    }

    /// The parts every constructor shares: the capabilities, the warm
    /// index, and the write confinement, in that order - the index warms
    /// whatever the roots end up being, and the confinement is what the
    /// roots are for.
    fn finish_with(mut api: Api, roots: Vec<PathBuf>) -> Headless {
        api.add_capability("mcp");
        // The stock index, opened on a background thread the moment the
        // headless session exists: an agent's first openvid search arrives
        // seconds after the session opens, and the cold open of a 435 MB
        // SQLite index is seconds of that first call's time otherwise -
        // time a caller reads as a hang. Best-effort by construction: the
        // thread discards every outcome, a missing index is still the
        // prepare's to download, and a race with the first real asker is
        // settled by the library's own OnceLock.
        api.warm_openvid();
        if api.roots().is_empty() {
            api.restrict_writes_to(roots);
        }
        let stopper = api.stopper();
        Headless { api, stopper }
    }
}

/// The write roots a headless session takes for itself: the ones
/// `CONCAT_MCP_ROOTS` names, or the directory the process was started
/// in.
fn session_roots() -> Vec<PathBuf> {
    std::env::var_os("CONCAT_MCP_ROOTS")
        .map(|roots| {
            // An empty component - CONCAT_MCP_ROOTS="" or ":" - is not
            // a root; left in, it passed the emptiness check and then
            // matched every path there is, turning "confine writes"
            // into "confine nothing".
            std::env::split_paths(&roots)
                .filter(|root| !root.as_os_str().is_empty())
                .collect::<Vec<PathBuf>>()
        })
        .filter(|roots: &Vec<PathBuf>| !roots.is_empty())
        .unwrap_or_else(|| {
            // The directory the server was started in, not the whole
            // home. "Anywhere under home" read as a safety property
            // while it handed an agent every folder that matters -
            // .ssh, .config, the documents - when a headless session's
            // work area is where it was started. An operator who wants
            // more names CONCAT_MCP_ROOTS.
            std::env::current_dir().into_iter().collect()
        })
}

impl Backend for Headless {
    fn call(&mut self, request: Request) -> Result<Value, ApiError> {
        match self.api.dispatch(request) {
            Response::Result(reply) => serde_json::to_value(&reply)
                .map_err(|error| ApiError::failed(format!("the reply did not encode: {error}"))),
            Response::Error(error) => Err(error),
        }
    }

    fn describe(&self) -> Value {
        let roots: Vec<String> = self
            .api
            .roots()
            .iter()
            .map(|root| root.display().to_string())
            .collect();
        serde_json::json!({ "mode": "headless", "writesUnder": roots })
    }

    fn roots(&self) -> Vec<PathBuf> {
        self.api.roots().to_vec()
    }

    fn finish(&mut self) {
        self.stopper.cancel_all();
        self.api.finish();
    }
}

/// The one headless API of this process, shared by every headless
/// caller of it.
///
/// `Api` is not `Sync`, and until 30 November 2026 every headless lane
/// of an AUTO EDIT solved that the cheap way - a fresh [`Api`] of its
/// own - which split the one run's job register across as many
/// registers as there were lanes: the transcribe stage booked its job
/// in a lane's private register, the export's words verify asked the
/// session's own API for that transcript and was told no transcribe
/// job ever ran, and the first real finance AUTO EDIT died at its last
/// gate over words it had transcribed minutes before. The window's
/// server never had the problem - every connection it takes is a
/// caller of ONE API on one thread - and this is the same shape for a
/// headless process: one `Api`, behind one mutex, every caller holding
/// a cheap handle to it.
///
/// The mutex is held for the length of one dispatch, exactly as long
/// as the window's server holds its one API thread on one dispatch:
/// the long work is jobs, booked and returned at once, and the waiting
/// happens in polls, so the callers of one run interleave the way the
/// window's connections do.
pub struct SharedHeadless {
    inner: Arc<Shared>,
}

/// What every [`SharedHeadless`] handle holds a piece of.
struct Shared {
    /// The one API, on whichever thread first locked it.
    api: Arc<Mutex<Api>>,
    /// What stops the API's jobs, from any handle.
    stopper: Stopper,
    /// Where the API allows writes, kept beside it so `roots` and
    /// `describe` answer without a lock on the API itself.
    roots: Mutex<Vec<PathBuf>>,
}

impl Clone for SharedHeadless {
    fn clone(&self) -> Self {
        SharedHeadless {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl SharedHeadless {
    /// The shared backend over an API the caller made - the process's
    /// own on its first headless open, a test's over a scratch folder.
    pub fn over(api: Api) -> SharedHeadless {
        let stopper = api.stopper();
        let roots = Mutex::new(api.roots().to_vec());
        SharedHeadless {
            inner: Arc::new(Shared {
                api: Arc::new(Mutex::new(api)),
                stopper,
                roots,
            }),
        }
    }

    /// The process's own one headless API, made on the first headless
    /// open and kept for the process's life: the session's backend and
    /// every lane a fan opens are handles to this one.
    fn the_process_api() -> Result<SharedHeadless, String> {
        static THE_ONE: OnceLock<Result<SharedHeadless, String>> = OnceLock::new();
        THE_ONE
            .get_or_init(|| {
                let mut api = Api::new(Arc::new(|_| {}))?;
                // The same setup a private headless session had: the
                // capability, the warm index, the confinement - in that
                // order, for the same reasons [`Headless::finish_with`]
                // does them.
                api.add_capability("mcp");
                api.warm_openvid();
                if api.roots().is_empty() {
                    api.restrict_writes_to(session_roots());
                }
                Ok(SharedHeadless::over(api))
            })
            .clone()
    }

    /// Widens where the one API writes - the union of the standing
    /// roots and `extra` - for every caller of the process. The CLI's
    /// auto edit names its project this way; the lanes its run opens
    /// inherit the widening with the sharing.
    fn write_under(&self, extra_roots: Vec<PathBuf>) {
        if extra_roots.is_empty() {
            return;
        }
        let Ok(mut api) = self.inner.api.lock() else {
            return;
        };
        api.add_write_roots(extra_roots);
        let roots = api.roots().to_vec();
        drop(api);
        if let Ok(mut kept) = self.inner.roots.lock() {
            *kept = roots;
        }
    }
}

impl Backend for SharedHeadless {
    fn idle(&mut self) -> Vec<String> {
        // The one API, locked for the park: the models a run left loaded
        // are held by the process's own transcriber and speech, shared by
        // every handle and every lane, so one park frees them all.
        self.inner
            .api
            .lock()
            .map(|api| api.park_models())
            .unwrap_or_default()
    }

    fn call(&mut self, request: Request) -> Result<Value, ApiError> {
        let mut api = self
            .inner
            .api
            .lock()
            .map_err(|_| ApiError::failed("the one headless API's lock is poisoned"))?;
        match api.dispatch(request) {
            Response::Result(reply) => serde_json::to_value(&reply)
                .map_err(|error| ApiError::failed(format!("the reply did not encode: {error}"))),
            Response::Error(error) => Err(error),
        }
    }

    fn describe(&self) -> Value {
        let roots: Vec<String> = self
            .inner
            .roots
            .lock()
            .map(|roots| {
                roots
                    .iter()
                    .map(|root| root.display().to_string())
                    .collect()
            })
            .unwrap_or_default();
        serde_json::json!({ "mode": "headless", "writesUnder": roots })
    }

    fn roots(&self) -> Vec<PathBuf> {
        self.inner
            .roots
            .lock()
            .map(|roots| roots.clone())
            .unwrap_or_default()
    }

    fn finish(&mut self) {
        self.inner.stopper.cancel_all();
        if let Ok(mut api) = self.inner.api.lock() {
            api.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_api::{Api, AppDirs, Request};
    use serde_json::json;

    /// A finished run's hand-off, over a real server: the session an
    /// agent opened is closed by the release, a second release of the
    /// same folder is already-released rather than an error, and the
    /// close takes nothing with it - the document on disk is what the
    /// run's own autosaves wrote, so the close asks for no save of its
    /// own and the edits are all still there for the window to open.
    #[test]
    fn a_release_closes_the_session_an_agent_left_open() {
        let scratch = tempfile::tempdir().expect("scratch");
        let home = scratch.path().to_path_buf();
        let dirs = AppDirs {
            config: home.join("config"),
            data: home.join("data"),
        };
        let server = concat_server::Server::start(
            concat_server::Config {
                json: Some("127.0.0.1:0".parse().expect("an address")),
                roots: vec![home.clone()],
                ..concat_server::Config::default()
            },
            move |events| Ok(Api::with_dirs(dirs, events)),
        )
        .expect("a server");
        let address = server.json_addr().expect("listening");
        let mut agent = Window::connect(address, server.token()).expect("a connection");
        agent
            .call(Request::ProjectCreate {
                location: home.display().to_string(),
                name: "Edited".to_owned(),
                video: None,
            })
            .expect("the project is made");
        let path = home.join("Edited").display().to_string();
        // The server holds the project open, the way a run's own calls
        // would leave it: a read through a second connection is served
        // from that session.
        let mut other = Window::connect(address, server.token()).expect("a second connection");
        assert!(
            other
                .call(Request::ProjectGet { path: path.clone() })
                .is_ok()
        );
        // The release closes it, and says so with nothing.
        release_on(agent, &path).expect("the release closes the session");
        // A folder the server no longer holds reads as not open, and
        // releasing it again is the same answer as releasing one it never
        // had: already released, not an error - a run that fell back
        // headless hands the window a folder no server session holds.
        let mut third = Window::connect(address, server.token()).expect("a third connection");
        let refused = third
            .call(Request::ProjectGet { path: path.clone() })
            .expect_err("the session is closed");
        assert_eq!(refused.code, concat_api::ErrorCode::NotOpen);
        release_on(third, &path).expect("an already-released folder is not an error");
        // The document is the whole edit: the close asked for no save,
        // and the project's own manifest is still on disk for the window
        // to open.
        assert!(std::path::Path::new(&path).join("concat.json").is_file());
    }

    /// The mode a backend names is the one its lanes open in: a window
    /// connection answers window, so a run it serves mints more
    /// connections to the same server; a headless API and a backend that
    /// is neither of the two real ones - a test's - answer headless, the
    /// mode that needs no window.
    #[test]
    fn the_mode_a_backend_names_is_the_one_its_lanes_open_in() {
        let scratch = tempfile::tempdir().expect("scratch");
        let home = scratch.path().to_path_buf();
        let dirs = AppDirs {
            config: home.join("config"),
            data: home.join("data"),
        };
        let server = concat_server::Server::start(
            concat_server::Config {
                json: Some("127.0.0.1:0".parse().expect("an address")),
                roots: vec![home.clone()],
                ..concat_server::Config::default()
            },
            move |events| Ok(Api::with_dirs(dirs, events)),
        )
        .expect("a server");
        let window = Window::connect(server.json_addr().expect("listening"), server.token())
            .expect("a connection");
        assert_eq!(window.mode(), Mode::Window);
        drop(window);

        // A backend that is neither of the two real ones - a test's -
        // answers headless, the mode that needs no window; the real
        // headless backend says the same through the same default.
        struct Stranger;
        impl Backend for Stranger {
            fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
                Ok(json!({}))
            }
            fn describe(&self) -> Value {
                json!({})
            }
        }
        assert_eq!(Stranger.mode(), Mode::Headless);
    }

    /// A job one headless caller books, another headless caller of the
    /// same process sees: the one run's job register is one register.
    /// Until 30 November 2026 every headless lane of an AUTO EDIT
    /// minted an `Api` of its own, so the transcribe a lane booked was
    /// invisible to the export's words verify on the session's own
    /// backend - "no transcribe job ever ran" for words transcribed
    /// minutes before, the failure that ended the first real finance
    /// AUTO EDIT at its last gate. The shared API is the fix; this is
    /// its promise, in the smallest shape that broke.
    #[test]
    fn a_job_a_lane_books_the_sessions_own_caller_sees() {
        let scratch = tempfile::tempdir().expect("scratch");
        let home = scratch.path().to_path_buf();
        let dirs = AppDirs {
            config: home.join("config"),
            data: home.join("data"),
        };
        let shared = SharedHeadless::over(Api::with_dirs(dirs, Arc::new(|_| {})));
        let mut lane = shared.clone();
        let mut session = shared.clone();

        // A wav small enough to need no model: the transcriber books its
        // job and the job ends failed on the model that is not
        // downloaded - a failed job is still a booked job, and the
        // register the words verify reads is what this test is about.
        // The shape is the e2e fixture's: a RIFF header with a data
        // chunk, probeable, silent.
        let mut wav: Vec<u8> = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&116u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&80u32.to_le_bytes());
        wav.extend_from_slice(&[0u8; 80]);
        let voice = home.join("lane.wav");
        std::fs::write(&voice, &wav).expect("a wav");

        let booked = lane
            .call(Request::SpeechTranscribe {
                path: voice.to_string_lossy().into_owned(),
                model: Some("tiny.en".to_owned()),
                language: None,
                initial_prompt: None,
            })
            .expect("the lane books the take");
        let job = booked["job"].as_str().expect("the job's name").to_owned();

        // The session's own caller - the one that never held the lane's
        // job name, the way the export's words verify never does - asks
        // by path, and the lane's job answers. Before the shared API
        // this was the NotFound that ended the run.
        let seen = session
            .call(Request::ExportStatus {
                job: None,
                path: Some(voice.to_string_lossy().into_owned()),
                transcript: false,
            })
            .expect("the session's own caller sees the lane's job");
        assert_eq!(seen["job"].as_str(), Some(job.as_str()), "{seen}");

        // And the transcript ask - the words verify's own - finds the
        // transcriber's job the same way, by its kind, whatever else
        // the run measured on the take after it.
        let words = session
            .call(Request::ExportStatus {
                job: None,
                path: Some(voice.to_string_lossy().into_owned()),
                transcript: true,
            })
            .expect("the transcript ask finds the transcriber's job");
        assert_eq!(words["job"].as_str(), Some(job.as_str()), "{words}");
    }
}
