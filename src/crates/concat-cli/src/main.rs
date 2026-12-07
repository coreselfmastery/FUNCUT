// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Command line driver for the Concat engine.
//!
//! This exists so the engine can be exercised end to end without a UI. The
//! `render` command is the vertical slice: probe, build a timeline, plan every
//! frame, decode, composite, encode. The `api` command is the Concat API's
//! first transport: JSON-RPC requests in, responses and events out, one per
//! line, so a script in any language edits and exports a project; `serve`
//! is the same API on a socket, for callers that are other processes.
//! `preview` draws one effect's card the way the window draws the
//! catalogue's: a still through the package's own shader on the GPU. `check` is what an author runs on
//! an effect package before sharing it: the same load the window does, its
//! fixtures, and its probes on the GPU, with every fault named.

use std::error::Error;
use std::io::{BufRead, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::{Parser, Subcommand};
use concat_api::rpc::{Call, Message};
use concat_core::time::{FrameRate, Rational};
use concat_core::timeline::{Clip, MediaRef, Timeline, Track, TrackKind};
use concat_media::{EncodeOptions, Encoder, FrameSink, ReaderPool};
use concat_render::{Compositor, WgpuCompositor, plan_frame};

#[derive(Parser)]
#[command(name = "concat-cli", version, about = "Concat engine command line")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Report what is inside a media file.
    Probe {
        /// The file to inspect.
        path: PathBuf,
    },

    /// Decode, composite and re-encode a clip - the end-to-end slice.
    Render {
        /// Source video.
        input: PathBuf,
        /// Where to write the result.
        output: PathBuf,
        /// How many frames to render.
        #[arg(long, default_value_t = 90)]
        frames: u64,
        /// Fade up from black over this many frames. Zero disables the fade.
        #[arg(long, default_value_t = 15)]
        fade: u64,
    },

    /// Speak the Concat API: a JSON-RPC request per line on stdin, a
    /// response per line on stdout, with events from running jobs as they
    /// happen. A bare `{"method": ..., ...}` without the envelope works too.
    Api {
        /// One request to run instead of reading stdin.
        request: Option<String>,
    },

    /// Serve the Concat API on a socket until the process is stopped:
    /// JSON-RPC lines over TCP or a Unix socket, and gRPC in a build that
    /// has it. With no address given, JSON-RPC on 127.0.0.1:7420. Every
    /// connection presents a token first; with none given, one is minted
    /// and printed with the addresses.
    Serve {
        /// The TCP address for JSON-RPC lines, e.g. 127.0.0.1:7420.
        #[arg(long)]
        json: Option<SocketAddr>,
        /// A Unix socket path for JSON-RPC lines.
        #[arg(long)]
        socket: Option<PathBuf>,
        /// The TCP address for gRPC. Needs a build with the `grpc` feature.
        #[arg(long)]
        grpc: Option<SocketAddr>,
        /// The token every connection presents first. Minted when not
        /// given, and printed either way.
        #[arg(long, env = "CONCAT_API_TOKEN")]
        token: Option<String>,
        /// A folder the API may write under: created projects, exports,
        /// preview files. Repeatable. Your home when none is given; `/`
        /// for anywhere.
        #[arg(long = "root", value_name = "DIR")]
        roots: Vec<PathBuf>,
    },

    /// Draw one effect's card - a still through the package's own shader
    /// on the GPU, at its defaults or its manifest's `[card]` settings,
    /// the way the window draws the catalogue's - and write it as a JPEG:
    /// `concat-cli preview still.jpg out.jpg --effect concat.vignette`.
    Preview {
        /// A still, or the first frame of a video.
        input: PathBuf,
        /// Where to write the JPEG.
        output: PathBuf,
        /// The package's catalogue id or alias, e.g. `concat.vignette`.
        #[arg(long)]
        effect: String,
        /// Card width in pixels; the picture is scaled before the effect
        /// runs, so pixel-sized effects look as they will on the card.
        #[arg(long, default_value_t = concat_host::cards::WIDTH)]
        width: u32,
        /// Card height in pixels.
        #[arg(long, default_value_t = concat_host::cards::HEIGHT)]
        height: u32,
    },

    /// Check effect packages before sharing them: load each folder the way
    /// the window does, hold its id against the built-ins, run its
    /// fixtures and its probes, and name every fault. `path` is one package folder - the
    /// one with `effect.toml` in it - or a folder of them, such as the
    /// app's own effects folder. Exits non-zero when any package fails.
    Check {
        /// A package folder, or a folder of package folders.
        path: PathBuf,
    },

    /// Run the one-click AUTO EDIT spine - the window's button as one
    /// command: the 22-stage program over a narration project (or a
    /// script the run speaks itself), editing a sibling copy by default,
    /// leaving an editable timeline, the stage receipt and report, and
    /// the MP4 the run renders. Prints the run's JSON reply on stdout and
    /// its stage lines on stderr; a failed or cancelled run exits
    /// non-zero, with its reply still printed for the caller to read.
    /// Ctrl-C kills the process where it stands (there is no cooperative
    /// cancellation to wait for): the source project is never touched -
    /// the edit lands on the sibling - and a re-run of the same command
    /// starts a fresh sibling and re-runs every stage, without placing a
    /// second copy of any edit the durable idempotency ledger already
    /// answered for; with `--no-copy` the same project is re-edited the
    /// same way, edits already on the timeline never duplicated.
    AutoEdit {
        /// The project folder: narration audio inside it, or none when a
        /// script is given for the run to speak.
        path: PathBuf,
        /// The authoritative wording. Spoken by the run itself when the
        /// project carries no narration; aligned against when it does.
        #[arg(long)]
        script: Option<String>,
        /// The live stock shelf the B-roll shops.
        #[arg(long, default_value = "pexels", value_parser = ["pexels", "pixabay"])]
        stock_provider: String,
        /// Edit the project itself instead of a sibling copy. The sibling
        /// is the safe default: the source is never touched.
        #[arg(long)]
        no_copy: bool,
        /// The frame the edit is built for. Absent keeps the frame the
        /// project already has.
        #[arg(long, value_parser = ["horizontal", "vertical", "square"])]
        orientation: Option<String>,
        /// Refuse the non-commercial beds and the research-only shelf
        /// (the default, licence-safe for monetized work) or spend them
        /// for personal and research use: `--monetized=false`.
        #[arg(
            long,
            action = clap::ArgAction::Set,
            num_args = 0..=1,
            default_value_t = true,
            default_missing_value = "true"
        )]
        monetized: bool,
        /// The author's creative intent as a JSON object, merged into the
        /// project's creative-brief.json before the run: audience,
        /// platform, goal, tone and the rest.
        #[arg(long)]
        brief: Option<String>,
        /// The TTS voice a script-voiced run speaks with, as the engine's
        /// own voice index. Absent keeps the stock voice.
        #[arg(long)]
        voice: Option<u32>,
        /// The caption look: auto (the delivery's own verdict per line),
        /// pop (the viral look on every line) or classic (the calm read
        /// end to end). Absent is auto.
        #[arg(long, value_parser = ["auto", "classic", "pop"])]
        caption_style: Option<String>,
        /// How hard the edit leans into pattern interrupts, motion cards
        /// and SFX accents: max, balanced or safe. Absent is balanced.
        #[arg(long, value_parser = ["max", "balanced", "safe"])]
        creative: Option<String>,
        /// Stop at the certified timeline: no render, no waits - the
        /// saved project is the deliverable, for iteration loops.
        #[arg(long)]
        no_export: bool,
    },

    /// Record one effect as a short clip - the effect in motion, at speed:
    /// a plate drifting under it, the package's own shader drawing every
    /// frame on the GPU, its animated knobs running at their own clock,
    /// and an optional knob swept floor to ceiling so a static look is
    /// seen at speed too. `concat-cli clip concat.vhs --out vhs.mp4` is
    /// what docs/SHADER_GALLERY.md is built from.
    Clip {
        /// The package's catalogue id or alias, e.g. `concat.vhs`.
        effect: String,
        /// Where to write the MP4.
        #[arg(long)]
        out: PathBuf,
        /// A still the effect runs over; the bundled card still when
        /// absent.
        #[arg(long)]
        over: Option<PathBuf>,
        /// Seconds to record.
        #[arg(long, default_value_t = 2.0)]
        seconds: f64,
        /// Frames a second.
        #[arg(long, default_value_t = 24.0)]
        fps: f64,
        /// Clip width in pixels; the picture is scaled before the effect
        /// runs, so pixel-sized effects look as they will in the clip.
        #[arg(long, default_value_t = 480)]
        width: u32,
        /// Clip height in pixels.
        #[arg(long, default_value_t = 270)]
        height: u32,
        /// A knob to sweep from its floor to its ceiling over the clip,
        /// so a static look shows at speed: `--sweep bleed`.
        #[arg(long)]
        sweep: Option<String>,
        /// How far the plate drifts over the clip, as a scale delta:
        /// `0.06` grows six percent, `0` holds the plate still.
        #[arg(long, default_value_t = 0.06)]
        drift: f64,
    },

    /// The everything download: every model row, every sound file, every
    /// sticker picture, both music catalogs, the stock index, the vision
    /// critic and the rerank pair - each through the same code path a
    /// first use takes, so what lands is what the editor would have
    /// landed, only earlier. The window's own `--prefetch` walk as a CLI
    /// verb for machines that never build a window (a server, a sandbox,
    /// a notebook installing over ssh): one line per landing and one per
    /// refusal on standard output, exit non-zero when nothing could run.
    /// A file that is already there, whole, is walked past, so re-running
    /// it never re-downloads what it already filled.
    Prefetch,
}

fn main() -> Result<(), Box<dyn Error>> {
    // A crash names the module it happened in on standard error, as the
    // window's does; see concat-host's crash.rs.
    concat_host::crash::catch();
    match Cli::parse().command {
        Command::Probe { path } => probe(&path),
        Command::Render {
            input,
            output,
            frames,
            fade,
        } => render(&input, &output, frames, fade),
        Command::Api { request } => api(request),
        Command::Serve {
            json,
            socket,
            grpc,
            token,
            roots,
        } => serve(json, socket, grpc, token, roots),
        Command::Preview {
            input,
            output,
            effect,
            width,
            height,
        } => preview(&input, &output, &effect, width, height),
        Command::Check { path } => check(&path),
        Command::Clip {
            effect,
            out,
            over,
            seconds,
            fps,
            width,
            height,
            sweep,
            drift,
        } => clip(
            &effect,
            &out,
            over.as_deref(),
            seconds,
            fps,
            width,
            height,
            sweep.as_deref(),
            drift,
        ),
        Command::AutoEdit {
            path,
            script,
            stock_provider,
            no_copy,
            orientation,
            monetized,
            brief,
            voice,
            caption_style,
            creative,
            no_export,
        } => auto_edit(
            &path,
            script.as_deref(),
            &stock_provider,
            !no_copy,
            orientation.as_deref(),
            monetized,
            brief.as_deref(),
            voice,
            caption_style.as_deref(),
            creative.as_deref(),
            no_export,
        ),
        Command::Prefetch => prefetch(),
    }
}

/// The everything download, the same walk the window's `--prefetch`
/// makes: every model row, every sound file, every sticker picture, both
/// music catalogs, the stock index, the vision critic and the rerank
/// pair, each fetched through the same code path a first use takes.
fn prefetch() -> Result<(), Box<dyn Error>> {
    let dirs = concat_host::AppDirs::locate()?;
    println!(
        "prefetch: filling {} (the everything walk - every model, every sound, every sticker,",
        dirs.data.display()
    );
    println!("prefetch: both music catalogs, the stock index, the vision rerank pair)");
    let cancel = std::sync::atomic::AtomicBool::new(false);
    concat_api::prefetch::everything(&dirs, &cancel, &|line| println!("prefetch: {line}"))?;
    Ok(())
}

/// The stdin transport. Every line in is one call; every line out is one
/// JSON object, a response or an event, written whole under stdout's lock
/// and flushed, so a caller reading a pipe sees progress as it happens and
/// never half a line. A line that is not a call gets an error response and
/// the loop goes on. At the end of input the jobs still running - an export
/// begun on the last line - are waited for, so their events are written
/// before the process exits.
fn api(single: Option<String>) -> Result<(), Box<dyn Error>> {
    let mut api = concat_api::Api::new(Arc::new(|event| emit(&Message::Event(event))))?;
    let mut serve = |line: &str| {
        let (id, response) = match Call::parse(line) {
            Ok(call) => (call.id, api.dispatch(call.request)),
            Err((id, error)) => (id, concat_api::Response::Error(error)),
        };
        emit(&Message::Reply { id, response });
    };
    match single {
        Some(line) => serve(&line),
        None => {
            for line in std::io::stdin().lock().lines() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                serve(&line);
            }
        }
    }
    api.finish();
    Ok(())
}

/// One line to stdout. A line that cannot be written is a caller that
/// went away, and the loop learns that from stdin's end.
fn emit(message: &Message) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", message.to_json());
    let _ = out.flush();
}

/// The socket transports, until the process is stopped. Where they listen
/// is printed, one line each, and then the token they take, so a script
/// that started this knows where to connect and what to present.
fn serve(
    json: Option<SocketAddr>,
    socket: Option<PathBuf>,
    grpc: Option<SocketAddr>,
    token: Option<String>,
    roots: Vec<PathBuf>,
) -> Result<(), Box<dyn Error>> {
    let nothing_asked = json.is_none() && socket.is_none() && grpc.is_none();
    let config = concat_server::Config {
        json: json.or_else(|| nothing_asked.then(|| DEFAULT_JSON.parse().expect("an address"))),
        socket,
        grpc,
        token,
        roots,
        // The listing is the window's: a server in a terminal prints its
        // address and token for whoever started it.
        discovery: None,
    };
    let server = concat_server::Server::start(config, concat_api::Api::new)?;
    if let Some(address) = server.json_addr() {
        println!(
            "Concat API {}: JSON-RPC on {address}",
            concat_api::API_VERSION
        );
    }
    if let Some(path) = server.socket_path() {
        println!(
            "Concat API {}: JSON-RPC on {}",
            concat_api::API_VERSION,
            path.display()
        );
    }
    if let Some(address) = server.grpc_addr() {
        println!("Concat API {}: gRPC on {address}", concat_api::API_VERSION);
    }
    println!(
        "Concat API {}: token {}",
        concat_api::API_VERSION,
        server.token()
    );
    let roots = server.roots();
    println!(
        "Concat API {}: writes under {}",
        concat_api::API_VERSION,
        if roots.is_empty() {
            "anywhere".to_owned()
        } else {
            roots
                .iter()
                .map(|root| root.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        }
    );
    loop {
        std::thread::park();
    }
}

/// Where `serve` listens when not told: loopback, on a port nothing else
/// is known to use.
const DEFAULT_JSON: &str = "127.0.0.1:7420";

/// `effect`'s card drawn from `input`, scaled to `width` by `height`, as
/// a JPEG at `output`.
fn preview(
    input: &Path,
    output: &Path,
    effect: &str,
    width: u32,
    height: u32,
) -> Result<(), Box<dyn Error>> {
    let catalogue = concat_effects::Catalogue::builtin();
    let package = catalogue
        .get(effect)
        .ok_or_else(|| format!("no package answers to {effect}"))?;
    let card = concat_host::cards::Card::of(catalogue, package, Path::new(""))
        .ok_or_else(|| format!("{effect} draws no picture to make a card of"))?;
    let compositor =
        WgpuCompositor::new().ok_or("no GPU or software renderer is available to draw with")?;
    let mut painter = concat_host::cards::Painter::new(compositor, input, width, height)?;
    painter.draw_to(&card, output)?;
    println!("{} -> {}", package.id(), output.display());
    Ok(())
}

/// `effect` recorded as a short clip: the package's own shader drawing
/// every frame on the GPU, a plate drifting under it, its animated knobs
/// running at their own clock, and one knob swept floor to ceiling when
/// asked, so a static look is seen at speed too. What
/// docs/SHADER_GALLERY.md is built from - the same draw a card gets, at
/// every moment of a clip instead of one.
fn clip(
    effect: &str,
    out: &Path,
    over: Option<&Path>,
    seconds: f64,
    fps: f64,
    width: u32,
    height: u32,
    sweep: Option<&str>,
    drift: f64,
) -> Result<(), Box<dyn Error>> {
    let catalogue = concat_effects::Catalogue::builtin();
    let package = catalogue
        .get(effect)
        .ok_or_else(|| format!("no package answers to {effect}"))?;
    if package.shader().is_none() {
        return Err(format!("{} draws no picture to clip", package.id()).into());
    }
    let fps = fps.clamp(1.0, 120.0);
    let seconds = seconds.clamp(0.1, 30.0);
    let frames = ((seconds * fps).round() as u64).max(2);
    let rate = FrameRate::approximated(fps).ok_or("the frame rate is not a time")?;

    // The swept knob, if there is one: its floor and ceiling, from the
    // package's own manifest, so the sweep is what the slider really
    // travels. A knob the package does not carry is refused by name
    // rather than swept to nothing - except `intensity`, which every
    // filter answers even when its manifest declares no knob of its
    // own: 0 to 100, the one every static look sweeps.
    let (sweep, from, to) = match sweep {
        Some(key) => {
            let floor = package.params_at(concat_effects::At::Min);
            let ceiling = package.params_at(concat_effects::At::Max);
            let (from, to) = match (floor.get(key), ceiling.get(key)) {
                (Some(from), Some(to)) => (*from, *to),
                _ if key == concat_effects::INTENSITY
                    && package.kind() == concat_effects::Kind::Filter =>
                {
                    (0.0, 100.0)
                }
                _ => {
                    return Err(
                        format!("{} has no knob called {key:?} to sweep", package.id()).into(),
                    );
                }
            };
            (Some(key), from, to)
        }
        None => (None, 0.0, 0.0),
    };

    // The plate: the caller's still, or the bundled one every card is
    // drawn from, written to a scratch folder for a decoder to read.
    let scratch = std::env::temp_dir().join(format!("concat-clip-{}", std::process::id()));
    std::fs::create_dir_all(&scratch)?;
    let still = match over {
        Some(path) => path.to_path_buf(),
        None => concat_host::cards::still_in(&scratch)?,
    };

    let compositor =
        WgpuCompositor::new().ok_or("no GPU or software renderer is available to draw with")?;
    let mut painter = concat_host::cards::Painter::new(compositor, &still, width, height)?;
    let mut encoder = Encoder::create(out, width, height, rate, &EncodeOptions::default())?;

    println!(
        "recording {} as {} frames of {width}x{height} at {fps} fps",
        package.id(),
        frames
    );
    for index in 0..frames {
        let time = index as f64 / fps;
        // The drift: the plate grows by `drift` over the clip and slides
        // a third as far, so it reads as a camera and not a zoom - the
        // compositor resamples, the effect treats the moving picture.
        let progress = if frames > 1 {
            index as f64 / (frames - 1) as f64
        } else {
            0.0
        };
        let transform = concat_core::timeline::Transform {
            scale: 1.0 + drift * progress,
            offset_x: -drift * progress / 3.0,
            offset_y: drift * progress / 6.0,
            ..concat_core::timeline::Transform::IDENTITY
        };
        // The knobs: the package's defaults, with the swept one travelling
        // floor to ceiling over the clip.
        let mut set = package.params_at(concat_effects::At::Default);
        if let Some(key) = sweep {
            set.insert(key.to_owned(), from + (to - from) * progress);
        }
        let frame = painter.effect_frame(package, &set, time, transform)?;
        encoder.write_frame(&frame)?;
    }
    encoder.finish()?;
    let _ = std::fs::remove_dir_all(&scratch);
    println!("wrote {} frames to {}", encoder.written(), out.display());
    Ok(())
}

/// Every package at `path` through the loader and its fixtures, one line
/// per package and one per fault. The built-ins are what the ids are held
/// against: a user package cannot take a name the window already knows.
fn check(path: &Path) -> Result<(), Box<dyn Error>> {
    let folders = if path.join("effect.toml").is_file() {
        vec![path.to_path_buf()]
    } else {
        let folders = concat_effects::package_folders(path)?;
        if folders.is_empty() {
            return Err(format!(
                "{}: no package here - a package is a folder with an effect.toml in it",
                path.display()
            )
            .into());
        }
        folders
    };
    let taken = concat_effects::Catalogue::builtin();
    let mut failed = 0;
    let mut gpu = None;
    for folder in &folders {
        let mut problems = concat_effects::Package::check_folder(folder, taken);
        if problems.is_empty() {
            problems = check_probes(folder, &mut gpu);
        }
        if problems.is_empty() {
            println!("ok    {}", folder.display());
        } else {
            failed += 1;
            println!("FAIL  {}", folder.display());
            for problem in problems {
                for line in problem.lines() {
                    println!("      {line}");
                }
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} of {} package(s) failed", folders.len()).into());
    }
    println!("{} package(s) checked", folders.len());
    Ok(())
}

/// The probes of the package in `folder`, each run on the GPU, one line
/// per probe that does not hold. The compositor is made on the first
/// package that has any, and a machine that cannot make one says so as a
/// fault: a probe that did not run has not passed.
fn check_probes(folder: &Path, gpu: &mut Option<WgpuCompositor>) -> Vec<String> {
    // A folder that does not load was reported by `check_folder`.
    let Ok(package) = concat_effects::Package::from_folder(folder) else {
        return Vec::new();
    };
    if package.probes.is_empty() {
        return Vec::new();
    }
    if gpu.is_none() {
        *gpu = WgpuCompositor::new();
    }
    let Some(gpu) = gpu.as_mut() else {
        return vec![format!(
            "{}: no GPU or software renderer is available to run its probes on",
            package.id()
        )];
    };
    let mut problems = Vec::new();
    for (n, probe) in package.probes.iter().enumerate() {
        let label = probe.label(n);
        let got = match (package.probe_pass(probe), package.probe_transition(probe)) {
            (Some(pass), _) => gpu.probe(&[pass], probe.input, 8, 0.0),
            (None, Some(cut)) => {
                gpu.probe_transition(&cut, probe.input, probe.to.unwrap_or_default(), 8, 0.0)
            }
            (None, None) => continue,
        };
        match got {
            Some(got) => {
                if let Err(error) = probe.check(got) {
                    problems.push(format!("{}: {label}\n  {error}", package.id()));
                }
            }
            None => problems.push(format!("{}: {label}: the GPU did not answer", package.id())),
        }
    }
    problems
}

fn probe(path: &PathBuf) -> Result<(), Box<dyn Error>> {
    let info = concat_media::probe(path)?;

    println!("{}", info.path.display());
    match info.duration {
        Some(duration) => println!("  duration  {:.3}s ({duration})", duration.as_f64()),
        None => println!("  duration  unknown"),
    }

    match &info.video {
        Some(video) => println!(
            "  video     #{} {} {}x{} @ {} ({})",
            video.index,
            video.codec,
            video.width,
            video.height,
            video.frame_rate,
            video.frame_rate.fps()
        ),
        None => println!("  video     none"),
    }

    // Every audio stream, the default first: a recording with its tracks
    // apart lists them all, and a clip may play any one.
    if info.audio_streams.is_empty() {
        println!("  audio     none");
    }
    for audio in &info.audio_streams {
        let name = match (audio.title.is_empty(), audio.language.is_empty()) {
            (true, true) => String::new(),
            (false, true) => format!(" \"{}\"", audio.title),
            (true, false) => format!(" [{}]", audio.language),
            (false, false) => format!(" \"{}\" [{}]", audio.title, audio.language),
        };
        println!(
            "  audio     #{} {} {} Hz, {} channels{name}",
            audio.index, audio.codec, audio.sample_rate, audio.channels
        );
    }

    Ok(())
}

/// The vertical slice.
///
/// Frames come from the reader pool by (media, source time), which is what
/// makes this loop correct for *any* plan - overlapping clips, gaps, jumps -
/// not just one clip played start to finish. The shortcut this function
/// carried for its whole early life is gone; the pool it was waiting for
/// exists (`concat_media::pool`).
fn render(input: &PathBuf, output: &PathBuf, frames: u64, fade: u64) -> Result<(), Box<dyn Error>> {
    let info = concat_media::probe(input)?;
    let video = info.require_video()?;
    let (width, height) = (video.width, video.height);
    let rate = video.frame_rate;

    let timeline = single_clip_timeline(input, width, height, rate, frames);

    // Sized to the machine, as the window's own pool is, so a headless
    // render on a small laptop holds a share of its memory and not a
    // fixed half gigabyte beside the encoder and the compositor.
    let pool = ReaderPool::sized_for(concat_media::memory::total());
    let mut encoder = Encoder::create(output, width, height, rate, &EncodeOptions::default())?;
    // The GPU, or the software adapter where the machine has none.
    let mut compositor =
        WgpuCompositor::new().ok_or("no GPU or software renderer is available to draw with")?;

    println!("rendering {frames} frames at {width}x{height} {rate}");

    for index in 0..frames {
        let mut plan = plan_frame(&timeline, rate.time_of_frame(index as i64));
        // The plan says what is on screen; the pool fills in the pictures.
        // A gap in the timeline is a plan with no layers, and black.
        for layer in &mut plan.layers {
            let frame = pool.frame_at(
                &layer.media,
                layer.source_time,
                width,
                height,
                false,
                None,
                None,
                None,
                // Straight to the GPU compositor: deep for an HDR source.
                true,
            )?;
            layer.source = Some(frame);
            layer.opacity *= fade_in(index, fade);
        }
        let composed = compositor.render(&plan);

        encoder.write_frame(&composed)?;
    }

    encoder.finish()?;
    println!("wrote {} frames to {}", encoder.written(), output.display());
    Ok(())
}

fn single_clip_timeline(
    input: &PathBuf,
    width: u32,
    height: u32,
    rate: FrameRate,
    frames: u64,
) -> Timeline {
    let mut timeline = Timeline::new(width, height, rate);
    let track = timeline.add_track(Track::new("V1", TrackKind::Video));
    let duration = rate.time_of_frame(frames as i64);
    timeline
        .add_clip(
            track,
            Clip::new(MediaRef::new(input), Rational::ZERO, duration),
        )
        .expect("the track was just added");
    timeline
}

/// Ramps from 0.0 to 1.0 over the first `fade` frames.
fn fade_in(index: u64, fade: u64) -> f32 {
    if fade == 0 || index >= fade {
        1.0
    } else {
        index as f32 / fade as f32
    }
}

/// The window's one-click AUTO EDIT spine as one command: the tool the
/// MCP server serves, driven over the headless backend with the run's
/// own stage lines on standard error and its JSON reply on standard
/// out. A failed or cancelled run is the tool's own error outcome, and
/// the exit code says so; the source project is never touched when the
/// sibling copy is kept (the default).
fn auto_edit(
    path: &Path,
    script: Option<&str>,
    stock_provider: &str,
    copy: bool,
    orientation: Option<&str>,
    monetized: bool,
    brief: Option<&str>,
    voice: Option<u32>,
    caption_style: Option<&str>,
    creative: Option<&str>,
    no_export: bool,
) -> Result<(), Box<dyn Error>> {
    // The path is spoken to the tools as JSON, which is UTF-8: a folder
    // whose name is not is refused here, by its real spelling, rather
    // than mangled into a path that then does not exist.
    let path_text = path
        .to_str()
        .ok_or_else(|| {
            format!(
                "the project folder {} is not a valid UTF-8 path",
                path.display()
            )
        })?
        .to_owned();
    // A folder with no project is a script the operator handed over
    // unwrapped: the run cannot edit a `concat.json` that was never
    // written (the copy stage would reserve the sibling, copy nothing,
    // and fail reading the manifest the source never had). The project
    // is created here, in the orientation the run was asked for - the
    // same frames the director's own orientation words map to, so a
    // vertical reel is born 1080x1920 and never re-framed later.
    if !path.join("concat.json").is_file() {
        let (width, height) = match orientation.map(str::trim) {
            Some("horizontal") => (1920, 1080),
            Some("square") => (1080, 1080),
            // The house frame a bare `--script` run speaks into: the
            // vertical reel the one-click edit ships as.
            _ => (1080, 1920),
        };
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("auto-edit")
            .to_owned();
        let folder = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        concat_host::projects::create(
            &folder.to_string_lossy(),
            &name,
            width,
            height,
            30,
            1,
        )
        .map_err(|error| {
            format!(
                "could not make a project in {}: {error}",
                path.display()
            )
        })?;
    }
    // The headless backend confines writes to where the server was
    // started - right for a session, wrong for a command that names its
    // project anywhere on the disk: the run would pay for models,
    // transcription and the whole edit, then have its Export stage
    // refused for writing outside the process's own folder. The roots
    // are widened to the project's own folder and its parent (the
    // sibling the copy lands in, and the recorded takes kept beside
    // the source) before the backend opens; the operator's own
    // CONCAT_MCP_ROOTS, when set, keeps its say too.
    let mut roots: Vec<PathBuf> = std::env::current_dir().into_iter().collect();
    if let Some(named) = std::env::var_os("CONCAT_MCP_ROOTS") {
        roots.extend(std::env::split_paths(&named).filter(|root| !root.as_os_str().is_empty()));
    }
    roots.push(path.canonicalize().unwrap_or_else(|_| path.to_path_buf()));
    if let Some(parent) = path
        .canonicalize()
        .ok()
        .and_then(|real| real.parent().map(Path::to_path_buf))
    {
        roots.push(parent);
    }
    let mut backend = concat_mcp::backend::open_headless_under(roots)?;
    let toolbox = concat_mcp::tools::Toolbox::new();
    let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut arguments = serde_json::json!({
        "path": path_text,
        "stockProvider": stock_provider,
        "copy": copy,
        "monetized": monetized,
    });
    if let Some(script) = script {
        arguments["script"] = serde_json::json!(script);
    }
    if let Some(orientation) = orientation {
        arguments["orientation"] = serde_json::json!(orientation);
    }
    if let Some(brief) = brief {
        let parsed: serde_json::Value = serde_json::from_str(brief)
            .map_err(|error| format!("--brief is not valid JSON: {error}"))?;
        if !parsed.is_object() {
            return Err(format!(
                "--brief is the author's intent as a JSON object of fields; this is a {}",
                json_kind(&parsed)
            )
            .into());
        }
        arguments["brief"] = parsed;
    }
    // The .18 dials, threaded straight through to the tool's own door:
    // the voice a script-voiced run speaks with, the caption look, the
    // creativity dial, and the timeline-only flag. Each is absent by
    // default - the command the .17 operator typed runs byte-identical.
    if let Some(voice) = voice {
        arguments["voice"] = serde_json::json!(voice);
    }
    if let Some(style) = caption_style {
        arguments["captionStyle"] = serde_json::json!(style);
    }
    if let Some(dial) = creative {
        arguments["creative"] = serde_json::json!(dial);
    }
    if no_export {
        arguments["noExport"] = serde_json::json!(true);
    }
    // The run's own stage lines, on the error stream: the JSON reply on
    // standard out stays machine-readable while a person watching the
    // command still sees the spine walk.
    let progress = |done: f64, total: f64, message: String| {
        if total > 0.0 {
            eprintln!("[{done:.0}/{total:.0}] {message}");
        } else {
            eprintln!("{message}");
        }
    };
    let outcome = match concat_mcp::auto_edit::run(
        &toolbox,
        arguments,
        concat_mcp::tools::Context {
            backend: backend.as_mut(),
            cancelled: &cancelled,
            progress: Some(&progress),
        },
    ) {
        Ok(outcome) => outcome,
        Err(error) => {
            // The failure reply is still the machine-readable answer a
            // caller reads: the JSON object says the run never completed,
            // and the exit code says the same thing a person reads.
            let reply = serde_json::json!({
                "outcome": "failed",
                "isError": true,
                "error": { "message": error.to_string() },
            });
            emit_line(&serde_json::to_string_pretty(&reply)?);
            return Err(error.into());
        }
    };
    let reply = outcome
        .structured
        .clone()
        .unwrap_or_else(|| serde_json::json!({}));
    // One guarded write: a caller that closed the pipe (jq, head) must
    // not turn a finished run into a panic.
    emit_line(&serde_json::to_string_pretty(&reply)?);
    if outcome.is_error {
        return Err("the auto edit did not complete".into());
    }
    Ok(())
}

/// What a JSON value is, in the words an error message wants.
fn json_kind(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "a boolean",
        serde_json::Value::Number(_) => "a number",
        serde_json::Value::String(_) => "a string",
        serde_json::Value::Array(_) => "an array",
        serde_json::Value::Object(_) => "an object",
    }
}

/// One line to stdout, written the way a closed pipe cannot turn into a
/// panic: the run's own work is done, and a caller that went away is a
/// caller that read what it wanted.
fn emit_line(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fade_ramps_then_holds() {
        assert_eq!(fade_in(0, 10), 0.0);
        assert_eq!(fade_in(5, 10), 0.5);
        assert_eq!(fade_in(10, 10), 1.0);
        assert_eq!(fade_in(99, 10), 1.0);
    }

    #[test]
    fn a_zero_length_fade_is_fully_opaque_immediately() {
        assert_eq!(fade_in(0, 0), 1.0);
    }

    #[test]
    fn the_timeline_covers_exactly_the_requested_frames() {
        let timeline =
            single_clip_timeline(&PathBuf::from("a.mp4"), 1920, 1080, FrameRate::NTSC_30, 90);
        assert_eq!(timeline.frame_count(), 90);
        assert_eq!(timeline.clip_count(), 1);
    }
}
