// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The agent's door into motion comps: one binary, JSON in, JSON out.
//!
//! This is what an MCP tool, a Forge run or a shell script calls. Every verb
//! prints exactly one JSON document and exits non-zero on failure, so a model
//! can pipe it and parse it without guessing.
//!
//! ```sh
//! # what is in the library
//! agent list
//! # what is in a comp: nodes, tracks, slots, whether it needs a markup engine
//! agent inspect comps/funcut.lower-third.glass.json
//! # a template comp: the variables render before the parse
//! agent inspect comps/quote.json --vars '{"title": "Ship it", "seconds": 4.5}'
//! # change it: a batch of operations, validated before anything is written
//! agent edit comps/lower-third.json ops.json -o edited.json
//! # apply a critic's fixes: a patch is applied as written, a skip is said
//! agent fix edited.json fixes.json -o fixed.json
//! # see one frame (tens of milliseconds) and the whole comp
//! agent frame edited.json 1.5 -o still.png
//! agent bake edited.json cache/lower-third
//! # the same comp as one file the timeline plays: bake, then encode
//! agent bake edited.json cache/lower-third --encode comp.mp4
//! # a whole reel: several comps, layered scenes, a curtain, a bed of sound
//! agent reel storyboard.json -o reel.mp4
//! ```

use std::path::{Path, PathBuf};

use concat_motion::authoring::{CompSummary, apply_json};
use concat_motion::chromium::Chromium;
use concat_motion::comp::{Asset, Comp};
use concat_motion::critic::Fix;
use concat_motion::engine::{BakeRequest, CompEngine, EnginePreference};
use concat_motion::presets;
use concat_motion::sequence::SceneLayer;
use concat_motion::storyboard;
use serde_json::json;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print(&usage());
        std::process::exit(2);
    }
    let verb = args.remove(0);
    let result = match verb.as_str() {
        "list" => list(),
        "inspect" => inspect(&args),
        "edit" => edit(&args),
        "fix" => fix(&args),
        "frame" => frame(&args),
        "bake" => bake(&args),
        "reel" => reel(&args),
        "render" => render(&args),
        "captions" => captions(&args),
        "help" | "--help" | "-h" => Ok(usage()),
        other => Err(format!("no verb called {other:?}")),
    };
    match result {
        Ok(value) => print(&value),
        Err(message) => {
            print(&json!({ "ok": false, "error": message }));
            std::process::exit(1);
        }
    }
}

fn print(value: &serde_json::Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into())
    );
}

fn usage() -> serde_json::Value {
    json!({
        "ok": true,
        "usage": {
            "list": "agent list - every preset in the motion library",
            "inspect": "agent inspect <comp.json> [--vars JSON]",
            "edit": "agent edit <comp.json> <ops.json|-> [-o out.json] [--vars JSON]",
            "fix": "agent fix <comp.json> <fixes.json|-> [-o out.json] [--vars JSON] - apply a critic's fixes (where/problem/change/op, and a patch when the number was measured); a patch is applied as written, a skip is said",
            "frame": "agent frame <comp.json> <seconds> [-o frame.png] [--width N] [--vars JSON]",
            "bake": "agent bake <comp.json> <dir> [--width N] [--height N] [--fps N] [--opaque] [--encode out.mp4|webm|mov] [--crf N] [--vars JSON]",
            "reel": "agent reel <storyboard.json> [-o reel.mp4] [--cache DIR] [--frame SECONDS] [--plan] [--geneva-timeout SECONDS]",
            "render": "agent render <storyboard.json> [-o out.mp4] [--parts N] [--farm DIR] [--frame SECONDS] [--plan] [--geneva-timeout SECONDS] - the whole board in one pass; --parts N renders through geneva farm, the parallel path for long reels; --farm DIR renders in resumable parts that survive a failed run and serve on the way back",
            "captions": "agent captions <words.json> [-o storyboard.json] [--words-per-line N] [--max-line S] [--preset ID] [--plate IMG] [--audio WAV|MP3]"
        },
        "ops": [
            {"op": "set-slot", "slot": "Name", "value": "Grace Hopper"},
            {"op": "set-text", "node": "caption", "text": "Make it move."},
            {"op": "set-words", "node": "caption",
             "words": [["Make", 0.0, 0.4], ["it", 0.4, 0.8], ["move.", 0.8, null]]},
            {"op": "move", "node": "card", "start": 3.5},
            {"op": "retime", "node": "card", "duration": 2.5},
            {"op": "set-track", "node": "card", "property": "scale",
             "keys": [[0.0, 0.9, {"kind": "spring", "stiffness": 260, "damping": 15, "mass": 1}], [0.6, 1.0, null]]},
            {"op": "set-track-points", "node": "card", "keys": [[0.0, 240, 540, null], [0.7, 960, 540, {"kind": "spring", "stiffness": 170, "damping": 26, "mass": 1}]]},
            {"op": "set-noise-track", "node": "card", "property": "scale", "seed": 7, "amount": 0.05, "rate": 10},
            {"op": "fade-in", "node": "card", "seconds": 0.8, "curve": {"kind": "steps", "count": 6, "position": "jump-end"}},
            {"op": "slide-to", "node": "card", "x": 960, "y": 540, "seconds": 0.7},
            {"op": "pop", "node": "card", "from": 0.9, "seconds": 0.5},
            {"op": "add-group", "id": "row", "x": 960, "y": 540},
            {"op": "add-rect", "id": "bar", "width": 600, "height": 6, "fill": "#22d3c5", "radius": 3, "x": 960, "y": 700},
            {"op": "add-text", "id": "kicker", "text": "CHAPTER 02", "size": 28, "weight": 700, "color": "#22d3c5", "x": 240, "y": 140},
            {"op": "add-chart", "id": "quarter", "x": 200, "y": 160, "width": 1520, "height": 760,
             "chart": {"kind": "bar", "title": "Units shipped", "data": [{"label": "Q1", "value": 96}, {"label": "Q2", "value": 74}, {"label": "Q3", "value": 118}, {"label": "Q4", "value": 132}]}},
            {"op": "add-counter", "id": "total", "x": 960, "y": 460,
             "counter": {"from": 0, "to": 420000, "label": "goals this season", "format": {"suffix": " goals"}}},
            {"op": "add-particles", "id": "embers", "x": 360, "y": 980, "width": 1200, "height": 60,
             "system": {"seed": 7, "count": 64, "lifetime": [1.2, 2.6], "speed": [40, 160], "angle": [-100, -80], "gravity": [0, -60], "colors": ["#d9a441", "#e8c982"]}},
            {"op": "set-camera", "camera": {"zoom": [1.0, 1.1], "pan": [0, -40], "seconds": 4.0, "depths": [["plate", 0.4], ["title", 1.4]]}},
            {"op": "set-blend", "node": "glow", "blend": "screen"},
            {"op": "set-opacity", "node": "card", "opacity": 0.9},
            {"op": "set-duration", "seconds": 6.0},
            {"op": "set-background", "color": "#06070bff"},
            {"op": "delete", "node": "kicker"}
        ]
    })
}

/// `agent reel <storyboard.json> [-o out.mp4] [--cache DIR] [--frame SECONDS] [--plan]`
///
/// The storyboard is the contract, and it is the library's own
/// (`concat_motion::storyboard`): the same document the MCP `motion_reel`
/// tool takes, so a reel that renders one way renders the other way too.
/// A scene's `layers` stack bottom first - plates under the comp, and with
/// `above: true` grain, vignettes and light leaks over it - each with its
/// own drift, blend, opacity and timing. The short form is still the whole
/// story for a single plate: `"plate": "back", "zoom": 0.04`.
///
/// ```json
/// { "width": 1920, "height": 1080, "fps": 30,
///   "assets": { "back": "assets/back.jpg", "mid": "assets/mid.png", "score": "assets/score.wav" },
///   "scenes": [
///     { "preset": "funcut.chapter.chip", "hold": 3.0,
///       "layers": [
///         { "asset": "back", "zoom": 0.04 },
///         { "asset": "mid", "pan": [-0.03, 0.0], "fade_in": 0.5, "fade_out": 0.8 }
///       ],
///       "ops": [ { "op": "set-slot", "slot": "Chapter", "value": "01 / INTRO" } ] },
///     { "comp": "comps/mine.json", "at": 3.0 }
///   ],
///   "audio": [ { "asset": "score", "gain_db": -2.0 } ],
///   "curtain": { "color": "#05060aff", "open": 0.6, "close": 0.8, "dip": 0.2, "depth": 1.0 } }
/// ```
///
/// Every scene is resolved and every operation applied before anything renders, so a storyboard that
/// does not make sense comes back as one JSON error naming the scene - not as a broken file.
fn reel(args: &[String]) -> Result<serde_json::Value, String> {
    let script_path = args.first().ok_or("reel needs a storyboard file")?;
    let out = flag(args, "-o").map(PathBuf::from);
    let cache = flag(args, "--cache")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("cache/reel"));
    let at_frame: Option<f64> = flag(args, "--frame").and_then(|value| value.parse().ok());
    let plan_only = args.iter().any(|arg| arg == "--plan");
    // `--geneva-timeout SECONDS`: no call to the sidecar may run past
    // this. A render is the long call, so the number is its cap; the
    // quick calls - plan, one frame - are capped at their own 60 s
    // default when this is looser than that, and at this when it is
    // tighter. A call that outlives its cap is killed and named, and a
    // sidecar that fails three times in a minute is refused with the
    // fallback story instead of being asked a fourth.
    let geneva_timeout = flag(args, "--geneva-timeout").and_then(|value| value.parse::<f64>().ok());
    if let Some(secs) = geneva_timeout
        && !(5.0..=3600.0).contains(&secs)
    {
        return Err("--geneva-timeout is seconds, between 5 and 3600".to_owned());
    }

    let script = Path::new(script_path);
    let text =
        std::fs::read_to_string(script).map_err(|error| format!("{script_path}: {error}"))?;
    let board = storyboard::Storyboard::parse(&text)?;
    let root = board
        .source_dir
        .clone()
        .or_else(|| script.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let sequence = board.sequence(&root)?;

    let geneva = engine()?;
    let geneva = match geneva_timeout {
        Some(secs) => geneva.with_limits(concat_motion::CallLimits::capped_at(
            std::time::Duration::from_secs_f64(secs),
        )),
        None => geneva,
    };
    let planned =
        concat_motion::sequence::plan(&geneva, &sequence).map_err(|error| error.to_string())?;
    let summary = json!({
        "ok": true,
        "scenes": planned.scenes,
        "duration": planned.duration,
        "width": board.width,
        "height": board.height,
        "fps": board.fps,
        "layers": planned.document["layers"].as_array().map(Vec::len).unwrap_or(0),
        "assets": planned.files.len(),
        "warnings": planned.warnings,
    });
    if plan_only {
        let mut value = summary;
        value["timeline"] = planned.document.clone();
        return Ok(value);
    }
    if let Some(at) = at_frame {
        let path = out.unwrap_or_else(|| PathBuf::from("frame.jpg"));
        let report = planned
            .frame(&geneva, &cache, at, &path)
            .map_err(|error| error.to_string())?;
        return Ok(
            json!({ "ok": true, "at": at, "frame": path.display().to_string(),
                          "report": report, "plan": summary }),
        );
    }

    let path = out.unwrap_or_else(|| PathBuf::from("reel.mp4"));
    // The scene-aware cache: one scene, one entry, so an edit to one
    // scene re-renders that scene and serves the rest. The cache flag's
    // directory is the cache root.
    let report = concat_motion::reel::render_reel(&geneva, &board, &root, &path, &cache, 18)
        .map_err(|error| error.to_string())?;
    let mut value = summary;
    value["written"] = json!(path.display().to_string());
    // The reel's own length and its own warnings, not the whole-board
    // plan's: a board whose scenes overlap is joined flush by the cache,
    // and the file is as long as the segments made it - the plan's number
    // would describe a different reel than the one on the disk.
    value["duration"] = json!(report.duration);
    let mut warnings = planned.warnings.clone();
    warnings.extend(report.warnings.iter().cloned());
    value["warnings"] = json!(warnings);
    value["cache"] = json!({
        "scenesDrawn": report.renders,
        "scenesServed": report.scenes.len() - report.renders,
        "joinedFromCache": report.joined_from_cache,
        "seconds": report.seconds,
    });
    value["report"] = json!({"ok": true});
    Ok(value)
}

/// `agent render <storyboard.json> [-o out.mp4] [--parts N] [--frame SECONDS] [--plan]`
///
/// The whole board in **one pass** - the same plan the reel verb lays,
/// rendered as the single document it is, without the scene-by-scene
/// cache. The cache is the everyday door; this is the long-reel one, and
/// the reason it exists is `--parts N`: **`geneva farm`** cuts the render
/// into parts, hands each to its own worker process, and joins them
/// without a re-encode - minutes for the price of one on a machine with
/// cores to spare, and the door to workers on other machines (see
/// PERFORMANCE.md's "the farm" for what the flag pays for).
///
/// `--farm DIR` is the other farm - the resumable one
/// ([`concat_motion::farm`]): the engine's own `plan` verb chooses the
/// boundaries, every part renders with a plain `--frames` call and lands
/// in DIR marked done, and the parts **survive their own failure**. A
/// run that dies at part seven serves parts one to six on the way back
/// and draws only what is missing; an unchanged plan serves every part
/// and joins. The staged folder is self-contained, so a part is also the
/// unit of work a worker elsewhere renders whole (sync the folder, run
/// the one command back) - and the reply reports, part by part, what
/// drew and what was served.
///
/// The storyboard is the same contract `reel` takes; a scene's
/// transitions and pulse are baked exactly as the cache would bake them,
/// so the two doors agree frame for frame.
fn render(args: &[String]) -> Result<serde_json::Value, String> {
    let script_path = args.first().ok_or("render needs a storyboard file")?;
    let out = flag(args, "-o").map(PathBuf::from);
    let cache = flag(args, "--cache")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("cache/render"));
    let at_frame: Option<f64> = flag(args, "--frame").and_then(|value| value.parse().ok());
    let plan_only = args.iter().any(|arg| arg == "--plan");
    let parts: Option<u32> = flag(args, "--parts").and_then(|value| value.parse().ok());
    if let Some(parts) = parts
        && !(1..=64).contains(&parts)
    {
        return Err("--parts is between 1 and 64".to_owned());
    }
    // The resumable farm: parts that live in DIR, marked done one by
    // one, and served on the way back. `--parts` is the ceiling the
    // engine's own plan is asked for; without it the farm asks for four
    // and honours whatever the plan answers.
    let farm_dir = flag(args, "--farm").map(PathBuf::from);
    if farm_dir.is_some() && parts.is_some() && args.iter().any(|arg| arg == "--frame") {
        return Err("--farm renders the whole board; --frame is one still".to_owned());
    }
    let geneva_timeout = flag(args, "--geneva-timeout").and_then(|value| value.parse::<f64>().ok());
    if let Some(secs) = geneva_timeout
        && !(5.0..=3600.0).contains(&secs)
    {
        return Err("--geneva-timeout is seconds, between 5 and 3600".to_owned());
    }

    let script = Path::new(script_path);
    let text =
        std::fs::read_to_string(script).map_err(|error| format!("{script_path}: {error}"))?;
    let board = storyboard::Storyboard::parse(&text)?;
    let root = board
        .source_dir
        .clone()
        .or_else(|| script.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let sequence = board.sequence(&root)?;
    let geneva = engine()?;
    let geneva = match geneva_timeout {
        Some(secs) => geneva.with_limits(concat_motion::CallLimits::capped_at(
            std::time::Duration::from_secs_f64(secs),
        )),
        None => geneva,
    };
    let planned =
        concat_motion::sequence::plan(&geneva, &sequence).map_err(|error| error.to_string())?;
    let summary = json!({
        "ok": true,
        "scenes": planned.scenes,
        "duration": planned.duration,
        "width": board.width,
        "height": board.height,
        "fps": board.fps,
        "layers": planned.document["layers"].as_array().map(Vec::len).unwrap_or(0),
        "assets": planned.files.len(),
        "warnings": planned.warnings,
    });
    if plan_only {
        let mut value = summary;
        value["timeline"] = planned.document.clone();
        return Ok(value);
    }
    if let Some(at) = at_frame {
        let path = out.unwrap_or_else(|| PathBuf::from("frame.jpg"));
        let report = planned
            .frame(&geneva, &cache, at, &path)
            .map_err(|error| error.to_string())?;
        return Ok(
            json!({ "ok": true, "at": at, "frame": path.display().to_string(),
                          "report": report, "plan": summary }),
        );
    }

    let path = out.unwrap_or_else(|| PathBuf::from("render.mp4"));
    let report = if let Some(farm) = farm_dir {
        let parts = parts.unwrap_or(4);
        let farmed = concat_motion::farm::render(&geneva, &planned, &cache, &farm, &path, parts)
            .map_err(|error| error.to_string())?;
        let mut value = summary;
        value["written"] = json!(path.display().to_string());
        value["parts"] = json!(farmed.parts.len());
        value["farm"] = json!(farm.display().to_string());
        value["farmReport"] = concat_motion::farm::report_json(&farmed);
        value["report"] = json!({ "ok": true, "summary": { "errors": 0, "warnings": 0 } });
        return Ok(value);
    } else {
        match parts {
            Some(parts) => planned
                .render_parts(&geneva, &cache, &path, parts)
                .map_err(|error| error.to_string())?,
            None => planned
                .render(&geneva, &cache, &path)
                .map_err(|error| error.to_string())?,
        }
    };
    let mut value = summary;
    value["written"] = json!(path.display().to_string());
    value["parts"] = json!(parts.unwrap_or(1));
    value["farm"] = json!(parts.is_some());
    value["report"] = report;
    Ok(value)
}

/// `agent captions <words.json> [-o storyboard.json] [...]`
///
/// A transcript in, a storyboard out: the words are broken into caption lines
/// (sentence ends, silences, word count and length all break a line), each line
/// becomes one caption comp, and the result is the same storyboard `reel`
/// renders. Two commands between a transcript and a finished caption video.
///
/// The transcript is a list of words with times, in any of the shapes a
/// recogniser gives: `[["Make", 0.2, 0.55], ...]`, a `{"words": [...]}`
/// wrapper, or objects `{"text": "Make", "start": 0.2, "end": 0.55}`.
fn captions(args: &[String]) -> Result<serde_json::Value, String> {
    let path = args.first().ok_or("captions needs a transcript file")?;
    let out = flag(args, "-o").map(PathBuf::from);
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let document: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))?;
    let words = read_words(&document).map_err(|error| format!("{path}: {error}"))?;

    let mut caps = concat_motion::captions::Captions::default();
    if let Some(count) = flag(args, "--words-per-line").and_then(|value| value.parse().ok()) {
        caps.words_per_line = count;
    }
    if let Some(line) = flag(args, "--max-line").and_then(|value| value.parse().ok()) {
        caps.max_line = line;
    }
    if let Some(id) = flag(args, "--preset") {
        caps.comp = id;
    }
    let plate = flag(args, "--plate");
    let audio = flag(args, "--audio");

    let lines = concat_motion::captions::lay_out(&words, &caps);
    let mut sequence = concat_motion::captions::sequence(&words, &caps, 1920, 1080, 30.0);
    if let Some(plate) = &plate {
        sequence.asset(
            "plate",
            Asset {
                src: plate.clone(),
                kind: None,
            },
        );
        for scene in &mut sequence.scenes {
            scene.layers.push(SceneLayer::new("plate").zooming(0.04));
        }
    }
    if let Some(audio) = &audio {
        sequence.asset(
            "score",
            Asset {
                src: audio.clone(),
                kind: None,
            },
        );
        sequence.bed(concat_motion::sequence::AudioBed {
            asset: "score".into(),
            gain_db: -3.0,
            fade_in: 0.3,
            fade_out: 1.0,
        });
    }

    // The storyboard the `reel` verb eats, written from the same sequence.
    let scenes: Vec<serde_json::Value> = sequence
        .scenes
        .iter()
        .map(|scene| {
            json!({
                "preset": scene.comp.id,
                "at": scene.at,
                "hold": scene.hold,
                "layers": scene.layers.iter().map(|layer| json!({
                    "asset": layer.asset,
                    "zoom": layer.zoom,
                })).collect::<Vec<_>>(),
                "ops": scene.ops,
            })
        })
        .collect();
    let mut assets = serde_json::Map::new();
    for (id, asset) in &sequence.assets {
        assets.insert(id.clone(), json!(asset.src));
    }
    let storyboard = json!({
        "width": sequence.width,
        "height": sequence.height,
        "fps": sequence.fps,
        "assets": assets,
        "scenes": scenes,
        "audio": sequence.audio.iter().map(|bed| json!({
            "asset": bed.asset, "gain_db": bed.gain_db,
            "fade_in": bed.fade_in, "fade_out": bed.fade_out
        })).collect::<Vec<_>>(),
    });

    if let Some(path) = &out {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(&storyboard).map_err(|error| error.to_string())?;
        std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    }

    Ok(json!({
        "ok": true,
        "words": words.len(),
        "lines": lines.len(),
        "duration": sequence.duration(),
        "written": out.map(|path| path.display().to_string()),
        "text": lines.iter().map(|line| line.text.clone()).collect::<Vec<_>>(),
        "storyboard": storyboard,
    }))
}

/// Read a transcript in any of the shapes a recogniser gives.
fn read_words(document: &serde_json::Value) -> Result<Vec<concat_motion::captions::Word>, String> {
    use concat_motion::captions::Word;
    let list = match document {
        serde_json::Value::Array(list) => list,
        serde_json::Value::Object(map) => match map.get("words") {
            Some(serde_json::Value::Array(list)) => list,
            _ => return Err("an object transcript needs a `words` array".into()),
        },
        _ => return Err("a transcript is an array of words or {\"words\": [...]}".into()),
    };
    let mut words = Vec::with_capacity(list.len());
    for (index, entry) in list.iter().enumerate() {
        let word = match entry {
            serde_json::Value::Array(parts) => {
                let text = parts
                    .first()
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| format!("word {index}: the first field is its text"))?;
                let start = parts
                    .get(1)
                    .and_then(|value| value.as_f64())
                    .ok_or_else(|| format!("word {index}: the second field is its start time"))?;
                let end = parts
                    .get(2)
                    .and_then(|value| value.as_f64())
                    .unwrap_or(start + 0.25);
                Word::new(text, start, end)
            }
            serde_json::Value::Object(fields) => {
                let text = fields
                    .get("text")
                    .or_else(|| fields.get("word"))
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| format!("word {index}: it needs a `text`"))?;
                let start = fields
                    .get("start")
                    .and_then(|value| value.as_f64())
                    .ok_or_else(|| format!("word {index}: it needs a `start`"))?;
                let end = fields
                    .get("end")
                    .and_then(|value| value.as_f64())
                    .unwrap_or(start + 0.25);
                Word::new(text, start, end)
            }
            _ => return Err(format!("word {index} is neither a triple nor an object")),
        };
        words.push(word);
    }
    Ok(words)
}

fn list() -> Result<serde_json::Value, String> {
    let presets: Vec<serde_json::Value> = presets::ALL
        .iter()
        .map(|preset| {
            json!({
                "id": preset.id,
                "name": preset.name,
                "category": preset.category.as_str(),
                "engine": preset.engine.as_str(),
            })
        })
        .collect();
    Ok(json!({ "ok": true, "count": presets.len(), "presets": presets }))
}

fn load(path: &str, vars: Option<&serde_json::Value>) -> Result<Comp, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    // The template preprocessor runs before the parse: a comp file without
    // placeholders passes through untouched, and a template without its
    // variables is refused here rather than rendered empty.
    let text =
        concat_motion::template::render(&text, vars).map_err(|error| format!("{path}: {error}"))?;
    let comp: Comp = serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))?;
    Ok(comp)
}

/// The template variables a verb was handed, from `--vars`: a JSON object
/// (or `null`, which reads as none) rendered into a comp file's
/// placeholders before the parse.
fn vars_of(args: &[String]) -> Result<Option<serde_json::Value>, String> {
    match flag(args, "--vars") {
        None => Ok(None),
        Some(text) => {
            let value: serde_json::Value =
                serde_json::from_str(&text).map_err(|error| format!("--vars is JSON: {error}"))?;
            if !value.is_object() {
                return Err("--vars is a JSON object of template variables".into());
            }
            Ok(Some(value))
        }
    }
}

fn inspect(args: &[String]) -> Result<serde_json::Value, String> {
    let vars = vars_of(args)?;
    let comp = load(
        args.first().ok_or("inspect needs a comp file")?,
        vars.as_ref(),
    )?;
    Ok(json!({
        "ok": true,
        "comp": CompSummary::of(&comp),
        "hash": format!("{:016x}", comp.hash()),
        "problems": comp.validate().iter().map(|problem| json!({
            "path": problem.path, "message": problem.message, "help": problem.help
        })).collect::<Vec<_>>(),
    }))
}

fn edit(args: &[String]) -> Result<serde_json::Value, String> {
    let vars = vars_of(args)?;
    let comp_path = args.first().ok_or("edit needs a comp file")?;
    let ops_path = args
        .get(1)
        .ok_or("edit needs an operations file (or - for stdin)")?;
    let out = flag(args, "-o").map(PathBuf::from);

    let comp = load(comp_path, vars.as_ref())?;
    let batch = if ops_path == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .map_err(|error| format!("reading stdin: {error}"))?;
        serde_json::from_str(&text).map_err(|error| format!("stdin: {error}"))?
    } else {
        let text =
            std::fs::read_to_string(ops_path).map_err(|error| format!("{ops_path}: {error}"))?;
        serde_json::from_str(&text).map_err(|error| format!("{ops_path}: {error}"))?
    };

    let edited = apply_json(&comp, &batch).map_err(|error| error.to_string())?;
    if let Some(path) = &out {
        write_comp(&edited, path)?;
    }
    Ok(json!({
        "ok": true,
        "written": out.map(|path| path.display().to_string()),
        "hash": format!("{:016x}", edited.hash()),
        "comp": CompSummary::of(&edited),
    }))
}

/// `agent fix <comp.json> <fixes.json|-> [-o out.json]`
///
/// The other half of the critic loop: the fixes a critique returned,
/// applied to the comp they critiqued. The fixes file is the `fixes`
/// array a critic writes - `[{where, problem, change, op}, ...]`, or the
/// `{"fixes": [...]}` object that wraps it - and a fix may carry a
/// `patch` with the exact numbers of its change as JSON
/// (`{"start": 1.9}`, `{"dx": -180, "dy": 0}`, `{"factor": 1.2}`,
/// `{"curve": "spring-pop"}`), which is applied as written: no
/// sentence parsed, no unit guessed at. A fix that cannot be applied -
/// no node its `where` names, no number in its change, a patch that is
/// not the shape its op reads - is skipped with the reason said,
/// because a wrong patch applied confidently is worse than a
/// suggestion left on the table. What landed, what was skipped and
/// why, and the problems the edited comp still has, all come back in
/// the one JSON document.
fn fix(args: &[String]) -> Result<serde_json::Value, String> {
    let vars = vars_of(args)?;
    let comp_path = args.first().ok_or("fix needs a comp file")?;
    let fixes_path = args
        .get(1)
        .ok_or("fix needs a fixes file (or - for stdin)")?;
    let out = flag(args, "-o").map(PathBuf::from);

    let mut comp = load(comp_path, vars.as_ref())?;
    let document: serde_json::Value = if fixes_path == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .map_err(|error| format!("reading stdin: {error}"))?;
        serde_json::from_str(&text).map_err(|error| format!("stdin: {error}"))?
    } else {
        let text = std::fs::read_to_string(fixes_path)
            .map_err(|error| format!("{fixes_path}: {error}"))?;
        serde_json::from_str(&text).map_err(|error| format!("{fixes_path}: {error}"))?
    };
    let list = match &document {
        serde_json::Value::Array(list) => list.clone(),
        serde_json::Value::Object(map) => match map.get("fixes") {
            Some(serde_json::Value::Array(list)) => list.clone(),
            _ => return Err("the fixes are an array, or an object with a `fixes` array".into()),
        },
        _ => return Err("the fixes are an array, or an object with a `fixes` array".into()),
    };

    // A fix that is not one is skipped with its reason, never guessed
    // at: the report carries it so the caller can escalate.
    let mut fixes = Vec::new();
    let mut unparsed = Vec::new();
    for (index, entry) in list.iter().enumerate() {
        match Fix::parse(entry) {
            Ok(fix) => fixes.push(fix),
            Err(reason) => unparsed.push(json!({ "index": index, "reason": reason })),
        }
    }
    let report = concat_motion::critic::apply(&mut comp, &fixes);
    if let Some(path) = &out {
        write_comp(&comp, path)?;
    }
    Ok(json!({
        "ok": true,
        "written": out.map(|path| path.display().to_string()),
        "hash": format!("{:016x}", comp.hash()),
        "allApplied": report.all_applied() && unparsed.is_empty(),
        "applied": report.applied.iter().map(|(fix, message)| json!({
            "where": fix.r#where, "op": fix.op, "change": fix.change,
            "patch": fix.patch, "message": message
        })).collect::<Vec<_>>(),
        "skipped": report.skipped.iter().map(|(fix, reason)| json!({
            "where": fix.r#where, "op": fix.op, "change": fix.change,
            "reason": reason
        })).collect::<Vec<_>>(),
        "unparsed": unparsed,
        "problems": comp.validate().iter().map(|problem| json!({
            "path": problem.path, "message": problem.message, "help": problem.help
        })).collect::<Vec<_>>(),
    }))
}

fn write_comp(comp: &Comp, path: &Path) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(comp).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

fn engine() -> Result<Chromium, String> {
    let preference = EnginePreference::default();
    let engine = Chromium::discover(preference.chromium.as_deref()).ok_or(
        "no chromium motion engine: set CONCAT_GENEVA_BIN to the geneva-chromium wrapper, put the \
         wrapper on PATH, or run chromium-engine/install.sh",
    )?;
    let probe = engine.probe();
    if !probe.available {
        return Err(format!(
            "the chromium engine does not run: {}",
            probe.detail
        ));
    }
    Ok(engine)
}

fn frame(args: &[String]) -> Result<serde_json::Value, String> {
    let vars = vars_of(args)?;
    let comp_path = args.first().ok_or("frame needs a comp file")?;
    let at: f64 = args
        .get(1)
        .ok_or("frame needs a time in seconds")?
        .parse()
        .map_err(|_| "the time is a number of seconds".to_string())?;
    let out = flag(args, "-o").map(PathBuf::from);
    let width: Option<u32> = flag(args, "--width").and_then(|value| value.parse().ok());

    let comp = load(comp_path, vars.as_ref())?;
    let geneva = engine()?;
    // The comp's assets resolve from its own folder, like a bake's do.
    let source_dir = Path::new(comp_path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let produced = geneva
        .frame(&comp, at, width, &source_dir)
        .map_err(|error| error.to_string())?;
    // The scratch a frame is drawn in is the call's own, and it is never
    // kept: the file is copied out to where the caller asked (or, when
    // they asked nowhere, to a deterministic temp file named by the comp
    // and the moment - the engine is deterministic, so a second call
    // writes the same bytes over the same name) and the rest goes. The
    // old shape returned a path inside the scratch and left the whole
    // directory behind when no -o was given.
    let path = out.unwrap_or_else(|| {
        std::env::temp_dir().join(format!(
            "concat-motion-frame-{:016x}-{at:.3}.png",
            comp.hash()
        ))
    });
    std::fs::copy(&produced, &path).map_err(|error| format!("{}: {error}", path.display()))?;
    let _ = produced
        .parent()
        .and_then(|dir| std::fs::remove_dir_all(dir).ok());
    Ok(json!({ "ok": true, "at": at, "frame": path.display().to_string() }))
}

fn bake(args: &[String]) -> Result<serde_json::Value, String> {
    let vars = vars_of(args)?;
    let comp_path = args.first().ok_or("bake needs a comp file")?;
    let dir = PathBuf::from(args.get(1).ok_or("bake needs an output directory")?);

    let comp = load(comp_path, vars.as_ref())?;
    let geneva = engine()?;
    let request = BakeRequest {
        width: flag(args, "--width").and_then(|value| value.parse().ok()),
        height: flag(args, "--height").and_then(|value| value.parse().ok()),
        fps: flag(args, "--fps").and_then(|value| value.parse().ok()),
        alpha: !args.iter().any(|arg| arg == "--opaque"),
        source_dir: Path::new(comp_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default(),
        ..BakeRequest::default()
    };
    let started = std::time::Instant::now();
    let baked = geneva
        .bake(&comp, &request, &dir)
        .map_err(|error| error.to_string())?;
    let seconds = started.elapsed().as_secs_f64();
    // `--encode out.mp4`: the timeline the bake staged is rendered once
    // more with its encode instruction switched to a video codec, straight
    // to a file the editor's timeline plays like any other footage. The
    // codec is the extension's: `.webm` asks Chromium for VP9, `.mov` for
    // ProRes 4444, and anything else for the H.264 every player reads.
    let mut notes: Vec<String> = Vec::new();
    let file = match flag(args, "--encode") {
        Some(target) => {
            let crf: u8 = flag(args, "--crf")
                .and_then(|value| value.parse().ok())
                .unwrap_or(request.crf);
            let out = PathBuf::from(target);
            let out = if out.is_absolute() {
                out
            } else {
                std::env::current_dir().unwrap_or_default().join(out)
            };
            if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            let (container, codec, profile) = match out.extension().and_then(|ext| ext.to_str()) {
                Some(ext) if ext.eq_ignore_ascii_case("webm") => ("webm", "vp9", None),
                Some(ext) if ext.eq_ignore_ascii_case("mov") => ("mov", "prores", Some("4444")),
                _ => ("mp4", "h264", None),
            };
            let timeline = dir.join("timeline.json");
            let text = std::fs::read_to_string(&timeline)
                .map_err(|error| format!("{}: {error}", timeline.display()))?;
            let mut document: serde_json::Value = serde_json::from_str(&text)
                .map_err(|error| format!("{}: {error}", timeline.display()))?;
            let mut video = serde_json::Map::new();
            video.insert("codec".to_string(), json!(codec));
            match profile {
                // ProRes quality is the profile; a crf is not a thing there.
                Some(profile) => {
                    video.insert("profile".to_string(), json!(profile));
                }
                None => {
                    video.insert("crf".to_string(), json!(crf));
                }
            }
            document["output"]["encode"] = json!({
                "container": container,
                "video": video,
            });
            std::fs::write(
                &timeline,
                serde_json::to_string_pretty(&document).map_err(|error| {
                    format!("the staged timeline could not be written: {error}")
                })?,
            )
            .map_err(|error| format!("{}: {error}", timeline.display()))?;
            let render: Vec<String> = vec![
                "--format".into(),
                "json".into(),
                "render".into(),
                "timeline.json".into(),
                "-o".into(),
                out.display().to_string(),
            ];
            geneva
                .run_in(&dir, &render)
                .map_err(|error| error.to_string())?;
            // A render that says yes and leaves nothing is a bug in the
            // chain, not a file: the reply says so instead of a path.
            if !out.is_file() {
                return Err(format!(
                    "geneva reported success but {} was not written",
                    out.display()
                ));
            }
            // The honest note every overlay comp earns: the sidecar's video
            // codecs are 4:2:0 or 4:4:4 with no alpha channel, and only the
            // PNG sequence keeps what a transparent background meant.
            if comp.background.a < 1.0 {
                notes.push(format!(
                    "this comp has a transparent background; {codec} cannot carry alpha, so the encoded file is opaque where the comp was not - the PNG sequence in the bake keeps it"
                ));
            }
            Some(out.display().to_string())
        }
        None => None,
    };
    let mut reply = json!({
        "ok": true,
        "frames": baked.frames,
        "width": baked.width,
        "height": baked.height,
        "fps": baked.fps,
        "alpha": baked.alpha,
        "engine": baked.engine.as_str(),
        "engine_version": baked.engine_version,
        "hash": format!("{:016x}", baked.hash),
        "dir": baked.dir.display().to_string(),
        "seconds": seconds,
        "frames_per_second": baked.frames as f64 / seconds.max(1e-9),
    });
    if let Some(file) = file {
        reply["file"] = json!(file);
    }
    if !notes.is_empty() {
        reply["notes"] = json!(notes);
    }
    Ok(reply)
}

/// The value after `name`, when it is present.
fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|at| args.get(at + 1))
        .cloned()
}
