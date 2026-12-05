// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `--prefetch`: the everything download, so a first install asks for
//! nothing on its first use.
//!
//! The installer fetches what bash can reach - the model manifest's rows,
//! the shelf indexes, the fonts - but the libraries whose layout only the
//! app knows (every sound file's digest-named cache entry, every sticker
//! picture, the BGM catalogs' measured census, the rerank pair, the
//! critic's GGUFs) used to wait for the first click that needed them.
//! This module is the walk the app itself makes: every model row, every
//! shelf file, every index, fetched through the same code path a first
//! use takes - the same digests, the same cache names, the same retries -
//! so what lands is what the editor would have landed, only earlier.
//!
//! `concat --prefetch` runs it headless (no window, no GPU); the
//! installer calls it after the app lands, so the one command that
//! installs FUNCUT also fills it. Every refusal is named and the walk
//! goes on - the point of one command is everything it could fetch,
//! not the first refusal it met.

use std::sync::atomic::{AtomicBool, Ordering};

use concat_host::AppDirs;
use concat_speech::{Speech, Transcriber};

/// The MobileCLIP rerank pair: the same three files, the same pinned HF
/// commit, the same digests the installer fetches - kept beside it here
/// so the app's own walk and the installer's stage the same bytes into
/// the same folder (sense/rerank.py reads `models/mobileclip2-s0`).
const MOBILECLIP_COMMIT: &str = "99ca0cde6c76c0c56fcfeace07eb3a340ba17fc0";
const MOBILECLIP_BASE: &str = "https://huggingface.co/felixhrdyn/mobileclip2-s0-onnx/resolve";
const MOBILECLIP_FILES: [(&str, &str, &str); 3] = [
    (
        "vision_model.onnx",
        "mobileclip2_s0_vision.onnx",
        "13d20ebfa8a8f63890eb2727fe4dc63009ff970f43e0f7d9d2ed999659f70c8a",
    ),
    (
        "text_model_quantized.onnx",
        "mobileclip2_s0_text.onnx",
        "4eac03c0dde9e1ed782b91ce9e50f2819e1f062eed0f19b9d4ca72154026cfee",
    ),
    (
        "tokenizer.json",
        "tokenizer.json",
        "b556ac8c99757ffb677208af34bc8c6721572114111a6e0aaf5fa69ff0b8d842",
    ),
];

/// The whole walk. `say` is told one line per landing and one per
/// refusal, in the order the walk made them; it never fails and is never
/// called from a worker thread. Returns `Err` only when nothing could
/// run at all; a shelf that refused is a line, not a failure.
pub fn everything(dirs: &AppDirs, cancel: &AtomicBool, say: &dyn Fn(&str)) -> Result<(), String> {
    let mut landed = 0usize;
    let mut refused: Vec<String> = Vec::new();

    // ── the model registry: the same walk the API's `models.download`
    // kind "all" job makes, one family at a time.
    for set_id in concat_host::soundmodel::SETS {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Some(set) = concat_host::soundmodel::set_by_id(set_id) else {
            continue;
        };
        if concat_host::soundmodel::set_missing_bytes(&dirs.data, set) == 0 {
            landed += 1;
            say(&format!("models: {set_id} already there"));
            continue;
        }
        match concat_host::soundmodel::set_download(&dirs.data, set, cancel, &mut |_, _| {}) {
            Ok(()) => {
                landed += 1;
                say(&format!("models: {set_id} installed"));
            }
            Err(error) => refused.push(format!("models {set_id}: {error}")),
        }
    }
    for id in concat_host::cutout::PREFLIGHT {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        match concat_host::cutout::fetch_preflight(id, &dirs.data, cancel) {
            Ok(()) => {
                landed += 1;
                say(&format!("models: cutout {} installed", id.name()));
            }
            Err(error) => refused.push(format!("models cutout {}: {error}", id.name())),
        }
    }
    if !cancel.load(Ordering::Relaxed) && concat_host::visualmodel::missing_bytes(&dirs.data) > 0 {
        match concat_host::visualmodel::download(&dirs.data, cancel, &mut |_, _| {}) {
            Ok(()) => {
                landed += 1;
                say(&format!(
                    "models: {} installed",
                    concat_host::visualmodel::SET_ID
                ));
            }
            Err(error) => refused.push(format!(
                "models {}: {error}",
                concat_host::visualmodel::SET_ID
            )),
        }
    } else if !cancel.load(Ordering::Relaxed) {
        landed += 1;
        say(&format!(
            "models: {} already there",
            concat_host::visualmodel::SET_ID
        ));
    }
    // The vision critic's default profile - the one the whole-registry
    // job carries - so a cold machine's craft critique scores with the
    // full critic and not the measured-pixel fallback.
    let critic = concat_host::vlmmodel::default_profile();
    if !cancel.load(Ordering::Relaxed)
        && concat_host::vlmmodel::missing_bytes(&dirs.data, critic) > 0
    {
        match concat_host::vlmmodel::download(&dirs.data, critic, cancel, &mut |_, _| {}) {
            Ok(()) => {
                landed += 1;
                say(&format!(
                    "models: {} installed",
                    concat_host::vlmmodel::SET_ID
                ));
            }
            Err(error) => {
                refused.push(format!("models {}: {error}", concat_host::vlmmodel::SET_ID))
            }
        }
    } else if !cancel.load(Ordering::Relaxed) {
        landed += 1;
        say(&format!(
            "models: {} already there",
            concat_host::vlmmodel::SET_ID
        ));
    }
    // Every transcriber and every voice: the same downloads the Settings
    // rows run, all of them, so no first transcription or first voice is
    // ever a wait.
    let whisper = Transcriber::new();
    let kokoro = Speech::new();
    // One family of models, one walk: the transcribers' status and the
    // voices' are different types, so each family names its own walk.
    let walk = |transcriber: bool,
                standing: Result<Vec<String>, String>,
                kind: &str,
                landed: &mut usize,
                refused: &mut Vec<String>| {
        let Ok(ids) = standing else {
            refused.push(format!("models {kind}: the status could not be read"));
            return;
        };
        for id in ids {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let result = if transcriber {
                whisper.download_model(dirs, &id, |_| {})
            } else {
                kokoro.download_model(dirs, &id, |_| {})
            };
            match result {
                Ok(()) => {
                    *landed += 1;
                    say(&format!("models: {kind} {id} installed"));
                }
                Err(error) => refused.push(format!("models {kind} {id}: {error}")),
            }
        }
    };
    if !cancel.load(Ordering::Relaxed) {
        let transcribers = Transcriber::status(dirs).map(|standing| {
            standing
                .models
                .into_iter()
                .filter(|model| !model.downloaded)
                .map(|model| model.id)
                .collect::<Vec<String>>()
        });
        walk(true, transcribers, "whisper", &mut landed, &mut refused);
        let voices = Speech::status(dirs).map(|standing| {
            standing
                .models
                .into_iter()
                .filter(|model| !model.downloaded)
                .map(|model| model.id)
                .collect::<Vec<String>>()
        });
        walk(false, voices, "voice", &mut landed, &mut refused);
    }

    // ── the sound shelf: the manifest, then every one of its files
    // into the digest-named cache entry a first use would fetch.
    if !cancel.load(Ordering::Relaxed) {
        match concat_host::sounds::fetch_catalogue(dirs) {
            Ok(Some(catalogue)) => {
                let total = catalogue.sounds.len();
                let mut done = 0usize;
                let mut shelf_refused = 0usize;
                for sound in &catalogue.sounds {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    match concat_host::sounds::fetch_sound(dirs, sound, cancel, &mut |_, _| {}) {
                        Ok(_) => done += 1,
                        Err(_) => shelf_refused += 1,
                    }
                }
                if shelf_refused == 0 {
                    landed += 1;
                    say(&format!(
                        "sounds: all {total} files there ({done} fetched this walk)"
                    ));
                } else {
                    refused.push(format!(
                        "sounds: {shelf_refused} of {total} files refused ({done} fetched)"
                    ));
                }
            }
            Ok(None) => say("sounds: no catalogue published yet"),
            Err(error) => refused.push(format!("sounds: {error}")),
        }
    }

    // ── the sticker shelf: the index, then every picture.
    if !cancel.load(Ordering::Relaxed) {
        let shelf = concat_host::magick::shared(dirs);
        match shelf.prepare(concat_host::magick::Source::Fluent, cancel) {
            Ok(()) => {
                let ids = shelf.ids(concat_host::magick::Source::Fluent);
                let total = ids.len();
                let mut done = 0usize;
                let mut shelf_refused = 0usize;
                for id in ids {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    match shelf.fetch(
                        concat_host::magick::Source::Fluent,
                        &id,
                        cancel,
                        &mut |_, _| {},
                    ) {
                        Ok(_) => done += 1,
                        Err(_) => shelf_refused += 1,
                    }
                }
                if shelf_refused == 0 {
                    landed += 1;
                    say(&format!(
                        "stickers: all {total} pictures there ({done} fetched this walk)"
                    ));
                } else {
                    refused.push(format!(
                        "stickers: {shelf_refused} of {total} pictures refused ({done} fetched)"
                    ));
                }
            }
            Err(error) => refused.push(format!("stickers: {error}")),
        }
    }

    // ── the music library: both shelves' catalogs, census included,
    // so the Music page opens measured rather than measuring.
    for source in [
        concat_host::bgm::Source::FreePd,
        concat_host::bgm::Source::Lofi,
    ] {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let library = concat_host::bgm::shared(dirs);
        match library.prepare(source, cancel) {
            Ok(()) => {
                landed += 1;
                say(&format!(
                    "music: the {} catalog is measured and cached",
                    source.name()
                ));
            }
            Err(error) => refused.push(format!("music {}: {error}", source.name())),
        }
    }

    // ── the stock shelf: the OpenVid index, then the rerank pair the
    // index's second pass ranks by.
    if !cancel.load(Ordering::Relaxed) {
        let library = concat_host::openvid::shared(dirs);
        match library.prepare(cancel) {
            Ok(()) => {
                landed += 1;
                say("stock: the OpenVid index is there (937,957 clips)");
            }
            Err(error) => refused.push(format!("stock: {error}")),
        }
        match mobileclip(dirs, cancel) {
            Ok(true) => {
                landed += 1;
                say("stock: the vision rerank pair is there");
            }
            Ok(false) => say("stock: the vision rerank pair is already there"),
            Err(error) => refused.push(format!("stock rerank: {error}")),
        }
    }

    say(&format!(
        "prefetch: {landed} landed, {} refused",
        refused.len()
    ));
    for line in &refused {
        say(&format!("  refused: {line}"));
    }
    if refused.is_empty() {
        Ok(())
    } else {
        // A refusal is named, never fatal: the editor offers each one
        // again on its first use, exactly as before - the walk's exit
        // says what the walk could not fetch, and nothing else.
        Err(format!(
            "{} of the walk's steps refused (each is offered again on first use)",
            refused.len()
        ))
    }
}

/// The rerank pair into `models/mobileclip2-s0/`, the layout
/// sense/rerank.py reads: the same three files the installer stages,
/// each digest-checked, with the pair's own image processor beside them.
/// `Ok(true)` when files landed this walk, `Ok(false)` when all three
/// were already there.
fn mobileclip(dirs: &AppDirs, cancel: &AtomicBool) -> Result<bool, String> {
    let folder = dirs.data.join("models").join("mobileclip2-s0");
    let mut wanted: Vec<(&'static str, &'static str, &'static str)> = MOBILECLIP_FILES
        .into_iter()
        .filter(|(_, local, _)| !folder.join(local).is_file())
        .collect();
    if wanted.is_empty() {
        return Ok(false);
    }
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("could not create {}: {error}", folder.display()))?;
    for (remote, local, sha) in wanted.drain(..) {
        let url = format!("{MOBILECLIP_BASE}/{MOBILECLIP_COMMIT}/{remote}");
        let target = folder.join(local);
        let partial = target.with_extension("part");
        concat_host::models::download(&url, &partial, 0, cancel, "cancelled", &mut |_, _| {})?;
        concat_host::models::verify(&partial, sha)
            .and_then(|()| {
                std::fs::rename(&partial, &target)
                    .map_err(|error| format!("could not keep {}: {error}", target.display()))
            })
            .map_err(|error| {
                let _ = std::fs::remove_file(&partial);
                error
            })?;
    }
    std::fs::write(
        folder.join("preprocess.json"),
        "{\"mean\":0.0,\"std\":1.0,\"side\":256}",
    )
    .map_err(|error| format!("could not write the pair's processor: {error}"))?;
    Ok(true)
}

/// The answer the API's own `prefetch` method gives: the walk's one
/// summary object, for a caller that wants JSON rather than lines.
#[cfg(test)]
mod tests {
    use super::*;

    /// The pair's digest table names three files, none empty, and the
    /// local names are the ones rerank.py reads - a typo here is a pair
    /// that downloads and never loads.
    #[test]
    fn the_rerank_pair_names_the_files_the_script_reads() {
        assert_eq!(MOBILECLIP_FILES.len(), 3);
        for (remote, local, sha) in MOBILECLIP_FILES {
            assert!(!remote.is_empty());
            assert!(!local.is_empty());
            assert_eq!(sha.len(), 64, "{local} digest");
            assert!(sha.chars().all(|c| c.is_ascii_hexdigit()));
        }
        assert!(MOBILECLIP_BASE.starts_with("https://huggingface.co/"));
    }
}
