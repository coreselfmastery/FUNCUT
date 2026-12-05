// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The editor window as a program: what a desktop launches.
//! Everything is in the library; see `lib.rs`.

mod launch;

use launch::Launch;

fn main() -> Result<(), slint::PlatformError> {
    // First of all, so that even `--version` says where it crashed if it
    // does: v0.2.7-rc.4's Windows on ARM build died there with nothing
    // but an exit code (#326). It writes to standard error until the log
    // opens, and to both after.
    concat_host::crash::catch();
    let launch = launch::parse(std::env::args_os().skip(1));
    // Before the log, the GPU and the window: all this proves is that the
    // executable and the libraries it links were loaded, and it should
    // prove nothing else. A write that fails - a closed pipe, a GUI build
    // with no standard output - is not a reason to panic.
    if launch == Ok(Launch::Version) {
        use std::io::Write;
        // The running version, not the workspace's bare number: a release
        // built from one of the fork's own tags - v0.2.8-funcut.6 - carries
        // that iteration through `FUNCUT_ITERATION`, and a `--version` that
        // printed only `0.2.8` would name upstream's release, not this
        // fork's, and could not be told from an upstream install.
        let _ = writeln!(
            std::io::stdout(),
            "concat {}",
            concat_host::updates::Version::current()
        );
        return Ok(());
    }
    // Before the log and the window too: what this proves is that whisper's
    // CPU kernels load on this CPU, and nothing else should be in the way.
    if launch == Ok(Launch::WhisperCpu) {
        use std::io::Write;
        let cpu = concat_speech::transcribe::cpu_backend().map_err(slint::PlatformError::Other)?;
        let _ = writeln!(std::io::stdout(), "whisper runs on {cpu}");
        return Ok(());
    }
    // `--help` answered the way every CLI answers it: printed, exit 0,
    // before the log, the GPU or a window - before this, the flag started
    // the app and failed as an unknown option, printing the usage as an
    // error nobody had asked a question to get.
    if launch == Ok(Launch::Help) {
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{}", launch::HELP);
        return Ok(());
    }
    // The everything download: no window, no GPU, and standard output is
    // the progress a terminal (or the installer) reads. One line per
    // landing and one per refusal, in the order the walk made them, so a
    // first install's own log answers "what came down".
    if launch == Ok(Launch::Prefetch) {
        let _ = concat_host::logs::open_console(None);
        return concat::prefetch().map_err(slint::PlatformError::Other);
    }
    // An agent's MCP server: no window, no GPU, and standard output kept
    // for the protocol alone. The engine's log goes to standard error,
    // which the agent's client shows; not to a file, where every agent
    // session would push one of the window's own logs out of the folder.
    if let Ok(Launch::Mcp(mode)) = launch {
        let mode = mode
            .or_else(|| {
                std::env::var("CONCAT_MCP_MODE")
                    .ok()
                    .and_then(|word| concat_mcp::Mode::parse(&word))
            })
            .unwrap_or_default();
        let _ = concat_host::logs::open_console(None);
        return concat_mcp::run(mode).map_err(|error| {
            log::error!("mcp: {error}");
            slint::PlatformError::Other(error)
        });
    }
    // A desktop's console is its standard error, which a packaged build
    // has wired to nowhere; hence the file underneath it.
    concat::open_logging(None);
    // A failure here is the one this binary would otherwise swallow: with
    // no console, the runtime's "Error: ..." on standard error is lost.
    // https://github.com/jub0t/Concat/issues/135
    let launch = launch
        .map_err(slint::PlatformError::Other)
        .inspect_err(concat::report_startup_failure)?;
    match launch {
        Launch::Normal(project) => {
            // The named project is read before the window is built: a
            // path that is not a project is an error dialog naming it
            // and a non-zero exit, not an empty editor that reads as
            // the project having been wiped. The read is the same
            // loader as Open project; the window opens only on it.
            let project = project
                .map(|path| concat::open_launch_project(&path))
                .transpose()
                .map_err(slint::PlatformError::Other)
                .inspect_err(concat::report_startup_failure)?;
            concat::run_with_project(project).inspect_err(concat::report_startup_failure)
        }
        Launch::Software => {
            concat::draw_in_software();
            concat::run_with_project(None).inspect_err(concat::report_startup_failure)
        }
        // Logged and returned, never put up in a dialog: a smoke run is a
        // machine's, and a modal box with nobody to press OK would hang it
        // rather than fail it. Returning the error exits non-zero.
        //
        // A machine without a display at all cannot prove the window, and
        // the full smoke died of the raw winit error there - exit 1, no
        // check run. The headless path runs every check that needs no
        // window instead, and the log names which smoke ran.
        Launch::Smoke => {
            if concat::headless() {
                concat::smoke_headless().inspect_err(|error| {
                    log::error!("smoke: could not start: {error}");
                })
            } else {
                concat::smoke().inspect_err(|error| {
                    log::error!("smoke: could not start: {error}");
                })
            }
        }
        // Answered above, before the log was opened.
        Launch::Version
        | Launch::WhisperCpu
        | Launch::Help
        | Launch::Prefetch
        | Launch::Mcp(_) => Ok(()),
    }
}
