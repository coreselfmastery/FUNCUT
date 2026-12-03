// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The AUTO EDIT seam: the adapter from a [`Backend`] to the runner's
//! [`ToolCaller`] port, and the runner's own vocabulary re-exported for
//! the window that stands the button on it.
//!
//! The runner crate (`concat-director`) owns the loop - the stages, the
//! progress events, the cancellation with rollback, the retries - and
//! drives one port, [`ToolCaller`]: one MCP-shaped call at a time, a
//! tool's name and its arguments, answered as the JSON the tool replies
//! with. The backend that stands behind that port lives here, which is
//! why the runner cannot name it; this module is the landing the
//! runner's docs promised.
//!
//! [`BackendToolCaller`] performs the same translation `tools/call`
//! performs for the protocol: the tool's name and arguments go to the
//! toolbox, the toolbox runs the tool against the backend, and the
//! outcome crosses back as the runner's `Ok(json)` or `Err(refusal)`.
//! A tool the server does not serve is a refusal that names it - the
//! same answer `tools/call` gives - and an error outcome carries the
//! sentence the tool wrote, with no opinion of the adapter's own about
//! retrying: the runner decides the way the watcher does, from the tool
//! and the message.
//!
//! The window's Forge page drives this adapter directly for its AUTO
//! EDIT button: the same toolbox, the same backend, the same meanings,
//! with the runner's events becoming the button's progress. An MCP
//! `auto_edit` tool for agents would stand on the same adapter.
//!
//! ```
//! use concat_director::{Runner, ToolCaller};
//! use concat_mcp::backend::Backend;
//! use concat_mcp::director::BackendToolCaller;
//! use concat_mcp::tools::Toolbox;
//! use std::sync::atomic::AtomicBool;
//! use std::sync::Mutex;
//! use std::path::PathBuf;
//!
//! struct Answers(Mutex<Vec<serde_json::Value>>);
//!
//! impl Backend for Answers {
//!     fn call(&mut self, _request: concat_api::Request)
//!         -> Result<serde_json::Value, concat_api::ApiError> {
//!         Ok(self.0.lock().unwrap().pop().unwrap_or_default())
//!     }
//!     fn describe(&self) -> serde_json::Value { serde_json::json!("test") }
//! }
//!
//! let mut backend = Answers(Mutex::new(vec![serde_json::json!({ "ok": true })]));
//! let toolbox = Toolbox::new();
//! let cancelled = AtomicBool::new(false);
//! let mut caller = BackendToolCaller::new(&toolbox, &mut backend, &cancelled);
//! let (runner, _events) = Runner::new(PathBuf::from("/edits/Reel"));
//! // ... the program, and runner.run(&program, &mut caller)
//! # let _ = runner;
//! # let _: &mut dyn ToolCaller = &mut caller;
//! ```

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};

use crate::backend::Backend;
use crate::tools::{Context, Outcome, Toolbox};

pub use crate::director_program::{
    AutoEditProgramSource, TakePaths, TakePlacement, auto_edit_program,
};
pub use concat_director::{
    AutoEditError, AutoEditEvent, AutoEditProgress, AutoEditState, DerivedStep, EDIT_APPLY,
    EDIT_UNDO, EditProgram, ErrorPolicy, FanStep, LaneFactory, ProgramStep, ReplyGate, RunOutcome,
    Runner, Stage, StageStep, ToolCall, ToolCaller, ToolError,
};

/// The runner's port, stood on this crate's own ground: the toolbox a
/// `tools/call` would reach, the backend it would run the tool against,
/// and the flag a cancellation raises - the same three the protocol
/// thread holds, so a call the runner makes means exactly what the same
/// call from an agent would mean.
pub struct BackendToolCaller<'a> {
    /// The served tools, with their schemas.
    toolbox: &'a Toolbox,
    /// Where the tool's requests go.
    backend: &'a mut dyn Backend,
    /// Set when the run is asked to stop: a tool that polls it - the
    /// export's wait, an analysis - gives up at its next look, the same
    /// look a protocol cancellation would make it take.
    cancelled: &'a AtomicBool,
    /// The caller's own progress reporter, when it asked for one: the
    /// long tools a run waits behind - an export's render, an analysis
    /// with stages - report through it, and a caller watching the run
    /// from a terminal reads the same percent the window's own bar
    /// shows. The runner's own events are the stage-level truth; this
    /// is the within-tool one, and neither replaces the other.
    progress: Option<&'a (dyn Fn(f64, f64, String) + Sync)>,
}

impl<'a> BackendToolCaller<'a> {
    /// The adapter over `toolbox` and `backend`, stopped by `cancelled`.
    pub fn new(
        toolbox: &'a Toolbox,
        backend: &'a mut dyn Backend,
        cancelled: &'a AtomicBool,
    ) -> BackendToolCaller<'a> {
        BackendToolCaller {
            toolbox,
            backend,
            cancelled,
            progress: None,
        }
    }

    /// The caller's own reporter, riding every tool call the runner
    /// makes through this adapter: the export's percent lines, an
    /// analysis's stage lines, said where the caller asked for them.
    pub fn with_progress(
        mut self,
        progress: Option<&'a (dyn Fn(f64, f64, String) + Sync)>,
    ) -> BackendToolCaller<'a> {
        self.progress = progress;
        self
    }
}

impl ToolCaller for BackendToolCaller<'_> {
    fn call(&mut self, call: &ToolCall) -> Result<Value, ToolError> {
        // The same context a tools/call builds: the backend, the cancel
        // flag, and the caller's own progress reporter when it asked for
        // one - the runner's own events are the stage-level progress
        // this run reports, the tool's own percent lines are the detail
        // inside it.
        let context = Context {
            backend: &mut *self.backend,
            cancelled: self.cancelled,
            progress: self.progress,
        };
        let made = self
            .toolbox
            .call(&call.tool, call.arguments.clone(), context);
        // The spine's own evidence tap: FUNCUT_TRACE_REPLIES names a file
        // every call the run makes lands in, one JSON line per call - the
        // tool, its arguments, and the reply exactly as the runner reads
        // it. An acceptance run that fails on a reply's shape can name
        // the seam without a debugger: the tap is off unless the variable
        // names a path, and a path that will not open is dropped on
        // purpose - a diagnostic may never change the run it watches.
        if let Some(path) = std::env::var_os("FUNCUT_TRACE_REPLIES").filter(|path| !path.is_empty())
        {
            use std::io::Write as _;
            let said = match &made {
                Some(outcome) => outcome
                    .structured
                    .clone()
                    .unwrap_or_else(|| serde_json::json!({})),
                None => serde_json::json!({ "unavailable": true }),
            };
            let line = format!(
                "{}\t{}\t{}\n",
                call.tool,
                serde_json::to_string(&call.arguments).unwrap_or_default(),
                serde_json::to_string(&said).unwrap_or_default(),
            );
            if let Ok(mut tap) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = tap.write_all(line.as_bytes());
            }
        }
        match made {
            None => Err(ToolError {
                message: format!("there is no {} tool on this server", call.tool),
                // A tool this server does not serve will not be served by
                // trying again: the adapter says so, rather than leaving
                // the runner to read the message for a marker it does not
                // carry.
                retryable: Some(false),
                retry_after: None,
                code: None,
            }),
            Some(Outcome {
                is_error: false,
                structured,
                ..
            }) => Ok(structured.unwrap_or_else(|| json!({}))),
            Some(Outcome {
                is_error: true,
                content,
                structured,
                ..
            }) => Err(ToolError {
                message: refusal_message(&content, structured.as_ref()),
                // No opinion: the runner reads the tool and the message
                // the way the watcher does, and a transient-sounding
                // refusal from a tool whose retries land is tried again.
                retryable: None,
                retry_after: None,
                code: refusal_code(structured.as_ref()),
            }),
        }
    }
}

/// The sentence a refusal carries: the structured error's message - the
/// same field a client that reads `structuredContent` shows - falling
/// back to the first words of the content blocks, which is the same
/// sentence in the text form.
fn refusal_message(content: &[Value], structured: Option<&Value>) -> String {
    if let Some(message) = structured
        .and_then(|value| value.get("error"))
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
    {
        return message.to_owned();
    }
    content
        .iter()
        .find_map(|block| block.get("text").and_then(Value::as_str))
        .map(str::to_owned)
        .unwrap_or_else(|| "the tool refused without a message".to_owned())
}

/// The JSON-RPC number a refusal carried, when it carried one: the
/// structured error's `code`, read as the number the runner's records
/// keep. The protocol's own error codes are words (`invalid`,
/// `notFound`); those stay in the message, where the sentence already
/// says them.
fn refusal_code(structured: Option<&Value>) -> Option<i64> {
    structured
        .and_then(|value| value.get("error"))
        .and_then(|error| error.get("code"))
        .and_then(Value::as_i64)
}

/// One lane of a fan step: its own backend, opened fresh, behind the same
/// shared toolbox - the caller a lane factory mints. The window's server
/// takes as many connections as the run asks for; a headless lane is an
/// in-process `Api` of its own.
pub struct LaneCaller {
    /// The served tools, shared with the run's own caller: one build,
    /// many lanes.
    toolbox: Arc<Toolbox>,
    /// This lane's own connection.
    backend: Box<dyn Backend>,
    /// The run's stop flag, shared.
    cancelled: Arc<AtomicBool>,
}

impl ToolCaller for LaneCaller {
    fn call(&mut self, call: &ToolCall) -> Result<Value, ToolError> {
        let context = Context {
            backend: self.backend.as_mut(),
            cancelled: &self.cancelled,
            progress: None,
        };
        match self
            .toolbox
            .call(&call.tool, call.arguments.clone(), context)
        {
            None => Err(ToolError {
                message: format!("there is no {} tool on this server", call.tool),
                retryable: Some(false),
                retry_after: None,
                code: None,
            }),
            Some(Outcome {
                is_error: false,
                structured,
                ..
            }) => Ok(structured.unwrap_or_else(|| json!({}))),
            Some(Outcome {
                is_error: true,
                content,
                structured,
                ..
            }) => Err(ToolError {
                message: refusal_message(&content, structured.as_ref()),
                retryable: None,
                retry_after: None,
                code: refusal_code(structured.as_ref()),
            }),
        }
    }
}

/// The lane factory the window's Forge page hands the runner: every lane
/// opens its own backend in the run's own mode, over the one shared
/// toolbox, stopped by the one shared flag.
pub struct LaneOpener {
    /// The mode the run's own backend opened in.
    mode: crate::backend::Mode,
    /// The tools every lane serves - the same catalogue, built once.
    toolbox: Arc<Toolbox>,
    /// Set when the run is asked to stop.
    cancelled: Arc<AtomicBool>,
}

impl LaneOpener {
    /// A factory over the run's own mode, toolbox and stop flag.
    pub fn new(
        mode: crate::backend::Mode,
        toolbox: Arc<Toolbox>,
        cancelled: Arc<AtomicBool>,
    ) -> LaneOpener {
        LaneOpener {
            mode,
            toolbox,
            cancelled,
        }
    }
}

impl concat_director::LaneFactory for LaneOpener {
    fn lane(&self) -> Result<Box<dyn ToolCaller>, String> {
        let backend = crate::backend::open(self.mode)?;
        Ok(Box::new(LaneCaller {
            toolbox: Arc::clone(&self.toolbox),
            backend,
            cancelled: Arc::clone(&self.cancelled),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_api::{ApiError, Request};
    use concat_director::{AutoEditError, Stage};
    use serde_json::json;

    /// A backend that answers from a script, one reply per request, and
    /// records every request it took.
    struct Scripted {
        replies: Vec<Result<Value, ApiError>>,
        taken: Vec<Request>,
    }

    impl Backend for Scripted {
        fn call(&mut self, request: Request) -> Result<Value, ApiError> {
            self.taken.push(request);
            self.replies.pop().unwrap_or(Ok(json!({})))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "test" })
        }
    }

    /// The one call every test makes, against a fresh adapter over
    /// `backend`'s remaining replies.
    fn answered(tool: &str, arguments: Value, backend: &mut Scripted) -> Result<Value, ToolError> {
        let toolbox = Toolbox::new();
        let cancelled = AtomicBool::new(false);
        let mut caller = BackendToolCaller::new(&toolbox, backend, &cancelled);
        concat_director::ToolCaller::call(
            &mut caller,
            &ToolCall {
                tool: tool.to_owned(),
                arguments,
            },
        )
    }

    #[test]
    fn a_call_that_lands_crosses_as_the_structured_reply() {
        let mut backend = Scripted {
            replies: vec![Ok(json!({
                "state": "done", "stage": "muxing",
                "frame": 100, "total": 100, "fraction": 1.0,
            }))],
            taken: Vec::new(),
        };
        let reply = answered("export_status", json!({ "job": "j1" }), &mut backend)
            .expect("the call landed");
        assert_eq!(reply["state"], "done");
        assert_eq!(reply["fraction"], 1.0);
        // The tool ran against the backend exactly once.
        assert_eq!(backend.taken.len(), 1);
    }

    #[test]
    fn a_tool_this_server_does_not_serve_is_refused_by_name() {
        let mut backend = Scripted {
            replies: Vec::new(),
            taken: Vec::new(),
        };
        let error =
            answered("no_such_tool", json!({}), &mut backend).expect_err("the tool is not served");
        assert_eq!(
            error.message,
            "there is no no_such_tool tool on this server"
        );
        // The adapter's own word: trying again cannot serve a tool this
        // server does not have.
        assert_eq!(error.retryable, Some(false));
        // And the runner records the same word, whatever the stage.
        let recorded = AutoEditError::new(
            Stage::Plan,
            Some(ToolCall {
                tool: "no_such_tool".to_owned(),
                arguments: json!({}),
            }),
            error,
        );
        assert!(!recorded.retryable);
    }

    #[test]
    fn a_refusal_crosses_with_the_sentence_the_tool_wrote() {
        // The shape Outcome::error writes: content text, and a
        // structured error beside it. A backend refusal the tool passes
        // through arrives this way.
        let mut backend = Scripted {
            replies: vec![Err(ApiError::failed("the render queue is busy"))],
            taken: Vec::new(),
        };
        let error = answered(
            "export_start",
            json!({ "path": "/edits/Reel", "output": "/edits/Reel/export.mp4" }),
            &mut backend,
        )
        .expect_err("the export was refused");
        assert_eq!(error.message, "the render queue is busy");
        // No opinion of the adapter's own: the runner reads the tool and
        // the message, and a busy queue is not the network's side.
        assert_eq!(error.retryable, None);
    }

    #[test]
    fn a_transient_refusal_is_left_to_the_runners_own_reading() {
        let mut backend = Scripted {
            replies: vec![Err(ApiError::failed("the connection was reset"))],
            taken: Vec::new(),
        };
        let error = answered(
            "transcribe",
            json!({ "path": "/vo/take.wav" }),
            &mut backend,
        )
        .expect_err("the transcription was refused");
        assert_eq!(error.retryable, None);
        // The runner's reading of that same refusal: a tool whose retries
        // land, and a failure that sounds like the network's side.
        let recorded = AutoEditError::new(
            Stage::Transcribe,
            Some(ToolCall {
                tool: "transcribe".to_owned(),
                arguments: json!({ "path": "/vo/take.wav" }),
            }),
            error,
        );
        assert!(recorded.retryable);
    }

    #[test]
    fn a_schema_refusal_names_the_misspelled_key() {
        // The toolbox checks a call's arguments against the schema it was
        // listed with before anything runs; a key the schema does not
        // name - `lufsTarget` where the words go - is refused with the
        // key in the sentence, the same answer an agent's tools/call
        // gets.
        let mut backend = Scripted {
            replies: Vec::new(),
            taken: Vec::new(),
        };
        let error = answered(
            "measure_loudness",
            json!({ "path": "/o.mp4", "lufsTarget": -14 }),
            &mut backend,
        )
        .expect_err("the arguments are not the schema's");
        assert!(
            error.message.contains("lufsTarget"),
            "the refusal names what was wrong: {message}",
            message = error.message
        );
        // Nothing reached the backend: the safety net answered first.
        assert!(backend.taken.is_empty());
    }
}
