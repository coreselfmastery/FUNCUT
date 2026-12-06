# Third-party notices

## The sticker shelf (Fluent Emoji)

The library's Stickers page serves 1,285 rendered 3D emoji from
Microsoft's Fluent Emoji, none of them redistributed by this repository;
what a user's machine fetches is kept in that machine's own cache, one
picture at a time. See `docs/MAGICK.md`.

**Fluent Emoji** is the fluentui-emoji set,
https://github.com/microsoft/fluentui-emoji, by Microsoft, licensed **MIT**
- free for commercial and personal use. The shelf's small TSV index
(every emoji's codepoints, CLDR name, keywords, group, licence and PNG
path, ~135 KB) is published as the `fluent-emoji-index-v1` release asset
of this repository and digest-checked by the app; the pictures themselves
are fetched only from Microsoft's repository (raw.githubusercontent.com,
with jsDelivr as the mirror behind it).

The two shelves this one replaced were not usable in commercial work and
were removed rather than warned about: MAGICK (CC BY-NC 4.0, OneOverZero)
and OpenMoji (CC-BY-SA 4.0, HfG Schwäbisch Gmünd) served their last
picture before this notice was written.

## FFmpeg

Concat links FFmpeg's libraries - libavformat, libavcodec, libavfilter,
libavdevice, libavutil, libswscale and libswresample - through the
`ffmpeg-the-third` crate. The Slint app spawns no `ffmpeg` or `ffprobe`
process.

FFmpeg is licensed under the LGPL-2.1-or-later; builds that include x264
(which the H.264 export uses) are GPL-2.0-or-later. Concat's own sources are
AGPL-3.0-or-later, and section 13 of the GPL-3.0 and AGPL-3.0 expressly
permits linking the two, so a distributed build may be conveyed on those
terms. The Linux bundles carry a BtbN `gpl-shared` build
(https://github.com/BtbN/FFmpeg-Builds), unmodified, as BtbN publishes
it - the same build CI links against.
FFmpeg source code: https://ffmpeg.org/download.html

## whisper.cpp

Transcription compiles whisper.cpp (https://github.com/ggml-org/whisper.cpp,
MIT) and ggml into the app through the `whisper-rs` crate. Whisper models
originate at https://huggingface.co/ggerganov/whisper.cpp (MIT); Concat
mirrors them and downloads them on demand from that mirror, and never
bundles them. See "The model mirror" below.

The one model Concat does bundle is Silero VAD v6.2.0 in whisper.cpp's
format (`ggml-silero-v6.2.0.bin`, from https://huggingface.co/ggml-org/whisper-vad,
MIT; Silero VAD itself is MIT, https://github.com/snakers4/silero-vad,
Copyright (c) 2020-present Silero Team). It finds where the speech is, so
captions are timed from it.

## Slint (used under GPL-3.0-only)

The `concat` crate (`src/crates/concat`) builds against
[Slint](https://github.com/slint-ui/slint), which its authors offer under
**any one** of three licences, at the user's choice: a Royalty-free licence, a
paid commercial licence, or **GNU GPL-3.0-only**.

**Concat uses Slint under the GPL-3.0-only option.** That choice is deliberate
and it is recorded here because nothing in the source tree would otherwise say
which of the three applies. The Royalty-free and commercial options are not
used: both are aimed at shipping proprietary applications, and neither can
grant downstream recipients the freedoms Concat's own licence promises them.

Section 13 of the GPL-3.0 exists for exactly this combination:

> Notwithstanding any other provision of this License, you have permission to
> link or combine any covered work with a work licensed under version 3 of the
> GNU Affero General Public License into a single combined work, and to convey
> the resulting work.

So the combined binary is conveyable. Slint's portion remains GPL-3.0-only,
Concat's portion remains AGPL-3.0-or-later, and the AGPL's section 13 network
requirement applies to the combination as a whole. Anyone forking Concat who
would rather not be bound by the GPL must take Slint under one of its other
two licences and remove or replace Concat's AGPL-licensed code accordingly;
the two cannot be mixed.

Slint pulls in its Skia renderer (see `src/crates/concat/Cargo.toml`) along
with winit and their transitive crates, which are
predominantly MIT/Apache-2.0/BSD licensed. The Skia renderer crate,
`i-slint-renderer-skia`, is built from a patched copy in
`src/patches/i-slint-renderer-skia`; its changes are listed in
`src/patches/README.md` and marked `Concat:` in the source.
`cargo tree -p concat` gives the resolved set of any given build.

## Fonts

The window and the title painter embed the interface's font into the binary
(`src/crates/concat/build.rs`, `EmbedResourcesKind::EmbedFiles`, and
`include_bytes!` in `concat-text`), so a distributed binary carries it and its
licence travels with it. The files and the full licence text are in
`src/crates/concat-text/fonts/`.

- **Hanken Grotesk**: Copyright 2021 The Hanken Grotesk Project Authors
  (https://github.com/marcologous/hanken-grotesk), SIL Open Font License
  1.1. The Regular, Medium, SemiBold, Bold and Italic static instances are
  embedded. See `fonts/LICENSE-HankenGrotesk.txt`.

These are the base fonts every title can use, embedded by `concat-text`
(`BASE_FONTS`) and registered with the window for the text presets. Each
file's licence is beside it in `src/crates/concat-text/fonts/`, as
`LICENSE-<Family>.txt`; OFL is the SIL Open Font License 1.1.

- **Inter**: Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter). OFL. See `fonts/LICENSE-Inter.txt`.
- **Montserrat**: Copyright 2024 The Montserrat Project Authors (https://github.com/JulietaUla/Montserrat). OFL. See `fonts/LICENSE-Montserrat.txt`.
- **Space Grotesk**: Copyright Florian Karsten. OFL. See `fonts/LICENSE-SpaceGrotesk.txt`.
- **Archivo Black**: Copyright 2017 The Archivo Black Project Authors (https://github.com/Omnibus-Type/ArchivoBlack). OFL. See `fonts/LICENSE-ArchivoBlack.txt`.
- **Bebas Neue**: Copyright 2010 Dharma Type. OFL. See `fonts/LICENSE-BebasNeue.txt`.
- **Anton**: Copyright 2020 The Anton Project Authors (https://github.com/googlefonts/AntonFont). OFL. See `fonts/LICENSE-Anton.txt`.
- **DM Serif Display**: Copyright 2014-2018 Adobe, with Reserved Font Name 'Source'; Copyright 2019 Colophon Foundry. OFL. See `fonts/LICENSE-DMSerifDisplay.txt`.
- **Abril Fatface**: Copyright 2011 TypeTogether. OFL. See `fonts/LICENSE-AbrilFatface.txt`.
- **Bangers**: Copyright 2010 The Bangers Project Authors. OFL. See `fonts/LICENSE-Bangers.txt`.
- **Permanent Marker**: Copyright Font Diner. Apache License 2.0. See `fonts/LICENSE-PermanentMarker.txt`.
- **Pacifico**: Copyright 2018 The Pacifico Project Authors. OFL. See `fonts/LICENSE-Pacifico.txt`.
- **Lobster**: Copyright 2010 The Lobster Project Authors, with Reserved Font Name "Lobster". OFL. See `fonts/LICENSE-Lobster.txt`.
- **Caveat Brush**: Copyright 2015 Google Inc. OFL. See `fonts/LICENSE-CaveatBrush.txt`.
- **Staatliches**: The Staatliches Project Authors. OFL. See `fonts/LICENSE-Staatliches.txt`.
- **Black Ops One**: The Black Ops One Project Authors. OFL. See `fonts/LICENSE-BlackOpsOne.txt`.
- **Germania One**: The Germania One Project Authors. OFL. See `fonts/LICENSE-GermaniaOne.txt`.
- **Atomic Age**: The Atomic Age Project Authors. OFL. See `fonts/LICENSE-AtomicAge.txt`.
- **Hammersmith One**: The Hammersmith One Project Authors. OFL. See `fonts/LICENSE-HammersmithOne.txt`.
- **Secular One**: The Secular One Project Authors. OFL. See `fonts/LICENSE-SecularOne.txt`.
- **Londrina Solid**: The Londrina Solid Project Authors. OFL. See `fonts/LICENSE-LondrinaSolid.txt`.
- **Bungee Hairline**: The Bungee Project Authors. OFL. See `fonts/LICENSE-BungeeHairline.txt`.
- **Rubik Scribble**: The Rubik Scribble Project Authors. OFL. See `fonts/LICENSE-RubikScribble.txt`.
- **Shadows Into Light Two**: The Shadows Into Light Two Project Authors. OFL. See `fonts/LICENSE-ShadowsIntoLightTwo.txt`.
- **Pixelify Sans**: The Pixelify Sans Project Authors. OFL. See `fonts/LICENSE-PixelifySans.txt`.
- **Google Sans Code**: The Google Sans Code Project Authors. OFL. See `fonts/LICENSE-GoogleSansCode.txt`.
- **Kosugi Maru**: Copyright MOTOYA Co., Ltd. Apache License 2.0. See `fonts/LICENSE-KosugiMaru.txt`.
- **Frijole**: The Frijole Project Authors. OFL. See `fonts/LICENSE-Frijole.txt`.
- **Emilys Candy**: The Emilys Candy Project Authors. OFL. See `fonts/LICENSE-EmilysCandy.txt`.
- **Mystery Quest**: The Mystery Quest Project Authors. OFL. See `fonts/LICENSE-MysteryQuest.txt`.
- **Zen Tokyo Zoo**: The Zen Tokyo Zoo Project Authors. OFL. See `fonts/LICENSE-ZenTokyoZoo.txt`.

The Noto faces in `src/crates/concat-text/fonts/` are the fallback for the
scripts the other faces do not draw, in the interface and in titles and
captions alike, compiled into the binary once
(`src/crates/concat-text/src/lib.rs`, `SCRIPT_FALLBACKS`). Each is the
Regular face from the notofonts project's own release, cut down with
fonttools' `pyftsubset`; the release, the SHA-256 of the archive it came
in and the command that cut it are recorded beside each face there. A subset is a Modified
Version under the OFL, and keeps the family name the release gave it, as
the OFL allows for Noto, which reserves no font name.

- **Noto Sans CJK SC** (a subset: GB 2312, Big5 level 1, JIS X 0208, the Hangul of KS X 1001 and the kana): Copyright 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name 'Source'. OFL. See `src/crates/concat-text/fonts/LICENSE-NotoSansCJK.txt`.
- **Noto Sans Arabic UI** 2.011 (a subset: the Arabic block and the characters the Arabic, Persian and Urdu interface uses): Copyright 2022 The Noto Project Authors (https://github.com/notofonts/arabic). OFL. See `src/crates/concat-text/fonts/LICENSE-NotoSansArabicUI.txt`.
- **Noto Sans Hebrew** 3.001 (a subset: the Hebrew block): Copyright 2022 The Noto Project Authors (https://github.com/notofonts/hebrew). OFL. See `src/crates/concat-text/fonts/LICENSE-NotoSansHebrew.txt`.
- **Noto Sans Devanagari** 2.007 (a subset: the Devanagari block): Copyright 2022 The Noto Project Authors (https://github.com/notofonts/devanagari). OFL. See `src/crates/concat-text/fonts/LICENSE-NotoSansDevanagari.txt`.
- **Noto Sans Bengali** 3.011 (a subset: the Bengali block): Copyright 2022 The Noto Project Authors (https://github.com/notofonts/bengali). OFL. See `src/crates/concat-text/fonts/LICENSE-NotoSansBengali.txt`.
- **Noto Sans Thai** 2.002 (a subset: the Thai block): Copyright 2022 The Noto Project Authors (https://github.com/notofonts/thai). OFL. See `src/crates/concat-text/fonts/LICENSE-NotoSansThai.txt`.

The licence does not permit selling the font on its own; shipping the
`fonts/` directory as it stands satisfies it.

## sherpa-onnx and Kokoro voices

Text to speech uses the sherpa-onnx runtime
(https://github.com/k2-fsa/sherpa-onnx, Apache-2.0), linked statically on
Linux. It carries onnxruntime
(MIT), piper-phonemize (MIT) and espeak-ng
(**GPL-3.0-or-later**, https://github.com/espeak-ng/espeak-ng) for
grapheme-to-phoneme conversion. Because espeak-ng is compiled into the app
binary or into the sherpa-onnx libraries shipped with it, distributed builds
must comply with the GPL-3.0 for that combined work. Concat's own sources are AGPL-3.0-or-later; section 13 of both GPL-3.0
and AGPL-3.0 expressly permits that combination, so the combined binary may be
conveyed on those terms.

Kokoro voice model bundles (Apache-2.0,
https://huggingface.co/hexgrad/Kokoro-82M) originate in the sherpa-onnx
releases - including espeak-ng's data files. Concat mirrors those bundles
and downloads them on demand from that mirror, and never bundles them with
the app. See "The model mirror" below.

The Pocket TTS bundle is Kyutai's Pocket TTS (CC-BY-4.0,
https://huggingface.co/kyutai/pocket-tts, https://kyutai.org) as exported
to ONNX by KevinAHM (https://huggingface.co/KevinAHM/pocket-tts-onnx,
CC-BY-4.0) and packaged in the sherpa-onnx releases, with two sample
recordings from Kyutai's delayed-streams-modeling repository as its named
voices. It is downloaded on demand like the Kokoro bundles. Reading in the
voice of a recording is a use the person doing it is answerable for:
Concat offers it for the narrator's own voice, and Kyutai asks that no
one's voice be cloned without their consent.

Chatterbox Turbo (MIT, https://huggingface.co/ResembleAI/chatterbox-turbo-ONNX,
Resemble AI) is driven through ONNX Runtime directly, from Resemble's own
ONNX export, downloaded on demand like the other voices. Its GPT-2
tokenizer is read by the tokenizers crate (Apache-2.0). Resemble's Python
package stamps a Perth watermark on what it speaks; the ONNX pipeline
carries no such step and Concat adds none, which MIT permits and which
anyone passing the sound off as a person's should know is not there.

## ONNX Runtime

The cutout models run on Microsoft's ONNX Runtime
(https://github.com/microsoft/onnxruntime, MIT), through the `ort` crate
(https://github.com/pykeio/ort, MIT OR Apache-2.0). The Linux bundles ship
a SHA-256-pinned SourceForge mirror of Microsoft's ONNX Runtime 1.30.1 release beside the binary -
`lib/libonnxruntime.so.1.30.1`, one runtime that the
`ort` crate and sherpa-onnx share - unmodified from Microsoft's v1.30.1
release, fetched through a SHA-256-pinned SourceForge mirror. Its upstream
release is https://github.com/microsoft/onnxruntime/releases/tag/v1.30.1. Its
licence (MIT, Copyright (c) Microsoft Corporation) and third-party
notices are in that release's archive.

## The cutout models

Remove background runs four models, none of which ship inside the app
except the first:

- Google's MediaPipe Selfie Segmentation (Apache-2.0), in the ONNX
  conversion published by the ONNX Community
  (https://huggingface.co/onnx-community/mediapipe_selfie_segmentation,
  Apache-2.0), compiled into the `concat-vision` crate; see
  `src/crates/concat-vision/models/NOTICE.md`. The answer when nothing
  has been downloaded.
- Robust Video Matting, the MobileNetV3 variant, by Peter Lin and others
  (https://github.com/PeterL1n/RobustVideoMatting, GPL-3.0), from that
  repository's releases, downloaded on first use. The person model.
- IS-Net from "Highly Accurate Dichotomous Image Segmentation" by Qin and
  others (https://github.com/xuebinqin/DIS, Apache-2.0), in the ONNX
  export the rembg project publishes
  (https://github.com/danielgatis/rembg, MIT), downloaded on first use.
  The object model.
- SlimSAM (https://github.com/czg1225/SlimSAM, Apache-2.0), in the ONNX
  export published at https://huggingface.co/Xenova/slimsam-77-uniform
  (Apache-2.0), downloaded on first use. The brushes' model.

Downloaded models live in the app's data directory under `cutout-models`
and are never bundled; the three that are downloaded come from Concat's own
mirror of the sources named above, described below. They are all run by
ONNX Runtime
(https://github.com/microsoft/onnxruntime, MIT) through the `ort` crate
(https://github.com/pykeio/ort, MIT OR Apache-2.0), with whatever
accelerator the runtime brings on this machine. How the runtime is
carried is under "ONNX Runtime" above.

## The sound models (two readers, three generators)

Settings > Models carries four rows of sound models beside the cutout
models, each a set of files rather than one graph, downloaded on demand
into the same `cutout-models` folder and never bundled with the app. The
settings sheet, the `models_download` API and `sound_model.py`'s
`generate` all read one table
(`src/crates/concat-host/src/soundmodel.rs`), so a row and a generation
name the same bytes. See `docs/SOUND-MODEL.md` and
`docs/SOUND-GENERATION.md`.

One row is the reader's set, and gives a sound a meaning:

- **CLAP**, LAION's contrastive audio-text model, in the int8 ONNX
  export Xenova publishes
  (https://huggingface.co/Xenova/clap-htsat-unfused - the audio tower,
  the text tower and the tokenizer), **Apache-2.0** per
  `models/manifest.toml` and the choice table in `docs/SOUND-MODEL.md`.
- **YAMNet**, Google's AudioSet event classifier, in the community ONNX
  conversion at https://huggingface.co/zeropointnine/yamnet-onnx, with
  its class map. The conversion and Google's original weights are both
  **Apache-2.0**; `docs/SOUND-MODEL.md` also asks that the conversion
  be checked against the TensorFlow original before it is trusted,
  because a conversion that is subtly wrong still produces plausible
  labels.

Three rows are generators, and write sound from words; the code holds
each to the licence its weights carry:

- **TinyAudio-MF** (`sfx-small`): the small sound-effect generator - 87
  M parameters, one mean-flow step, 10 s at 44.1 kHz. Its five files
  (pipeline, tokenizer, text encoder, flow step and VAE decoder) are
  fetched from https://huggingface.co/junxiliu/TinyAudio, **MIT** per
  `models/manifest.toml` and the model table in
  `src/crates/concat-vision/src/models.rs`.
- **Stable Audio Open Small** (`sfx-large`): the heavier sound-effect
  generator - 341 M parameters, eight distilled rectified-flow steps,
  11.9 s of stereo at 44.1 kHz. Its nine files are fetched from the
  ONNX export at
  https://huggingface.co/fernhoof/stable-audio-open-small, under the
  **Stability AI Community License** as this repository's tables record
  it: free for research and for commercial use under $1M annual revenue,
  with the licence's own attribution terms (`docs/SOUND-GENERATION.md`).
  Read the licence itself before shipping client work over that line.
- **TinyMusician** (`bgm`): the music-bed generator - MusicGen at 15
  layers, four codebooks, 32 kHz mono. Its five files are fetched from
  the ONNX export at https://huggingface.co/itsmax/TinyMusician, whose
  repository carries no licence file of its own - `models/manifest.toml`
  records exactly that. Its model card names `facebook/musicgen-small`
  as its base, and MusicGen-small's weights are **CC-BY-NC 4.0**, so
  this repository treats the export as a derivative bound by those
  terms; the licence the app's tables record is "CC-BY-NC-4.0
  (MusicGen-small weights)". There is no licence file upstream to
  check that conclusion against, so verify the base model's licence
  before shipping. Either way, a bed this model writes never goes into
  monetized or client work.

The licence is wired, not advised: `generate` refuses the music
generator in a monetized project (`reason: "licence"`, before anything
is loaded), a generated file carries its licence beside it
(`<file>.licence.json`), and `sounds_add` / `bgm_import` read that
record and refuse a non-commercial file in a monetized edit - the same
line MobyGratis is held to. The generator's reply carries its `licence`
and `commercial`, so a run can record which model wrote which file and
what that allowed.

## The model mirror

Every downloaded model named above is mirrored onto a release of Concat's own
repository, and the app fetches it from there; the upstream each was
obtained from is the fallback and is named above in every case. The table of
what is mirrored, and the digest each download is checked against, is
`models/manifest.toml`; `.github/workflows/models.yml` is what fills the
mirror.

Mirroring is redistribution, and each model keeps the licence it arrived
under - Apache-2.0 for the Kokoro bundles, SlimSAM, IS-Net, CLAP and
YAMNet, CC-BY-4.0 for Pocket TTS, BSD-3-Clause for Real-ESRGAN, MIT for
Chatterbox Turbo, the whisper conversions and TinyAudio-MF, the Stability
AI Community License for Stable Audio Open Small, GPL-3.0 for Robust
Video Matting, and CC-BY-NC 4.0 - inherited from MusicGen-small's
weights - for TinyMusician, whose own repository carries no licence file
at all. Those terms are met by the attributions above and by the licence
files each mirrored archive carries; the sound models are mirrored as the
loose files their publishers serve, renamed to one flat layout (save the
three `sfx-large` weight files, which keep the names their graphs were
exported with), and carry no licence file beside them, so their terms are
the attributions above alone. A mirrored file is a verbatim copy, never a
modification. Nothing in the mirror is bundled with the app, and Concat
claims no rights over any of it.

## Effect preview photograph

The effect catalogue cards are drawn from a photograph by Vitaly Gariev on
Unsplash (https://unsplash.com/@silverkblack), used under the Unsplash
License. The still lives at `src/crates/concat-host/assets/card-still.jpg`
and is embedded in the app; each card is the effect's own shader run over
it on the GPU when the app first needs the card (`concat-host`'s
`cards.rs`).

## The background-music library (FreePD and MobyGratis)

The library's Music page (#71) serves two shelves of whole tracks, fetched
on demand from their own publishers and never bundled with the app or held
in this repository.

**FreePD** (~1,000 tracks) is Kevin MacLeod's CC0 library, fetched from the
Internet Archive's mirror of the site (https://archive.org/details/freepd),
which is the source freepd.com itself pointed at before it closed. The
catalog is the Archive item's own file listing; each track is the item's
own file. The tracks are CC0 1.0 (public domain), contributed by Kevin
MacLeod, Frank Nora, Alexander Nakarada, Rafael Krux, Bryan Teoh, Komiku,
Monplaisir, *imp*, DimensionBucket, Magdalen, Hussalonia, Manny the
Martyr and others; the app names each track's artist on its card, which
CC0 does not require and the library does anyway. FreePD:
https://freepd.com (site closed; the Archive item is the source).

**Lo-Fi** (166 tracks) is Moby's MobyGratis instrumentals, republished as
the OpenLo-Fi pack (https://github.com/btahir/open-lofi), with Moby's
own blessing at https://mobygratis.com. MobyGratis grants free use for
**non-commercial projects only** — the pack's own CC0 label does not
widen what Moby granted, so treat these 166 tracks as non-commercial:
never in monetized or client work. The catalog is the
pack's own manifest and the tracks are read, one ranged read each, out of
the pack's single zip on its GitHub release; the app credits each track
to "Moby (MobyGratis)". MobyGratis: https://mobygratis.com.

Nothing here is redistributed by this repository: the URLs are constants
in `src/crates/concat-host/src/bgm.rs`, and what a user's machine fetches
is kept in that machine's own cache. See `docs/BGM.md`.

## The built-in sound library (the `audio/` folder)

The Audio page's built-in shelf serves 530 CC0 sound effects, which this
repository redistributes directly from `audio/` at its root (see
`docs/AUDIO_LIBRARY.md`); a user's machine fetches them one at a time
from this repository's `audio-v1` release or its `main` branch, checks
each against the SHA-256 in `audio/manifest.json`, and keeps them in that
machine's own cache.

100 of them are curated from Kenney's audio packs (45) and CC0 packs on
OpenGameArt (55) - each sound's `source` line in the manifest names the
page a reviewer can check the licence on - and 110 more are designed and
synthesised for this repository (the hundred-sound Hollywood pack and
ten risers and sweeps, seeded and deterministic, CC0 by authorship,
their `source` lines naming this repository). Both groups were trimmed
of head silence, normalised to −1 dBFS and encoded Ogg Vorbis q5 at
44.1 kHz.

The other 320 are Wyzowl's sfx-kit
(https://huggingface.co/datasets/wyzowl/sfx-kit), a CC0 1.0 collection of
sound effects built for video editing, re-encoded here to 48 kHz Ogg
Vorbis q5 from the dataset's 24-bit WAV masters with no re-gain and no
trimming, so the dataset's loudness tiers and sync-point metadata survive
the conversion (the manifest carries each sound's `syncAt`). The
manifest's `source` line on every one of them points back at the dataset.


## The motion engine (Chromium)

`motion_bake`, `motion_frame` and the sequence tools draw through the
**Chromium motion engine** (`chromium-engine/`), this repository's own
AGPL-3.0-or-later Python engine: pure standard library, driving a
headless Chromium over the DevTools protocol. The runtime pieces it
stages at install time are:

- **chrome-headless-shell** (Chrome for Testing), fetched by
  `chromium-engine/install.sh` from Google's `chrome-for-testing-public`
  storage. The binary ships under Google's Chrome for Testing terms;
  it is invoked as a separate process, never linked into Concat.
- **OFL fonts** (Inter, Montserrat, Bebas Neue, Playfair Display,
  JetBrains Mono, Archivo, Archivo Black, Space Grotesk, and the Noto
  script families) fetched from the google/fonts repository — all
  SIL Open Font License 1.1.
- the vendored JavaScript framework shelf (22 libraries: React,
  three.js, PixiJS, GSAP, anime.js, p5.js, paper.js, opentype.js,
  Tone.js, D3, curtains.gl, lottie-web, matter-js, Babel, the Tailwind
  Play engine and friends), sha-256-pinned by
  `chromium-engine/fetch-vendor.py`; each carries its own licence, MIT
  or BSD-style.

The Linux `.deb`, `.rpm` and AppImage built by `build-app.yml` carry
the staged engine tree beside the Concat executable (which is where the
engine's own discovery looks first). Source installs and tarball users
stage it with `chromium-engine/install.sh` instead. Concat's own
sources, the engine included, are AGPL-3.0-or-later.

## The maestro skill (design, motion and video judgment for agents)

**maestro** (https://github.com/leobbaroni/maestro), by leobbaroni, is a
unified design, motion, 3D and video skill for AI coding agents. This
repository redistributes it at `.claude/skills/maestro/` — the project-skill
install path its own documentation defines — vendored verbatim at maestro
5.0.0, commit `64e1d6ba443dc477547ad646c8b090afd15a0c04`, along with its
root `NOTICE.md` and `LICENSE`. Maestro's own text is **MIT**
(`.claude/skills/maestro/LICENSE`). The skill has two layers: `references/`
(28 distilled modules — rewritten and editorially reconciled, no verbatim
redistribution) and `library/` (unmodified verbatim copies of nine
permissively licensed corpora, each carrying its own license file alongside):

- **taste-skill** (https://github.com/Leonxlnx/taste-skill), by Leonxlnx — MIT
- **genjutsu** (https://github.com/AThevon/genjutsu), by Adrien Thevon — MIT
- **gsap-skills** (https://github.com/greensock/gsap-skills), by GreenSock — MIT
- **design-dna** (https://github.com/zanwei/design-dna), by zanwei — MIT
- **motion-design-skill** (https://github.com/lottiefiles/motion-design-skill),
  by LottieFiles — MIT
- **higgsfield-ai/skills** (https://github.com/higgsfield-ai/skills), by
  Higgsfield AI — MIT
- **comfy-skills** (https://github.com/Comfy-Org/comfy-skills), by
  Comfy-Org — MIT
- **impeccable** (https://github.com/pbakaus/impeccable), by Paul Bakaus —
  **Apache-2.0**, its upstream NOTICE.md carried alongside per §4(d)
- **video-shotcraft** (https://github.com/Vincentwei1021/video-shotcraft),
  by Wei Yihao — **Apache-2.0**, partially vendored: shot cards, pipeline,
  demos and components only; its preview gallery, template project and audio
  binaries are not redistributed, and third-party audio it references carries
  separate per-file licensing recorded in the ATTRIBUTION manifests inside
  the vendored copy

A tenth `library/` directory, `higgsfield-directors/`, is the maestro
author's own material and tracks no upstream. MIT and Apache-2.0 are both
compatible with this repository's AGPL-3.0-or-later. The full upstream
attribution table — including sources that informed the distilled layer only
(threejs-skills, remotion, hyperframes, hallmark) — is
`.claude/skills/maestro/NOTICE.md`; the upstream-drift pins for re-syncing
the vendor live in `scripts/maestro/` (see `scripts/maestro/README.md`).

## The clip-skills skill (editing craft for agents)

**clip-skills** (https://github.com/appergb/ClipSkills), by appergb, is a
bilingual (Chinese body, English triggers) editing-craft skill for AI
agents: where to cut, how to shape the audio spine, B-roll matching,
pacing, grading workflow, voice processing and export numbers. This
repository redistributes it at `.claude/skills/clip-skills/`, vendored at
upstream commit `4d85c26` **plus** a documented FUNCUT delta (the
`editor-funcut.md` execution guide and three added knowledge modules —
subtitles, transitions, voice — the same delta
`.claude/skills/clip-skills/NOTICE.md` lists). Upstream text is **MIT**
(`.claude/skills/clip-skills/LICENSE.txt`); the FUNCUT-authored additions
are AGPL-3.0-or-later with the rest of this repository. The upstream
drift pin for re-syncing the vendor lives in `scripts/clipskills/`.

## The voice-signal crates (linked into the `voice-signals` binary)

The `voice_signals` sense tool's Rust half links four analysis crates and a
WAV reader, all pure Rust, no C, no models fetched at build or run time:

- **spectral-prosody** 0.1.1
  (crates.io/crates/spectral-prosody), **MIT** — autocorrelation pitch
  estimation, energy envelopes and the spectral-graph rhythm/phrase
  decomposition the prosody ear is built on.
- **oximedia-audio-analysis** 0.2.1
  (crates.io/crates/oximedia-audio-analysis), **Apache-2.0** — LPC formants,
  the noise profiler, SNR, spectral flux, dynamics and the voice-quality
  analyzer behind the forensic ear.
- **polyvoice** 0.17.0 (crates.io/crates/polyvoice), **MIT** — the
  `EnergyVad` and agglomerative cosine clustering the speaker ear uses,
  built with default features off (no ONNX runtime, no model files). 0.17
  is pinned because the later lines declare an MSRV above the toolchain
  this repository builds with.
- **anno** 0.14.0 (crates.io/crates/anno), **MIT OR Apache-2.0** — the
  offline pattern NER behind the entity ear, built with default features
  off so nothing downloads at first use.
- **hound** 3.5.1 (crates.io/crates/hound), **Apache-2.0** — the WAV
  handoff between the Python bridge and the Rust ears.

## Tools fetched at runtime by the sense layer (not redistributed here)

The MCP sense tools (`watch_render`, `stock_contact_sheet`,
`motion_overlay`, `craft_critique`, `local_vlm`) can fetch optional
binaries and models into the user's own application-data directory on
first use. None of these files are committed to or redistributed by this
repository:

- **FFmpeg static build** from https://johnvansickle.com/ffmpeg/ (Linux
  x86_64/arm64), used only when there is no `ffmpeg` on `PATH` and a
  rendered movie must be decoded. These builds are **GPL-3.0** because
  they include x264 and other GPL components. Set `FUNCUT_FFMPEG` to a
  system FFmpeg to avoid the download entirely.
- **llama.cpp** `llama-server` from
  https://github.com/ggml-org/llama.cpp (MIT), pinned to release
  `b11930`.
- **SmolVLM2-500M-Video-Instruct** and **SmolVLM-500M-Instruct**
  GGUF conversions from `ggml-org` on Hugging Face (Apache-2.0), and
  **MiniCPM-V 2** from `openbmb` (Apache-2.0).

Users who redistribute a build containing these runtime-fetched files
must satisfy those components' own licences. See
`src/crates/concat-mcp/sense/README.md`.


## The chromium engine's framework shelf (`chromium-engine/vendor/`)

The shelf is committed byte-pinned (sha256 recorded in
`chromium-engine/vendor/manifest.json`, produced by
`chromium-engine/fetch-vendor.py`), so every machine renders from
identical bytes with no network. Libraries and licences:

- **react / react-dom / @react-three/fiber / @react-three/drei /
  @react-three/rapier / three.js / pixi.js / gsap / anime.js / paper.js /
  opentype.js / tone.js / curtains.gl (curtainsjs) / lottie-web /
  matter-js / @babel/standalone / tailwindcss (Play engine)** — MIT
- **d3** — ISC
- **p5.js** — LGPL-2.1: bundled unmodified from the pinned URL; the
  licence permits redistribution of the unmodified library, and the pin
  records its source for the corresponding source availability.
- rapier's bundled `@dimforge/rapier3d-compat` WASM — Apache-2.0 OR MIT.

An aggregator note for the shelf as a whole ships in
`chromium-engine/vendor/manifest.json` (per-library `license` field).
