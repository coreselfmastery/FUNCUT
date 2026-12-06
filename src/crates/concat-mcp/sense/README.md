# concat-sense — giving the editor eyes and a feel for the voice

Standard-library Python files, shipped inside the `concat-mcp` binary
via `include_str!`. They need **no pip install, no Python packages, no
system-wide installation**. Python 3 itself is required (Concat already
needs it for `analyze_scenes` / `transcribe`); set `FUNCUT_PYTHON` if it is
not `python3`.

Decoding has two paths:

- **Timeline previews (no decoder at all).** `watch_render` asks the API's
  `preview.frame` for base64 PNGs and `sense.py` decodes them with its own
  pure-Python PNG reader (zlib + filters + nearest-neighbour fit). Concat
  links FFmpeg as a library and does **not** ship an ffmpeg CLI, so this path
  matters: it works on a stock install with zero downloads.
- **Rendered movie files.** If `ffmpeg` is on `PATH` (or `FUNCUT_FFMPEG` /
  `spec.ffmpeg` names it), it is used. Otherwise a pinned ~42 MB static build
  is bootstrapped once into the app data dir on Linux x86_64/arm64. On other
  platforms set `FUNCUT_FFMPEG` to an ffmpeg binary; the error message says
  exactly that. This same decoder supplies the audio energy envelope.

## Why this exists

Before this layer, the MCP server had exactly one tool (`preview_frame`) that
returned an MCP `type: image` content block. Everything else that produced
pixels (`motion_frame`, stock results, rendered exports) handed the agent a
**file path** — which a coding agent cannot see. The director was cutting
blind. `sense.py` closes that loop:

```
render / candidates  ->  decode real frames  ->  labelled contact sheet PNG
                     ->  pixel + audio metrics ->  base64 image over MCP
                     ->  local VLM (or honest heuristic) craft score
                     ->  concrete revisions -> edit -> render again
```

## Commands

All commands take `--spec '<json>'` (or `--spec -`, which reads the spec
from standard input - the form the Rust layer uses, because a spec carrying
real frames is megabytes and Linux caps one argv string at 128 KiB) and
print one JSON object on stdout. Diagnostics go to stderr, so stdout stays
parseable.

| command | purpose |
| --- | --- |
| `sheet` | Decode frames into one labelled PNG contact sheet; measure each tile. |
| `critique` | Six-axis craft score + concrete revisions, from the sheet + brief. |
| `rank` | Semantically rank stock candidates against the creative brief. |
| `overlay` | Composite a baked RGBA PNG sequence over a plate video (or a solid colour) into an H.264 clip, honouring alpha at the compositing step. |
| `loudness` | EBU R128 integrated LUFS, true peak dBTP and loudness range of a media file, checked against a platform target. |
| `rhythm` | BPM, energy-onset curve and beat-aligned cut times spread across the whole piece, with no Python extras. |
| `track` | The subject's path across a clip, frame by frame: samples up to 24 frames, finds the subject in each (what stands out from the frame and from the temporal median across samples), smooths the path - holding through occlusion and exits, entering from centre - and returns crop keyframes. The `track_subject` MCP tool turns them into clip_transform offsets. |
| `vlm` | `status` / `setup` for the local vision model. |
| `emotion` | The emotional read of the voiceover: per-line emotion, act, easing, colour, duck, vocabulary + the arc; `brand` / `gate` / `verify` / `template` beside it. |
| `voice` | The acoustic read of the voiceover (`voice_signals.py`): per-line loudness, pauses classified, speech rate, sentence type, emphasis words, fillers, word confidence, speakers, entities + director hints; `selftest` beside it. |
| `discourse` | The script read as language (`discourse.py`, ten tools named in `spec.tool`): connectives and cohesion, topic tiling, surface and Searle speech acts, readability, the claim graph, script quality, sarcasm, code switching, and the cross-lingual emotion read for Bengali / Hindi / Spanish / French. |
| `voiceq` | The take's health (`voice_quality.py`, six tools): vocal events, voice quality class, recording quality verdict, reverb RT60, restarts, filler types. Decodes once to 16 kHz mono PCM; numpy used when installed, never required. |
| `prosody` | How the voice moves (`prosody_style.py`, six tools): emphasis types, speaking style, rhythm and meter with the beatSync map, tempo changes, the accent proxy (caption pacing only), the vocal-tract read. |
| `audiorepair` | The clean and the music (`audio_repair.py`, eight tools): the measured enhance chain, hum/hiss/rumble removal, two-pass loudness (the three that WRITE a new file - the input is never touched), the diagnose→repair-by-diagnosis pair, music-vs-speech spans, offline identification with the libraryQuery, and the structure map with cutSafePoints. |
| `sound` | What a sound file IS (`sound_sense.py`, four tools): the measured read of one sound (level, crest, attack, body, transients, centroid, bands, flatness, pitch movement, and where its peak actually falls), the six role fits a cut shops for with the evidence behind each, candidate ranking, a placed accent checked for sync, role, level and repetition, and a cached library index that reports a `syncAt` the file contradicts. |
| `captions` | The words and the take, made to agree (`captions.py`, five tools): TTS quality, the AI-voice disclosure heuristic, the SHA-256 voice seal (seal / verify / status), caption alignment with drift correction, and subtitle hygiene with the changeLog. |
| `visual` | What a shot DOES (`visual_sense.py`, thirty-nine tools): per-frame optical flow and its peaks/onsets, camera pan/tilt/zoom, shot scale from the subject's area, audio-visual sync, scene cuts, the technical read (sharpness, noise, letterbox, blown highlights), palette, saliency, composition (rule of thirds), motion blur (step-vs-ramp crispness per axis), the box linker `tracks`, the batch `measure_clips` read the gather spends, the `rank_frames` CLIP rerank the gather scores its fetched candidates by (each winner's vision embedding coming back for near-duplicate suppression), the motion-peak `bench`, the `models` shelf, and installing a door from the Hub - `hf_search` finds a repo, `hf_files` lists its ONNX files, `download` fetches the one you pick and pins the digest it arrived with (`HF_TOKEN` for a gated repo). Pure stdlib for the classical reads. Behind them the model shelf - thirty ONNX doors driven by one generic runner (TransNetV2, MoViNet-A0, V-JEPA-2, the film-shot classifier, a scene graph, Depth Anything V2 / MiDaS, FastSAM, SegFormer-B0, ByteTrack / Grounding DINO, DINOv2 / CLIP / SigLIP2, RAFT, DOVER / LAION aesthetic, ViNet-S, SMBlurDetect, MoveNet pose, MediaPipe hands, EyeGaze, MicroExpNet, SyncNet, AQA, Florence-2 / UForm / SmolVLM2) - each row naming its file, size, licence, decoder and consumer in [docs/VISUAL-MODELS.md](../../../../docs/VISUAL-MODELS.md); a door whose model or `onnxruntime` is absent refuses with the reason. |
| `soundmodel` | What a sound MEANS (`sound_model.py`, five tools): one record per asset - identity, YAMNet's 521 AudioSet labels, a 512-d CLAP embedding with the description it best matches, the `sound_sense.py` measurements, loudness/clipping/silence, roles, sync offset and trim advice - plus a cached shelf index, a ranking that fuses CLAP with the measured fit using weights fitted on the 530 shipped sounds, `plan` - every signal at once, into a per-moment sound design with the evidence behind each choice - and `generate` - words into a short sound or a music bed, with one of the three downloaded generators (TinyAudio-MF, Stable Audio Open Small, TinyMusician). numpy + onnxruntime when installed, never required; without them the reply says `model: absent` and measures only. |
| `selftest` | Generate a synthetic PNG, decode it, measure it, and exercise the model-reply, loudness, cut-spread and subject-tracking parsers — no fixtures; the beat path (onset curve, click-track BPM) runs when an ffmpeg is on PATH. `vlm.py selftest`, `emotion.py selftest` and `voice_signals.py selftest` check the critic and the readers the same way, and the eight family modules' own `selftest` proves all eighty-three consumption-layer tools on synthetic takes — CI runs the seven whose modules are standard-library only. |

Example:

```bash
python3 sense.py selftest
python3 sense.py sheet --spec '{"path":"render.mp4","samples":12,"audio":true}'
python3 sense.py critique --spec '{"sheet": <sheet json>, "brief": {...}, "autoSetup":true}'
python3 sense.py vlm --spec '{"action":"status"}'
python3 sense.py emotion --spec '{"script":"You won't believe what they found."}'
python3 sense.py voice --spec '{"action":"selftest"}'
cat big-spec.json | python3 sense.py sheet --spec -
```

`sense.py sheet` returns `pngB64` (base64 PNG), `tiles[]` with measured
`luma`, `contrast`, `detail`, `blackFraction`, `barRatio`, `cropHint`, a
perceptual `hash`, and `craft` aggregates plus plain-English `notes`.
`cropHint` is the frame's energy centroid — a real answer to "where should a
9:16 crop sit?" instead of always taking the centre column.

### Honest capability of the bundled 0.5B critic

Tested end-to-end on 2026-10-27 with the real
`SmolVLM2-500M-Video-Instruct-Q8_0` model and llama.cpp `b11930`: setup,
health, image inference and grammar-constrained JSON all work. But given a
long six-axis critique prompt the model **hallucinated an entire film from a
plain blue frame** and returned nested string "scores". It cannot grade
craft. `craft_critique` therefore uses it only as a bounded **visible-defect
flag detector** (`engine: "local-vlm-flags"`, confidence 0.58, at most
±1.0 per axis, with strict schema validation and degenerate-answer
rejection). Full six-axis scoring (`engine: "local-vlm"`) happens only when
`FUNCUT_VLM_ENDPOINT` names a stronger user-supplied model. `rank` got the
same short-prompt/schema treatment and falls back cleanly.

## The local VLM (`vlm.py`)

`vlm.py` is the "1B model for every PC, no install" path. It downloads, on
first use and only on request, into the app's own data directory:

- **`mini` (default)** — `ggml-org/SmolVLM2-500M-Video-Instruct-GGUF`,
  Q8_0 model (437 MB) + Q8_0 mmproj projector (109 MB). **0.5B parameters,
  ~546 MB total**, CPU-only, runs on a 4 GB laptop, and understands sequences
  of video frames natively.
- **`image`** — `ggml-org/SmolVLM-500M-Instruct-GGUF`, same size, tuned for
  single images.
- **`minicpm`** — `openbmb/MiniCPM-V-2-gguf`, Q2_K + f16 projector (~2.2 GB)
  for stronger text/chart reading on machines with more RAM.

The `llama-server` binary comes from the pinned `ggml-org/llama.cpp` release
`b11930` prebuilt CPU archives for Linux x64/arm64, macOS x64/arm64, and
Windows x64/arm64. Nothing is installed into the system; files live in
`$XDG_DATA_HOME/app.concat.editor/vlm` (or `FUNCUT_VLM_DIR`).

If the user already runs Ollama, LM Studio, LM Studio-compatible servers, or
any OpenAI-compatible endpoint, set `FUNCUT_VLM_ENDPOINT` and the download is
skipped entirely. `vlm.py` resolves the endpoint in this order:
`FUNCUT_VLM_ENDPOINT`, the saved hosted-provider config (`vlm.json` in the
data dir, written by the `local_vlm {action: "configure"}` MCP tool),
`127.0.0.1:8099`, `:8080`, `:1234` (OpenAI-compatible) and `:11434`
(Ollama).

## Hosted free-tier providers (`configure` / `providers`)

`vlm.py` also speaks to hosted vision APIs — the free tiers of groq
(`https://api.groq.com/openai/v1`, default `meta-llama/llama-4-scout-17b-16e-instruct`),
gemini (`https://generativelanguage.googleapis.com/v1beta/openai`,
`gemini-3.5-flash-lite`), zai (`https://api.z.ai/api/paas/v4`,
`glm-4v-flash`) and openrouter (`https://openrouter.ai/api/v1`,
`qwen/qwen2.5-vl-72b-instruct:free`). `FUNCUT_VLM_API_KEY` (or the
provider's own env var — `GROQ_API_KEY`, `GEMINI_API_KEY`, `ZAI_API_KEY`,
`OPENROUTER_API_KEY`) is sent as a Bearer token, which is the only thing a
hosted endpoint needs beyond the base URL; `FUNCUT_VLM_MODEL` overrides the
model id. A keyed entry is trusted even when its probe fails, so `ask()`
surfaces the provider's own 401 instead of silently dropping to pixels, and
a hosted entry unlocks the full six-axis prompt by itself. **A hosted
provider means the contact-sheet frames are sent to that provider's API** —
the local rungs never leave the machine. See `docs/VLM.md`.

**No model is bundled in the repository.** The deterministic pixel/audio
scorer always works and is explicitly labelled `engine: "heuristic"` with
`confidence: 0.5` so the agent never mistakes a measurement for taste. It
measures exposure (black AND blown-out frames), contrast, detail,
letterbox/pillarbox bars, colour saturation, full-frame duplicate hashing,
static transitions, the opening frame (the hook axis), the audio envelope
and EBU R128 loudness — every axis score is a formula over those facts.

## The ear the shelf never had (`sound_sense.py`)

The 530-sound library is searched by what its manifest *says* - name, tags,
description, `useFor` (`concat-host/src/sounds.rs`, `Listed::score`) - and
the 1,191-track music library by title, artist and category
(`concat-host/src/bgm.rs:1317`). Nothing in the editor had ever opened the
file, so "cinematic reveal" and "quick transition" were the same string
with a different row, and the Director offset every accent by the
manifest's `syncAt` - a claim nobody had checked.

`sound_sense.py` is the ear. It decodes at 32 kHz mono (the top octave is
where a whoosh lives) and measures the waveform, then scores six roles -
`quick_transition`, `cinematic_reveal`, `action_impact`,
`gentle_entrance`, `emotional_texture`, `tension_build` - as weighted sums
of that evidence, with multiplicative gates for the properties the weights
alone let the others borrow (a transition moves air, an impact and a
reveal are heavy, a gentle entrance is light and still, a texture is
held). Every reply carries `confidence` and
the evidence dict, because a score with no number behind it is taste, and
taste is what this module refuses to fake.

Commands: `describe_sound`, `rank_sounds`, `check_placement`,
`index_library`, and `selftest` (six synthetic sounds whose expected read
is arithmetic, plus the 30 ms tick, the silent file and the stereo file a
library always contains - no ffmpeg, no fixtures, no network). Decoding a `.ogg`
needs the ffmpeg CLI the other modules already need; the selftest does
not. `rank_sounds` takes an `index` and answers from the cached
measurements - the whole 530 in 0.11 s instead of 148 s - and
`check_placement` takes the clip's `inPoint`, so a trimmed head moves the
peak with the clip instead of reading as a late accent. See
`docs/SOUND-SENSE.md` for the audit, the formulas, the measured
library evidence and the wiring plan.

## What a sound means (`sound_model.py`)

`sound_sense.py` measures; this module names. YAMNet (521 AudioSet classes,
16 MB) says what a file contains, and CLAP puts audio and text in one 512-d
space so a written description can be compared with the file itself rather
than with its filename. The two answer different questions, and the
measurements still gate them: a model asked "is this a whoosh" will answer
about a file of silence.

`docs/SOUND-MODEL.md` has the whole case, including the part that matters
for trust: on the 530 shipped sounds, P@64, CLAP beats the measurements on
transitions (0.62 vs 0.38) and loses on risers and textures (0.31 vs 0.44,
0.31 vs 0.42). The fused ranking therefore weights the two per role, and on
transitions the weight on the measurements is zero - they pull the model
down. `scripts/sound-model/bench.py` reproduces that table and fails when it
drifts.

The models are optional. numpy and onnxruntime are used when installed and
never required, the same rule `voice_quality.py` follows: without them every
tool answers with `"model": {"state": "absent", "reason": ...}` and
measurement-only records. The models live in `$FUNCUT_MODELS` (or
`~/.local/share/funcut/models`), so a bigger CLAP is a file swap, not a code
change.

The same module writes sound: `generate` takes `kind` (`sfx-small` -
TinyAudio-MF, `sfx-large` - Stable Audio Open Small, `bgm` - TinyMusician),
`prompt`, `seconds`, `seed`, `steps` and `threads`, and lands a 44.1 kHz
(or 32 kHz) WAV in `<project>/generated-audio/` - or a temporary folder
without a project - which `sounds_add` and `bgm_import` then take by
`file`. The three sets are downloaded by the Models sheet beside the
reader's, into the same folder, and `docs/SOUND-GENERATION.md` carries the
measured cost of each and the licences.

## The emotion read (`emotion.py`)

`emotion.py` is the third sense: what the voiceover **feels like**, measured
from the words themselves. The director pipeline had eyes (the sheets) and
hands (the edit tools); the edit was driven by structure alone. This file
adds the missing driver — every line of narration read as an emotion, an
intensity, an act and a viewer state, and each of those mapped to what the
edit actually does: the easing curve (tense eases in, warm eases out, a
burst pops), the colour temperature, the SFX register, the BGM duck depth,
the TTS delivery and the stock-query vocabulary.

Two engines, both honest about what they are: a **stem lexicon** (always
available, zero dependencies, confidence 0.55, English-only) and the hosted
`tabularisai/multilingual-emotion-classification` text classifier
(XLM-RoBERTa across 23 languages — Bengali, Hindi, Urdu, Arabic, Chinese,
Spanish and more — its 11 labels folded onto the edit's 7) on
the run's own chat model (`FUNCUT_LLM_*` / `OPENAI_*` / `GEMINI_API_KEY`, the door `llm.rs` walks) or HuggingFace's free Inference API when `FUNCUT_EMOTION_API_KEY` / `HF_TOKEN`
is set (75/25 blend with the lexicon, confidence 0.85 — the model is the
read, multilingual and semantic; the lexicon keeps a quarter for the
punctuation and caps the model never will). The pipeline never *requires*
the key; a non-English script without one is answered with an honest note
rather than a silent run of neutral lines.

Commands (same `--spec` contract): `extract` (per-line read + the arc),
`brand` (validate and apply a brand guide), `gate` (the placement gate:
0–1 failed checks passes, 2+ rejects, all rejected = DROP THE BEAT),
`verify` (word-level alignment of the edit against the re-transcribed
export), `template` (a ready-to-edit brand guide) and `selftest`
(deterministic, no network). The MCP tool is `emotion`; see
`docs/EMOTION.md` for the full map.

## The voice-signal read (`voice_signals.py`)

`voice_signals.py` is the fourth sense: what the voiceover **is** as sound.
The emotion read says how a line feels; this one says how it was said —
loud or quiet, fast or slow, rising or falling, which word carries the
stress, what it names, who is speaking, and where the pauses carry weight.
It is the reading the director cuts by (the skill's Phase 1c and its
"A — the voice is a score" law).

Two halves, one JSON out. The Python half is pure stdlib plus ffmpeg:
per-line momentary loudness (one `ebur128` pass, the 100 ms M-series
folded per line, relative to the take's integrated level), pauses from
`silencedetect` **classified** (breath / beat / dramatic hold / scene turn /
dead air — only dead air is a cut candidate), speech rate (words per
minute, vowel-group syllables per second, a pace class), sentence type
from punctuation cross-checked against the prosody's terminal rise,
fillers, repeated motifs, a measured word-confidence gate (timing,
silence overlap, energy), Unicode-script language detection with font and
music-genre hints, and the BGM decision from the noise floor. The Rust
half is the `voice-signals` binary (`cargo build -p voice-signals`;
found on `PATH`, beside the script, or via `FUNCUT_VOICE_SIGNALS_BIN`):
spectral-prosody pitch contours, energy-envelope emphasis words, rhythm
layers and phrase boundaries; oximedia formants, noise profile, SNR,
spectral flux, dynamics and voice quality; polyvoice VAD + voice-print
diarization with change times; anno offline NER for the entities
(`$10,450` → stat card, a name → lower-third, a date → timeline, PII →
redact). WhisperX, when `pip`-installed, replaces the whisper token
timestamps with aligned words carrying real scores.

Everything degrades loudly: `sources` names the ear that produced each
family, and an absent ear is a note, never a guess. Commands: `extract`
and `selftest` (a synthetic two-voice take with every pause class built
in). The MCP tool is `voice_signals`; see `docs/VOICE-SIGNALS.md`.

## Licensing note

SmolVLM2 is Apache-2.0; MiniCPM-V 2 is Apache-2.0; llama.cpp is MIT. The
OpenVid clips themselves come from a research dataset assembled from
Pixabay/Pexels/WebVid/CelebV and are **not** a blanket commercial licence.
`OpenvidClip.source` and `caption` are returned to the agent so it can make
an informed decision; see `docs/STOCK_LICENSING.md`.


## Why `overlay` exists

The motion sidecar's encoded videos are opaque. VP9-with-alpha and ProRes
4444 were tested and came back with every alpha byte at 255; FFmpeg's WebM
muxer does not reliably write `AlphaMode` (a `yuva420p` encode round-tripped
as `yuv420p`). Rather than ship a feature that silently discards
transparency, `overlay` composites the RGBA PNG bake over the *actual*
footage using ffmpeg's `overlay` filter, with `setpts` for the start offset
and an `enable` window for the comp's duration. The output is an ordinary
H.264 clip that the existing `media_import` / `clip_add` path understands.
The original alpha sequence is left untouched, so one bake can be
re-composited over many plates.


## Loudness is measured, not promised

`watch_render {path, audio:true}` and the `measure_loudness` tool run
FFmpeg's `ebur128` meter and report **integrated LUFS, true peak dBTP and
loudness range LU**, the error against the target, and whether the target
was met. Short-form platforms sit near −14 LUFS with a true peak below
−1 dBTP; broadcast EBU R128 is −23 LUFS. `export_wait` reports no
loudness, so a plan's target used to be the only number anyone had —
which is not proof of compliance. `craft_critique`'s `sound` score now
uses the real measurement, and `measure_loudness` gives a headless
check on any exported file.


## The revision journal

`craft_critique` with a `project` writes `<project>/craft-history.json`
(last 20 passes: engine, overall, the six scores, notes and revisions) and
returns `pass`, `previousOverall`, `delta`, `improved` and a `trend`
sentence. An agent in a later turn can therefore see whether its revision
actually helped. `delta <= 0` means "undo or rethink", not "try again with
a nicer prompt".


## Rhythm without librosa

`analyze_beats` needs the optional Python analysis extras. `suggest_cuts`
(and `sense.py rhythm`) works with ffmpeg alone: decode 8 kHz mono PCM,
take the positive short-time energy derivative as an onset function,
autocorrelate it over 60–200 BPM, then pick the strongest onset in each
time bucket so the cuts cover the WHOLE piece rather than clustering in
one loud chorus. On a synthetic 120 BPM kick track it reports 120.0 BPM
and returns ten cut times spread from 0.45 s to 7.45 s. It is an honest
approximation, not a claim of librosa-grade tracking — and the tool
explicitly tells the agent to keep a few cuts off the pulse.
