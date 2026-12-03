// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Concat for AI agents: a Model Context Protocol server over standard
//! input and output, shipped inside the app as `concat --mcp`.
//!
//! It is a thin adapter, and deliberately so. Every tool is a
//! [`concat_api::Request`] - a method of the API, or one of its edit
//! commands - and its argument schema is cut out of the schema `schemars`
//! generates from those types ([`schema`]), so an edit means here exactly
//! what it means in the window, over JSON-RPC and over gRPC, and a field
//! added to a command reaches agents on the next build with nothing
//! written for it here. What this crate owns is the protocol
//! ([`protocol`]), the choice of tools and what an agent is told about
//! them ([`tools`]), a compact reading of a project for an agent's context
//! ([`summary`]), where requests go ([`backend`]): the window's own
//! server when the Automation page has it on, or an API in this process
//! when it does not, and the AUTO EDIT seam ([`director`]): the runner's
//! port stood on this crate's own toolbox and backend, for the window's
//! button and an agent's tool alike. The edit plan's own schemas are
//! generated here too ([`plan_schema`]): the canonical assembled from a
//! template and the plan types, the compact projected from the canonical,
//! both committed and drift-tested.

pub mod acceptance;
pub mod auto_edit;
pub mod backend;
pub mod creative;
pub mod director;
pub mod director_program;
pub mod llm;
pub mod motion;
pub mod plan_schema;
pub mod protocol;
pub mod schema;
pub mod sense;
pub mod sheet;
pub mod summary;
pub mod tools;
pub mod visual_read;
pub mod voice_read;

pub use backend::{Backend, Headless, Mode, Window};

/// Serves MCP on standard input and output until the client closes its
/// end, through the backend `mode` picks. Logs to standard error, which
/// MCP clients show as the server's log; standard output carries nothing
/// but protocol.
pub fn run(mode: Mode) -> Result<(), String> {
    run_with(mode, protocol::Serving::from_environment())
}

/// [`run`], with the safety net given rather than read from the
/// environment - for the binary's flags and for a test.
pub fn run_with(mode: Mode, serving: protocol::Serving) -> Result<(), String> {
    let backend = backend::open(mode)?;
    eprintln!("concat mcp: serving through {}", backend.describe());
    if serving.read_only {
        eprintln!("concat mcp: read-only - every tool that changes something is refused");
    }
    if let Some(allowed) = &serving.allowed {
        eprintln!(
            "concat mcp: allowlist - {} tool{} served",
            allowed.len(),
            if allowed.len() == 1 { "" } else { "s" }
        );
    }
    protocol::serve_with(
        std::io::BufReader::new(std::io::stdin()),
        std::io::stdout(),
        backend,
        serving,
    );
    Ok(())
}
