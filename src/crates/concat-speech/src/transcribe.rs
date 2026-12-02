// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Whisper transcription: audio in, timed caption segments out.
//!
//! whisper.cpp runs in-process through `whisper-rs`, the way Kokoro runs
//! through sherpa-onnx: no binary to ship or find, and cancellation is a
//! callback returning `true`. On macOS the Metal build is used, so the
//! encoder runs on the GPU.
//!
//! Two pieces:
//!
//! 1. **Models.** Downloaded on demand from Hugging Face into the app data
//!    folder as plain `.bin` files, streamed with progress, written to a
//!    `.part` and renamed - a torn download must never look usable. A loaded
//!    model is cached until another is asked for, because loading one takes
//!    seconds.
//! 2. **Transcription.** The engine's audio decoder hands over the clip's
//!    window as 16 kHz mono floats - the input whisper wants - and the
//!    segments come back relative to the window.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use concat_host::{AppDirs, SingleFlight};
use concat_media::{AudioDecoder, AudioOptions, SampleFormat};
use serde::{Deserialize, Serialize};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams,
};

use crate::{DownloadProgress, JobStage};

/// One downloadable Whisper model. Sizes are approximate, for progress bars
/// when the server declines to send a Content-Length.
struct KnownModel {
    id: &'static str,
    label: &'static str,
    /// One line for the settings row: what this size trades away.
    blurb: &'static str,
    approx_bytes: u64,
    /// What the finished file must hash to; a download with nothing to
    /// check against is refused. See [`concat_host::models`].
    sha256: &'static str,
    english_only: bool,
}

/// The models the settings panel offers, fastest first.
///
/// All from the official `ggerganov/whisper.cpp` conversions. Nothing bigger
/// than `small`: `medium` is 1.5 GB and minutes-per-minute on CPU, which is
/// the opposite of what this feature is for.
const KNOWN_MODELS: &[KnownModel] = &[
    KnownModel {
        id: "tiny.en",
        label: "Tiny (English)",
        blurb: "Fastest draft. Rough on names and punctuation.",
        approx_bytes: 77_704_715,
        sha256: "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f",
        english_only: true,
    },
    KnownModel {
        id: "tiny",
        label: "Tiny (Multilingual)",
        blurb: "Fastest draft, any language.",
        approx_bytes: 77_691_713,
        sha256: "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21",
        english_only: false,
    },
    KnownModel {
        id: "base.en",
        label: "Base (English)",
        blurb: "The sweet spot: solid captions at ~10x realtime.",
        approx_bytes: 147_964_211,
        sha256: "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002",
        english_only: true,
    },
    KnownModel {
        id: "base",
        label: "Base (Multilingual)",
        blurb: "Solid captions, any language.",
        approx_bytes: 147_951_465,
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        english_only: false,
    },
    KnownModel {
        id: "small.en",
        label: "Small (English)",
        blurb: "Noticeably better wording; a few times slower.",
        approx_bytes: 487_614_201,
        sha256: "c6138d6d58ecc8322097e0f987c32f1be8bb0a18532a3f88f734d1bbf9c41e5d",
        english_only: true,
    },
    KnownModel {
        id: "small",
        label: "Small (Multilingual)",
        blurb: "Best quality offered, any language.",
        approx_bytes: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        english_only: false,
    },
];

fn known(id: &str) -> Option<&'static KnownModel> {
    KNOWN_MODELS.iter().find(|model| model.id == id)
}

/// Whether a model can only hear English. Whisper names those with an
/// `.en` suffix, and they cannot refuse non-English audio - they
/// transliterate it, which is the failure this is here to catch before
/// the words are spent on captions.
pub fn is_english_only(model_id: &str) -> bool {
    known(model_id).map_or_else(|| model_id.ends_with(".en"), |model| model.english_only)
}

/// The same size model with every language, for an English-only id:
/// `base.en` -> `base`, `small.en` -> `small`. `None` when the id is not
/// one of the library's English-only models.
pub fn multilingual_model(model_id: &str) -> Option<&'static str> {
    known(model_id)
        .filter(|model| model.english_only)
        .and_then(|model| known(model.id.trim_end_matches(".en")))
        .map(|model| model.id)
}

/// The file a model arrives as, and what it is called on the mirror.
fn model_archive(id: &str) -> String {
    format!("ggml-{id}.bin")
}

/// The whisper.cpp commit the table's digests were taken at: what the
/// fallback fetches is pinned to it, so `main` moving on changes nothing.
const UPSTREAM_COMMIT: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";

/// Where the mirror was filled from, and the second place a download tries.
fn model_upstream(id: &str) -> String {
    format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/{UPSTREAM_COMMIT}/ggml-{id}.bin")
}

/// Where downloaded models live: `<app data>/whisper-models/ggml-<id>.bin`.
fn models_dir(dirs: &AppDirs) -> Result<PathBuf, String> {
    let dir = dirs.data.join("whisper-models");
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
    Ok(dir)
}

/// whisper's abort callback: `user_data` is the run's cancel flag, and a
/// true here stops the computation where it stands. See `transcribe`.
unsafe extern "C" fn abort_when_set(user_data: *mut std::ffi::c_void) -> bool {
    // SAFETY: the caller passed `Arc::as_ptr` of an `AtomicBool` it keeps
    // alive for as long as whisper may call this.
    unsafe { (*(user_data as *const AtomicBool)).load(Ordering::Relaxed) }
}

/// Makes sure whisper has a CPU to run on, and names that CPU.
///
/// A build linked whisper statically - every one but the x86_64 Windows and
/// Linux bundles - has its CPU backend from the start. Those two link it as
/// shared libraries, with the kernels in one module per x86_64 generation
/// (ggml-cpu-sandybridge, -haswell, -icelake, ...), and ggml registers
/// nothing until it is told where to look: it then scores every module it
/// finds against the CPU and loads the best one. That is how the same
/// bundle runs AVX2, FMA and F16C on a Haswell or a Ryzen - eight times as
/// fast as the AVX-only build on a Ryzen 5 2600 (#388) - and still runs on
/// a Sandy Bridge (#193, #318).
///
/// The modules are beside the program on Windows and in its lib/ folder on
/// Linux; a `cargo test` binary is one folder further down, in deps/.
/// Only those folders are searched - not the working directory, which ggml
/// would otherwise also look in. ggml logs which module it chose.
///
/// Called once per process; later calls answer from the first.
pub fn cpu_backend() -> Result<String, String> {
    use whisper_rs::whisper_rs_sys as sys;

    fn cpu() -> Option<String> {
        // SAFETY: a lookup in ggml's registry of devices, which ggml
        // guards itself; the description is a C string ggml owns for the
        // life of the process.
        unsafe {
            let device = sys::ggml_backend_dev_by_type(
                sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_CPU,
            );
            if device.is_null() {
                return None;
            }
            let description = sys::ggml_backend_dev_description(device);
            Some(if description.is_null() {
                "CPU".to_owned()
            } else {
                std::ffi::CStr::from_ptr(description)
                    .to_string_lossy()
                    .into_owned()
            })
        }
    }

    static LOADED: std::sync::OnceLock<Result<String, String>> = std::sync::OnceLock::new();
    LOADED
        .get_or_init(|| {
            if let Some(cpu) = cpu() {
                return Ok(cpu);
            }
            let program = std::env::current_exe()
                .map_err(|error| format!("could not find the program's folder: {error}"))?;
            let beside = program.parent().unwrap_or(std::path::Path::new("."));
            let mut folders = vec![beside.to_path_buf(), beside.join("lib")];
            if beside.file_name().is_some_and(|name| name == "deps")
                && let Some(profile) = beside.parent()
            {
                folders.push(profile.to_path_buf());
            }
            for folder in &folders {
                // ggml reads the path as UTF-8 on every platform.
                let Some(text) = folder.to_str() else {
                    continue;
                };
                let Ok(path) = std::ffi::CString::new(text) else {
                    continue;
                };
                // SAFETY: a NUL-terminated path that outlives the call.
                unsafe { sys::ggml_backend_load_all_from_path(path.as_ptr()) };
                if let Some(cpu) = cpu() {
                    log::info!(
                        "whisper: CPU kernels loaded from {}: {cpu}",
                        folder.display()
                    );
                    return Ok(cpu);
                }
            }
            Err(format!(
                "whisper's CPU kernels (ggml-cpu-*) are missing from {} - reinstall Concat",
                folders[0].display()
            ))
        })
        .clone()
}

fn model_file(dirs: &AppDirs, id: &str) -> Result<PathBuf, String> {
    // Ids come from our own table; anything else is a bug, not input.
    known(id).ok_or_else(|| format!("unknown model {id:?}"))?;
    Ok(models_dir(dirs)?.join(format!("ggml-{id}.bin")))
}

/// Silero VAD v6.2.0 in whisper.cpp's format, from ggml-org/whisper-vad
/// (MIT; sha256 2aa269b7...6987). It tells whisper where the speech is, so
/// whisper hears only that and times each caption from where its words
/// begin. Without it a caption started where the one before had ended:
/// the silence between them went to the next line, which came up seconds
/// before anyone spoke (#438). Under a megabyte, so it ships inside the
/// app rather than as a second download.
const VAD_MODEL: &[u8] = include_bytes!("../assets/ggml-silero-v6.2.0.bin");

/// The spans of `samples` (16 kHz mono) that are speech, in seconds, by
/// Silero VAD. Empty when the model cannot be had or will not run: the
/// captions then keep whisper's own times, as they always did.
fn speech_spans(dirs: &AppDirs, samples: &[f32], threads: usize) -> Vec<(f64, f64)> {
    let spans = vad_model(dirs).and_then(|path| {
        let path = path
            .to_str()
            .ok_or_else(|| format!("{} is not a path whisper can open", path.display()))?
            .to_owned();
        let mut context_params = WhisperVadContextParams::new();
        context_params.set_n_threads(threads as i32);
        context_params.set_use_gpu(false);
        let mut context = WhisperVadContext::new(&path, context_params)
            .map_err(|error| format!("could not load {path}: {error}"))?;
        let segments = context
            .segments_from_samples(WhisperVadParams::new(), samples)
            .map_err(|error| format!("voice detection failed: {error}"))?;
        // Centiseconds, like whisper's own timestamps.
        Ok(segments
            .map(|span| (f64::from(span.start) / 100.0, f64::from(span.end) / 100.0))
            .collect())
    });
    spans.unwrap_or_else(|error: String| {
        log::warn!("transcribe: captions keep whisper's times: {error}");
        Vec::new()
    })
}

/// A caption's span drawn in to the speech it covers. Whisper starts a
/// caption where the one before it ended, so the silence between two lines
/// went to the second, which came up seconds before it was said (#438); the
/// voice detector knows where the words begin and end. A caption over no
/// detected speech - a whisper too quiet for the detector, say - keeps the
/// times whisper gave it.
fn on_speech(start: f64, end: f64, speech: &[(f64, f64)]) -> (f64, f64) {
    let mut covered = speech
        .iter()
        .filter(|(from, to)| *from < end && *to > start);
    let Some(&(first, mut last)) = covered.next() else {
        return (start, end);
    };
    if let Some(&(_, to)) = covered.next_back() {
        last = to;
    }
    (start.max(first), end.min(last))
}

/// How far the voice detector may draw a caption's span in before the
/// read counts as trimmed (A3-10, FUNCUT audit #3). Whisper starts a
/// caption where the one before it ended, so `on_speech` pulling the
/// silence out is its whole job - but a clamp past this bar compresses
/// the word timings too, and a caption straddling two VAD spans is
/// clamped from both sides. The words-verify's tolerance accounts for
/// it through the transcript's `vadTrimmed` flag; under the bar the
/// compression is whisper's own timestamp noise.
const VAD_TRIM_SECS: f64 = 0.2;

/// Whether the VAD's clamp moved a caption's span far enough to matter
/// (A3-10): either edge drawn in by more than [`VAD_TRIM_SECS`]. The
/// clamp only ever shrinks a span - a caption over no detected speech
/// keeps whisper's times - so a `false` here is either no clamp or a
/// small one, never a stretch.
fn span_trimmed(raw_start: f64, raw_end: f64, start: f64, end: f64) -> bool {
    start - raw_start > VAD_TRIM_SECS || raw_end - end > VAD_TRIM_SECS
}

/// The VAD model as a file whisper can open, written beside the
/// transcription models the first time it is wanted.
fn vad_model(dirs: &AppDirs) -> Result<PathBuf, String> {
    let path = models_dir(dirs)?.join("ggml-silero-v6.2.0.bin");
    let whole = std::fs::metadata(&path).is_ok_and(|meta| meta.len() == VAD_MODEL.len() as u64);
    if !whole {
        let part = path.with_extension("part");
        std::fs::write(&part, VAD_MODEL)
            .and_then(|()| std::fs::rename(&part, &path))
            .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    }
    Ok(path)
}

/// One model, as the settings panel shows it.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    /// The model id, e.g. "base.en".
    pub id: String,
    /// Display name.
    pub label: String,
    /// One line on what this size trades away.
    pub blurb: String,
    /// Whether the model only understands English.
    pub english_only: bool,
    /// Approximate download size in bytes, for display.
    pub size_bytes: u64,
    /// Whether the file is on disk.
    pub downloaded: bool,
}

/// What the settings panel shows.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranscriberStatus {
    /// Where models are stored, so the settings panel can say so.
    pub models_dir: String,
    /// Every model the panel offers.
    pub models: Vec<ModelStatus>,
}

/// One caption, in seconds relative to the transcribed window's start.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    /// Seconds from the window's start.
    pub start: f64,
    /// Seconds from the window's start.
    pub end: f64,
    /// What was said.
    pub text: String,
    /// The same words, measured one by one: whisper's token timestamps
    /// grouped into words, clamped to the segment's own span. This is
    /// what `captions_animate` needs - segment times with per-word
    /// estimates interpolated from them are not timing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
    /// The segment's own recognition confidence, 0..=1: the mean of its
    /// words' token probabilities over ALL its words - a word the engine
    /// reported no probability for counts at 0.5 (A3-15, FUNCUT audit
    /// #3). Absent only when the segment has no words at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
    /// True when more than a fifth of the segment's words reported no
    /// token probability, so `confidence` counts them at the 0.5 middle
    /// rather than whisper's own answer (A3-15, FUNCUT audit #3): a
    /// caller spending the confidence as certainty wants to know when
    /// most of the mean is the filler's honest middle. Absent (false)
    /// when enough words reported.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub low_reported: bool,
}

/// One word, measured from the tokens it was made of.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    /// Seconds from the window's start.
    pub start: f64,
    /// Seconds from the window's start.
    pub end: f64,
    /// The word itself, without the leading space that began it.
    pub text: String,
    /// How sure whisper was of this word, 0..=1: the mean probability of
    /// the tokens it was grouped from. Absent when the engine reported no
    /// token probabilities. This is the reading an uncertain-word gate
    /// spends; a word is not made true by being transcribed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
}

/// One transcription's whole answer: the timed words, and the language the
/// multilingual model heard when it detected one.
#[derive(Clone, Debug, PartialEq)]
pub struct Transcription {
    /// The timed segments, relative to the transcribed window's start.
    pub segments: Vec<Segment>,
    /// The language whisper detected, as an ISO code, when the model is
    /// multilingual; `None` for an English-only model or a failed
    /// detection. A Bengali take read by `base.en` comes back with Latin
    /// transliteration, so this field is what lets a caller notice that
    /// the model and the audio disagreed.
    pub language: Option<String>,
    /// Whether the voice detector drew any kept caption's span in by more
    /// than [`VAD_TRIM_SECS`], compressing the word timings the captions,
    /// the emphasis and any alignment all inherit (A3-10, FUNCUT audit
    /// #3). The clamp is the fix for captions that started where the
    /// previous one ended (#438), but a take whose VAD disagreed with
    /// whisper's own timing sense silently moved every word under it; the
    /// words-verify reads this flag to widen its tolerance for exactly
    /// those transcripts instead of false-failing a good edit.
    pub vad_trimmed: bool,
}

/// What to transcribe.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeRequest {
    /// The media file to transcribe.
    pub path: String,
    /// Which of the file's audio streams, by index; `None` is the first -
    /// the same choice the clip's playback makes, so the words come from
    /// the track that is heard.
    pub audio_stream: Option<u32>,
    /// Seconds into the file where the clip's source window begins.
    pub source_start: f64,
    /// How much source the clip covers, in seconds (`duration * speed`).
    pub window: f64,
    /// Which model to use, e.g. "base.en".
    pub model_id: String,
}

/// Normalizes a caller's language hint to Whisper's ISO language code.
/// English-only models always run English and refuse an explicit other
/// language instead of quietly pretending to honor it.
fn whisper_language(multilingual: bool, hint: Option<&str>) -> Result<String, String> {
    let hint = hint.map(str::trim).filter(|hint| !hint.is_empty());
    if !multilingual {
        if let Some(hint) = hint {
            let primary = hint.split(['-', '_']).next().unwrap_or(hint);
            if !hint.eq_ignore_ascii_case("auto") && !primary.eq_ignore_ascii_case("en") {
                return Err(format!(
                    "model is English-only; choose a multilingual Whisper model for `{hint}`"
                ));
            }
        }
        return Ok("en".to_owned());
    }
    let Some(hint) = hint else {
        return Ok("auto".to_owned());
    };
    if hint.eq_ignore_ascii_case("auto") {
        return Ok("auto".to_owned());
    }
    if hint.contains('\0') {
        return Err("language hint must be an ISO language code, not contain NUL".to_owned());
    }
    let code = hint
        .split(['-', '_'])
        .next()
        .unwrap_or(hint)
        .to_ascii_lowercase();
    if code.is_empty() || whisper_rs::get_lang_id(&code).is_none() {
        return Err(format!(
            "unknown Whisper language hint `{hint}`; use an ISO language code or `auto`"
        ));
    }
    Ok(code)
}

/// The initial prompt, as whisper takes it: a glossary of the proper nouns
/// and jargon a take uses, handed to the model before the first window so
/// the spelling the opening words establish is the one the whole run
/// keeps. A null byte is refused rather than passed on - whisper's own
/// setter panics on one, and a refusal naming the byte is the honest door -
/// and an empty prompt is no prompt, the cold start the caller did not
/// name.
fn whisper_prompt(prompt: Option<&str>) -> Result<Option<&str>, String> {
    let Some(prompt) = prompt.map(str::trim).filter(|prompt| !prompt.is_empty()) else {
        return Ok(None);
    };
    if prompt.contains('\0') {
        return Err("initial prompt must be words, not contain NUL".to_owned());
    }
    Ok(Some(prompt))
}

#[cfg(test)]
mod language_hint_tests {
    use super::{whisper_language, whisper_prompt};

    #[test]
    fn multilingual_models_receive_normalized_language_hints() {
        assert_eq!(whisper_language(true, None).unwrap(), "auto");
        assert_eq!(whisper_language(true, Some(" AUTO ")).unwrap(), "auto");
        assert_eq!(whisper_language(true, Some("fr-FR")).unwrap(), "fr");
        assert_eq!(whisper_language(true, Some("EN_us")).unwrap(), "en");
        assert!(whisper_language(true, Some("zz")).is_err());
        assert!(whisper_language(true, Some("fr\0")).is_err());
    }

    #[test]
    fn english_only_models_refuse_hints_they_cannot_honor() {
        assert_eq!(whisper_language(false, None).unwrap(), "en");
        assert_eq!(whisper_language(false, Some("en-US")).unwrap(), "en");
        assert_eq!(whisper_language(false, Some("auto")).unwrap(), "en");
        assert!(
            whisper_language(false, Some("fr"))
                .unwrap_err()
                .contains("English-only")
        );
    }

    #[test]
    fn a_glossary_prompt_is_trimmed_and_a_nul_is_refused() {
        assert_eq!(whisper_prompt(None).unwrap(), None);
        assert_eq!(whisper_prompt(Some("  ")).unwrap(), None);
        assert_eq!(
            whisper_prompt(Some("  FUNCUT, Kokoro, oximedia  ")).unwrap(),
            Some("FUNCUT, Kokoro, oximedia")
        );
        assert!(whisper_prompt(Some("FUNCUT\0")).is_err());
    }
}

struct LoadedModel {
    id: String,
    context: WhisperContext,
}

/// The transcriber: the one transcription and the one model download that
/// can run at a time, and the model kept loaded between runs.
pub struct Transcriber {
    gate: Arc<SingleFlight>,
    downloads: Arc<SingleFlight>,
    /// Held for the whole transcription, which is what lets
    /// [`Transcriber::delete_model`] refuse to delete a model mid-use.
    model: Mutex<Option<LoadedModel>>,
}

impl Default for Transcriber {
    fn default() -> Self {
        Self::new()
    }
}

impl Transcriber {
    /// An idle transcriber, loading nothing until asked to transcribe.
    pub fn new() -> Self {
        Self {
            gate: Arc::new(SingleFlight::new()),
            downloads: Arc::new(SingleFlight::new()),
            model: Mutex::new(None),
        }
    }

    /// Per-model state, for the settings panel.
    pub fn status(dirs: &AppDirs) -> Result<TranscriberStatus, String> {
        let dir = models_dir(dirs)?;
        Ok(TranscriberStatus {
            models_dir: dir.to_string_lossy().into_owned(),
            models: KNOWN_MODELS
                .iter()
                .map(|model| ModelStatus {
                    id: model.id.to_owned(),
                    label: model.label.to_owned(),
                    blurb: model.blurb.to_owned(),
                    english_only: model.english_only,
                    size_bytes: model.approx_bytes,
                    downloaded: dir.join(format!("ggml-{}.bin", model.id)).is_file(),
                })
                .collect(),
        })
    }

    /// Streams one model from Concat's mirror into the models folder. Blocks
    /// for the whole download: run it on its own thread.
    ///
    /// Written to `<file>.part` and renamed at the end: a download killed
    /// halfway must never be mistaken for a model, because whisper would fail
    /// on it with a message that blames the model rather than the download.
    pub fn download_model(
        &self,
        dirs: &AppDirs,
        id: &str,
        mut progress: impl FnMut(DownloadProgress),
    ) -> Result<(), String> {
        let job = self.downloads.begin("model download")?;
        let destination = model_file(dirs, id)?;
        if destination.is_file() {
            return Ok(());
        }
        let estimate = known(id).map(|model| model.approx_bytes).unwrap_or(0);
        let partial = destination.with_extension("bin.part");
        let (received, total) = crate::fetch_model(
            &model_archive(id),
            &model_upstream(id),
            &partial,
            id,
            estimate,
            known(id).map(|model| model.sha256).unwrap_or(""),
            job.cancel_flag(),
            &mut progress,
        )?;
        std::fs::rename(&partial, &destination)
            .map_err(|error| format!("could not finish {}: {error}", destination.display()))?;
        progress(DownloadProgress {
            id: id.to_owned(),
            received,
            total,
            unpacking: false,
            done: true,
        });
        Ok(())
    }

    /// What model `id` is called as a file, and every address a download
    /// of it tries, in order: for a person whose network lets their
    /// browser through and not Concat, who can fetch the first in the
    /// browser and hand the file to [`concat_host::models::supply`] under
    /// that name. `None` for a model Concat does not know.
    pub fn model_sources(id: &str) -> Option<(String, Vec<String>)> {
        known(id)?;
        let file = model_archive(id);
        let sources = concat_host::models::sources(&file, &model_upstream(id));
        Some((file, sources))
    }

    /// Asks the running download to stop. Idle is a harmless no-op.
    pub fn cancel_download(&self) {
        self.downloads.cancel();
    }

    /// Removes a downloaded model file, unless a transcription is using it.
    pub fn delete_model(&self, dirs: &AppDirs, id: &str) -> Result<(), String> {
        let file = model_file(dirs, id)?;
        let mut loaded = self.model.try_lock().map_err(|_| {
            "a transcription is running - wait for it or cancel it first".to_owned()
        })?;
        if loaded.as_ref().is_some_and(|model| model.id == id) {
            *loaded = None;
        }
        std::fs::remove_file(&file)
            .map_err(|error| format!("could not remove {}: {error}", file.display()))
    }

    /// The model still loaded from the last run, which the next run on it
    /// does not load again. None while a run holds it.
    pub fn loaded_model(&self) -> Option<String> {
        let loaded = self.model.try_lock().ok()?;
        loaded.as_ref().map(|model| model.id.clone())
    }

    /// Transcribes one clip's audio window into caption segments using
    /// Whisper's automatic language behavior (English for English-only
    /// models). Timestamps come back relative to the window: 0 is
    /// `source_start`; the caller maps them onto its timeline.
    pub fn transcribe(
        &self,
        dirs: &AppDirs,
        request: &TranscribeRequest,
        progress: impl FnMut(JobStage) + Send + 'static,
    ) -> Result<Vec<Segment>, String> {
        self.transcribe_with_language(dirs, request, None, None, progress)
    }

    /// Transcribes one clip's audio window into caption segments. Blocks
    /// for the whole run: run it on its own thread. `language_hint` accepts
    /// an ISO language code, a BCP-47 tag (primary language is used), or
    /// `auto`; multilingual models honor it, while English-only models refuse
    /// an explicit non-English hint. `initial_prompt` is the glossary - the
    /// proper nouns and jargon the take uses - handed to whisper before its
    /// first window, so the spelling the opening words establish is the one
    /// the whole run keeps; `None` is whisper's own cold start. `progress`
    /// is told each stage as it begins, and in whisper's work each window it
    /// starts: whisper reads thirty seconds at a time, so `next` is a
    /// window on.
    ///
    /// Timestamps come back relative to the window: 0 is `source_start`. The
    /// caller owns the clip, so the map onto the timeline (divide by speed,
    /// add the clip's start) happens there, next to the numbers it needs.
    pub fn transcribe_with_language(
        &self,
        dirs: &AppDirs,
        request: &TranscribeRequest,
        language_hint: Option<&str>,
        initial_prompt: Option<&str>,
        progress: impl FnMut(JobStage) + Send + 'static,
    ) -> Result<Vec<Segment>, String> {
        self.transcribe_detailed(dirs, request, language_hint, initial_prompt, progress)
            .map(|transcription| transcription.segments)
    }

    /// [`Self::transcribe_with_language`], keeping the language the
    /// multilingual model detected beside the words. An English-only
    /// model reports no detection: it heard what it was built to hear.
    pub fn transcribe_detailed(
        &self,
        dirs: &AppDirs,
        request: &TranscribeRequest,
        language_hint: Option<&str>,
        initial_prompt: Option<&str>,
        mut progress: impl FnMut(JobStage) + Send + 'static,
    ) -> Result<Transcription, String> {
        let job = self.gate.begin("transcription")?;
        let cancel = job.cancel_handle();

        let model_path = model_file(dirs, &request.model_id)?;
        if !model_path.is_file() {
            return Err(format!(
                "model {} is not downloaded - download it with models_download, or \
                 Settings > Transcriber in the window",
                request.model_id
            ));
        }
        // NaN is refused along with zero and negative windows.
        if request.window.is_nan() || request.window <= 0.0 {
            return Err("nothing to transcribe: the clip covers no time".to_owned());
        }

        // The window, as whisper wants it: 16 kHz mono floats.
        progress(JobStage::Reading);
        let mut decoder = AudioDecoder::open(
            &request.path,
            &AudioOptions {
                start: Some(request.source_start),
                duration: Some(request.window),
                filters: Vec::new(),
                rate: 16_000,
                channels: 1,
                format: SampleFormat::F32,
                stream: request.audio_stream.map(|index| index as usize),
            },
        )
        .map_err(|error| error.to_string())?;
        let samples = decoder.collect_f32().map_err(|error| error.to_string())?;
        if samples.is_empty() {
            return Err("nothing to transcribe: the clip has no audio".to_owned());
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("transcription cancelled".to_owned());
        }

        let mut loaded = self
            .model
            .lock()
            .map_err(|_| "transcriber state poisoned".to_owned())?;
        if loaded.as_ref().map(|model| model.id.as_str()) != Some(request.model_id.as_str()) {
            // Load before overwriting: a failed load keeps the old model.
            progress(JobStage::Loading);
            cpu_backend()?;
            let context =
                WhisperContext::new_with_params(&model_path, WhisperContextParameters::default())
                    .map_err(|error| format!("could not load the model: {error}"))?;
            *loaded = Some(LoadedModel {
                id: request.model_id.clone(),
                context,
            });
        }
        let context = &loaded.as_ref().expect("model loaded above").context;
        let mut state = context
            .create_state()
            .map_err(|error| format!("could not start whisper: {error}"))?;

        // Two hardware threads are left to the rest of the app: playback,
        // the window and the decoders. On every one of a four-core
        // machine's eight, whisper starved them, and the preview stuttered
        // and its sound broke up for as long as a run went on (#388).
        let threads = std::thread::available_parallelism()
            .map(|count| count.get().saturating_sub(2).clamp(1, 8))
            .unwrap_or(4);
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(threads as i32);
        let language = whisper_language(context.is_multilingual(), language_hint)?;
        params.set_language(Some(&language));
        // The glossary, when the caller gave one: whisper starts its run
        // from these words, so the proper nouns it meets already spelled
        // right are spelled right in every window that follows.
        if let Some(prompt) = whisper_prompt(initial_prompt)? {
            params.set_initial_prompt(prompt);
        }
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_suppress_blank(true);
        // Token-level timestamps: the words this run measures are what
        // `captions_animate` needs, and they cost one flag - whisper
        // fills each token's t0/t1 from the same attention that timed
        // the segments.
        params.set_token_timestamps(true);
        // Whisper's own non-speech suppression - suppress_nst, off by
        // whisper.cpp's C default. OpenAI's reference decoder refuses
        // the tokens no caption is ever made of ("*", "#", the brackets,
        // the long dashes), and the greedy read on music and silence
        // reaches for exactly those to spell its hallucinations. The
        // .18 acceptance's read-back counted 31 duplicated words the
        // render never placed (A3-4, A3-5); the temperature fallback
        // ladder is armed by the C defaults already, and this is the one
        // door the reference implementation keeps closed that ours did
        // not.
        params.set_suppress_nst(true);
        // The raw hooks, not `set_abort_callback_safe`. whisper-rs 0.16's
        // safe one hands whisper a pointer to a boxed trait object with a
        // trampoline typed for the closure itself, so whisper reads the
        // box's two words as the closure and the answer is whatever byte
        // sits there: true, as a rule, and every encode was aborted before
        // it began - "failed to encode", error -6, on the first clip. The
        // flag itself is what whisper is given here, and it outlives the
        // call: `cancel` is held to the end of this function.
        // SAFETY: `abort_when_set` reads `user_data` as the `AtomicBool`
        // inside `cancel`, which lives until `full` has returned.
        unsafe {
            params.set_abort_callback(Some(abort_when_set));
            params.set_abort_callback_user_data(Arc::as_ptr(&cancel) as *mut std::ffi::c_void);
        }
        // Whisper calls back as it starts each window, with how far into
        // the sound it is; the window it starts reads thirty seconds more.
        let window = (30.0 / request.window).min(1.0) as f32;
        progress(JobStage::Working {
            done: 0.0,
            next: window,
        });
        params.set_progress_callback_safe(move |percent: i32| {
            let done = (percent as f32 / 100.0).clamp(0.0, 1.0);
            progress(JobStage::Working {
                done,
                next: (done + window).min(1.0),
            });
        });

        // Where the speech is, for timing the captions; see `VAD_MODEL`.
        // Without it the captions come out as whisper timed them.
        let speech = speech_spans(dirs, &samples, threads);
        let run = state.full(params, &samples);

        // An abort ends whisper's run as an error of its own - "failed to
        // encode", -6 - so a Cancel read as a failure, and the person was
        // told transcription failed when they had stopped it (#388).
        if let Err(error) = run {
            if cancel.load(Ordering::Relaxed) {
                return Err("transcription cancelled".to_owned());
            }
            return Err(format!("transcription failed: {error}"));
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("transcription cancelled".to_owned());
        }

        let language = if context.is_multilingual() {
            language_code(state.full_lang_id_from_state())
        } else {
            None
        };
        // A3-10 (FUNCUT audit #3): the VAD clamp that pulls the silence
        // out of a caption's span can also compress its word timings,
        // and the read never said which it did. Any kept caption drawn
        // in past [`VAD_TRIM_SECS`] flags the whole transcript so the
        // words-verify can account for it.
        let mut vad_trimmed = false;
        let segments: Vec<Segment> = state
            .as_iter()
            .filter_map(|segment| {
                // Whisper's timestamps are centiseconds.
                let raw_start = segment.start_timestamp() as f64 / 100.0;
                let raw_end = segment.end_timestamp() as f64 / 100.0;
                let (start, end) = on_speech(raw_start, raw_end, &speech);
                let trimmed = span_trimmed(raw_start, raw_end, start, end);
                let text = segment.to_str_lossy().ok()?.trim().to_owned();
                // `words_of` clamps its word timestamps into the segment, and
                // a clamp needs end >= start: measure the words AFTER the
                // degenerate spans are gone. A hallucinated segment whose
                // end falls before its start used to reach the clamp first
                // and panic it, taking the whole transcription job down.
                keep_segment(start, end, text).map(|mut seg| {
                    if trimmed {
                        vad_trimmed = true;
                    }
                    let (words, looped) = collapse_loops(&words_of(&segment, start, end));
                    if looped > 0 {
                        // A loop collapsed: the caption is rebuilt from the
                        // words that survived - the stored transcript's
                        // words and its text never disagree about what was
                        // said - and the segment's span shrinks to the
                        // surviving turn's own times, not the loop's tail.
                        seg.text = words
                            .iter()
                            .map(|word| word.text.as_str())
                            .collect::<Vec<_>>()
                            .join(" ");
                        if let (Some(first), Some(last)) = (words.first(), words.last()) {
                            seg.start = first.start;
                            seg.end = last.end;
                        }
                    }
                    seg.words = words;
                    seg.confidence = mean_confidence(&seg.words);
                    seg.low_reported = low_reported(&seg.words);
                    seg
                })
            })
            .collect();
        Ok(Transcription {
            segments,
            language,
            vad_trimmed,
        })
    }

    /// Asks the running transcription to stop at its next check.
    pub fn cancel(&self) {
        self.gate.cancel();
    }

    /// Whether a transcription is running.
    pub fn is_busy(&self) -> bool {
        self.gate.is_busy()
    }
}

/// Whisper marks silence and music with bracketed stage directions
/// ("[BLANK_AUDIO]", "(upbeat music)"). Those are not captions, and neither
/// is an empty or degenerate span.
fn keep_segment(start: f64, end: f64, text: String) -> Option<Segment> {
    if text.is_empty() || (text.starts_with('[') && text.ends_with(']')) {
        return None;
    }
    (end > start).then_some(Segment {
        start,
        end,
        text,
        words: Vec::new(),
        confidence: None,
        low_reported: false,
    })
}

/// The shortest run of the same phrase that is a transcriber's loop, not a
/// repeat the take said: an edit never places the same phrase three times
/// in a row, while a clip-boundary seam can duplicate a word once.
const LOOP_MIN_REPEATS: usize = 3;

/// The longest phrase a loop can run: whisper's loops are a word or a short
/// phrase - "Thank you. Thank you. Thank you." - not a sentence.
const LOOP_MAX_GRAM: usize = 4;

/// A word's loop key: lowercase, letters and digits kept, every other run
/// squeezed to one space - "Thank" and "thank," are the same word to the
/// loop detector, and a word that keys to nothing (pure punctuation) is no
/// loop's anchor.
fn loop_key(word: &Word) -> String {
    let mut key = String::with_capacity(word.text.len());
    let mut gap = false;
    for letter in word.text.chars().flat_map(char::to_lowercase) {
        if letter.is_ascii_alphanumeric() {
            if gap {
                key.push(' ');
                gap = false;
            }
            key.push(letter);
        } else if !key.is_empty() {
            gap = true;
        }
    }
    key
}

/// Collapse a transcriber's loop to the one turn the take said: a word or
/// short phrase (up to [`LOOP_MAX_GRAM`] words) repeated
/// [`LOOP_MIN_REPEATS`] or more times in a row keeps its FIRST turn - the
/// words, each with its own measured times - and the repeats are dropped,
/// counted apart. Whisper's greedy read loops on music and silence ("Thank
/// you. Thank you. Thank you." over a window that never spoke), and the
/// .18 acceptance's read-back counted 31 duplicated words the render never
/// placed (A3-4, A3-5). The collapse runs in the segment-keeping path, so
/// the stored transcript - the words the captions animate and the verify
/// re-reads - never carries a loop, while a seam's single repeat survives
/// to be judged as the render's own.
fn collapse_loops(words: &[Word]) -> (Vec<Word>, usize) {
    let keys: Vec<String> = words.iter().map(loop_key).collect();
    let mut kept = Vec::with_capacity(words.len());
    let mut looped = 0;
    let mut i = 0;
    while i < words.len() {
        let mut fired = false;
        for n in 1..=LOOP_MAX_GRAM {
            if i + LOOP_MIN_REPEATS * n > words.len() {
                break;
            }
            let block = &keys[i..i + n];
            if block.iter().any(String::is_empty) {
                continue;
            }
            let mut repeats = 1;
            while i + (repeats + 1) * n <= words.len()
                && keys[i + repeats * n..i + (repeats + 1) * n] == *block
            {
                repeats += 1;
            }
            if repeats >= LOOP_MIN_REPEATS {
                // One turn kept - the words the take may have said once,
                // each with its own times. The rest is the loop the
                // transcriber made, not the edit.
                kept.extend_from_slice(&words[i..i + n]);
                looped += (repeats - 1) * n;
                i += repeats * n;
                fired = true;
                break;
            }
        }
        if !fired {
            kept.push(words[i].clone());
            i += 1;
        }
    }
    (kept, looped)
}

/// The ISO code whisper names a language id by. `None` for the "failed to
/// detect" id (-1) and for an id whisper has no name for.
fn language_code(id: i32) -> Option<String> {
    if id < 0 {
        return None;
    }
    whisper_rs::get_lang_str(id)
        .filter(|code| !code.is_empty())
        .map(str::to_owned)
}

/// The confidence a word the engine reported no probability for stands
/// at in the segment mean (A3-15, FUNCUT audit #3): the honest middle -
/// not absent, which inflated the mean by letting the weak words opt
/// out, and not zero, which says whisper doubted a word it never rated.
const UNREPORTED_WORD_CONFIDENCE: f32 = 0.5;

/// A segment's confidence: the mean over ALL its words - every word in
/// the denominator, an unreported one counting at
/// [`UNREPORTED_WORD_CONFIDENCE`]. Averaging only the words that
/// reported probabilities let the doubts silently opt out: a segment of
/// two confident words read high while the weak ones went unnamed
/// (A3-15, FUNCUT audit #3). `None` only when the segment has no words
/// at all; see [`low_reported`] for when the mean is mostly the filler's
/// middle.
fn mean_confidence(words: &[Word]) -> Option<f32> {
    if words.is_empty() {
        return None;
    }
    let total: f32 = words
        .iter()
        .map(|word| word.confidence.unwrap_or(UNREPORTED_WORD_CONFIDENCE))
        .sum();
    Some(total / words.len() as f32)
}

/// Whether a segment's confidence stands mostly on the filler: more than
/// a fifth of its words carried no reported probability, so the 0.5 the
/// mean counts them at does more of the answering than whisper did
/// (A3-15, FUNCUT audit #3).
fn low_reported(words: &[Word]) -> bool {
    !words.is_empty()
        && words
            .iter()
            .filter(|word| word.confidence.is_none())
            .count()
            * 5
            > words.len()
}

/// Groups a segment's tokens into measured words.
///
/// A whisper token that begins a word begins with a space (the tokenizer's
/// own convention), so a space-led token closes the word in progress and
/// opens the next; every other token appends to the word in progress. A
/// word runs from its first token's t0 to its last token's t1, both clamped
/// to the segment - a token whose attention wandered outside its segment is
/// a timing glitch, not a caption that starts before its own sentence.
/// whisper's own stage-direction tokens (`[_TT_...]` and friends) decode
/// bracketed and are skipped on sight.
fn words_of(segment: &whisper_rs::WhisperSegment<'_>, start: f64, end: f64) -> Vec<Word> {
    let mut tokens = Vec::new();
    for index in 0..segment.n_tokens() {
        let Some(token) = segment.get_token(index) else {
            continue;
        };
        let text = token
            .to_str_lossy()
            .unwrap_or_default()
            .trim_matches('\u{fffd}')
            .to_owned();
        let data = token.token_data();
        tokens.push((text, data.t0, data.t1, data.p));
    }
    group_words(&tokens, start, end)
}

/// The grouping itself, on `(text, t0, t1, probability)` in centiseconds -
/// the part a test can run without a model behind it. A word's confidence
/// is the mean probability of the tokens it was grouped from: a word is
/// only as sure as its pieces, and whisper reports one probability per
/// token, not per word.
fn group_words(tokens: &[(String, i64, i64, f32)], start: f64, end: f64) -> Vec<Word> {
    let mut words = Vec::new();
    let mut current: Option<(String, f64, f64, f32, usize)> = None;
    // A clamp needs low <= high: a hallucinated segment whose end fell
    // before its start must cost the segment, not panic the job - and this
    // must hold even if a future caller measures the words before the
    // degenerate spans are filtered again.
    let (lo, hi) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    let probability = |p: f32| p.is_finite().then(|| p.clamp(0.0, 1.0));
    for (text, t0, t1, p) in tokens {
        // Stage directions arrive space-led too (" [BLANK_AUDIO]"), so the
        // bracket check reads the trimmed text.
        let stage = text.trim();
        if stage.is_empty() || (stage.starts_with('[') && stage.ends_with(']')) {
            continue;
        }
        let t0 = (*t0 as f64 / 100.0).clamp(lo, hi);
        let t1 = (*t1 as f64 / 100.0).clamp(lo, hi);
        let opens_word = text.starts_with(' ') || current.is_none();
        if let Some((closed, word_start, word_end, sum, count)) = current.take_if(|_| opens_word) {
            push_word(&mut words, closed, word_start, word_end, sum, count);
        }
        if let Some((word, _, word_end, sum, count)) = current.as_mut() {
            word.push_str(text);
            *word_end = t1;
            if let Some(p) = probability(*p) {
                *sum += p;
                *count += 1;
            }
        } else {
            let word = text.trim_start();
            if !word.is_empty() {
                let (sum, count) = probability(*p).map_or((0.0, 0), |p| (p, 1));
                current = Some((word.to_owned(), t0, t1, sum, count));
            }
        }
    }
    if let Some((text, word_start, word_end, sum, count)) = current.take() {
        push_word(&mut words, text, word_start, word_end, sum, count);
    }
    words
}

/// Closes one word, dropping the empty ones a run of skipped tokens can
/// leave behind.
fn push_word(
    words: &mut Vec<Word>,
    text: String,
    start: f64,
    end: f64,
    probability_sum: f32,
    probability_count: usize,
) {
    let text = text.trim();
    if !text.is_empty() && end > start {
        words.push(Word {
            start,
            end,
            text: text.to_owned(),
            confidence: (probability_count > 0).then(|| probability_sum / probability_count as f32),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints the captions a downloaded model makes of a file, for timing
    /// them by hand against the speech: `CONCAT_CAPTION_FILE=talk.wav
    /// CONCAT_CAPTION_MODEL=base.en cargo test -p concat-speech --
    /// --ignored --nocapture captions_of_a_file`.
    #[test]
    #[ignore = "needs a downloaded model and a file to caption"]
    fn captions_of_a_file() {
        let path = std::env::var("CONCAT_CAPTION_FILE").expect("CONCAT_CAPTION_FILE");
        let model_id = std::env::var("CONCAT_CAPTION_MODEL").unwrap_or("base.en".to_owned());
        let dirs = AppDirs::locate().expect("app dirs");
        // Past the end is fine: the decoder stops where the sound does.
        let window = 3600.0;
        let segments = Transcriber::new()
            .transcribe(
                &dirs,
                &TranscribeRequest {
                    path,
                    audio_stream: None,
                    source_start: 0.0,
                    window,
                    model_id,
                },
                |_| {},
            )
            .expect("transcribes");
        for segment in segments {
            println!(
                "{:7.2} {:7.2}  {}",
                segment.start, segment.end, segment.text
            );
        }
    }

    /// The reporter's clip in #438: five lines, each after a silence.
    /// Whisper started each where the last had ended; the speech says
    /// where it starts.
    #[test]
    fn a_caption_starts_and_ends_with_the_speech_it_covers() {
        let speech = [(3.07, 4.93), (14.08, 16.48), (25.09, 27.52)];
        assert_eq!(on_speech(0.0, 7.0, &speech), (3.07, 4.93));
        assert_eq!(on_speech(7.0, 18.0, &speech), (14.08, 16.48));
        // A line whisper split in two keeps its split.
        assert_eq!(on_speech(25.0, 26.0, &speech), (25.09, 26.0));
        assert_eq!(on_speech(26.0, 30.0, &speech), (26.0, 27.52));
        // Two spans under one caption: from the first to the last.
        assert_eq!(on_speech(0.0, 20.0, &speech), (3.07, 16.48));
        // Over no detected speech, or with no detector: whisper's times.
        assert_eq!(on_speech(40.0, 45.0, &speech), (40.0, 45.0));
        assert_eq!(on_speech(0.0, 7.0, &[]), (0.0, 7.0));
    }

    /// A3-10 (FUNCUT audit #3): a VAD clamp that compresses a caption's
    /// span far enough to move its word timings flags the read, so the
    /// words-verify can account for it instead of false-failing a good
    /// edit; the small clamp that is the clamp's whole job (#438) does
    /// not.
    #[test]
    fn a_vad_clamp_far_enough_to_matter_flags_the_transcript() {
        let speech = [(3.0, 4.9)];
        // 3 s of silence drawn out of the head: a real compression.
        let (start, end) = on_speech(0.0, 7.0, &speech);
        assert_eq!((start, end), (3.0, 4.9));
        assert!(span_trimmed(0.0, 7.0, start, end));
        // The #438 trim itself - a tenth of a second off each edge - is
        // under the bar, as is no clamp at all.
        let (start, end) = on_speech(2.95, 5.05, &speech);
        assert_eq!((start, end), (3.0, 4.9));
        assert!(!span_trimmed(2.95, 5.05, start, end));
        assert!(!span_trimmed(0.0, 7.0, 0.0, 7.0));
    }

    #[test]
    fn stage_directions_and_degenerate_spans_are_not_captions() {
        assert_eq!(
            keep_segment(0.0, 2.5, " Hello there.".trim().to_owned()).map(|s| s.text),
            Some("Hello there.".to_owned())
        );
        assert!(keep_segment(2.5, 2.5, "degenerate".to_owned()).is_none());
        assert!(keep_segment(3.0, 4.0, "[BLANK_AUDIO]".to_owned()).is_none());
        assert!(keep_segment(3.0, 4.0, String::new()).is_none());
    }

    /// Whisper's greedy read loops on music and silence - "Thank you."
    /// until the window ends - and the .18 acceptance's read-back counted
    /// 31 duplicated words the render never placed (A3-4, A3-5). A loop
    /// is the transcriber's, not the take's: one turn of the phrase is
    /// kept - the FIRST, with the times whisper measured for it - and the
    /// repeats are counted apart as the transcriber's own.
    #[test]
    fn a_looped_phrase_collapses_to_the_one_turn_the_take_said() {
        let mut tokens = Vec::new();
        let mut at = 0_i64;
        for _ in 0..3 {
            tokens.push((" Thank".to_owned(), at, at + 40, 0.9));
            at += 40;
            tokens.push((" you.".to_owned(), at, at + 30, 0.9));
            at += 30;
        }
        let words = group_words(&tokens, 0.0, at as f64 / 100.0);
        let (kept, looped) = collapse_loops(&words);
        let text = |word: &Word| word.text.clone();
        assert_eq!(
            kept.iter().map(text).collect::<Vec<_>>(),
            vec!["Thank", "you."]
        );
        // The surviving turn keeps the first occurrence's own times - not
        // the last's, and not stretched over the loop.
        assert_eq!(kept[0].start, 0.0);
        assert_eq!(kept[0].end, 0.4);
        assert_eq!(kept[1].start, 0.4);
        assert_eq!(kept[1].end, 0.7);
        // Four words were the loop, never the take.
        assert_eq!(looped, 4);
    }

    /// A clip-boundary seam repeats a word or a phrase once - a duplicate
    /// the render may owe - and two turns are not a loop: the words
    /// survive untouched, nothing is counted as looped, and the verify
    /// still gets to judge the duplicate as the render's own.
    #[test]
    fn a_seams_single_repeat_is_not_a_loop() {
        let tokens = vec![
            (" the".to_owned(), 0, 20, 0.9),
            (" seam".to_owned(), 20, 50, 0.9),
            (" the".to_owned(), 50, 70, 0.9),
            (" seam".to_owned(), 70, 100, 0.9),
        ];
        let words = group_words(&tokens, 0.0, 1.0);
        let (kept, looped) = collapse_loops(&words);
        assert_eq!(kept.len(), words.len());
        assert_eq!(looped, 0);
    }

    /// A loop in the middle of a segment: the words around it survive, the
    /// phrase collapses to its first turn, and the keys are blind to case
    /// and punctuation - "Thank" and "thank," are the same word to the
    /// detector, so a loop the decode whispered unevenly is still a loop.
    #[test]
    fn a_loop_mid_segment_collapses_and_the_words_around_it_survive() {
        let tokens = vec![
            (" Hello".to_owned(), 0, 30, 0.9),
            (" Thank".to_owned(), 30, 60, 0.9),
            (" you.".to_owned(), 60, 90, 0.9),
            (" thank".to_owned(), 90, 120, 0.9),
            (" you,".to_owned(), 120, 150, 0.9),
            (" Thank".to_owned(), 150, 180, 0.9),
            (" you!".to_owned(), 180, 210, 0.9),
            (" Goodbye".to_owned(), 210, 240, 0.9),
        ];
        let words = group_words(&tokens, 0.0, 2.4);
        let (kept, looped) = collapse_loops(&words);
        let text = |word: &Word| word.text.clone();
        assert_eq!(
            kept.iter().map(text).collect::<Vec<_>>(),
            vec!["Hello", "Thank", "you.", "Goodbye"]
        );
        assert_eq!(looped, 4);
        assert_eq!(kept[1].start, 0.3);
        assert_eq!(kept[2].end, 0.9);
    }

    /// A hallucinated segment whose end falls before its start: the words
    /// are clamped inside a low..=high range that exists, instead of the
    /// t0.clamp(start, end) that panicked (min > max) and took the whole
    /// transcription job down over one bad segment.
    #[test]
    fn an_end_before_its_start_clamps_instead_of_panicking() {
        let tokens = vec![
            (" backwards".to_owned(), 500, 200, 0.9),
            (" span".to_owned(), 200, 100, 0.9),
        ];
        let words = group_words(&tokens, 5.0, 3.0);
        // The swap keeps every timestamp inside 3.0..=5.0 - a wrong but
        // bounded answer, not a panic.
        for word in &words {
            assert!((3.0..=5.0).contains(&word.start), "{}", word.start);
            assert!((3.0..=5.0).contains(&word.end), "{}", word.end);
            assert!(word.end >= word.start);
        }
        // The empty and single-token edges clamp quietly too.
        assert!(group_words(&[], 2.0, 1.0).is_empty());
        let one = group_words(&[(" alone".to_owned(), 0, 50, 0.9)], 1.0, 0.0);
        assert!(one.is_empty() || one[0].end <= 1.0);
    }

    /// Words as whisper really emits them: space-led tokens that open
    /// words, piece tokens that continue them, stage directions skipped,
    /// times clamped to the segment's own span.
    #[test]
    fn tokens_group_into_measured_words() {
        let tokens = vec![
            (" Hello".to_owned(), 0, 30, 0.9),
            (" wor".to_owned(), 30, 62, 0.9),
            ("ld".to_owned(), 62, 90, 0.9),
            ("[_TT_700]".to_owned(), 90, 120, 0.9),
            (" 5".to_owned(), 120, 150, 0.9),
            (" fall".to_owned(), 150, 200, 0.9),
            ("acies".to_owned(), 200, 250, 0.9),
            (" [BLANK_AUDIO]".to_owned(), 250, 280, 0.9),
        ];
        let words = group_words(&tokens, 0.0, 2.8);
        let text = |word: &Word| word.text.clone();
        assert_eq!(
            words.iter().map(text).collect::<Vec<_>>(),
            vec!["Hello", "world", "5", "fallacies"]
        );
        assert_eq!(words[0].start, 0.0);
        assert_eq!(words[0].end, 0.3);
        assert_eq!(words[1].start, 0.3);
        assert_eq!(words[1].end, 0.9);
        assert_eq!(words[3].start, 1.5);
        assert_eq!(words[3].end, 2.5);
        // A token whose attention ran past its segment clamps to it: a
        // caption never ends after the sentence it belongs to.
        let runaway = vec![(" out".to_owned(), 250, 9999, 0.9)];
        let words = group_words(&runaway, 2.5, 2.8);
        assert_eq!(words[0].end, 2.8);
        // Nothing kept but stage directions: no words, no panic.
        assert!(group_words(&[("[_TT_150]".to_owned(), 0, 150, 0.9)], 0.0, 1.5).is_empty());
    }

    /// A word's confidence is the mean of the token probabilities it was
    /// grouped from, so a piece the recogniser doubted drags the word's
    /// confidence down instead of being averaged away at segment level.
    #[test]
    fn a_words_confidence_is_the_mean_of_its_token_probabilities() {
        let tokens = vec![
            (" sure".to_owned(), 0, 30, 0.98),
            (" doubt".to_owned(), 30, 60, 0.42),
            ("ful".to_owned(), 60, 90, 0.52),
            (" certain".to_owned(), 90, 120, 0.90),
        ];
        let words = group_words(&tokens, 0.0, 1.2);
        let confidence = |word: &Word| word.confidence.expect("whisper reported probabilities");
        assert!((confidence(&words[0]) - 0.98).abs() < 1e-6);
        assert!((confidence(&words[1]) - 0.47).abs() < 1e-6);
        assert!((confidence(&words[2]) - 0.90).abs() < 1e-6);
        let mean = mean_confidence(&words).expect("the segment has words");
        assert!((mean - (0.98 + 0.47 + 0.90) / 3.0).abs() < 1e-6);
        // Every word reported: no low_reported flag, the mean is all
        // whisper's own answer.
        assert!(!low_reported(&words));
    }

    /// A3-15 (FUNCUT audit #3): the mean is over ALL the words - an
    /// unreported one counts at 0.5, the honest middle - so a segment
    /// whose weak words silently opted out can no longer read high on
    /// its confident ones alone; more than a fifth unreported flags the
    /// segment as lowReported, so a caller spending the confidence
    /// knows how much of it is the filler's middle.
    #[test]
    fn unreported_words_count_in_the_mean_at_the_honest_middle() {
        let words = vec![
            Word {
                start: 0.0,
                end: 0.2,
                text: "sure".to_owned(),
                confidence: Some(0.9),
            },
            Word {
                start: 0.2,
                end: 0.4,
                text: "guess".to_owned(),
                confidence: None,
            },
            Word {
                start: 0.4,
                end: 0.6,
                text: "again".to_owned(),
                confidence: Some(0.8),
            },
        ];
        let mean = mean_confidence(&words).expect("the segment has words");
        assert!((mean - (0.9 + 0.5 + 0.8) / 3.0).abs() < 1e-6);
        assert!(low_reported(&words));
        // A fifth unreported exactly - one word of five - is not "more
        // than a fifth": the bar is strict. One of four clears it.
        let word = |rated: bool| Word {
            start: 0.0,
            end: 0.1,
            text: "w".to_owned(),
            confidence: rated.then_some(0.9),
        };
        assert!(!low_reported(&[
            word(false),
            word(true),
            word(true),
            word(true),
            word(true)
        ]));
        assert!(low_reported(&[
            word(false),
            word(true),
            word(true),
            word(true)
        ]));
        // No words at all: no mean to report and no flag to raise.
        assert_eq!(mean_confidence(&[]), None);
        assert!(!low_reported(&[]));
    }

    /// A non-finite probability is not a confidence reading: the word is
    /// kept, its confidence absent, and the segment does not average a
    /// NaN into every word beside it.
    #[test]
    fn a_non_finite_token_probability_leaves_the_word_unrated() {
        let words = group_words(&[(" odd".to_owned(), 0, 30, f32::NAN)], 0.0, 0.3);
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].confidence, None);
        // The word itself stays unrated, but the segment's mean still
        // counts it - at the 0.5 middle, with the lowReported flag saying
        // the middle did all the answering (A3-15).
        assert_eq!(mean_confidence(&words), Some(0.5));
        assert!(low_reported(&words));
    }

    /// The `.en` suffix is the model's own word for "English only", and the
    /// multilingual counterpart is the same size with the suffix dropped.
    #[test]
    fn english_only_models_name_their_multilingual_counterpart() {
        assert!(is_english_only("base.en"));
        assert!(!is_english_only("base"));
        assert!(!is_english_only("small"));
        assert_eq!(multilingual_model("base.en"), Some("base"));
        assert_eq!(multilingual_model("small.en"), Some("small"));
        assert_eq!(multilingual_model("tiny.en"), Some("tiny"));
        assert_eq!(multilingual_model("base"), None);
    }

    #[test]
    fn every_known_model_is_asked_of_the_mirror_before_upstream() {
        for model in KNOWN_MODELS {
            let file = model_archive(model.id);
            assert_eq!(file, format!("ggml-{}.bin", model.id));
            assert!(model_upstream(model.id).ends_with(&file));
            let sources = concat_host::models::sources(&file, &model_upstream(model.id));
            let (mirror, upstream) = (&sources[0], &sources[1]);
            assert!(mirror.contains(concat_host::models::RELEASE));
            assert!(mirror.ends_with(&file));
            assert_eq!(*upstream, model_upstream(model.id));
            assert!(model.approx_bytes > 0);
        }
    }

    #[test]
    fn status_lists_every_model_undownloaded_in_an_empty_data_dir() {
        let scratch =
            std::env::temp_dir().join(format!("concat-whisper-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let status = Transcriber::status(&AppDirs::under(&scratch)).expect("status");
        assert_eq!(status.models.len(), KNOWN_MODELS.len());
        assert!(status.models.iter().all(|model| !model.downloaded));
        let _ = std::fs::remove_dir_all(&scratch);
    }
}

#[cfg(test)]
mod real_audio {
    use super::*;

    /// The whole path through whisper on a real file with a downloaded
    /// model - the thing the unit tests cannot cover, and what the abort
    /// hook broke. Ignored: it wants the app's model directory and a file
    /// named in CONCAT_TRANSCRIBE_AUDIO.
    ///
    ///   CONCAT_TRANSCRIBE_AUDIO=speech.wav cargo test -p concat-speech -- --ignored real_audio
    #[test]
    #[ignore = "needs a downloaded tiny.en and CONCAT_TRANSCRIBE_AUDIO"]
    fn transcribes_a_file_with_the_installed_model() {
        let Ok(audio) = std::env::var("CONCAT_TRANSCRIBE_AUDIO") else {
            eprintln!("CONCAT_TRANSCRIBE_AUDIO not set; nothing to transcribe");
            return;
        };
        let dirs = AppDirs::locate().expect("the app's directories");
        let transcriber = Transcriber::new();
        let request = TranscribeRequest {
            path: audio,
            audio_stream: None,
            source_start: 0.0,
            window: 30.0,
            model_id: "tiny.en".to_owned(),
        };
        let segments = transcriber
            .transcribe(&dirs, &request, |stage| eprintln!("{stage:?}"))
            .expect("transcription");
        for segment in &segments {
            eprintln!("{:.2}-{:.2} {}", segment.start, segment.end, segment.text);
        }
        assert!(!segments.is_empty(), "no words heard");
    }
}
