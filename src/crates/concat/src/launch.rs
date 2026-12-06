// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Desktop launch arguments, kept separate from the window and engine.

use std::ffi::OsString;
use std::path::PathBuf;

const USAGE: &str = "usage: concat [--project <PROJECT_DIRECTORY> | --software | --mcp [auto|window|headless] | --version | --smoke | --prefetch | --whisper-cpu]";

/// What `--help` prints: the usage line, then one line per option in
/// the order the parser knows them - the same words the source's own
/// doc comments carry, so a flag cannot appear here without appearing
/// there. `main` prints it and exits 0.
pub const HELP: &str = "\
Concat - the video editor.

usage: concat [--project <PROJECT_DIRECTORY> | --software | --mcp [auto|window|headless] | --version | --smoke | --prefetch | --whisper-cpu]

  (no arguments)     the editor window, on its launch screen
  --project DIR      the editor window, on the project in DIR
  --software         the window drawn in software (safe graphics)
  --mcp [MODE]       serve the API to an AI agent instead of a window;
                     auto, window or headless (CONCAT_MCP_MODE, auto)
  --version          print the version and exit
  --smoke            start the way a launch does, exit at the first
                     frame - for CI
  --prefetch         download everything the editor would otherwise
                     fetch on first use - every model, every sound,
                     every sticker, both music catalogs, the stock
                     index and the vision rerank pair - and exit; the
                     installer runs this so a first install is ready
  --whisper-cpu      load whisper's CPU kernels, print the CPU, exit";

/// What one run of the binary was asked to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Launch {
    /// The window, on the launch screen or on the project it names.
    Normal(Option<PathBuf>),
    /// The window on the launch screen, drawn in software from now on: what
    /// the Start menu's "Concat (safe graphics)" runs, for a driver that
    /// draws the window as coloured squares, where Settings' GPU switch
    /// cannot be seen to be turned off (#389, #242, #449).
    Software,
    /// Serve the Concat API to an AI agent as an MCP server on standard
    /// input and output, with no window: what an agent's configuration
    /// names (docs/MCP.md). The mode, when given: through the window's
    /// server, on its own, or whichever is there; `CONCAT_MCP_MODE`
    /// otherwise, and `auto` without that.
    Mcp(Option<concat_mcp::Mode>),
    /// Print the version and exit, before logging, the GPU or a window: a
    /// run that gets this far has proved the executable and every library
    /// it links were found and loaded, which on Windows fails before `main`.
    Version,
    /// Print the help and exit: `--help` and `-h`, the way every CLI
    /// answers, before logging, the GPU or a window. A run that starts the
    /// app instead of answering the flag was a run that swallowed the
    /// question.
    Help,
    /// Start the way a desktop launch does, through the first publish of
    /// the window's models, and exit instead of entering the event loop.
    /// For CI, which has no one to close a window.
    Smoke,
    /// The everything download: every model row, every sound file, every
    /// sticker picture, both music catalogs' census, the stock index and
    /// the vision rerank pair - fetched headless, through the same paths
    /// a first use takes, then exit. The installer runs it so a first
    /// install asks for nothing; a warm machine's run walks past what is
    /// already there and fetches only the rest.
    Prefetch,
    /// Load whisper's CPU kernels the way the first transcription does,
    /// print the CPU they run on and exit, before logging, the GPU or a
    /// window. For CI on an emulated older CPU: where the kernels are one
    /// module per CPU generation, ggml opens every one of them to ask it
    /// whether it suits, and a module whose loading alone used an
    /// instruction the CPU lacks would crash here, not at somebody's first
    /// transcription (#388).
    WhisperCpu,
}

/// No arguments preserves the launch screen; a project names its directory.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Launch, String> {
    let mut args = args.into_iter();
    let Some(option) = args.next() else {
        return Ok(Launch::Normal(None));
    };
    let launch = if option == "--version" {
        Launch::Version
    } else if option == "--help" || option == "-h" {
        Launch::Help
    } else if option == "--smoke" {
        Launch::Smoke
    } else if option == "--prefetch" {
        Launch::Prefetch
    } else if option == "--software" {
        Launch::Software
    } else if option == "--whisper-cpu" {
        Launch::WhisperCpu
    } else if option == "--mcp" {
        match args.next() {
            None => Launch::Mcp(None),
            Some(word) => Launch::Mcp(Some(
                word.to_str()
                    .and_then(concat_mcp::Mode::parse)
                    .ok_or_else(|| format!("--mcp takes auto, window or headless\n{USAGE}"))?,
            )),
        }
    } else if option == "--project" {
        let path = args
            .next()
            .filter(|path| !path.is_empty() && path != "--project")
            .ok_or_else(|| "--project requires a project directory".to_string())?;
        Launch::Normal(Some(PathBuf::from(path)))
    } else {
        return Err(USAGE.into());
    };
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    Ok(launch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Launch, String> {
        parse(args.iter().map(|arg| OsString::from(*arg)))
    }

    #[test]
    fn no_arguments_keeps_the_launch_screen() {
        assert_eq!(parse_strs(&[]).unwrap(), Launch::Normal(None));
    }

    #[test]
    fn accepts_a_directory_with_spaces_and_unicode() {
        assert_eq!(
            parse_strs(&["--project", "podcasts/Café com amigos"]).unwrap(),
            Launch::Normal(Some(PathBuf::from("podcasts/Café com amigos")))
        );
    }

    #[test]
    fn version_and_smoke_take_no_arguments() {
        assert_eq!(parse_strs(&["--version"]).unwrap(), Launch::Version);
        assert_eq!(parse_strs(&["--smoke"]).unwrap(), Launch::Smoke);
        assert_eq!(parse_strs(&["--prefetch"]).unwrap(), Launch::Prefetch);
        assert_eq!(parse_strs(&["--software"]).unwrap(), Launch::Software);
        assert_eq!(parse_strs(&["--whisper-cpu"]).unwrap(), Launch::WhisperCpu);
        for args in [
            vec!["--version", "--smoke"],
            vec!["--whisper-cpu", "--version"],
            vec!["--smoke", "--project", "one"],
            vec!["--version", "extra"],
            vec!["--project", "one", "--smoke"],
            vec!["--prefetch", "extra"],
        ] {
            assert!(parse_strs(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn help_answers_both_spellings_and_takes_no_arguments() {
        assert_eq!(parse_strs(&["--help"]).unwrap(), Launch::Help);
        assert_eq!(parse_strs(&["-h"]).unwrap(), Launch::Help);
        for args in [vec!["--help", "extra"], vec!["-h", "--version"]] {
            assert!(parse_strs(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn mcp_takes_an_optional_mode_and_nothing_else() {
        use concat_mcp::Mode;
        assert_eq!(parse_strs(&["--mcp"]).unwrap(), Launch::Mcp(None));
        assert_eq!(
            parse_strs(&["--mcp", "headless"]).unwrap(),
            Launch::Mcp(Some(Mode::Headless))
        );
        assert_eq!(
            parse_strs(&["--mcp", "window"]).unwrap(),
            Launch::Mcp(Some(Mode::Window))
        );
        assert_eq!(
            parse_strs(&["--mcp", "auto"]).unwrap(),
            Launch::Mcp(Some(Mode::Auto))
        );
        for args in [
            vec!["--mcp", "sometimes"],
            vec!["--mcp", "headless", "extra"],
            vec!["--mcp", "--project"],
        ] {
            assert!(parse_strs(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn rejects_missing_empty_duplicate_and_unknown_arguments() {
        for args in [
            vec!["--project"],
            vec!["--project", ""],
            vec!["--project", "--project"],
            vec!["--project", "one", "--project", "two"],
            vec!["--unknown"],
            vec!["one"],
        ] {
            assert!(parse_strs(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn preserves_non_unicode_paths_for_the_open_error_handler() {
        use std::os::unix::ffi::OsStringExt;
        let path = OsString::from_vec(vec![b'/', 0xff]);
        assert_eq!(
            parse([OsString::from("--project"), path.clone()]).unwrap(),
            Launch::Normal(Some(PathBuf::from(path)))
        );
    }
}
