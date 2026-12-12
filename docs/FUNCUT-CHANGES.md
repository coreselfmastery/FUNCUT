# FUNCUT versus Concat: what changed, and what it cost

This is the honest ledger of this fork against the upstream it stands on
([jub0t/Concat](https://github.com/jub0t/Concat), the commit this fork's `main`
is built from). Every number here is either read straight out of the code or
marked as an estimate; nothing is a benchmark this fork ran on your machine,
because the point of the changes is that the *machine decides* now.

Three kinds of change live here: **memory sizing** (the caches that had one
fixed size now scale to the machine) and the new features - the OpenVid
stock library, the background-music library, pause removal for
voiceovers, the built-in CC0 sound library, the Wyzowl sound effects
that grew it to 430 and the designed Hollywood pack that grew it to 530,
the hundred viral transitions and the hundred viral effects that grew the
package count to 327, the sticker library, the hosted free-tier vision
critic with a stronger measured baseline, the analysis and speech layer
on the API, the perception tools, the maestro judgment skill and the clip-skills editing-craft skill for
the AI director, the emotion-driven edit - the voiceover read that now
drives every layer - the funcut-director skill, the motion layer and its
skill, the data-graphics layer - charts (ten kinds: bar, line, area,
donut, dot, compare, progress, candlestick, timeline and table, the paired
kinds reading a second number a point and a candlestick its open, high and
low), counters, seeded
particles and a baked camera as authoring operations, any
domain's numbers drawn as native nodes - and the Forge
integration. The complete verified inventory of what this
fork ships is [`docs/FEATURES.md`](FEATURES.md); section 10a of this
ledger maps the capability groups that grew up around the emotion work.
Everything else in the
program is upstream's own, including
its existing small-machine machinery: proxies for large files, preview quality
tiers, hardware decode where it wins, and the swap-friendly design of the
playback cache.

## The visual model shelf (`visual_sense.py`, 30 doors)

- **Every model on the shelf, and the one runner that drives them.** The
  picture reader grew from five hard-wired doors to a **shelf of thirty
  ONNX models** - TransNetV2, MoViNet-A0, V-JEPA-2, a film-shot classifier,
  a scene graph, Depth Anything V2 and MiDaS, FastSAM, SegFormer-B0,
  ByteTrack, DINOv2, CLIP, SigLIP2, RAFT, DOVER and the LAION aesthetic
  predictor, ViNet-S, SMBlurDetect, MoveNet pose, MediaPipe hands, EyeGaze
  and MobileGaze, MicroExpNet, SyncNet, an AQA head, Florence-2, UForm and
  both SmolVLM2 sizes - behind **one generic runner** and ten decoders
  (`logits`, `prob`, `embedding`, `depth`, `masks`, `boxes`, `keypoints`,
  `segments`, `scalar`, `flow`). A door is a registry row: file, size,
  licence, tier, input size, layout, decoder and consumer. Point `modelId`
  at another checkpoint of the same class and nothing else changes, which
  is what makes a bench a one-line swap. [VISUAL-MODELS.md](VISUAL-MODELS.md)
  is the table, generated from the registry so it cannot drift.
- **Three readings the shelf needed anyway, and they need no model.**
  `composition` scores where the eye lands (distance from the nearest third
  intersection, left-right balance, headroom); `motion_blur` measures
  whether each frame's transitions are steps or ramps, per axis - a smear
  turns a step into a ramp along the axis it ran, so a pan's smear reads as
  blur without a reference frame; `tracks` links per-frame boxes into
  identities by overlap and velocity, which is what tells a cut whether the
  subject it framed is the subject the next shot inherits.
- **What the AUTO EDIT button spends now.** `measure_clips` adds
  composition to the sheet's score and a blur veto beside the technical one,
  so a clip whose "motion" is a pan's smear sinks behind a clean one, and a
  shot composed on a third beats a centred one. The rows carry
  `composition` and `blur`, and `CONSUMERS` names what spends each.
- **A door installs itself from the Hub, in three calls.** `hf_search`
  asks the Hub's own API for ONNX repos; `hf_files` lists the ONNX files in
  one repo with their sizes; `download` fetches the file the operator picks
  - `hfRepo` + `file`, or a row's own verified repo, or any `url`. A gated
  repo takes `token` or `HF_TOKEN`, and the token is never echoed back. With
  `sha256` the digest is checked before anything is kept; without it the
  digest that arrived is **pinned** in the folder's `index.json` and checked
  on every later download of that file, so a swapped file is caught from the
  second read on. Four rows carry a repo verified by a real download here
  (`transnetv2`, `depth-anything-v2-small`, `dinov2-small`, `clip-vit-b32`);
  the rest name their upstream page and take a repo from `hf_search`, because
  a guessed file URL is worse than none.
- **The folder the app downloads into is the folder the reader reads.**
  The reader now resolves the app's own `cutout-models` folder the way the
  sound reader does, so "download it in the model page and the picture reader
  uses it" is true without either side knowing about the other.
- **Verified on real weights, not on shapes.** In this tree: TransNetV2 found
  a cut at frame 39 of a synthetic 100-frame clip at p 0.9996 (its input is
  100x27x48 channels-last, raw 0-255 - the row carries that, and the runner
  grew a non-square aspect to hold it); Depth Anything V2 produced a 518x518
  map with the near/far split the synthetic frame deserved; DINOv2 produced a
  CLS embedding (its output is `(1, 257, 384)`, so the decoder pools the CLS
  row instead of flattening every patch into the "embedding").
- **Twenty-eight new family actions, and the guards to match.** The visual
  family is 38 readings behind one door; the family table, the schema's
  `action` enum, the `modelId` enum and the count guard (`members == 82`
  after the generation merge added the sound model's fifth action) all
  moved together, and the visual selftest grew from 21 checks to 48 - the
  shelf's rows, **every one of the thirty doors through the real runner** with
  a stub session standing in for the weights, the Hub URL and the pin, the
  enrichment and both vetoes. A door that cannot decode its own output shape
  now fails in CI rather than on a user's clip.
- **A picture row in the window, with digests that were computed, not
  guessed.** Settings > Models carries "Picture models" beside the sound
  row: TransNetV2, Depth Anything V2, DINOv2 and CLIP's vision tower, 172 MB
  as one set, fetched through the same verified path as every other model
  (`concat_host::visualmodel` is `soundmodel`'s twin) into the folder the
  sidecar reads. The four are rows in `concat-vision`'s table and in
  `models/manifest.toml`, each digest computed from the file this branch
  downloaded. The other twenty-six doors stay per-model Hub installs.
- **The sheet spends what is installed, and says what it skipped.**
  `measure_clips` runs at most `enrichDoors` (default 3) of the shelf's cheap
  doors per clip - a measured taste prior (blended at a tenth of the score),
  shot type, depth and pose - on the frames it already decoded, with a
  session cache so a model loads once per process. With nothing installed the
  sheet is the classical one and costs a `stat()` per door; `enrich: false`
  forces that path. The four captioning rows are `vlm: true` and the generic
  runner refuses them with a pointer to `describe_scene`, rather than feeding
  a chat model a 3x224x224 tensor.

## The picture reader (`visual_sense.py`)

*(The earlier state of this work, kept for its record of what the gather
spends; the counts here - sixteen readings, five hard-wired doors - are
that era's, and the "not wired yet" list below it has since been closed:
the shelf section above is the current word, and the enrichment doors
are spent by `measure_clips` itself.)*

- **The edit can see what a shot does, not just what it looks like in
  one frame.** `concat-mcp/sense/visual_sense.py` samples the frames a
  clip actually plays and measures per-frame optical flow (mean, peak,
  peak time, onsets), the camera's own travel (pan / tilt / zoom /
  static from the flow's homography, and which way it goes:
  `left`/`right`/`up`/`down`/`zoom_in`/`zoom_out`), the shot scale from
  the subject's area, audio-visual sync, scene cuts, the technical read
  (sharpness, noise, brightness, contrast, letterbox, blown highlights),
  the palette, and a classical saliency map, behind the eighth family
  door, `sense_visual`. The classical layer needs no model; a door that
  is missing refuses with the reason.
- **What the gather spends, not what it measures.** `measure_clips` is
  called once per slot after the contact sheet: it ranks the candidates
  on their combined `visualScore` and vetoes a soft, noisy, letterboxed,
  flat, dark, blown or self-cutting clip behind one that passed. The
  choice re-checks the veto. The chosen shot's in-point lands a quarter
  second before its motion peak (through the new `setClipSource`
  command, which moves the source frame without moving the timeline).
  The continuity gate reads the travel word too: a pan left that meets a
  pan right on the seam is the one cut the picture itself calls wrong.
  The Ken Burns drift is skipped on a shot the read found already moving
  - the redundant push the camera read exists to prevent - and a still
  clip in a slot the continuity gate flagged as too still gets the push
  instead. The continuity manifest carries `motion`, `motionMin`,
  `dominantDirection` and `shotScale`, so the gate's motion, scale and
  stillness rules stand on measured picture rather than a gate that had
  to stand them down for missing fields. Captions move their band away
  from the saliency peak under each line. `measure_clips` rows are
  parsed by `visual_read.rs`, and `every_visual_reading_has_a_consumer`
  holds every field to a named consumer or a stated reason.
- **The bench is the evidence.** `bench {cuts, pauseCuts}` reports
  whether the cuts that landed on motion peaks score higher than the
  ones that landed on pauses. It is a measurement, not a claim, and it
  is what a future change should read before it moves a cut again.
- **What was honestly open then, and where it stands now.**
  `analyze_scenes` and `track_subject` still feed stock inspection;
  `palette` is recorded and spent by the continuity seam; the doors are
  wired through `measure_clips`'s enrichment (see the shelf section
  above). The remaining benches, in order: action class, masks, visual
  similarity on the cut stage.

## YouTube package (2026-11-24)

- **The AUTO EDIT plan carries a publishing half.** A `youtube` object
  names the mode (`short`, `reel` or `longform`), the creative profile
  the narration's words support, five title directions tied to the
  brief's actual payoff, three thumbnail concepts with the `frameAt`
  second to sample, up to three transcript-backed Short windows with
  their measured scores, and a section-by-section retention map with the
  one fix the edit vocabulary can apply. See
  [`docs/YOUTUBE.md`](YOUTUBE.md).
- **The Short finder measures instead of guessing.** It slides whole
  transcript lines to the target length and scores the opening question,
  the delivery intensity, a payoff phrase, the spoken coverage and the
  duration band. It keeps the top three and refuses two candidates that
  start within five seconds of each other.
- **The package is honest about its limits.** Titles carry the brief's
  promise, not a new claim. Thumbnails are frames and text, not rendered
  images. Short scores rank candidates inside one run; they do not
  predict views or retention.
- **The quality report also checks the spine.** Two more plan-level
  checks: every segment names a visual type, and the segments cover at
  least 95% of the measured runtime. They sit beside the hook, payoff,
  retention, repeat, title, thumbnail and Short checks.
- **Each Short is an actionable package, not a window.** A Short now
  carries the parts of its score, a standalone check with its reason,
  the frame to sample for its thumbnail, its vertical reframe, its
  caption treatment and the title direction that fits it. None of these
  is a rendered Short; they are the decisions a Short project starts
  from.
- **The profile is spent, not labelled.** `youtube.profilePlan` records
  the pattern-break density, motion intensity, caption weight and B-roll
  qualifier the creative profile chose, and the plan applies them: the
  style's motion intensity, the caption weight, the pattern-break count
  and a third stock query all come from it. The measured hook, turn,
  payoff and retention risk still win.
- **The package carries a plan-level quality report.** `youtube.quality`
  checks the hook length, payoff position, measured retention risks,
  neighbour repeats, title count, thumbnail frames and Short bounds, and
  returns `pass`, `warn` or `fail` with the value behind each check. It
  says it cannot see a black frame or a clipped sample; `watch_render`
  and `craft_critique` do that.
- **The plan test covers the package.** It asserts the mode, profile,
  five titles, three thumbnail frames, a non-empty Short list and one
  retention entry per section. The plan remains valid to `plan_validate`,
  which accepts the additional section without requiring it.

## Hardening pass (2026-11-24)

- **The panic save runs once.** A panic inside the last-chance save used to
  re-enter the panic hook and recurse; `logs::run_panic_save` now guards
  with `IN_PANIC_SAVE` and logs the second entry. The save still cannot
  survive `panic = "abort"` itself, and the comment says so instead of
  implying `catch_unwind` can.
- **AUTO EDIT names its slow stage.** `StageRecord` carries `elapsedMs`;
  the runner fills it for completed, warned and failed stages, and a
  resumed stage reports `0`. `docs/MCP.md` tells the agent to read it.
- **The plan test checks the plan's shape.** `the_plan_the_run_writes_validates`
  now asserts the five story roles, the retention analysis, the variety
  counts and a non-empty `signalLog`, not only that the validator accepts
  the document.
- **Every unsafe block has a SAFETY comment.** The count is 108 blocks and
  108 comments; `scripts/ci/check-unsafe-safety.py` fails the format job
  when a new block arrives without one.
- **CI runs the headless smoke and a 4 GB cap.** `cargo run -p concat --
  --smoke` now runs on every change, and `scripts/benchmark.py
  --memory-limit-mb 4096` holds a generated preview and render to the
  target laptop's address space.
- **The smoke runs, it does not compile.** The dev profile now carries the
  same `debug = 0` as the test and doctest profiles, so its artifacts are
  the ones nextest already built, and a `Build the headless binaries` step
  pays the window binary's Slint codegen and link once. The smoke and the
  4 GB benchmark reuse that build. Their ceilings are 60 and 40 minutes,
  with room for a cache miss; a timeout is a failure, so the number is for
  hangs, not for a slow compile. The engine job also puts the fetched
  FFmpeg's `bin` on `PATH`, so the 4 GB benchmark can generate the clip it
  measures instead of stopping with "no --video and no ffmpeg".
- **Translated READMEs point at this fork.** Downloads, releases, issues,
  discussions, star history and contributors now name
  `coreselfmastery/FUNCUT`, with a line crediting upstream Concat.
- **`main` requires a pull request.** Branch protection now requires a PR
  (zero approvals), the three `ci.yml` checks, admins, conversation
  resolution, and still refuses force pushes and deletions.

## The sound model layer (`sound_model.py`)

The reader measures; this layer names. YAMNet (521 AudioSet classes, 3.7 M
weights, 16 MB as ONNX) says what a file contains, and CLAP puts audio and
text in one 512-d space so the Director's written description can be
compared with the audio itself. Both are Apache-2.0 and both are optional:
numpy and ONNX Runtime are used when installed, never required, so a stock
install behaves exactly as before and says `model: absent` when asked.

The upgrade was measured before it was believed. On the 530 shipped sounds,
same labels, P@64, CLAP beats the measurements on transitions (0.62 against
0.38 - the role the reader was weakest at) and loses where physics is the
point: risers 0.31 against 0.44, textures 0.31 against 0.42. The fused
ranking therefore weights the two **per role**, fitted on that table, and on
transitions the weight on the measurements is zero, because there they drag
the model from 0.62 down to 0.42.

Cost, measured on this box: 530 assets indexed in **136-140 s** (0.26 s per
file, including the measurement pass and two decodes), a 3.2 MB index, and
**0.1 s** to rank all 530 from the cache - one text embedding and a matrix
multiply, no inference on the playback path. The cache is stamped with the
model files' size and mtime and with `MODEL_INDEX_VERSION`, which had to be
bumped mid-session when the YAMNet aggregation changed meaning: a cache that
cannot see a change lies.

The CLAP front-end is reimplemented in numpy and verified against the
reference extractor to **1e-5**. Three details cost a debugging session
each and are documented in `docs/SOUND-MODEL.md` §8 for anyone porting it:
`10*log10` floored at -100 (not `log10`), the slaney filterbank (not the
torchaudio one), and tiling `floor(10 s / length)` then zero-padding (not
tiling to length and truncating).

Not wired yet, and named so the next change is mechanical: the sidecar is not
registered in `concat-mcp/src/sense.rs`, the Director does not consume the
ranking, the settings sheet has no CLAP row (`ModelData` in
`src/crates/concat/ui/dialogs/settings.slint` already has every field that
row needs), and the music join - beat grid and sections from the Rust
analysis beside the CLAP music embedding - is not made.

## Sound generation: three small models that write audio

The reader names a sound; three more models write one, in the same
`cutout-models` folder and behind the same `sound_model.py`:

- **TinyAudio-MF** (`sfx-small`, 87 M, MIT) - a one-step mean flow,
  10 s mono at 44.1 kHz. Measured 11.5 s for 3 s of sound on four cores:
  the baseline accent.
- **Stable Audio Open Small** (`sfx-large`, 341 M, Stability AI Community
  License) - eight distilled steps, 11.9 s stereo. Measured 23.5 s for
  4 s: the hook.
- **TinyMusician** (`bgm`, ~135 M, CC-BY-NC 4.0) - MusicGen small as
  ONNX, four codebooks, 32 kHz. Measured 38.3 s for 3.9 s: the bed, and
  the reason the bed is written only for a short cut.

The download side is the existing one: three sets in
`concat-host/src/soundmodel.rs` (`SFX_SMALL`, `SFX_LARGE`, `BGM`), three
rows in the settings sheet beside the reader's, the same
`.part`-then-rename download, digest check and remove. The files are
renamed on the way out of upstream so the table holds three layouts
without a directory scheme: `sfx-small-*`, `sfx-large-*`, `bgm-*`.

The write side is `generate` on the sound-model family - `kind`,
`prompt`, `seconds`, `seed`, `steps`, `threads`, `project` - which lands
the file in `<project>/generated-audio/`. `sounds_add` and `bgm_import`
grew a `file` argument that copies a local file into the project's own
`audio` / `bgm` folder exactly as a shelf id is copied, so a generated
accent and a shelf accent are placed by the same code.

AUTO EDIT spends them in two places and falls back on measurement, not
on configuration: the sfx stage writes each accent (the hook with
`sfx-large`, the rest with `sfx-small`) and switches to the shelf for the
rest of the run when the model says it is absent; the music stage writes
the bed when the cut is 8 s or shorter - its decoder has no usable
cache, so cost is the square of the length - and keeps the shelf for
longer cuts. See [docs/SOUND-GENERATION.md](SOUND-GENERATION.md).

The three licences are not equal, and the layer now says so instead of
leaving it to the reader:

- TinyMusician's repository carries no licence file, but its card names
  `facebook/musicgen-small` as its base, and those weights are
  **CC-BY-NC 4.0** - an export of them inherits it. The table, the
  settings row and the reply all say CC-BY-NC now; "unclear" was wrong.
- `generate` refuses `bgm` in a project whose `creative-brief.json` says
  monetized (`reason: "licence"`, before anything is loaded), and
  AUTO EDIT's plan is monetized by default - so the bed it writes for a
  monetized cut is a warm ambient pad from `sfx-large` (community
  licence), asked for after the music model refuses. A project marked
  non-monetized still gets the music model.
- `generate` writes `<file>.licence.json` beside what it writes, and
  `sounds_add` / `bgm_import` read that record: a non-commercial bed
  cannot be imported into a monetized edit even if the caller's request
  says otherwise, which is the same authority rule MobyGratis follows.

Two limits are now answered before the load rather than after: the
generator measures the model's bytes against `MemAvailable` and refuses
with `reason: "memory"` when a kind would push the laptop into swap, and
sessions are built inside a call and released when it ends, so nothing is
held between calls. Threads default to half the cores (at most four), so
the editor keeps one to draw with.

The download is one table now: `concat_host::soundmodel::set_by_id` is
read by the settings sheet's rows, by `models_list` (which grew a `sound`
list of ids, sizes, licences and what is on disk) and by
`models_download { kind: "sound", id: ... }`, so a headless run and the
sheet fetch the same four sets - `sound-models`, `sfx-small`,
`sfx-large`, `bgm`.

## The sound reader (`sound_sense.py`)

- **The shelf now has an ear.** `concat-mcp/sense/sound_sense.py` decodes a
  sound and measures what it is - duration, peak and RMS level, crest,
  attack, body, decay, transients, band balance, spectral centroid,
  flatness (noise against tone), spectral flux (does the spectrum move),
  level climb - then scores six cut-time roles from those numbers with the
  evidence returned beside each fit, and reports where a manifest's
  `syncAt` disagrees with the file's real peak. Four tools:
  `describe_sound`, `rank_sounds`, `check_placement`, `index_library`; 37
  stdlib selftest checks in CI.
- **What it found in the bundled 530.** One pass in 141 s, 57 MB peak RSS.
  Against `syncAt`: 30% of the files are off by more than 100 ms and 15%
  by more than 300 ms - a maximum of 3.02 s - so an accent chosen for a cut
  was landing up to three seconds from it, and nothing downstream could
  tell. Roles over the shelf's own categories: Impact → `action_impact`
  30/83, UI → `gentle_entrance` 47/81, Ambience → `cinematic_reveal`
  15/27, Notification → `gentle_entrance` 25/28.
- **Where it is weak, said plainly.** `quick_transition` scores 1.7x the
  uniform baseline at P@64 against the curator's labels (foley and digital
  sweeps measure like whooshes); every other role is 2.4x to 6.1x. The
  reasoned audit, the measurement glossary and the per-category table are
  [`docs/SOUND-SENSE.md`](SOUND-SENSE.md).
- **Not wired yet.** No Rust call site invokes it; §6 of the audit names
  the exact places that would (`sounds.rs::search`, `bgm_search`,
  `sfx_queries_for_emotion`, and the critic's audio stage).

## AUTO EDIT's direction pass (`.15` tree)

- **The one-click edit auditions three films.** The deterministic fallback
  scores an evidence-first documentary, a kinetic explainer and a cinematic
  essay from the transcript's topic words, the frame, the runtime and the
  measured delivery; the strongest sets the style bible, grade family,
  caption hand, motion hand, sound world and B-roll vocabulary, and all
  three stay in `retention.creativeAlternatives` with their scores and the
  reason.
- **The five-beat skeleton is written, not implied.** Hook, curiosity gap,
  progression, payoff and ending become the plan's `sections`; a longform
  cut gets an intro, a re-hook at the retention dip, a CTA and an outro.
  The curiosity gap prefers the first measured question over the first
  sentence.
- **Retention is measured.** The pass names long low-energy stretches,
  repeated three-word explanations and cuts that keep the same act and
  mood in `retention.analysis`, then moves pattern breaks to those times.
- **Variety is rotated.** The plan records `visualVariety` (shot scales,
  entrances and B-roll categories actually used) and rotates shot scale,
  entrance and query style so no two neighbours repeat; the gather stage's
  clip-id, frame-hash and transition no-repeat rules still own the pixels.
- **The Director prompt carries the same contract.** Story architecture,
  retention analysis, visual variety, beat-aware cuts, three directions and
  topic-specific direction are named in the AUTO EDIT prompt even when the
  user's request is one line.

## Crash safety and installer honesty (`.15` re-cut)

- **A panic saves before it aborts.** The shipping profile is
  `panic = "abort"`, so a worker save can never finish. The panic hook now
  calls a registered save callback, and `Studio::save_now` writes the
  document synchronously on the panicking thread. A failed save is logged,
  not raised from the hook; the hook never waits on the callback lock.
- **The installer no longer installs another project by accident.**
  `install-linux.sh` leaves the upstream fallback empty unless
  `--use-upstream` asks for it, and a fork with no release fails with that
  instruction instead of silently taking Concat's build.
- **The audit is checked in.** `docs/AUDIT-2026-11-24.md` records the
  findings from the second pass and what remains, and `KNOWN_ISSUES.md`
  links to it.

## The native 3D scene layer (`.15`)

- **A comp can carry a real 3D scene.** `NodeKind::Scene3D` holds box,
  plane, sphere, cylinder and torus objects with position, rotation,
  scale, spin, colour, metalness, roughness and emissive; the comp's own
  `Camera3D` path supplies `at`, `x`, `y`, `z` and optional pitch, yaw,
  roll and fov stops.
- **The renderer is native CPU.** A z-buffer, per-pixel Phong, near-plane
  clipping and specular from the real eye; no GPU path, browser or
  JavaScript runtime. The measured cost is about 0.7 seconds per
  1920x1080 frame for the four-object showcase.
- **Two authoring ops open it.** `add-scene3d` and `set-scene3d`; the
  preset shelf grew to 33 with `funcut.scene3d.showcase`, and the
  authoring vocabulary to 30 ops.
- **Routing is explicit.** A comp whose only engine-specific feature is
  `scene3d` resolves to native even when the Chromium sidecar is installed;
  a comp that also carries markup keeps Chromium and warns that it cannot
  draw the scene. See section 78 for the full unit.

## Headless AUTO EDIT (`.14`)

- **AUTO EDIT is one MCP call.** `auto_edit` runs the window's fixed
  spine - handoff, audio repair, transcribe, voice signals, understand,
  plan, timeline, gather, captions, motion, music, sfx, preview, revise,
  timeline-ready, verify, watch - through the same `Runner` and the same
  `auto_edit_program` the button uses. It is the 114th catalogue tool and
  the 106th on the director's default surface.
- **The source is not the edit.** `copy` defaults to true: the call
  copies the project to `<name> edit`, rewrites every media path in the
  copy's `concat.json` (inside files stay inside; outside files are
  copied into the sibling's `media/`), and runs there. A second run
  takes `edit 2`, never over the first.
- **The reply is the run's state.** The tool returns the terminal
  `state` (`completed`, `completed-with-warnings`, `failed` or
  `cancelled`), the stage receipt, the report path and the project to
  open. Failed and cancelled runs are error outcomes carrying the same
  state, so an agent reads the stage that stopped it.
- **It leaves a cut, not a file.** The fixed spine has no Export stage:
  it saves the editable timeline, verifies the saved cut and watches it.
  `export_start` on the returned project is the next call when a file is
  wanted.
- **Narration audio is the door.** The headless tool refuses a project
  with no audio narration outside `bgm/`; the talking-head extraction
  remains the GUI handoff's work.
- **The sandbox path is documented.** README now carries the release
  installer, clone, native setup, build, MCP config and the `auto_edit`
  call; [`docs/SANDBOX.md`](SANDBOX.md) is the full recipe - install,
  headless server, client config, edit, export and the failure messages -
  and `docs/MCP.md` carries the contract and the tool table.

## The one-engine motion surface

- **One engine name, two internal renderers.** `EnginePreference::route` now
  answers `surface` (Chromium, the product-facing engine) and `renderer` (what
  will actually draw the comp), with a stable `reason` and the `delegated`
  features. A comp with paths, mattes, 3D, rigs, adjustment layers or a
  supported effect keeps the Chromium surface and delegates to the native
  rasterizer instead of exposing a second engine choice.
- **Lottie routes to the native rasterizer.** `Comp::needs_lottie()` walks
  nested comps; a Lottie comp no longer falls through to Chromium's warn-and-drop
  path. The native `rasterlottie` player draws the vector/solid subset and
  warns about the rest.
- **Every motion reply says the route.** `motion_inspect`, `motion_frame`,
  `motion_preview`, `motion_bake` and `motion_presets` carry `route` (or a
  per-preset route), so an agent sees the decision before paying for a bake.
- **The tests hold the contract.** Markup stays on Chromium with a missing
  sidecar; a simple comp falls back to native with `sidecar-missing`; a
  native-only feature is delegated under the Chromium surface; a Lottie comp
  routes to native; a requested native surface is reported as `requested`.
- **`remap` is the programmatic-video primitive.** It samples `time` or a
  numeric track, maps an input range onto an output range, and writes a
  target track - with `clamp`, a curve and a sample count. An emotion
  signal becomes a property range without hand-written keys.
- **Frame and preview caching.** `motion_frame` and `motion_preview` keep
  their PNGs under `motion/`, keyed by comp hash, engine, width and time;
  a repeated look is a file read and says `cached: true`.
- **Parallel preview.** `motion_preview` splits its samples across the
  available cores (capped at four), then restores time order. One core
  keeps the sequential path; the sidecar is a process per call and the
  native engine shares only its font registry.
- **Capability inventory.** `motion_presets` carries a `capabilities`
  document - nodes, animation, shapes, effects, graphics, text, render
  modes, delegated features and the exact Chromium limits - so an agent can
  plan against the engine instead of discovering its edges at bake time.
- **The timeline door.** `motion_bake {place: true}` bakes and places a
  `ClipKind::Motion` clip in one call; the clip references the comp and
  records the engine that drew it. `AddMotionClip` now takes the comp's
  own duration, and the Motion page passes it, so a sting is not stretched
  to five seconds and a long card is not cut off.

## 0. Latest director pass: one style bible, a retention contract and real generative media

- The plan now carries a **`style` bible** (name, palette, grade, caption
  system, motion hand, sound world, footage treatment, continuity rules) and
  a **`retention` contract** (hook, turnAt, payoffAt, patternBreaks,
  openLoops). `plan_validate` makes both `creativeReady` blockers and checks
  that the style's grade, caption accent, duck depth and footage orientation
  agree with the plan's own fields. The deterministic AUTO EDIT fallback
  writes both too, so the same gate judges the one-click path.
- `prompts/style_bible.md` defines the one-look contract; the Director is
  told to run a three-concept bake-off before it commits, and to keep the
  style through stock, stills, generated images and Chromium comps.
- `prompts/ai_media.md` documents the installed Higgsfield CLI as the
  generative door (Nano Banana 2 style keys, GPT Image 2, Seedance 2.0,
  Gemini Omni, Multi-Image to 3D, Seed Audio), the style-key reference
  workflow, and the honest fallback when no generator is installed. The
  AUTO EDIT prompt checks whether `higgsfield` exists and says which path
  the run must take.
- `prompts/motion_comps.md` now documents the 3D camera (`set-camera` with
  `depths`, `NodeKind::Camera`) and bone rigs (`NodeKind::Rig`), including
  the vertical-reel composition rules, so the Director has the Chromium power
  the presets alone did not show.
- The live stock shelves are documented as **video-only** in the tool
  description and in the AUTO EDIT prompt: there is no stock-photo result in
  this build. A still comes from `preview_frame`, a generated image, or a
  Chromium comp; a 16:9 clip in a 9:16 reel is filled and reframed, never
  letterboxed.

## 0a. Previous director pass: 25 plain phases, 18 cuts, recipes and a token budget

- The Director ladder is now **25 phases numbered 1–25**, with no lettered
  sub-phases. `DIRECTOR_PHASES`, `DIRECTOR_PHASE_LADDER` and the pane's tests
  agree on the same sequence, so a harness line cannot advance the wrong rung.
- The plan's cut vocabulary grew from 12 to **18**: `cutaway`, `insert`,
  `reaction`, `cross`, `freeze` and `contrast` join the original twelve.
- `prompts/signal_recipes.md` turns the 50+ `voice_signals` readings into a
  seam score, a cut density and a cut type, with a conservative fallback for
  low confidence and a named-unmeasured rule for absence.
- `prompts/emotion_to_edit.md` gives all seven emotion labels (and intensity)
  a pace/cut/caption/sound/grade/motion/duck recipe, so the emotion read is
  spent on the timeline rather than cited.
- `plan_validate`'s signal gate now requires every `signalLog` cut entry to
  land on a real segment boundary; a log at an arbitrary time is no longer
  evidence that the voice read drove a cut.
- `prompts/token_budget.md` estimates a 10-minute cut at 250–500k tokens
  (800k hard stop) and lists the reads that can be compressed without
  cutting the hook, the turn, the contact sheet, the frame proof or the
  whole-cut watch.
- The AUTO EDIT prompt now asks for a `timeline_read` after every batch and
  a live `timeline_seek` when the window owns the server, so the edit is
  visible as it is made. The deliverable stays the editable timeline; no
  export is forced.

## 1. Memory: fixed sizes versus the machine's own

Upstream's frame cache was already a share of installed RAM (a sixteenth,
clamped 256 MB to 1 GB). Every other cache that matters on a small machine
was a constant, tuned on workstations. This fork makes them all answer the
same question. A "small machine" is **6 GB of RAM or less** - the class of a
budget laptop - and nothing changes at all on a machine with 8 GB or more.

| Cache | Where | Upstream (raw) | FUNCUT on a small machine | On 8 GB+ |
| --- | --- | --- | --- | --- |
| Frame cache (decoded pictures) | `concat-media`, `ReaderPool::frame_budget` | 1/16 of RAM, 256 MB - 1 GB | **unchanged** (this was already right; on 4 GB it means 256 MB) | unchanged |
| Warm decoders kept for scrubbing | `concat-media`, `ReaderPool::readers_for` | 8 open decoders | **4** - a decoder holds tens of MB of its own buffers; the 5th reopens at the price of one seek | 8 |
| In-memory stills (title drags) | `concat-media`, `stills_for` | fixed 24 frames | **8** (rides the frame budget) | 16-24, by the budget |
| Title paintings (live redraw) | `concat-host`, `live_budgets` | 128 MB budget, 512 MB ceiling | **~42 MB / ~170 MB** | unchanged |
| Decoded audio spans kept mapped | `concat-host`, `memory_cache_cap` | 64 spans | **16** (they are file-backed; the kernel can evict either way) | unchanged |
| The export's own frame pool | `concat-export` | fixed 512 MB beside the encoder | **a share of RAM** like the editor's own pool | now RAM-sized too (1 GB at 16 GB+) |
| The CLI renderer's pool | `concat-cli` | fixed 512 MB | **a share of RAM** | as above |

What that means on a 4 GB laptop cutting a 20-minute YouTube video:

- The editor's caches now add up to roughly **350-450 MB** where upstream's
  fixed sizes added up to **900 MB - 1.2 GB** - beside the encoder, the GPU
  driver's own share and the desktop itself, all competing for the same 4 GB.
- The export path was the sharpest edge: upstream opened a *second*, fixed
  512 MB frame pool on top of the encoder and the compositor during an
  export. On this fork the export pool is 256 MB (the machine's share), the
  same as the editor's.
- The idle-decoder sweep (close after 10 s unused) is upstream's own and
  stays; the fork only halves how many sit warm in the first place.

What it costs on a small machine: a fifth file scrubbed back and forth
alongside four others pays one seek per jump; a ninth title dragged at once
is painted again instead of held; undo history across a long voiceover
session re-decodes a little more often. None of these are visible in normal
editing - they are the difference between *held longer* and *held at all*.

Where the detection lives: `concat-media`'s `memory` module (upstream had it
in `concat-host`; the fork moved it down one crate so the export and the
command-line renderer - which hold pools of their own - can size them for
the same machine). The line itself is `total <= 6 GiB`, tested from both
sides.

## 2. The feature: the OpenVid stock library

The library pane grew a fourth stock page beside Media and Audio:
**OpenVid** - 937,957 stock clips from the OpenVid-1M dataset on Hugging
Face (the Pixabay, Pexels and CelebV shelves cut to 512x512, and the WebVid
shelf of 720p and 1080p landscape footage, each clip with a caption and
quality scores beside it), searched in a local index, fetched one clip at
a time. The same library is scriptable: seven `openvid.*` tools on the MCP
server and JSON-RPC API (the seventh, `openvid_search_batch`, shops a
whole plan's B-roll list in one round trip), so an agent can search by
caption and quality
numbers, fetch and place clips without a window.

**How it stays small.** The dataset is 7.5 TB; what this machine holds is
one SQLite index of 435 MB (six hundredths of one percent), downloaded
once from this repository's releases and checked against a digest. Every
search - captions, quality floors, camera motion, duration, shelf, frame
shape - runs against that index in milliseconds and costs no network.
The index knows each clip's byte range inside the dataset's data files,
and Hugging Face's CDN honours a Range header, so fetching a clip is one
ranged GET of the clip's own size. A clip lands in `<data>/openvid/clips`
and is copied into the project's own `openvid` folder when it is laid on
a timeline, so a project owns its files the way a sound's copy does.

**What it costs on a small machine.** The index connection keeps
SQLite's default two-megabyte page cache; nothing about the library is
resident beyond that and the page of results on screen. The captions in
the index are zstd-compressed against a dictionary the index carries, and
a page of forty decompresses in well under a millisecond. The one-time
download is the only large moment, and it resumes if it is interrupted.

**The honest parts.** The dataset's metadata carries no frame sizes. What
the clips' own MP4 headers say, once read: the Pixabay, Pexels and CelebV
shelves are 512x512 squares (cut for text-to-video training) and the WebVid
shelf is 720p and 1080p landscape. A clip's frame size is read from its
own header the first time it is fetched - the end of the file its shelf
puts its `moov` box on, so one small read - and kept in a side table. The
first shape filter also takes a one-time census: a sixteen-clip sample of
every shelf, measured the same way in parallel and remembered, whose
unanimous verdict widens the filter to that shelf's unmeasured clips - so
Square finds the three square shelves at once and Horizontal the WebVid
shelf, without measuring 938,000 files - while a clip its own header has
spoken for is never overruled by its shelf's sample. Nothing vertical has
been measured in this library; the vertical filter says so in words
rather than returning everything quietly, and the page's note tells
someone filtering for vertical footage how a square clip still sits on a
vertical timeline. Search words are matched over the first 300 characters
of each caption - the scene descriptions - and everything past that is
one `openvid_get` away.

## 3. The feature: the background-music library

The library pane grew a fifth page beside Media, Audio and OpenVid:
**Music** - 1,025 whole CC0 background tracks (FreePD) plus 166
MobyGratis tracks (free for non-commercial use only) on two shelves,
searched locally, fetched one track at a time. FreePD is the Internet
Archive's
mirror of Kevin MacLeod's CC0 library (~1,000 tracks, grouped the way
freepd.com grouped them); Lo-Fi is Moby's MobyGratis instrumentals as the
OpenLo-Fi pack (166 tracks, 10 categories). Both shelves are scriptable:
five `bgm.*` tools on the MCP server and JSON-RPC API, so a person and an
agent see one library.

**How it stays small.** Nothing is bundled - not in the app, not in this
repository. A shelf's catalog arrives once (the Archive item's own file
listing, ~1 MB; the pack's own manifest, ~30 KB) and is kept, and a
track's audio arrives only when the track is picked, into `<data>/bgm`.
The Lo-Fi pack's whole audio sits in one 554 MB zip on a GitHub release,
and that zip honours byte ranges - so the library reads the zip's own
central directory once (~80 KB), measures every member's place and length
from its own headers (one ~4 KB ranged read a track, five at a time,
kept), and fetches a track as **one ranged read of exactly that track's
span**, inflated and checked against the CRC the zip itself carries. The
other 550 MB never moves; a small machine's disk never holds it either.

**What it costs on a small machine.** The catalogs are JSON held as one
`Vec` per shelf - a page of results is forty tracks - and nothing about
the library is resident beyond that and the tracks this machine has
actually played. The FreePD listing is 1 MB on the network once; the
Lo-Fi census is ~700 KB of ranged reads once; every fetch after that is
a single track's own size.

**The honest parts.** The zip and the manifest are pinned to the same
release tag, and a kept zip index is believed only while the live zip
still says the same total size - a zip that disagrees is read again
rather than misread. A Lo-Fi track's playing time is measured from its
own first MPEG frames (a Xing header's frame count exactly, a plain
frame's bitrate as the estimate a CBR track deserves); a track whose
length could not be measured is passed by a duration filter rather than
guessed at, and its card says "?" rather than a number. Nothing on
either shelf pays a licence: both are CC0 1.0, each card names its
artist, and `THIRD_PARTY_NOTICES.md` says where every byte comes from.

## 4. The feature: pause removal for voiceovers

Upstream records voiceovers well - count-in, teleprompter, retake, landing
the take on a lane under the picture - but cutting the pauses out of a take
was a manual business of scrubbing and splitting. This fork adds one button.

**Where it is:** the voiceover panel, under the transport, enabled once a
take has landed ("Remove silence" / your language's words for it).

**What it does, end to end:**

1. The take's file is streamed through FFmpeg - mono, 16 kHz - and folded
   into 20 ms windows, holding only one window at a time (the waveform
   module's own doctrine: an hour-long take costs the same memory as a
   jingle). A window is *quiet* when its loudest sample is under -40 dBFS.
2. A run of quiet windows **0.35 s or longer** is a pause; shorter gaps are
   the rhythm of speech and stay. Each pause is padded 60 ms a side so word
   onsets are not clipped, and padded pauses that touch merge.
3. Two guards keep a failed take from being edited instead of retaken: a
   take with nothing loud in it yields no pauses, and so does one whose
   pauses would leave under a fifth of a second of speech.
4. The pauses are mapped through the clip's in-point and speed onto the
   timeline and applied as **one** new edit command, `removeSpans` - one
   undo step, scriptable over the JSON-RPC API like every other command.
   The lane closes up behind the cuts (the app's own ripple semantics:
   other lanes keep their timing).

**How it is built** - the part that makes it robust rather than a bolt-on:

- The measurement (`concat-media`'s `silence` module) is pure past its
  input: six unit tests cover the finding, including one that writes a real
  WAV and reads it back through FFmpeg.
- The edit (`concat-project`'s `Command::RemoveSpans`) is a first-class
  command in the engine, alongside Split and Freeze Frame: spans are
  clamped into the clip, overlaps merge, a kept piece too short to stand
  alone folds into the pause beside it, the first piece keeps the clip's
  id and every look, later pieces are minted carrying the same looks, the
  way in stays with the first piece and the way out with the last, and
  keyframes are re-windowed per piece the way a split re-windows them.
  Eleven engine tests cover it: rippling, non-rippling, head/tail pauses,
  speed mapping, fade sharing, whole-clip coverage, no-ops, sliver
  folding, unsorted overlapping spans, old-document parsing, and NaN
  refusal.
- The window thread is never blocked: the measurement runs on the project
  thread pool and comes back as a message, the same shape as every other
  long thing the panel does.

**What it deliberately does not do:** it does not touch clips other than
the last take (select a clip, use the API's `removeSpans` if you want it
generally); it does not close other lanes' gaps; and it does not analyse
anything but a constant-speed clip - a clip with a speed curve is not one a
pause's place can be mapped onto, so the button waits until that is not the
case.

## 5. The feature: the built-in sound library

Upstream's Audio page has a Mine shelf and a design for a shelf of Concat's
own sounds, held back on "coming soon" because the assets repository it
reads has no manifest published. This fork ships the library itself.

**Where it is:** the Audio page's sidebar, "Built-in sounds" beside "My
sounds", with a search field, a category filter and a refresh button. The
MCP server grows two tools beside it: `sounds_search` and `sounds_add`.

**What it is:** 110 sounds, all CC0, in `audio/` at the root of this
repository - whooshes and swishes for transitions, impacts and cinematic
booms, risers and sweeps, ambiences (rain, wind, parks, dungeons), short
music beds, and UI clicks and digital pops. 7.1 MB in all; nothing ships
inside the app or loads at startup. The sources are Kenney's audio packs
and CC0 packs from OpenGameArt, each named in the manifest with the page a
reviewer can check the licence on, plus ten risers and sweeps generated
for this repository and dedicated to CC0. Every file was trimmed of head
silence, normalised to −1 dBFS and encoded Ogg Vorbis q5 at 44.1 kHz; every
entry carries its SHA-256, and the app checks a download against it and
deletes anything that does not match.

**How it reaches the app:** the manifest URL in `concat-host`'s `models.rs`
now points at this fork (`raw.githubusercontent.com/coreselfmastery/FUNCUT`)
instead of the unpublished upstream assets repository; each sound is
fetched on first use from the `audio-v1` release mirror, then the repository
itself, checked against its digest, and kept in the app's cache. The shelf
is upstream's own design all the way down - it was built and wired, only
unpublished - so the fork adds the UI it was missing (the sidebar row, the
search field, the category filter, the load and retry buttons) and a sixth
category, UI, with its word in all twenty-six locales.

**Search, both ways:** the shelf's field narrows the list as you type -
words ANDed and prefix-matched against each sound's name, id, category and
tags, the same rule the OpenVid search uses on captions - and the API's
`sounds.search` narrows by the same fields for agents, returning id, name,
category, tags, duration, bytes and whether the file is already local.
`sounds.add` downloads a sound if needed, copies it into the project's own
`audio` folder, imports it into the bin and - with a `start` - lays it on a
lane as one undoable step, exactly as the OpenVid import does for clips.

**What it deliberately does not do:** nothing is bundled into the binary
or fetched at startup; the shelf loads only when asked for, as upstream
designed. Only CC0 is offered - the shelf's own rule, and the licence every
curated pack actually carries - so nothing from the paid-for or
attribution-required libraries can appear on it; those still belong on the
Mine shelf, imported by hand, where they stay the user's own files.

## 6. The Intel graphics question, answered honestly

A Celeron's integrated GPU (Intel UHD/HD Graphics) is already used by this
program exactly where it helps, and deliberately not where it does not:

- **Drawing the preview and the export: yes, always.** The compositor runs
  on wgpu over Vulkan, and the Celeron's Intel driver (ANV) is a Vulkan
  driver. Every frame of the monitor and of an export is drawn on the iGPU
  in both upstream and this fork - nothing to enable.
- **Export encoding in HEVC or AV1: yes, automatically.** The encoder list
  tries Intel Quick Sync (`hevc_qsv`, `av1_qsv`) first when the export asks
  for hardware - many times faster than x265 on two weak cores, which is
  the difference between an export that sips CPU and one that owns the
  machine for an hour. This is upstream behaviour and stays.
- **Export encoding in H.264: on the CPU, deliberately, until the person
  names the GPU.** x264 makes a better picture per bit than the hardware
  H.264 encoders, and H.264 is the compatibility choice; the codebase
  measured this and chose quality. On a Celeron that means a 20-minute
  1080p H.264 export is slow - the honest advice is to export HEVC, which
  the chip does for nothing. Choosing GPU in the export sheet leads with
  the machine's own encoder for H.264 too, and that row now reaches NVENC
  as well as VAAPI.
- **Decoding: on the CPU on a small machine, NVDEC on a data-centre
  NVIDIA part.** The engine links VAAPI (the Linux decode API an Intel or
  AMD iGPU speaks) and NVDEC (NVIDIA's). On this class of machine the CPU
  keeps it, for two measured reasons: upstream found 8-bit H.264 - the
  format of essentially all YouTube footage - decoding *faster* on the CPU
  than through the iGPU-plus-copy-back path, and on Intel i915 drivers
  VAAPI has hung whole machines until reboot (upstream issue #70). A hard
  freeze is the one thing a "no compromises on this potato" build must not
  ship. A data-centre NVIDIA part (a T4, A100, L4 and the rest of the
  `Tesla` line) is the one card whose driver the app opens unasked, since
  that is the machine the headless director runs on; its model is read
  from `/proc/driver/nvidia/gpus`, so no driver is loaded to decide.
  Desktop cards and hybrid laptops stay on the CPU unless
  `CONCAT_HARDWARE_DECODE` names them, and the proxy system still covers
  4K sources with quarter-size copies that decode smoothly anywhere.

## 7. The feature: the Wyzowl sound effects, and a search that ranks

Section 5's library of 110 sounds grew by **320 CC0 sound effects from
Wyzowl's sfx-kit** (https://huggingface.co/datasets/wyzowl/sfx-kit) - a
collection built for video editors, with whooshes, swishes, zips, swipes,
reverse whooshes, risers and fallers, impacts, cinematic hits, booms and
bass drops, pops and transforms and shimmers, UI clicks, keyboard
typing, phone sounds, notifications, digital glitches, data and chart
sounds, foley materials, everyday props, mechanical switches, writing
and drawing, money, clocks, celebration and logo stings - **430 sounds,
4.4 MB more of Ogg, 11.5 MB in all**.

**What the metadata carries:** every one of the 320 arrives with more
than a name: a `description` ("A fast, crisp whip of air with a bright
edge and a little push behind it"), `useFor` lines ("Whip pans", "Fast
cuts between scenes", "Carousel and tab swipes"), and a `syncAt` point
- where in the file the sound's peak lands, the moment a move should
meet. The sounds themselves were only re-encoded: 48 kHz stereo and mono
Ogg Vorbis q5 out of the dataset's 24-bit WAV masters, no re-gain and no
trimming, because the dataset's loudness tiers (a *hard* whoosh is
louder than a *soft* one on purpose) and its timing metadata are the
product, and both must survive the conversion.

**Search, both ways, that ranks:** the search is now one implementation
in `concat-host` - `Catalogue::search` - asked by both the shelf's field
and the API's `sounds.search`, so a person and an agent are answered by
the same list. The words are still ANDed and still prefix-matched, but
they now match in six places instead of four - name, id, category, tags,
use-for lines and description - and where they matched says the order:
a word of the name counts most, then a tag, then the description, so
"fast whoosh" puts *Whoosh, fast and hard* ahead of a whoosh merely
tagged fast, and "card transition" finds the whooshes and swipes whose
use-for lines suggest cards. The little words that only glue a sentence
- "a", "the", "for", "with" - are dropped, so an agent's natural
"soft swish for a card transition" asks what it means and not one word
more; "in" and "out" stay, being what a zip does. `sounds.search` hands
the description, the use-for lines and the sync point back, so an agent
that cannot listen can still pick with the ears the metadata lends it,
and place by the moment a sound is for.

**Where the categories went:** the shelf's filter grew from six to
twelve - Whoosh, Impact, Riser, Motion, UI, Notification, Keyboard,
Digital, Foley, Writing, Ambience, Music - folding the dataset's own 28
categories into the ones a person browses by, each word translated in
all 26 locales. The dataset's own category words ride along in each
sound's tags ("swish", "zip", "notification", "foley"), so the search
narrows by them without a filter row of their own. A person hears a
sound the way the shelf always played it - a click previews it, fetching
it first (a few kilobytes now) when it is not cached; a plus or a drag
lays it on the timeline.

**What it deliberately does not do:** no `avoidFor` field is carried -
a search that matched what to avoid would find the wrong sounds on
purpose, and the descriptions say their own cautions in their own words
- and nothing of the dataset's pro extras (LUFS, true peak, rate ranges,
pairing advice) beyond the sync point, which is the one an agent can act
on. Everything else stays in the dataset, which the manifest's `source`
line points at.

## 8. The feature: the vision critic's three rungs

Upstream's `craft_critique` had two rungs: a measured pixel/audio baseline,
and a bundled 0.5B local model that flags visible defects. This fork adds
the third, and strengthens the first.

**The hosted rung.** `vlm.py` now speaks authenticated OpenAI-compatible
HTTP: a Bearer key travels with every request, so `FUNCUT_VLM_ENDPOINT`
finally works against endpoints that require one, and a saved provider
config (`vlm.json` in the app's own data dir) adds four free-tier hosted
vision APIs — groq (llama-4-scout), gemini (Flash models), zai (GLM vision
flash) and openrouter (`:free` models) — wired up by one MCP call:
`local_vlm {action:"configure", provider, apiKey}` (the key is masked in
every reply; `providers` lists the live table; `clear` removes it). A
keyed hosted entry is trusted even when its probe fails, so the critique
surfaces the provider's own 401 instead of silently dropping to pixels,
and a hosted entry unlocks the full six-axis prompt on its own. **The
privacy line is drawn in words everywhere it matters: a hosted provider
sends the contact-sheet frames to that provider's API; the local rungs
never leave the machine.** The full map is `docs/VLM.md`.

**The stronger baseline.** The no-VLM heuristic scorer measures more than
it did: overexposed frames (blown highlights were measured but never
consumed by any score), per-frame colour saturation and a whole-sheet
colour-starvation check, and an opening-frame hook check (a black, barred
or flat first frame costs the hook axis). The duplicate-shot dHash bug is
fixed — it sampled only the top ~2 of 18 grid rows before breaking at 64
bits, so two frames differing below the top border hashed identical and
duplicate detection was blind to the lower ~90% of every frame; the hash
now strides the whole frame. Confidence rises honestly from 0.45 to 0.5,
and the selftest covers every new path.

**The motion layer got faster and truer.** `Chromium::bake` honours its own
cache key: a bake whose manifest matches the comp hash, engine, engine
version, size, rate, alpha and frame count - with the frames still on
disk - answers without re-rendering (`cached: true` in the reply), so the
inspect -> frame -> bake iteration loop stops paying for a full re-render
every time. Bakes are clamped to 4096 a side (the tool description always
promised "never above 4K for safety"; now the clamp exists and the schema
agrees), and `captions_animate` takes `curtain: false` for hard cuts
between caption lines - the dips read as flashes when the reel is burned
over a voiceover.

## 9. The feature: the maestro judgment skill

The AI director got a second shelf to read: **maestro**
(https://github.com/leobbaroni/maestro, MIT, vendored verbatim at
`.claude/skills/maestro/` - 764 files at this count, its own documented project-skill
install path) - 28 distilled reference modules over ten vendored corpora:
a 157-card product-shot vocabulary, engine-agnostic motion principles, a
sound-design and beat-sync method, art-direction catalogs, critique gates.
The funcut-director skill routes into it phase by phase (its section 6):
the director is the hands, maestro is the eye, the Phase-0 brief stays the
single locked brief, and the hard floors win wherever guidance conflicts.
`scripts/maestro/` carries the upstream drift checker so the vendor can be
re-synced instead of freezing. All licenses (MIT / Apache-2.0) are
AGPL-compatible and attributed in `THIRD_PARTY_NOTICES.md`; the map is
`docs/MAESTRO.md`.

## 10. The feature: the emotion-driven edit

The director pipeline could see its cut (the contact sheets, the critic)
and change it (the edit tools), but structure alone drove every decision:
sections, pacing floors, variety laws. The `emotion` tool adds the missing
sense - what each line of the voiceover **feels like**, measured from the
words, and the laws that make every layer answer to that read.

The read itself: `emotion {action: "extract"}` on a `transcribe` job's
output (or `lines`/`script` before any recording exists) returns, per line,
one of seven emotions with intensity and a full score distribution, the
dramaturgical act (hook / setup / tension / turn / reveal / proof / cta), a
hormone shorthand for the viewer's state, the TTS delivery and speed that
would read the line, the easing curve as **exact concat-motion authoring
JSON** (tense eases in, warm eases out, a burst pops, anger snaps), the
colour temperature with a grade hint, the SFX register, the BGM duck depth
in dB, pacing, and 2-3 word stock queries - plus the whole piece's arc
(shape, score, warnings) checked against the brief's `emotionalArc`.
Two engines, both first-class: a stem lexicon always (confidence 0.55), or
the free hosted `j-hartmann/emotion-english-distilroberta-base` on
HuggingFace's Inference API when `FUNCUT_EMOTION_API_KEY` / `HF_TOKEN` is
set (65/35 blend, confidence 0.8). No key is ever required; a failed
hosted call falls back to the lexicon and says so.

What the read then drives: the edit plan carries per-segment `emotion`,
`act`, `easing`, `colourTemp` and `duckDb` (validated against the canonical
schema, optional so non-voiceover edits still pass); the **placement gate**
(`emotion {action: "gate"}`) checks every stock candidate against the beat's
emotion register, act shot and the brand guide's taboos - 0-1 failed checks
passes, 2+ rejects, every candidate rejected means DROP THE BEAT, never pad;
the brand guide system (`emotion {action: "template"}` returns one to copy,
`creative_brief` stores it as `brandKit`, taboos are enforced as blockers);
the mix ducks to the act's value (-15 under the naked hook, -9 letting the
reveal ride); the grade pushes per-act colour temperature inside one look;
and after export, `emotion {action: "verify"}` aligns the edit's word
timings against the re-transcribed render - matchRate, drift and duplicated
words - proving the speech itself survived the encode. The full map is
`docs/EMOTION.md`.

## 10a. The feature: the agent's senses and its director's brain

Six capability groups landed around the emotion work and belong in this
ledger (they were verified from source for the inventory in
`docs/FEATURES.md`, which lists them with their counts):

- **The analysis layer.** `analyze_scenes` (PySceneDetect, three
  detectors), `analyze_beats` (librosa: bpm, beats, downbeats, onsets),
  `analyze_silence` (ffmpeg silencedetect or librosa fallback), all run as
  jobs waited on with `analysis_wait`, the scripts embedded in the binary
  and materialized on first use - a missing wheel says the exact pip line.
  `suggest_cuts` covers rhythm with **no Python extras** (ffmpeg-only BPM +
  beat-aligned cut times), and `measure_loudness` puts EBU R128 (integrated
  LUFS, true peak, error against the platform target) on the API - the only
  proof a loudness target was met.
- **Speech on the API.** `transcribe` (Whisper, word timestamps, language
  hints), `tts_generate` (all three voice families, delivery presets,
  speed/pauses/steps), `models_list` / `models_download` - headless model
  fetching as jobs.
- **Perception.** `preview_frame`, `stock_contact_sheet` (one labelled
  image of B-roll candidates with pixel metrics, crop hints and
  ready-to-use 9:16 `clip_transform` offsets), `watch_render` (the whole
  cut as one contact sheet plus measured facts: black frames, letterbox
  bars, flat/duplicate shots, static transitions, audio envelope, R128),
  `motion_frame` - all return MCP image content so the model actually
  looks. `craft_critique` scores six axes on three honest rungs
  (`docs/VLM.md`) and journals every pass to `craft-history.json` with
  pass/delta/trend. `creative_brief` persists the why (and the brandKit)
  as `creative-brief.json`.
- **The funcut-director skill.** `.claude/skills/funcut-director/`: the
  0-8 phase pipeline with the 1b/5b sub-phases, the 13 hard floors, the 9
  hard rules, the v2 edit-plan schema (`templates/edit_plan.schema.json`)
  and the 18 prompt playbooks under `prompts/`. `plan_validate` enforces
  the schema's cross-field constraints **and the creative gate**
  (`creativeReady`, `creativeBlockers`, `craftScore`) before edits.
- **The motion layer and its skill.** `concat-motion` (the Chromium sidecar,
  12 presets, the authoring format, `motion_overlay`'s honest alpha path -
  `docs/MOTION.md`) plus the `motion` skill that teaches an agent to
  design with it, and the `concat-motion-agent` CLI.
- **The Forge integration.** The Forge page in the editor (library page 12:
  script box, voice/niche/mood, Start - the harness streams into the page
  and its edits land as undoable commands), `.forge/mcp.toml`, seven
  provider key fields, `FUNCUT_FORGE_MODEL`, overnight queues -
  `docs/forge/FORGE.md`, `ARCHITECTURE.md`, `RESEARCH.md`.
- **The sticker library** (also counted under the libraries): MAGICK
  145,193 + OpenMoji 4,565, five `magick` tools, the Stickers page -
  `docs/MAGICK.md`, and the CC BY-NC line the director skill enforces as
  floor N.

## 10b. The feature: the acceptance receipt

A run used to end in a word - `Completed`, or `CompletedWithWarnings` with
a list. The word says the pipeline walked; it does not say the edit was
measured, or that the B-roll came off a shelf whose licence allows
monetization, or which capability the program was built with and never
reached. `concat-director/src/receipt.rs` answers those from the run's own
reply log, and the runner attaches the result to both terminal states
(`AutoEditState::Completed.receipt`), where the AUTO EDIT pane writes it as
`auto-edit-receipt.json` beside the edit and prints its one-line summary
into the run's log.

- **Gates, one per dimension.** `story` (the plan validated **and** was
  creatively ready), `words` (the export's narration re-transcribed and
  compared to the edit), `audio` (the mix against the platform loudness
  target) and `export-integrity` (the rendered file opened by the media
  reader) are required. `visual` (the craft score), `captions` and `motion`
  are recorded when the run made them. A gate is answered only from the
  reply of the tool that measures it - a gate nobody measured is `skipped`,
  which is **not** a pass, and `derive_gates` has no path to a pass it did
  not read. A 9.2/10 craft score sitting beside a failed loudness reading
  and an unreadable export rejects the run; that is a test.
- **Verdict.** `accepted` only when every gate that answered passed and
  every required one answered; `incomplete` when a required gate has no
  evidence; `rejected` when any gate failed. The pane no longer needs to
  infer quality from an exit code.
- **Capability coverage.** Ten areas - measurement, planning, footage,
  motion, captions, music, sfx, grade, review, delivery - each `consumed`
  only when a tool that serves it answered successfully, read from the
  stage records' call lists. `unreached()` lists the rest. An editing
  operation (`clip_add`, `edit_apply`) claims no area: placing a clip
  decides nothing, and counting it would make every run look covered.
- **Asset provenance.** Every import's provider, id, licence and whether
  its rights allow a monetized edit, read from the import call's own
  arguments and reply. A live shelf's import carries its licence;
  OpenVid carries none and is recorded as `commercialOk: null`, which
  `unlicensed()` surfaces before publication. The manifest is the record a
  rights question is answered from, not a promise in a prompt.

The receipt is derived, not asserted: `derive_gates` and `provenance_of`
take the calls and replies the runner already keeps, so a program cannot
claim a capability it never invoked or a gate it never measured. `docs/`
and the director skill both document reading it before calling a run done.

## 11. Everything else: verified, not changed

The rest of the fork's work was verification, and it is worth saying what
that means concretely. The full engine test suites were run against every
change (the counts are that moment's; the library features added more
after): `concat-media` (125 tests), `concat-project` (174), `concat-host`
(111), `concat-export` (39), plus clippy and rustfmt clean across all
touched crates, and the locales inventory in sync for all 26 languages.
The three HDR/HLG tests that fail in that local run fail on the untouched
upstream tree in the same sandbox for the same reason (Debian's minimal
FFmpeg build lacks the HDR filters); GitHub's CI, which builds against a
full FFmpeg, is the authority and runs on every push.

Keyframes, transitions, effects, the cutout models, captions, the proxy
system, speed ramps - none of it is modified by this fork. The two things
that touch it are the memory table above (which changes *how much* is held,
never what is computed) and `removeSpans`, which is exercised by the eleven
engine tests listed above, including the keyframe and fade sharing.

## 12. The files

| File | What it is |
| --- | --- |
| `src/crates/concat-media/src/memory.rs` | new: the machine's RAM, and the small-machine line |
| `src/crates/concat-media/src/silence.rs` | new: the pause finder (streaming, pure, tested) |
| `src/crates/concat-media/src/pool.rs` | readers and stills scale with the machine |
| `src/crates/concat-host/src/titles.rs` | painting budgets scale with the machine |
| `src/crates/concat-host/src/playback.rs` | audio mappings scale with the machine |
| `src/crates/concat-project/src/commands/` | new `removeSpans` command + tests |
| `src/crates/concat/src/panes/voiceover.rs` | the button's wiring |
| `src/crates/concat/ui/dialogs/voiceover.slint` | the button itself |
| `audio/` | new: the CC0 sound library - 430 files and `manifest.json` (110 curated, 320 from Wyzowl's sfx-kit) |
| `src/crates/concat-host/src/models.rs`, `sounds.rs` | the manifest and mirror URLs point at this fork; the `tags`, `description`, `useFor` and `syncAt` a search narrows by, and `Catalogue::search`, the one ranked search both the shelf and the API ask |
| `src/crates/concat-api/`, `src/crates/concat-mcp/` | the `sounds.search` / `sounds.add` methods and tools |
| `src/crates/concat/src/panes/sounds.rs`, `ui/workspace/media-pane.slint`, `audio-page.slint`, `locales/` | the shelf's sidebar row, search field, category filter and words |
| `src/crates/concat-host/src/bgm.rs` | new: the music library - catalogs, ranged reads, search, tests |
| `src/crates/concat/src/panes/bgm.rs` | new: the Music page's wiring |
| `src/crates/concat/ui/workspace/bgm-page.slint` | new: the Music page itself |
| `src/crates/concat-api`, `src/crates/concat-mcp` | the `bgm.*` methods and the five agent tools |
| `docs/BGM.md` | the music library's own page |
| `src/crates/concat-export/`, `src/crates/concat-cli/` | pools sized for the machine |
| `install-linux.sh`, `docs/FUNCUT.md` | the one-line installer; the small-machine notes |
| `src/crates/concat-mcp/sense/vlm.py` | hosted providers, Bearer auth, the `vlm.json` config, masked keys |
| `src/crates/concat-mcp/sense/sense.py` | the stronger heuristic baseline (overexposure, saturation, opening frame, full-frame dHash) |
| `src/crates/concat-mcp/src/sense.rs`, `src/crates/concat-mcp/src/tools.rs` | the `local_vlm` configure/providers/clear actions and schemas |
| `src/crates/concat-motion/src/chromium.rs`, `engine.rs` | the bake cache short-circuit (`cached` never persisted) |
| `src/crates/concat-mcp/src/motion.rs` | the 4K clamp, `cached` in the reply, `curtain: false` for captions |
| `docs/VLM.md` | new: the vision critic's three rungs, providers, privacy line |
| `docs/MAESTRO.md`, `.claude/skills/maestro/`, `scripts/maestro/` | new: the judgment skill, vendored, with drift tracking |
| `src/crates/concat-mcp/sense/emotion.py` | new: the emotional read - lexicon + hosted engine, the act classifier, the brand guide, the placement gate, the transcript alignment |
| `src/crates/concat-mcp/sense/sense.py` | the `emotion` proxy beside the `vlm` one, selftested in CI |
| `src/crates/concat-mcp/src/sense.rs`, `src/crates/concat-mcp/src/tools.rs`, `src/crates/concat-mcp/src/protocol.rs` | the `emotion` MCP tool: embedded runtime, schema, dispatch, creative-loop wiring |
| `.claude/skills/funcut-director/SKILL.md`, `templates/edit_plan.schema.json`, `templates/edit_plan.example.json` | Phase 1b the read, the per-segment emotion fields, the gate as hard floor E, the export verify |
| `docs/EMOTION.md` | new: the emotion-driven edit's own page |

## 13. The upgrades: the multilingual emotion read, and Download

Two changes asked for by the fork's own use: the emotion read now speaks
the creator's language, and the finished export can be downloaded.

**The multilingual model.** The hosted half of the `emotion` read was
`j-hartmann/emotion-english-distilroberta-base` - English-only, and the
fallback lexicon is English-only too, so a voiceover in Bengali, Hindi,
Arabic or any other script read as neutral line after line, silently, and
every layer downstream (easing, colour, duck, stock queries, the gate)
answered a read that never happened. The hosted engine is now
`tabularisai/multilingual-emotion-classification` - XLM-RoBERTa fine-tuned
across 23 languages (English, Chinese, Spanish, Hindi, Arabic, Bengali,
Portuguese, Russian, Japanese, German, Indonesian, Tamil, Vietnamese,
Korean, French, Turkish, Italian, Polish, Ukrainian, Urdu, Dutch, Punjabi,
Swahili). Its eleven labels fold onto the edit's seven before anything
downstream sees a score: contempt rides the disgust register, frustration
the anger cut, gratitude and love the joy lift (love at calm arousal lands
on oxytocin, which is the state the edit wants anyway). The fold ADDS
multi-label probabilities, so a tender line reads more joyful than a
merely happy one - which it is. The blend moves with the model's standing:
75/25 model/lexicon (the multilingual semantic read is the read now; the
lexicon keeps a quarter for the punctuation and caps the model never
sees), confidence 0.85, engine reported as `model+lexicon`. Long
transcripts travel in batches of 64 lines per request. And the honesty
runs both ways: without a key, a mostly non-Latin script is answered with
a note that says the lexicon is English-only and names the env var,
rather than a silent run of neutral lines. Nothing downstream changes -
the seven labels, the PROFILE, the plan schema, the gate, the verify were
already written in the edit's seven, which is why a better model slots in
as a drop-in.

**Download.** The export sheet's finished state had Show in folder and
Export again; it now also has **Download**, which copies the finished file
into the person's Downloads folder - the one place a browser's muscle
memory goes looking. A copy, never a move: the export stays where it was
written, Reveal still finds it, and Again still starts over beside it. A
file of the same name already downloaded is never replaced - the copy
lands as `name (2).mp4`, `name (3).mp4`, the way a browser numbers its
own. The copy runs on a worker (an export can weigh gigabytes) and
reports through a toast in the person's language; the words ship in all
26 locales. Show in folder gets the folder icon it always meant to have,
and Download takes the arrow-into-tray.

The files:

| file | what |
| --- | --- |
| `src/crates/concat-mcp/sense/emotion.py` | `tabularisai/multilingual-emotion-classification`, the 11-to-7 label fold, 75/25 blend, confidence 0.85, batched hosted calls, the non-Latin note, the selftest's fold/multilingual cases |
| `src/crates/concat-mcp/src/tools.rs` | the `emotion` tool's description and schema strings |
| `docs/EMOTION.md`, `docs/MCP.md`, `src/crates/concat-mcp/sense/README.md`, `.claude/skills/funcut-director/SKILL.md` | the engines table, the model, the weights, the honest-fallback wording |
| `docs/FEATURES.md` | the inventory's emotion-engine and export bullets brought along |
| `src/crates/concat/src/panes/export.rs` | the `Download` message, the worker-side copy, the numbered-name logic, the test |
| `src/crates/concat/ui/dialogs/export.slint` | the Download button beside Show in folder; the folder glyph on Reveal |
| `src/crates/concat/src/lib.rs` | the button's wiring |
| `src/crates/concat/locales/*.json` | `export.download`, `export.downloadedTo`, `export.couldNotDownload` in all 26 languages |

## 14. The fix: the red turned green, and the emotion model reachable from the editor

Section 13 shipped one file short and one file rough, and CI said so in
red: `lib.rs` called `app.on_export_download()`, but the window's
`app.slint` never declared the `export-download` callback that generates
that method - the whole workspace stopped compiling at E0599 - and
`export.rs` had drifted past `cargo fmt`. The callback and its wiring in
the dialog instantiation are now there, exactly as `export-reveal` and
`export-again` do it beside it, and the formatter ran over the file. The
Slint tree compiles clean through the same `slint-build` 1.18.1 pass the
window crate uses, and the generated code carries `on_export_download`.

The second half closes a gap the multilingual model could not cross
alone: the Forge page handed the harness seven chat-provider keys, but
never a HuggingFace token - and the `emotion` tool reads its hosted
model only through `FUNCUT_EMOTION_API_KEY` / `HF_TOKEN`. A director
launched from the editor therefore ran the English-only lexicon forever,
model or no model. The page now carries a HuggingFace row (saved in the
settings file with the others), injected at run time under BOTH
spellings, so the director's very first `emotion` call reads the
voiceover with `tabularisai/multilingual-emotion-classification` - the
75/25 blend, the 23 languages, confidence 0.85 - the way the lexicon
always fed the whole plan: easing, colour, duck, stock queries, the
gate.

The files:

| file | what |
| --- | --- |
| `src/crates/concat/ui/app.slint` | the missing `export-download` callback and its wiring in the dialog instantiation |
| `src/crates/concat/src/panes/export.rs` | `cargo fmt` over section 13's additions |
| `src/crates/concat/ui/workspace/forge-page.slint` | the `hf-key` property and the HuggingFace row among the provider keys |
| `src/crates/concat/src/prefs.rs` | `ForgePrefs.hf`, documented |
| `src/crates/concat/src/panes/forge.rs` | the `hf` provider's save; `FUNCUT_EMOTION_API_KEY` and `HF_TOKEN` injected into the run's environment |
| `src/crates/concat/src/studio.rs` | the page's key sync |
## 15. The feature: a hundred viral transitions, a hundred effects, and the Hollywood sound pack

The fork's shelves of transitions (22), effects (23) and CC0 sounds (430)
were honest upstream inherited sets. This change triples the first two and
grows the third by a quarter, all of it verified the way the repo already
verifies its own.

**Where it is:** the Effects and Filters browsers in the editor, the
`effects_list` MCP tool, and the Audio page's Built-in sounds shelf.
Nothing new was wired by hand: a package is a folder under
`src/crates/concat-effects/packages/`, embedded by the build, loaded by
the catalogue, previewed by its own card and offered by the tools - so
the two hundred new packages appear everywhere the old ones do.

**What it is:**

- **100 transitions in ten new shelves** - Viral Zoom (punch-ins, crash
  zooms, dolly vertigo, velocity ramps), Whip & Pan (directional whips,
  lurches, pendulum swipes), Glitch (datamosh, signal drop, bitrate
  crash, pixel storms), Shape Reveal (elastic circles, stars, hearts,
  hexes, crosses with lit rims), Slice & Split (venetians, checkers,
  razors, blades), Spin & Flip (doors, cards, barrel rolls, portals),
  Flash & Impact (whiteouts, blackouts, strobes, exposure slams),
  Organic (ink bleeds, smoke, ripples, kaleidoscopes, melts), Meme &
  Bounce (shake cuts, jelly wobbles, squash-and-stretch, elastic snaps),
  Cinematic (film burns, letterbox slams, speed streaks, anamorphic
  squeezes) and Social FX (clean story slides, swipes, zoom slams).
  Every one is a two-input WGSL shader with an FFmpeg `xfade` fallback
  for export without a GPU, one to three knobs, and a preview card drawn
  by the shader itself.
- **100 effects in eight new shelves** - Light & Glow (god rays, bokeh
  sparkle, anamorphic streaks, star filters), Retro & Tape (VHS lines,
  CRT triads, tape tracking, projector flicker, halftone print), Distort
  (heat shimmer, twirl vortices, fisheye pulses, earthquakes, handheld
  sway), Speed & Motion (speed lines, radial blurs, motion echoes, beat
  pulses, directional blurs), Color Play (chromatic pulses, hue drifts,
  thermal, night vision, x-ray, posterize), Particles (snow, embers,
  confetti, fireflies, rain, fog, lightning, matrix drizzle), Frame &
  Focus (cinema bars, vignettes, split lines, photo frames), and Stylize
  (manga impact, blueprint, crosshatch, toon shade, glitch blocks).
- **100 Hollywood sounds** designed and synthesised in this repository -
  trailer slams and sub drops, braams and reverse sucks, doppler flybys
  and dragon passes, glitch zaps, portal and magic reveals, water, ice
  and fire design, dark drones and wide winds, and logo stingers - all
  seeded and deterministic, encoded Ogg Vorbis q4 at 48 kHz stereo,
  normalised with a decode-verify loop so nothing leaves full scale,
  each with its SHA-256, tags, a sentence of description, use-for lines
  and a `syncAt` peak position, in the same manifest the shelf and the
  `sounds.search` API already read.

**How it was verified:** the probe fixtures every WGSL package ships are
pinned from a double-precision model of the same shader under the exact
conditions of the GPU probe (the 8×8 half-float picture, the centre
pixel, time zero), including the integer hash the prelude defines, which
the model reproduces bit for bit - the same method `concat.film-grain`'s
fixtures document. The loader's own gates all run in CI: every package
loads, every knob the manifest declares is read by its shader and every
`params.` read is declared, and every package probes its default and
both slider bounds. The sounds are checked into `audio/` with digests
the app verifies on download, exactly like the rest of the library.

**What it costs:** each package is a few kilobytes of TOML and WGSL
embedded in the binary; two hundred of them add well under a megabyte
and load in the same catalogue pass as before. The sound files add
about 4.5 MB to the repository and to the `audio-v1` release mirror;
nothing ships inside the app or loads at startup. The shaders use only
the prelude's helpers plus plain arithmetic, so they run anywhere the
existing packages run, GPU or not (the `xfade` fallbacks cover the
rest), and they were written for the small machines this fork targets.

## 16. The feature: multi-layer scenes, and the reel on the MCP

A scene in a sequence could hold one plate - a still under the comp,
drifting a few percent. That is the CapCut background, and it is one
layer deep. This change makes a scene as deep as it has pictures for:
a scene's `layers` stack bottom first, plates under the comp and - with
`above` - grain, vignettes, light leaks and foreground cards over it,
each on its own clock.

**What a layer is.** `SceneLayer` in `concat-motion/src/sequence.rs`:
an asset id, a drift (`zoom`, the scale delta the plate always had, and
`pan`, a drift across the frame as fractions of its width and height),
a position (`offset` from the centre, `scale`, `fit`), a mix
(`blend` - `screen` turns a soft radial picture into a light leak,
`multiply` shades one into a vignette; `opacity`; `fade_in`/`fade_out`)
and its own timing (`start`, `hold`). Two rules hold themselves so a
layer cannot go wrong quietly: a cover-fitted layer that pans or sits
off-centre is scaled up by its own travel, so the frame's edge never
shows behind it (a `scale` under one is a deliberate shape and keeps
its edges), and each fade is held to half the span with the hold key
dropped when the two would land on the same time, so the engine never
meets a track that runs backwards.

**The timeline it becomes.** A scene paints, bottom to top: its plates
in order (`s0.plate`, `s0.plate2`, ...), its comp, its overlays in
order (`s0.overlay`, `s0.overlay2`, ...), the curtain. A layer naming
an asset the sequence does not carry stops the plan and names the
scene - the old plate's silent skip is gone; a storyboard with a
missing picture is a mistake to hear about. A layer that starts after
its scene ends is dropped with a warning, and one that outlives its
scene is cut to the scene's end.

**The storyboard is the library's own now.** The document the
`concat-motion-agent reel` verb eats moved out of the binary into
`concat-motion/src/storyboard.rs`, so the MCP door and the CLI door eat
the identical contract: scenes (preset or comp file, ops, at, hold,
plate/zoom short form, layers), assets by id, audio beds, a curtain.
The short form is unchanged - `plate` + `zoom` is still one layer under
the comp - and every error names the scene it stopped at, which the old
CLI errors did not do for a bad preset or comp file.

**The AI can drive the whole thing.** A new MCP tool, `motion_reel`
(the eighty-eighth), takes the same storyboard inline: `plan: true`
lays it out and returns the timeline without rendering, `frame:
seconds` renders one still and returns it as an inline image (the
look-before-you-render of the design loop), and the render lands under
the project's `motion/` ready for `media_import` and `clip_add`. The
cache is content-addressed by the storyboard's own hash. The door holds
its line: the project is the storyboard's world - every asset and comp
path is confined to it, a `source_dir` in the payload is ignored, and
a symlink cannot quietly move an asset out.

**How it was verified:** fourteen new unit tests read the emitted
timeline document itself - layer order around the comp and under the
curtain, the pan keyframes in pixels, the cover-safe scale (1 + twice
the travel), the fade keys and their clamping, per-layer timing inside
its scene, the dropped-late-layer warning, the refused unknown asset,
the short form's compatibility, and the storyboard parser's full
document, short form, error messages (scene index, fit and blend
vocabularies, unknown bed asset, comp paths out of the folder,
malformed operations) and hash stability. The tool carries a sample in
the MCP suite's every-tool-has-a-schema-and-a-sample test, and the
whole `concat-motion` and `concat-mcp` suites run green - 116 and 29
tests plus the six end-to-end ones, under the same pinned toolchain,
FFmpeg and ONNX Runtime CI pins.

Then it was verified for real, end to end, on this machine: the real
Chromium 1.6.0 sidecar rendered the `layers` example (two scenes, eight
timeline layers - two plates, a comp, two overlays, a second scene's
comp and its late-arriving foreground card, and the curtain) to 300
frames of 1080p30 H.264 with zero errors and zero warnings, and the
frames were measured: the mid plate's fade-in, the screen-blended
leak's lift in the top-left quadrant, the card arriving exactly at its
`start`, and the curtain's open, dip and close all land where the
document says. The MCP door was driven through the protocol itself:
`motion_reel` answered `tools/list` as the eighty-eighth tool, planned
the same storyboard, returned one still as a real inline image, and
rendered it under the project's `motion/` - and a storyboard that
named a path out of the project, or a project outside the session's
roots, was refused. A vision model looking at the returned still read
the stack back: the warm mid layer, the glow in the upper-left, and
the wordmark over both.

**What it costs:** one `Vec<SceneLayer>` per scene and one clip per
layer in a document that renders in a single pass; a layer adds no
engine, no binary and no protocol - it is a picture on the timeline the
compositor already draws. `Plate` (the old single-plate field) is gone
from the public `sequence` API; in-repo callers were moved to
`SceneLayer` in the same change, and the storyboard's `plate`/`zoom`
short form keeps every existing storyboard rendering as it did.

## 17. The verification: measured, then looked at

Section 16 ended with "the frames were measured". Measurement is not
inspection: a number that says a region changed does not say the card
floats over the footage, only that something happened where the card
should be. This change closes that gap, and leaves the procedure in the
repository so it is a command, not a memory.

**The assets are written, not carried.** `scripts/motion/layers-assets.py`
generates the `layers` example's pictures from the standard library
alone: two gridded plates (gridded on purpose - a grid under an overlay
is identifiable in a diff, where a smooth gradient is not), a radial
light leak, a 256x256 grain tile from a fixed LCG seed, and the three
faces the comps name, copied from `assets/fonts/`. Deterministic by
construction, so two machines produce byte-identical assets and the
example's cache key survives a re-run; the plates are PNG now, which is
what every diff and every engine reads exactly.

**`scripts/motion/inspect-frames.py` measures the two claims a layer
stack makes, and looks at them.** The card claim: the frame where the
card overlaps its scene (t = 7.0 s) against the same scene before the
card arrives (t = 5.5 s) - the card's centre region differs (mean luma
difference 58.5, peak 102), a border ring around it does not (0.0), and
four samples inside the frame but outside the card read the scene's own
tones, not the card's; a card that *replaced* the footage would fail
all three. The blend claim: the frame with the screen-blended leak
against the same frame rendered with that one layer dropped from the
staged timeline - the leak's core differs (mean 144.8) while a far
corner does not (0.0), and at the leak's rim the plate is lighter with
the leak than without it (mean luma 164 against 72) with the grid's
contrast surviving underneath (46 against 49); a cover would have no
ground detail under the rim at all. Then the frames were read back by a
vision model, which said the same thing in words: the grid lines and
the wordmark stay visible through the glow, the card sits over a comp
whose own text is still readable around it, and the frame reads as one
composed scene, not a collage.

**Determinism, measured.** Rendering the whole example twice from the
same assets produces byte-identical H.264 (the engine's report: 300
frames of 1080p30 in 22.7 s on two cores, zero errors, zero warnings,
one note naming the x264 build) - which is what makes a content-hash
cache honest, and what the scene-level cache coming next stands on.

**What it costs:** two scripts under `scripts/motion/` that need only
`python3` and the sidecar, one edit to the example (the plates are
`.png` now), and a section in `docs/MOTION.md` that says how to run the
whole procedure in four commands.

## 18. The guard: limits, a breaker, and diagnostics that parse

A call to the motion sidecar was `Command::output()`: however long the
binary took, the caller waited, and the MCP's 900-second client timeout
was the only thing between an agent and a sidecar that hung. A refusal
came back as the first line of stderr the caller had to guess at, and a
sidecar that failed again and again was asked again and again.

Every call is now bounded and counted. Bounded: a render runs under a
300 s limit, a plan or a frame under 60 s, both configurable - one cap
from `agent reel --chromium-timeout SECONDS` or the `motion_reel` tool's
`chromiumTimeoutSecs` - and a call that outlives its limit is killed and
refused as `MotionError::TimedOut`, which names the call and the limit.
The child's pipes are drained while it runs, so a chatty sidecar cannot
deadlock on a full buffer either. Counted: three failures inside sixty
seconds - a refusal, a crash, a timeout, from any door in the process -
open a circuit breaker for a minute; further calls are refused
immediately as `MotionError::CircuitOpen` with the fallback story in the
message, and a success closes it. `EnginePreference::choose` folds the
breaker into the engine choice: a failing sidecar is a missing one for
every comp the native compositor can draw - with a note the caller is
asked to log, because a fallback nobody can see is a fallback nobody can
trust - and a markup comp keeps Chromium, the native engine not being able
to draw it, so the honest answer is the fast refusal.

Refusals parse now. `--format json` was already asked for; the
diagnostics it carries are read whole - code, severity, the JSON-pointer
`path` into the timeline, message, value, help - and `MotionError::Engine`
carries them (`E302: ... (at /layers/1/clips/1/start)`), with the most
specific help available: the engine's own suggestion, else a table that
says what the code means in storyboard terms (the codes are the
sidecar's own `chromium guide errors`; E302 is clip overlap, W405 a font
the machine lacks), else `chromium explain <code>`, asked of the sidecar
itself.

Nine tests drive stub executables written into tempdirs - a sleeper that
outlives its limit and is killed, a broken sidecar that trips the
breaker in three and is refused fast on the fourth, a moody one whose
success closes the breaker, a fussy one whose diagnostics arrive whole
with the fix, an explainer for the unknown code, the fix table's shape,
the cap arithmetic, and the version probe under the same limits - and
two cover `choose`'s matrix: the shape comp that falls back to native
with the note, the markup comp that stays. Verified against the real
sidecar by the chromium.yml CI lane, which renders the layers example
end to end under the same guard.

**What it costs:** one watchdog thread pair per call (25 ms poll, pipes
drained), a process-global `Vec<Instant>` for the breaker, and one new
field on `MotionError::Engine` (`path`) whose in-repo constructors were
all updated in the same change.

## 19. The contract, checked before the bake

storyboard.rs defined the contract and resolved it; it did not check it.
A layer naming an asset the storyboard does not carry stopped the plan -
at plan time, a comp deep in the render; a negative `start` reached the
engine and came back as E300 in the sidecar's words, not the
storyboard's; a blend typo was caught one scene at a time.

`Storyboard::validate` is the step before all of that, and it reads the
document the way an engine never gets to: every asset a layer, a plate
or a bed names is carried; every blend one of the nine and every fit
one of the four; every `start`, `hold`, `at` and fade non-negative;
every zoom, pan, offset, scale, gain and opacity finite (and the two
fractions in range); a comp a name under the folder, not a route out of
it; a scene naming exactly one of a preset and a comp. Every problem is
found and returned together as `Vec<SceneError>` - one refusal that
lists them all, each with its scene and its layer (`scene 2, the layer
"leak": the blend "glow" is not one of ...`), because a twelve-scene
storyboard with six layers a scene is debugged from one refusal that
says which of the seventy-two is wrong, not from three render attempts.

`sequence()` calls it first, so both doors - the CLI's `reel` verb and
the MCP's `motion_reel` tool - refuse an invalid storyboard with the
same list, before a preset is resolved or an engine is woken.

Six tests: the missing asset named per case, the one-refusal list that
names every problem across three scenes, the bad fit beside the
out-of-range opacity, the non-finite scale (JSON cannot carry one; the
check is on the struct a program writes), the scene naming both a
preset and a comp, and the valid storyboard that validates clean - 133
tests green in total.

**What it costs:** one pass over the document before the pass that
resolves it, and nothing else; the checks are the ones the resolver and
the engine were making one scene at a time, moved to where they cost a
microsecond instead of a render.

## 20. The scene builder's three first-class options

The fields were on `SceneLayer`; the builder did not speak them as one
call, and the storyboard could not say the one that matters most.

`SceneLayer::parallax(rate)` is that one. A rate is a multiple of the
layer's own drift - `zoom` and `pan` as written, or, for a layer with no
drift of its own, the classic plate's four percent of growth and three
of slide - applied where the timeline is emitted, so the layer's own
numbers stay what they said and a layer built before the field existed
renders exactly as it did (`None` is the whole of backwards
compatibility; five tests pin it). Three layers at 0.5, 1.0 and 2.0 are
three depths of one scene, and the emitted timeline carries three
different scale keyframes and three different pan keyframes, asserted in
that order and in that ratio. The storyboard's layers carry `parallax`
too, validated as a positive multiple.

`blend(mode)` and `delay(secs)` join `blending()` and `starting_at()` as
the vocabulary's other names: a stack of layers taking the stage one
after another - `delay` 0.0, 0.4, 1.2 - is choreography, where a stack
that arrives at once is a collage, and the emitted timeline carries each
delay as the clip's own start. The `motion_reel` tool's layer schema
carries all three.

**What it costs:** one `Option<f64>` on a struct that is built by hand
or parsed once, and the rate arithmetic at emission - the layer's
document stays what its author wrote.

## 21. The card-or-scene router

An agent chose between a motion card and a multi-layer scene by prompt,
which nothing could test - the choice lived in a sentence a model wrote,
and a four-second beat could become a five-layer scene nobody can read,
quietly.

`concat_motion::route` is the deterministic default. `route(duration_secs,
beat_type)` - the beat types are the emotion read's seven acts - answers
Card, Scene or Nested: under 5 s is a card; a hook or a CTA stays a card
until 8 s, both being read at a glance; 5-15 s is a scene; over 15 s is
a nested composition, an act of scenes within, except the hook and the
CTA, which are each one beat however long the slot. A span that is not
a finite positive number routes as the shortest answer rather than as
whichever branch a NaN comparison fell through.

The answer carries its reason: `Decision::taken_by_default` names the
rule that fired, and the director's override rides along with the reason
it was taken (`Decision::overridden`) - an override nobody can see the
why of is a guess with confidence. The funcut-director skill's design
loop now routes before it designs, and the override is the only way off
the default.

The matrix is tested cell by cell - every beat at 0.5, 4.99, 5.0, 7.99,
8.0, 12.0, 15.0, 15.01 and 30.0 seconds - plus the NaN and the negative
span, the reasons the rules fire, the override path, and the names the
plan carries.

**What it costs:** one new module of pure functions, no state, no
engine; the agent calls it or reads its table, and the table is the
code.

## 22. The scene-aware reel cache: one run, one entry

A reel re-rendered on every edit is a reel nobody iterates on: the
whole ten-scene document rendered again because one layer of one scene
moved ten pixels. The reel's cache was the storyboard's own hash - all
or nothing.

`concat-motion::reel` renders a storyboard **run by run** (see §26 for
why a run, not a scene), and each is cached by a key derived from what
actually draws it: its scenes' documents (comp or preset, layers,
timing, operations), the **bytes** of every asset they name - a
re-saved picture misses, a renamed one does not have to - the geometry,
the engine and its version, and the curtain at the run's boundaries. An
edit to scene seven does not move scene three's key, and scene three's
run is served untouched. The joined reel is cached by its ordered run
keys, so an unchanged reel serves the join whole - byte-identical,
rendering nothing - and a one-run change re-renders that run, re-joins,
and nothing else. Audio beds render once, audio-only, cached by their
own numbers and their file's bytes, and mix over the joined picture at
the end. The run cache is shared across reels: a run identical in two
reels is one entry, drawn once.

Both doors eat it - `motion_reel` reports `cache: {scenesDrawn,
scenesServed, joinedFromCache, ...}` and the agent CLI's `reel` the same
- and a relative `-o` works, where the first cut of the join ran its
child in the empty string's directory and was refused with the one error
that looks like the executable is missing.

**Found and fixed on the way:** the comp timeline's `encode.video.`
`pixel_format: "rgba"` was never a field in the engine's schema - every
comp bake and every comp frame through the strict door was refused as
E101 (the sequence path never wrote it, which is why the layers example
rendered clean). The PNG image sequence is the alpha by being a PNG
sequence; the field is gone and the comp frame path works, verified
against the real sidecar.

Verified with stub-executable tests - a second render of an unchanged
reel renders nothing and is byte-identical; one layer changed
re-renders only its scene; asset bytes, not names, are the key; the
geometry is in it - and against the real sidecar: two scenes drawn the
first time, **zero** drawn and the join served the second, **exactly
one** drawn after one layer's parallax changed. 147 tests green.

**What it costs:** one directory of segments and joins under the
project's cache, a per-scene plan instead of one, and a join the engine
does back-to-back; an unchanged reel costs a handful of stat calls.

## 23. Nested compositions: a scene inside a scene

A scene could not reference another scene. An act that wanted its
opening sting inside its chapter card rebuilt the sting by hand, or
pre-rendered it to a file and carried the file - both of which forget
what the sting was the moment it changes.

A scene can be named (`"id": "intro"`) and another scene's layer can
place it (`"layers": [{"scene": "intro", "scale": 0.5, ...}]`): the
named scene is emitted once, as a reusable composition in the engine's
own format - its plates, its comp, its overlays, at relative times -
and every layer that names it shows it, each with the layer's own
timing, offset, scale, opacity, blend and fades. A composition that
itself places a scene nests one level per name, the engine holds the
stack to eight, and the segment cache includes a nested scene's own
key in its parent's, so editing the sting re-renders exactly the scenes
that show it.

A scene cannot be built from itself, directly or through another:
validation walks the names and refuses the chain as a sentence -
"a uses b uses a" - before a preset is resolved, and both doors eat the
same refusal. A layer naming an undefined scene, or both an asset and
a scene, is refused by name.

Verified: the placement's timeline asserted (composition source, start
at the parent's start plus the layer's delay, the layer's transform and
blend), the direct and the two-scene cycle refused with the chain
named, the undefined name and the both-at-once refused, and the whole
thing rendered against the real sidecar - a chapter-chip scene holding
a half-scale, offset, fading copy of a wordmark scene, two segments
drawn, zero errors. 151 tests green.

**What it costs:** one composition per named-and-placed scene in the
document (unused named scenes are not emitted), and the recursive plan
of each - a plan of a document, not a render, so the cost is
microseconds.

## 24. The reel contact sheet: the critic loop over the reel's own output

The agent authored scenes blind. `motion_reel` could return one still,
and the critic - the three-rung ladder behind `craft_critique` - never
saw the reel: the look and the score were two tools that did not meet.

`motion_reel {sheet: true}` closes the loop. It renders four stills of
the reel - a quarter in, half, three quarters, near the end, where the
exits live - tiles them into one 2x2 image in the server itself (the
`png` crate, the same one the API's inline frames use; no Python, no
second pass), and returns it as an inline image **and** as `pngPath`
under the project's `cache/sense/`, which is exactly the argument
`craft_critique` takes. The loop is then: `motion_reel {sheet: true}`
→ `craft_critique {sheet: pngPath, brief}` (the bare path string, or
the whole reading object - both are accepted) → revise what scores under
7 → again. The funcut-director skill's design loop says so now, at the
bake step: never ship an unscored reel.

A frame that is missing or unreadable is a black cell rather than a
refusal - the empty quarter is itself a finding, which is what a sheet
is for.

Verified: the tiler tested on four solid frames (each cell its own
colour, decoded back and asserted) and on three missing ones (black
cells, not refusals); the tool's argument carried through the schema;
32 tests green in concat-mcp.

**What it costs:** four frame renders at preview size and one PNG
encode - a quarter of a second of sidecar time on the measured
machine, once per look.

## 25. The sticker shelf swapped for a permissive set

The two sticker shelves were a liability wearing a search box: MAGICK's
145,193 AI-generated cutouts were **CC BY-NC 4.0** - unusable in a
monetized video - and OpenMoji's 4,565 colour emoji were **CC BY-SA
4.0**, whose share-alike term reaches into whatever it is layered on.
The fork had answered that with a blocking licence notice before the
page's first use; the honest fix was to stop shipping shelves that need
one.

**What changed:** the shelf is Microsoft's **Fluent Emoji**
(fluentui-emoji), 1,285 rendered 3D PNGs under the **MIT licence** -
free for commercial and personal use. The index is built by
`scripts/fluent-emoji-index.py` from the repository's own tree (one row
an emoji: codepoints, CLDR name, keywords, group, licence, PNG path) and
published as the `fluent-emoji-index-v1` release asset, digest-checked
by the build. Pictures fetch one plain GET each from
raw.githubusercontent.com with jsDelivr behind it. The `magick` tool
names stayed for compatibility - `source` accepts the old shelf names
and points them at the one shelf - and every result now carries a
`license` field, with the licence shown on the tile and as a line on
the page instead of a gate before it. The index is ~135 KB against the
old ~18 MB, and the first usable sticker arrives one download sooner.

Verified: the live end-to-end test (index down from the release, digest
checked, 1,285 rows parsed, a search, a real PNG fetched and
transparency-checked) runs green in `concat-host`; 11 unit tests hold
the parse, the search, the URL shapes, the licence field and the
favourites; the alpha check still refuses anything that is not a
transparent PNG.

## 26. The four pillars: the cut that shares its window, the noise that carries a seed, the cache that keeps its word

The motion layer had the vocabulary - six choreographed cuts, five curve
families, a beat-grid pulse, a critic that returns operations - and the
roadmap said what it lacked. This change is that audit implemented whole:

**The cut, choreographed in time.** A whip pan played as an exit, a
splice and an entrance, because the incoming scene started *at* the cut:
both halves animated, no frame ever held them both. The plan now lays a
scene entering by an overlapping cut `cut.seconds` **before** the scene
before it ends - the outgoing still on screen and sweeping out while
the incoming arrives - which is the whole read of one camera move. The
`stagger-exit` is the deliberate exception (its elements are gone
exactly *at* the cut; the reveal must never share the window), and a cut
longer than the scene before it can spare is clamped and said. The
shared window forced the reel cache's granularity to tell the truth:
scenes tied by an overlapping boundary are **one render unit** - a
composite no concat expresses - so the cache renders and keys them as
one *run*, while every plain boundary keeps its per-scene granularity.

**Noise with a seed.** `noise.rs` is a seeded simplex field - 2-D, 3-D,
fractal - a pure function of its seed, so the one randomness the
determinism contract allows is a function of the document. Two doors eat
it: a layer's `wobble` (`seed`, `amount` as a fraction of the frame,
`rate` as keys a second) folds the field onto the drift, baked into the
position keys at plan time (a cover layer grows to cover its own
wobble; a cut's sweep is never chopped into samples), and the
`set-noise-track` operation wanders a node's own property - position in
pixels (placed nodes only), scale, rotation, opacity around the resting
value. No seed is never a silently-picked one.

**The cache that keeps its word.** Three correctness bugs fixed and a
lifecycle added (`cache.rs`): the comp bake key covered the document but
not the **files it names** - "changed the logo, still the old logo" -
so every asset's bytes are streamed into the bake key now
(`manifest.json`'s `assets`); the file hash read whole files into RAM,
so it streams a megabyte at a time and answers *exactly* the old number
(no key in the wild missed); and every cache entry lands beside its
place and is renamed in, with the `.done` marker - written after the
rename, atomically itself - as the sentinel no half-written entry can
slip past. Every `render_reel` then sweeps its own cache root under a
2 GiB budget: least-recently-used *complete* entries go, serving counts
as a use, junk (orphan markers, stale temp files) goes first, and the
report says what went.

**The farm that remembers.** `--parts N` parallelised a render and
forgot it. `--farm DIR` (`farm.rs`, agent verb) asks the engine's own
`plan` verb where the good boundaries are, renders each part with a
plain `--frames` call, lands it in DIR marked `.done`, and joins with
the timeline's audio without a re-encode - so a run that dies at part
seven serves one to six on the way back and draws only the missing, and
the reply's `farmReport` says part by part what drew and what served.
The parts are keyed by the staged timeline's bytes: an edit re-renders
every part, an unchanged plan serves the lot.

**The discipline, as a lint instead of a mood.** `discipline.rs` audits
every planned scene and rides the plan's warnings: an entrance that
creeps in on `ease-in` or a straight line, an exit that hangs in the
doorway on `ease-out`, a bounce on a scene that never asked to be
playful (the `punchy` style is the ask, and it is honoured; `steps()` is
exempt as the mechanical reveal it is). Advice, not refusal.

**The determinism contract, published and enforced.**
`docs/DETERMINISM.md` writes the guarantee - same comp, same asset
bytes, same geometry, same engine build: bit-identical frames - and the
code holds it: `Comp::validate` refuses a markup that fetches
(`url(http://…)`, remote `src=`/`href=`), imports a stylesheet, or asks
the clock or an unseeded random for a value, with the token and a JSON
pointer. `scripts/motion/golden.py` proves it per run in CI: the
committed board renders at five fixed instants - one of them inside the
whip pan's shared window, both plates on screen - and is held to
committed goldens with a pure-Python DSSIM, plus one frame rendered
**twice and held to identical bytes** on the spot. The Chromium lane runs
it after the scene-quality floors; an intended change is `--update`,
said in the commit that moved the frames.

Verified: 305 tests in `concat-motion` (was 263), clippy and rustfmt
clean under the pinned channel - and for real, through the pinned
Chromium 1.6.0 sidecar: the whip-pan reel's boundary frames measured
pixel by pixel (left third the outgoing plate, centre and right the
incoming, at the shared window's middle); the run cache serving an
unchanged reel in under a millisecond; the farm's 317 frames in four
parts, resumed after one marker was deleted (one part drawn, four
served); the wobble's 21 keys, ±19 px of wander and the cover growth
read straight out of the emitted timeline; and every golden frame at
DSSIM 0.00000 against its committed image.

## 27. The plan's last four gaps, closed

The Chromium integration plan had ten steps, and the audit that re-read
them against the tree found ten built - and four places where what
shipped was beside the plan's own words rather than on them. This
change closes the four, each in the shape the plan asked for.

**What changed:**

- **`hue-rotate()` in the grade (step 8).** The LUT approximation was
  `saturate() contrast() brightness()` plus a soft-light cast; the plan
  named `saturate() hue-rotate() contrast()`. The grade now carries a
  `hue` field - degrees, -360..360, overridable per scene - emitted
  between the saturation and the contrast, and the temperatures that
  need a wheel turn carry one (`sickly` +25°, `split` -5°); the cast
  still does most of the hue work, and the warm/cold CI shifts are
  unchanged.
- **The critic score, as a number (step 6).** "Applying the fixes
  converges the score above 7" was held as "the defects are gone";
  `critic::score` makes it a number the loop can steer by: 10 to
  start, a contract problem -2, a clipped element -4, an element the
  reel never shows -2. The convergence test now asserts the broken
  scene scores 6 and the fixed one 10.
- **The act wired into the planner (step 4).** `curve_for_act` was
  exported for callers to translate; now a scene card names its `act`
  (hook, setup, tension, turn, reveal, proof, cta) and the planner
  gives a pulse that names no curve of its own the act's curve - calm
  for the hook, the overshoot for the reveal. A pulse that names a
  curve keeps it, and the pulse's `curve` field now takes a library
  name (`"bounce"`) as well as a full curve object, the same two forms
  `fadeCurve` always took.
- **`chromium_explain` as an MCP tool (step 7).** The engine's own
  answer to "what does E302 mean" was consulted inside refusals only;
  it is now a tool of its own - `code` is the code or a refusal
  sentence pasted whole, its first code-shaped token picked out - the
  door for the second and third codes a refusal carries. The catalogue
  is 91 tools; the README, FEATURES, MCP.md and the Forge allowlist
  all say so, held by the count test.

Verified: `cargo test -p concat-motion` - 268 tests and the doctests,
green, including the new `an_act_chooses_the_pulse_curve_when_nobody_
else_did`, `the_score_costs_what_the_contact_sheet_names` and the
three `hue-rotate` tests; `concat-mcp`'s count test holds 91 against
every document. The tool itself needs the sidecar and the ffmpeg
headers, so its build is CI's to run.

## 28. The whip's smear: the motion blur the whip pan shipped without

The whip pan shipped with its sweep, its shared window and no blur -
the dry read, for every whip, whether the scene asked for one or not.
A whip is a camera move, and a camera that moves that fast smears; the
sweep alone reads as a slide wearing the whip's name. This change gives
the whip its smear:

`whip-pan` carries `blur` (default 12 px - enough to smear the sweep,
not enough to read as a focus pull; `0` is the dry whip, the sweep
without the smear, which is a legitimate read). Both planes get it on
both sides: the plates rack through the cut's window - the outgoing
racking **up** into the boundary and gone into it, the incoming
resolving **out** of the same radius - and the comp's nodes rack beside
their slide, so the whole frame smears as one. The plan bakes it as a
keyframed blur effect on the plate clips and blur tracks on the comp's
nodes, the same machinery a rack focus rides; a dry whip racks nothing
at all - no track, no effect, the cut riding on the slide alone. Old
storyboards need nothing: the field defaults in, an unchanged document
is a changed read, and the scene keys - which hash the transition's own
serialisation - miss once, honestly.

Verified: 307 tests in `concat-motion` (was 305), clippy and rustfmt
clean under the pinned channel - and for real, through the pinned
Chromium 1.6.0 sidecar: the golden board's whip frame, re-rendered inside
the shared window, moved on purpose and was `--update`d - only
`whip.png` changed, every other golden byte-identical - the whip frame
still renders twice to identical bytes, and every golden frame holds
at DSSIM 0.00000 against its committed image.

## 29. `track_subject`: the crop path that follows the subject

The H->V reframe was answered by a single-frame `cropHint`: the energy
centroid of ONE frame, one static offset per clip. A vertical edit is
seconds long and the subject moves - the top feature for short-form
content, and the one the audit kept asking for.

`track_subject` (the 92nd tool) samples up to 24 frames across a clip
(or a `from`/`to` span), finds the subject in each, and returns the
crop path. The subject's weight in a tile is what stands out from the
frame's own median PLUS half of what stands out from the temporal
median of the same tile across every sampled frame - a static
background cancels to zero, a moving subject dominates, a
standing-out still subject still reads; confidence is how concentrated
the weight is, and a frame under the floor is "lost". A lost frame
HOLDS the last known position - through occlusion, through the subject
leaving the frame - rather than snapping to centre, and a subject that
enters late is entered upon from centre. The smoothed path is reduced
to keyframes at its turns, each with the exact `clip_transform`
offsets for the target aspect - the same geometry `reframeHint` uses,
so the two agree - ready for `keyframe_set` on the clip's
offsetX/offsetY. `moved: false` says the subject never went anywhere:
the single-frame hint is enough, key nothing.

The tracker lives in the sense layer (`track` command): pure stdlib,
no numpy, no OpenCV, the same ffmpeg decode the contact sheets use -
and it also takes `sources` as base64 PNGs, so the selftest drives it
with a synthetic blob that crosses the frame, vanishes for one sample,
and enters late, and CI proves the path follows it, holds through the
occlusion, and enters from centre with no decoder on the machine at
all. Verified against a real stepped-box video end to end: nine
frames, the box tracked -0.71 to 0.52, six keys at the turns.

**What it costs:** a frame decode a sample (24 at most) and one ffmpeg
probe - a few seconds on the 4 GB machine, once per look. Every
document that states the tool count now says 92; the Forge allowlist
carries the tool; the guard holds all of them.


## 30. The ship-blockers, answered: the cache's budget, the key's privacy, the stranger's endpoint, the pinned download, the batch's second pass

Five bugs the audit named and a roadmap's near side, closed in one pass.

**The comps bake cache is bounded.** `cache/comps/` grew a directory
per comp-content and size, forever: nothing swept it but the File
menu's clear-everything. The 1 November audit described an LRU that
never landed in a commit - this is it, built beside the reel cache's
own sweep instead of over it (`cache::sweep_comps`): a bake directory
is an entry when its `manifest.json` is there, the manifest's clock is
the use (a cache hit touches it, so a *served* bake outlives a merely
baked one), the bake this render just wrote is kept but counted, an
in-flight bake - no manifest, younger than an hour - is never touched,
and a crash's orphan goes as junk before anything useful does. Every
`motion_bake` sweeps its own root under the machine's own budget: 2
GiB, 1 GiB on a machine with six gigabytes or less,
`CONCAT_MOTION_CACHE_GIB` to name another. The reply says what the
sweep did only when it did something.

**The key's privacy.** `vlm.json` - a hosted critic's API key in
plaintext - was written 0644, world-readable on a shared machine. It
is written 0600 now, through a temp that is 0600 itself, in a
directory that is 0700, and a file from before the guard is tightened
at read. The vlm selftest pins the modes.

**The stranger's endpoint.** `local_vlm {action:'configure'}` took any
endpoint an agent named, and the critic's frames - and the key beside
them - would have been sent there: an exfiltration vector shaped like
a configuration option. The endpoint is allow-listed at all three
doors it leaves by (`configure`, `detect`, `ask`): a named provider's
own host, anything loopback, a host the operator listed in
`FUNCUT_VLM_EXTRA_ENDPOINTS`, the operator's own
`FUNCUT_VLM_ENDPOINT`, or `FUNCUT_VLM_ALLOW_ANY_ENDPOINT=1` for a
machine that wants it that way. Environment is the operator's; an
agent cannot write it.

**The pinned download.** The ffmpeg bootstrap fetched a rolling
"release" pointer from a personal site, digest-checked against an
empty table - the machinery was there, the pin was not. The bootstrap
now fetches BtbN's month-last autobuild of FFmpeg 8.1, the same
immutable tag `scripts/ci/deps.lock` pins the CI libraries from, and
every asset carries its digest, verified against the downloaded
bytes; the selftest refuses an unpinned asset or a rolling URL ever
again.

**The batch's second pass.** `openvid_search_batch` called the API
directly, past the dispatch arm that runs the CLIP rerank - eight
queries of BM25 word-matches, none of them looked at. The rerank rides
along now, once per query, exactly as `openvid_search` runs it;
`rerank: false` is the fast BM25-only sweep, and the reply's
`searches` carry each query's `rerank` verdict.

**The roadmap's near side.** Two looks the audit asked for - `vignette`
(the corners fall, the centre holds: the fringe's own shape in black,
all four edges) and `letterbox` (the cinema bars: solid black, holding
the frame to a ratio, 2.39 the scope screen, a ratio under the comp's
own the pillarbox) - with the grain's render coverage the looks never
had: a golden frame in the board (the existing five rendered
byte-identical beside it) and an eleventh scene held at a floor in the
quality manifest. Four curves the library lacked - `drift` (the sine's
own pace), `snap` (the harder emphasis), `accelerate` (from rest to
full speed) and `anticipate` (the wind-up that dips under its start) -
named, tested, mirrored everywhere the library's names are listed.
And the critic's fixes carry a `confidence` now, 0 to 1, said by the
prompt, clamped by the defence, refused out of range by the Rust
parser - the measured heuristic fixes say the engine's own 0.5 - so an
agent orders its work by a number instead of a hunch.

**What it costs:** the sweep is a directory walk a bake (the manifest
read it already had), the allow-list a hostname parse a call, the pin
nothing at all, and the batch's rerank the budget `openvid_search`
already ran per query. Eleven quality scenes hold their floors; six
golden frames hold at DSSIM 0.00000.

## 31. The library at eighteen: the six comps the vocabulary lacked

The preset library was twelve strong and thin in the places a real
video is made: one lower third, one chapter device, one code device,
one chart, one call to action. Chromium roadmap item 04 - eighteen
comps - closes the six gaps that were felt, not counted:

- **`funcut.lower-third.minimal`** - the documentary read: a name, a
  mono role, a hairline rule that draws from the left. No card, no
  shadow, for footage the glass card would have shouted over.
- **`funcut.chapter.numbered`** - the full-frame section change: a
  kicker, a giant number, an accent rule that draws, a title. The chip
  is the corner badge; this is the door.
- **`funcut.chapter.agenda`** - the table of contents: four numbered
  rows, each arriving a step after the one before, hairlines between.
- **`funcut.cta.endcard`** - the close: a kicker, a headline with one
  accent word, two buttons that settle one after the other, a footer.
  The subscribe card is the mid-roll ask; this is the last frame.
- **`funcut.code.diff`** - the second code device: a file header, a
  removed line in red, an added line in green, context between,
  landing on `steps()` a beat apart. Where the terminal types a
  session, the diff shows a change.
- **`funcut.chart.progress`** - one number, one fill: a wide hairline
  track and an accent bar that grows to the number it names.

All six carry the library's one design system (paper ink, editorial
gold, Archivo/Inter/JetBrains Mono), staggered CSS reveals, a spring
only where something is placed, and slots an agent fills - so the
`every_slot_can_be_filled` and `every_preset_builds_and_validates`
tests hold them to the library's own bar. The transitions side of
item 04 was already met: the catalogue's six choreographed cuts
(whip-pan, zoom-through, inverse-zoom, rack-focus, velocity-match,
stagger-exit) shipped with the overlap work in section 26.

Two drifts found and fixed on the way: `examples/reel.rs` still filled
a `Numbers` slot on the stat triptych that no longer exists (the reel
is an example, not a test, so nothing failed when the slot was
renamed - it failed the moment anyone ran it), and the committed
`examples/comps/` dumps predated the counting number's restyle. The
reel now plays all eighteen presets - nineteen scenes, 66.1 s - and
the dumps are the eighteen the source builds. Every new comp was
baked with the pinned sidecar 1.6.0 and its frames read before
landing; `docs/MOTION.md`, `docs/FEATURES.md`, `docs/MCP.md`, the
motion skill and the `motion_presets` tool description all say
eighteen now, because a catalogue the docs miscount is a catalogue an
agent misuses.

## 32. Typography's second pass: the directional sweeps, the tracking entrance, the paragraph and the gradient ink

Chromium roadmap item 13. The typography builder had three entrances,
two staggers and one treatment; the measured engine facts said three
more were free for the taking, and the module's own doctrine - build
what the engine draws, refuse what it does not - picked them:

- **Four entrances** - `slide-down`, `slide-from-left`,
  `slide-from-right` (the directional sweeps a third, a badge and a
  timestamp arrive on, the rises in pixels off the style's own size)
  and **`track-in`**, the cinematic title arrival: `letter-spacing`
  animates from `0.6 x size` to the style's rest while the line fades
  up. That last one rides a newly measured fact - the pinned engine
  **interpolates `letter-spacing` inside keyframes** (a 90 px line's
  right edge measured travelling 319 px), where the module's older
  facts are all refusals.
- **`paragraph(&[lines], ..)`** - the multi-line reveal, one `<div>`
  per line staggered `Kinetic::lines()`' 180 ms apart, the weight ramp
  riding the lines as it rides the words. An empty line takes no beat:
  a stanza break is not a 180 ms wait on nothing. Measured rendering:
  three lines at 180 ms stagger, each rising on the settle curve.
- **`gradient_headline(.., from, to)`** - the ink is a clip, not a
  colour: `linear-gradient` behind `background-clip: text`, the fill
  transparent, written after the base stylesheet so the cascade cannot
  lose it. Measured: the clip carries into the staggered inline spans -
  gold into ink across three words, drawn.

And one negative finding, held to the same standard: a **clip-path
wipe is not offered**. `inset()` in keyframes is refused outright
(E442, its own error naming `polygon()`), and a `polygon()` from-to
pair does not interpolate - it jumps to its end state at the delay's
edge (measured: zero ink at 0.2 s, full ink at 0.3 s, nothing between).
The module docs and MOTION.md both say so, so the next hand author
does not spend a bake discovering it.

The example (`examples/typography.rs`) grew to four nodes - the weight
ramp, the karaoke caption, a two-line paragraph and a gradient headline
arriving on its tracking - and its frames were read before landing: a
layout that clipped its own paragraph was caught by exactly that
discipline and restacked. Six tests hold the new surface to the
module's own bar, the static-transform guard included.

## 33. Scoped sub-compositions: the sting placed nine times, the scope kept

Chromium roadmap item 05. The `composition` node has said "define a
sting once, use it nine times" since the node table was written, but
nothing behind it was: the timeline mapping never emitted the
engine's `compositions` map, a placement's name resolved against
nothing, and the promise was a dead link. Now:

- **The document carries its comps**: `comps` maps a name to a whole
  comp document. A `composition` node places one - once or nine
  times, each placement with its own timing and transform. The name
  resolves **inside the same document**, which is the scoping rule:
  no reaching into another document's comps by id.
- **Each sub-comp is a scope**: its node ids, assets, curves and
  slots are its own; a parent and a child may both have a `card` and
  a `logo`; a diagnostic inside one is pointed at `/comps/{name}/...`.
  Cycles are refused at `validate` with a pointer into the document
  (the engine's E207 after, ours first), and so is nesting past the
  engine's eight levels.
- **The timeline flattens by scope**: the engine resolves composition
  names from one top-level map, so the mapping spells the sting's
  `logo` as `sting::logo` and an `outer` comp's sting as
  `outer::sting` - the document scopes, the timeline flattens, and
  neither knows the other's business. Staging copies every scope's
  files under the same spelling, with the same `.part`-then-rename
  discipline, and the bake's assets key covers them: changing the
  logo *inside the sting* is a different bake, measured by test.

A real bug found on the way, by rendering the thing: `source_of`
wrote an image node's `fit` **inside the timeline source**, which the
engine refuses as E101 (`asset` is the only field an image source
takes) - so every comp with an image node failed to bake through
`Chromium::bake` (the MCP `motion_bake` path and the agent CLI), while
the sequence path, which writes `fit` on the clip, was green. The
comp path now writes it on the clip too, and `examples/stings.rs` -
the worked proof: one definition, three placements, three sizes, the
third tilted, rendered with the pinned sidecar and read before
landing - carries an image inside its sting for exactly this reason.

## 34. The adapters: Lottie read as a document, GSAP written as tracks

Item 03 of the Chromium roadmap. `motion-adapter` is a new workspace
crate — the first new crate since the fork's own motion lane — with one
rule carried through both of its halves: **nothing converts silently.**

The Lottie half reads a bodymovin document into a comp: solids,
images, shape layers (rectangles, ellipses, paths), shape groups with
their own transforms, keyframed properties with their bezier and hold
eases, layer parenting, in/out points, precomps nested to eight deep
with the depth limit the cycle detector. The GSAP half applies a
GSAP-style timeline — tweens on `x`, `y`, `scale`, `rotation`,
`opacity` and `blur` with `delay`, `stagger`, `repeat`, `yoyo` and the
named ease families — to a comp's nodes as tracks, `x` and `y` written
as one position track the way a position moves.

Everything the comp vocabulary has no answer for is skipped with a note
naming the layer and the feature — text layers, mattes, masks, trim
paths, gradient paints, repeaters, effects, 3D, hidden layers — and
everything that converts approximately is approximated *and said*: a
non-uniform scale takes the mean, a curved motion path straightens, an
animated shape size holds its first value, a group paint over several
shapes splits per shape, an elastic ease reads as the library's pop
spring. A conversion with no notes lost nothing the source document
said; a document whose every layer is skipped is refused with the
comp's own words, because an empty comp is not a conversion either.

Two order rules are pinned by the tests because they are the ones the
reference players render by: the first layer of a `layers` array is
the front, and within a shape list later items paint on top. Paths are
re-based to their own bounding box and the box placed where the source
drew it; they are drawn by the native engine only, as any hand-written
path is, and the bake says so per node.

The crate is deliberately dependency-light — `concat-motion`, serde,
serde_json, thiserror, nothing else — because an adapter that reads a
document should not pull a pixel library to do it. It carries 42
tests: every supported feature and every refusal has a fixture, the
output of every fixture validates *and lints* by the library's own
rules, and the GSAP fixtures are built through the Lottie adapter so
the two halves are proven against each other's output. A
`motion-adapt` binary puts both verbs on the command line for the
agent and the curious; `docs/ADAPTERS.md` is the reference. The
adapters are not a player — a `.lottie` file already plays through the
Lottie engine — they are for when motion made elsewhere should become
document: editable, lintable, fillable by a slot, baked by whichever
engine the project prefers.

## 35. The farm's progress stream: a long render, said as it happens

Item 11 of the Chromium roadmap. `chromium farm` cuts a long render into
parts that survive their own failure, and until now the call was
silence: a forty-minute render blocked, and an agent watching it had
nothing to watch. The stream is the other half of the contract - every
state the farm passes through is one line of JSON, appended to
`progress.jsonl` in the farm's own directory as it happens, and read
back mid-render, from another process.

The events, in order: the plan (parts, frames, audio), each part's
start (its frame range) and landing or serving, the audio part under
its own name, the join, the done. One write call per event, the file
in append mode, nothing buffered between events - a progress stream
that only flushes at the end is a report wearing the name. A reader
racing the writer sees a torn tail and ignores it; a farm that has
said nothing answers a whole farm pending, because asking about a
render that has not started is a legitimate question with a boring
answer.

What the reader aggregates is the number an agent actually wants:
each part's state (pending, rendering, done, served), the frames
finished against the frames planned, the percent, the wall-clock
seconds the drawn parts cost, and an `etaSeconds` estimate from the
pace of the parts drawn so far - half the frames done at four seconds
a part says the other half is four seconds away.

The `motion_farm_progress` tool puts the reader at the MCP surface
(read-only, idempotent, nothing rendered, nothing written), and the
tool count the documents hold goes from ninety-five to ninety-six:
the README badge, FEATURES.md's inventory, FUNCUT.md, the Forge
architecture page, the allowlist in `.forge/mcp.toml` and the
allowlist's own count comments all say the new number, held there by
the count test that reads them. Seven tests over the stream itself -
the story read back whole, the pending farm, the torn tail, the pace
estimate, the live answer, the farm-level integration against the
stub engine - and the e2e arm that proves a farm which said nothing
answers live.

## 36. The scene read as an engineer reads it: `scene_analysis`, item 08

Item 08 of the Chromium roadmap. `motion_inspect` says what a comp holds;
`scene_analysis` says how well it is built - read off the document, with
no engine, no render and no write, so it costs nothing and refuses
nothing. It is the critique that happens before the pixels do.

The census: nodes by kind, the animated against the static, the
keyframes counted, the curves they ride named by their own CSS shape and
counted, the nesting depth walked parent by parent with the engine's own
32-deep cap, the effects. The timing: the first start, the last end, the
union of every node's window as the fraction of the comp's span anything
is on screen, and the gaps - spans of at least fifty milliseconds where
the comp draws its background and nothing else, the dead air of a motion
piece. The text: sizes against the frame height, the distinct fonts,
which nodes are karaoke by their own words, which carry plates, outlines,
shadows, gradient ink.

Per-text legibility is the part a render would otherwise have to tell
you: for every text node, the size as a percent of the frame height, and
a WCAG-shaped contrast ratio of the ink over the backdrop it actually
draws over - its own plate when the plate is opaque enough to matter,
else the comp's background, else honestly null, because a ratio read
against video nobody has seen would be a guess wearing a number. A
gradient ink answers with its worst stop: a ramp is only as legible as
its quietest moment. The verdicts are plain words - small (under three
percent of the frame height), low-contrast (under 3:1), both, or ok.

The assets are checked against the disk a bake would stage from - the
same folder the comp file lives in, so `present` is a fact, not an
expectation; a preset, which has no folder, answers `assetsChecked:
false` rather than pretending. And the lint's findings ride along with
their stable codes - every family the document and the disk can answer:
L1xx structure, L2xx timing, L3xx assets, L4xx motion, L5xx determinism,
each finding with its code, its place, its sentence and its help - the
lint had been a crate-internal discipline since it landed; this is its
door at the MCP surface, the fifth of the motion tools that need no
engine.

The tool count the documents hold goes from ninety-six to ninety-seven:
the README badge, FEATURES.md's inventory, FUNCUT.md, the Forge
architecture page, the allowlist in `.forge/mcp.toml` and the allowlist's
own count comments all say the new number, held there by the count test
that reads them. The e2e arm proves the sample analysis answers its four
numbers and its findings.

## 37. The motion watched: `motion_preview`, item 09

Item 09 of the Chromium roadmap. `motion_frame` is one exact moment; a
comp is a span. `motion_preview` is the span at a glance: `frames`
stills (1 to 12, six by default) spread evenly across the comp's
duration, each drawn small (width 16 to 640, 480 by default), answered
as one document of inline images in time order with each sample's time
and file - the entrance, the hold and the exit, for the cost of a
handful of frames instead of a bake.

The spread never lands on the dead last instant, where an exit has
usually already gone: the samples walk [0, duration) at even fractions,
so six frames of a six-second comp read 0.0, 1.0, 2.0, 3.0, 4.0, 5.0 -
the motion's own story, not its frame after the curtain. The count is
bounded because the point is a glance, not a flipbook; the width is
bounded because a preview that costs what a bake costs has missed its
own name. A comp without a duration is refused with the reason rather
than sampled six times at zero.

The reading the reply carries says what to watch for - the entrance
should land on its curve, the hold should breathe, the exit should
leave - and names its own borders: `motion_frame` for one exact time,
`scene_analysis` for the document with no engine at all, `motion_bake`
for the finished clip. The tool rides the render budget (300 s) with
the other frame-drawing tools, and its timeout place in the catalogue
says so.

The tool count goes ninety-seven to ninety-eight across every document
that holds it - the README badge, FEATURES.md's inventory, FUNCUT.md,
the Forge architecture page, the allowlist in `.forge/mcp.toml` and the
allowlist's own count comments - held there by the count test that
reads them.

## 38. The motion engine's own numbers: the timing benchmarks, item 15

Item 15 of the Chromium roadmap. The editor's benchmark
(`scripts/benchmark.py`) measures the machine's whole pipeline on a real
video; the motion engine's hot paths had no numbers of their own. Now
they do: five timing tests in `concat-motion`'s `bench` module,
`#[ignore]`d on the same contract the vision crate's
`time_a_frame_at_the_analysis_size` set — a timing assertion is flaky by
nature, so nothing fails a lane; run them by hand, in release, and read
what they print:

```sh
cargo test -p concat-motion --release -- --ignored --nocapture bench
```

The five, each earning its place: **the timeline document** (the pure
half of every bake - all eighteen presets turned into the JSON the
sidecar reads; the floor under the engine), **track sampling** (the
per-animated-property per-frame cost, with a spring and a steps curve on
the segments, because a linear-only track is the cheap case wearing the
expensive one's name), **the streaming hash** (the bake key's own cost
over a 128 MiB generated asset - generated, and saying so, because a
benchmark that pretends its file was a real clip is a boast), **the
comps sweep** (the LRU walk the bounded cache runs once a bake, over 48
manifested entries under a half budget), and **the noise field** (the
organic layers at the particle cap, 64 motes a frame plus drift).

The numbers a two-core sandbox printed on 3 November 2026 - a machine
weaker than the laptop this fork is for, so floors, not boasts: the
library's timeline documents in 0.3 ms, a track sample in 39 ns, the
streaming hash at 689 MiB a second (a 2 GB plate keys in about three
seconds, once), the 96 MiB sweep in 8 ms, and a frame of organic layers
under a microsecond. The shape they draw: the document layer is
microseconds, and the engine's real costs are the sidecar's frame draws
and the disk's hashes - which is where the farm and the cache spend
their effort.

`TESTING.md`'s skipped table carries the five by name (the six skipped
became the eleven), and `PERFORMANCE.md` carries the table of numbers
and how to run them.

## 39. The cloud farm: `motion_farm_cloud`, item 10 - the farm's legs on object storage

Item 10 of the Chromium roadmap, the last of it. The resumable farm
renders a long reel in parts that survive their own failure, and its
staged render directory is self-contained by design - the unit of work
a worker anywhere is handed whole. What it did not have was the
transport: the folders still had to reach the worker by NFS, SSHFS or a
synced copy. `farm-sync.py` - shipped as the MCP tool
`motion_farm_cloud` and runnable by hand - is the transport, on
S3-shaped object storage, written against nothing but the standard
library.

Four actions. `push` uploads a farm directory and its staged render
tree under one prefix, HEADing each file first and skipping the ones
whose stored sha256 metadata already matches - a re-push after a dead
worker costs what changed, not what existed. `pull` downloads them
back, atomically, skipping where the local size already matches.
`status` says what is remote, what is local, what differs. And `work`
is a worker's whole day: pull, render ONE missing part through the
sidecar with the farm's own atomic part-and-marker shapes, push the
part and its marker back, repeat until the answer says done - the
missing part found by the sidecar's own `plan` verb, asked for the
number the farm's progress stream names, and the marker written with
the joiner's own key: the FNV-1a of the staged timeline, computed here
exactly as `cache::stream_hash` computes it, or the part would be
re-rendered for nothing.

The wire is SigV4 over HTTPS - the standard AWS HMAC-SHA256 chain,
every request signed, the payload hash travelled as
x-amz-content-sha256 - and an upload streams a block at a time: the
file is hashed once, sent once, never held whole in memory, the same
megabyte-at-a-time rule the cache's own hashes follow. `FUNCUT_FARM_ENDPOINT`
names an S3-compatible host (MinIO, R2, a self-hosted one), so the
farm is not married to one company's storage.

The security posture is the one the VLM endpoint allow-list set:
everything the storage needs - the bucket, the endpoint, the region,
the credentials - comes from the environment the OPERATOR set, and
never from a tool's arguments. A prompted agent cannot aim a render,
or the credentials beside it, at a host the operator did not choose.

The selftest proves the whole thing with no network: a mock S3 that
VERIFIES the SigV4 signature of every request it serves (the same chain
recomputed from the request's own bytes), the sha256 skip on a re-push,
the FNV-1a's three published vectors, the part key's shape, and the
whole `work` loop - pull, three parts drawn one a call through a stub
sidecar, the fourth call serving, the joiner's pull landing everything.
Eight checks, wired into the CI lane beside the sense selftests. The
tool count goes ninety-eight to ninety-nine across every document that
holds it, held there by the count test that reads them.

## 40. The GPU encode door: the overlay on the machine's own encoder, item 06

The editor's compositor has been wgpu - GPU work, always - since the
fork began; item 06 was the motion chain's own GPU path, and the
overlay is that chain's one encode (an overlay of two planes is trivial
next to it).

`gpu` is a field on `motion_overlay`: `auto` (the default) picks
`h264_vaapi` where a VAAPI driver and a render node exist - the
finished frame uploaded once as nv12, the encoder fed in hardware;
`on` asks for it and falls back to libx264 **with a note that says
so**, because a clip that encodes beats a refusal that does not; `off`
stays in software. `FUNCUT_OVERLAY_ENCODER` is the operator's pin and
`FUNCUT_VAAPI_DEVICE` names another node; the reply says which encoder
ran, so the crf number is read for what it is (a QP on the vaapi path).
Presence is honest: the encoder in ffmpeg's list AND the node behind
it, or it is not a GPU this call can reach.

The pick is a pure function of what the machine has, what the call
asked for and what the operator pinned, and the selftest proves its
precedence table and both command shapes without a GPU in the room.
Verified end to end on the no-GPU sandbox: both the plate and the
colour branches, the fallback note in the reply, a valid 30-frame h264
out each way.

The docs tell the truth they had stopped telling: PERFORMANCE.md said
the wgpu compositor was "optional, off by default, behind
concat-render's `gpu` feature (Vulkan, Metal or DX12)" - it is always
built (the feature is an empty shim), and this fork is Linux-only, so
Metal and DX12 were never ours to promise.

## 41. The findings register, closed

The 1 November audit's ten findings, worked through on a machine with
the pinned toolchain: the shared `.part` in a staging directory
(`cache::part_path`, unique per writer), the scratch the frame verb
leaked when no `-o` was given (always copied out, always removed), the
exec bit discovery never checked (`runnable()` + `Chromium::pick`, with
a regression test that names no environment), the authored `at` that
flattened a choreographed cut in silence (the plan warns now, tested
both ways), and the words that overstated - the cache door's comment
and `BakeRequest::alpha`'s doc now say exactly what each moves.
Findings 2, 5, 8 and 9 were resolved before this pass (the postscript
in `audit/2026-11-01/chromium-four-pillars.md` says so, item by item).
379 lib tests and 6 doctests, clippy `-D warnings` clean.

## 42. The voice read as a score: `voice_signals`, item 11 - the sixth sense

The emotion read told the director what every line FEELS; nothing told
it what the voice IS. Six signals the editor already computed were
never wired to the edit (whole-file loudness, raw silence spans, a
derivable speech rate, whisper's word timings used raw, a language the
transcriber knew and the fonts never saw, an arc that warned but never
paced), three more were a regex away (sentence type, repeated motifs,
fillers), and the rest needed real extraction. This adds the
`voice_signals` tool: the Python half (sense/voice_signals.py, pure
stdlib, one ebur128 pass for per-line momentary loudness, silencedetect
spans CLASSIFIED breath/beat/dramatic/scene_turn/dead_air, speech rate
with a pace class, a measured word-confidence gate, script detection
with font and music-genre hints, sentence types cross-checked against
the prosody's terminal rise, motifs, fillers, and a regex complement
for the bare years and money the NER misses) and the Rust half (the
`voice-signals` crate: spectral-prosody for pitch, emphasis and rhythm,
oximedia-audio-analysis for formants, noise floor, SNR and flux,
polyvoice for VAD and voice-print diarization, anno for offline NER,
WhisperX bridged when installed). The director skill grew a Phase 1c
and an "A - the voice is a score" law: only dead air is cut, a dramatic
hold survives, SFX peaks land on emphasis words, the BGM obeys the
measured noise floor, and a speaker change is staged like a scene
change. polyvoice is pinned at 0.17 for the pinned toolchain's MSRV;
the diarization says in its own `method` that it is a voice-print
heuristic, not a neural model. 23 new tests in the crate, the
concat-mcp suite green end to end (36 lib, 7 e2e) on the CI dependency
set, and both selftests - the crate's synthetic two-voice take and the
sense script's - answer. Full map: docs/VOICE-SIGNALS.md.

## 43. The consumption layer: thirty-three tools in five families, item 12 - what the director DOES with the score

`voice_signals` (section 42) is the extraction layer: what the voice
contains. Thirty-three proposed tools were listed across the work and
never built - the consumption layer, what the director does with the
readings. All thirty-three now exist, in five pure-stdlib Python
families served through one table-driven door in sense.rs
(`Action::Sense(name)`): **discourse.py** (the script as language -
analyze_discourse, segment_topics, detect_speech_acts,
classify_speech_acts, score_readability, extract_claim_graph,
score_script_quality, detect_sarcasm, detect_code_switching,
detect_cross_lingual_emotion), **voice_quality.py** (the take's health -
detect_vocal_events, classify_voice_quality,
classify_recording_quality, measure_reverb, detect_restarts,
classify_filler_type; one 16 kHz mono decode per call, a pure-Python
radix-2 FFT where a spectrum is needed, numpy used when installed and
never required), **prosody_style.py** (the delivery - score_emphasis_type,
detect_speaking_style, measure_rhythm_meter, detect_tempo_changes,
detect_accent, measure_vocal_tract), **audio_repair.py** (the clean and
the music - enhance_speech, remove_hiss_hum_rumble, normalize_loudness
write a NEW file with every filter decision measured from THIS take and
returned with its why; detect_music_segments, identify_music,
analyze_music_structure read: BPM, the Krumhansl-key chroma, bar grids,
sections, drops and cutSafePoints), and **captions.py** (the words and
the take made to agree - evaluate_tts_quality, detect_ai_voice,
seal_voice, align_captions, clean_subtitles).

The honest-degradation contract holds everywhere: identify_music says
naming a song needs an online fingerprint service and hands back the
libraryQuery that IS the bgm_search; detect_accent exists for caption
pacing and says in its own reply that it is not a verdict on the
speaker; detect_ai_voice is a disclosure heuristic that states what
modern TTS can pass; classify_voice_quality names its jitter and
shimmer as autocorrelation proxies; remove_hiss_hum_rumble refuses to
write anything when the take is cleaner than the cure. The catalogue
carries **133 tools** (every doc, the README badge and the Forge
allowlist held to it by the tests that already did), the tool-list
context budget reviewed to 330 kB at 320,624 measured, CI runs the
five family selftests beside sense.py's own, and the whole chain is
proven end to end through the real MCP binary: 36 lib tests, 7 e2e
tests, ten sense-module selftests, and a 12-point protocol probe
(handshake, tools/list, and one call per family including the
seal/verify round trip and a loudness pass that writes its file).

## 44. The usable surface: descriptions to one line, five family doors, the director's default, and the decision log

Section 43 shipped 133 tools and a 320,624-character tool list - most of
that description prose (75,611 characters, 569 a tool) rather than the
parameter schemas that carry the arguments. No model holds that plus a
conversation plus a task. Four changes made the surface one an agent can
actually use, with nothing lost:

- **Every description is one line** - what a tool does and when to reach
  for it, under 200 characters, held by a test. The parameters, their
  units and their traps live in the schema (where an agent reads them
  when it calls) and the deep semantics in the director skill's
  `prompts/tool_reference.md`, where they always did: 75,611 -> under
  9,000 characters.
- **The thirty-three consumption-layer readings moved behind five family
  doors** - `sense_discourse`, `sense_voice_quality`,
  `sense_prosody_style`, `sense_audio_repair`, `sense_captions`, the
  `action` argument naming the reading (`sense_discourse {action:
  "score_script_quality", script}`), `selftest: true` proving one. 133
  tools became **105**; every reading survives, and a member named
  through the wrong family is refused with the family's real members
  listed.
- **`tools/list` now serves what the allowlist serves** - a tool off the
  list is neither listed nor callable, as if it were not there. The
  default an operator gets naming no list is the **director's surface**,
  95 of the 105: the creative loop the skill documents plus the remedies
  its own refusals point at. The ten left off (project_close,
  export_cancel, the farm pair, the specialist motion reads,
  track_subject, chromium_explain) are deliberate opt-ins;
  `CONCAT_MCP_ALLOW=all`, `--mcp-allow all` and the new `--full-tools`
  flag serve the whole catalogue.
- **The reading is now consumed**: `voice_signals` answers
  `signalConfidence` (one confidence and basis per signal family -
  formants on a phone-band take, reverb ±20% on a single channel,
  emphasis reliable) and `decisionPolicy` (which signals drive each cut,
  caption, graphic, BGM and transition decision, in priority order);
  the plan carries a **`signalLog`** - one entry per decision naming the
  signals behind it - and `plan_validate` checks it against the
  vocabulary, reports coverage, and refuses creativeReady to a plan with
  a voiceover and no log. The director skill's Phase 1c and Phase 3 and
  the canonical edit_plan.schema.json (v2, with signalLog) teach the
  loop.

Measured after: the whole catalogue 233,617 characters over 105 tools
(the cap follows, at 240 kB), the director's default 220,003 over 95
(its own 230 kB cap), the description guard at 200 characters a tool.
The crate: 40 lib tests, 7 e2e, ten sense-module selftests, clippy and
rustfmt clean, and the chain proven live through the real binary - a
family dispatch per door, the schema refusal naming a wrong family's
members, and a `voice_signals` extract answering `signalConfidence`
(13 families) and `decisionPolicy` (5 decisions) on a synthetic take.

## 45. The footage layer: the plan's slots, the search that takes a description seriously, the gate that reads the cut, and the revision that keeps its wins

The sound side of the director was done; what the picture did between the
words was still the agent's guess. The footage layer closes that, in five
moves, each one branch and one pull request:

- **The engine** (`concat-motion`'s `footage` module, `oximedia-auto =0.1.8`
  pinned patch-exact like `ort`): `suggest_footage(beats, transcript)`
  reads a beat grid and a transcript and returns a `FootagePlan` - the
  dialogue gaps the edit leaves uncovered (as the crate's own
  `CoverageGap`, carrying the topic tags the words either side asked
  for), the monotony runs it drones over, and the J/L cuts the dialogue's
  own boundaries propose. Gap scoring, colour continuity and cut
  positions come from the crate, wired not rebuilt.
- **The Slot schema** (`concat-motion`'s `plan` module, the canonical
  `edit_plan.schema.json`, and `plan_validate`): a plan may carry
  `slots` - slotId, role (the seven acts), treatment (hold, broll,
  graphic, black), job, entry, exit, the rich description CLIP ranks
  against, the fallback queries, hero, motionMin, durationS. The
  validator's laws: a description under 40 characters is refused, a
  drawn treatment takes no queries, b-roll takes at least one, and the
  b-roll share keeps the 30-45% band - warned past 45%, refused past
  60%. A plan without slots is a plan the segments alone describe.
- **The search takes a description seriously**: `openvid_search` and
  `openvid_search_batch` gain `excludeIds` (snake_case `exclude_ids`
  accepted) and the motion floor - both filtering before the ranking,
  an excluded id not ordered lower but not there, the clause one NOT IN
  with a bind an id, refusing past 500 rather than quietly forgetting.
- **`openvid_rank_for_slot`**: rank a page against a slot's rich
  description - BM25 builds it, the MobileCLIP2-S0 second pass re-orders
  it by what the clips show, the queries blend in as Jaccard similarity
  at `tag_weight` (0.3 default), the hard filters enforced twice (they
  ride the request and are checked again on what lands), a hero slot
  asking for thirty and any other for twelve, every clip carrying its
  `slotScore` and `slotRank`. An empty description is an error that says
  why, not a quiet fallback.
- **The gate and the revision**: `footage_continuity` reads a filled
  manifest the way an editor scrubs - colour jumps past the half-scale
  threshold, reversed travels, repeated scales, one-category runs,
  clips under their own slot's floor - each flag naming its slot, rule
  and remedy (search again with an avoid-hint, or the treatment
  downgrade: b-roll to graphic for a rhythm problem, b-roll to hold for
  stillness the slot can own). `concat-motion`'s `revision` module is
  the director's loop's other half: at or above 0.65 the edit ships,
  below it exactly the slots the critic named go back to the planning
  step while two revisions last, every attempt rendering to its own
  `edit_v1`/`edit_v2`/`edit_v3.mp4`, and after that the edit ships
  exhausted with the failures recorded per slot.

The catalogue grows to **107** tools, and the director's default grows
with it, to **97** - the two footage tools join the loop they serve,
on the allowlist and in the forge config, and the ten left off are the
ten the policy always named. The canonical plan schema, the forge
config, FEATURES.md and this ledger say so in the same breath.

## 46. The director learns the footage layer: slots in the plan, the slot's own search, the gate before the fetch, and the revision that keeps its wins

The layer's engine, schema, search and gates had all landed, and the
director's own instructions still taught the keyword path: shop by
query, judge by eye, revise by re-planning. The tools were on the
allowlist and in the catalogue, but the skill that runs the loop never
said a word about them - the documentation had advanced further than
the director's actual orders. This change is the skill catching up to
its own tools.

- **The plan writes its slots.** SKILL.md's Phase 3 now teaches the slot
  list beside the segments - the seven-act role, the treatment (only
  `broll` shops), the job, entry and exit against the words and the
  beat grid, the rich description of twelve to twenty-five words, the
  fallback queries, `hero`, `motionMin`, `durationS` - and the
  validator's laws (forty characters, no queries on a drawn treatment,
  the 30-45% b-roll band) are the skill's laws too. The edit-plan
  playbook carries the same fill order, FEATURES.md's phase list says
  the same words, and the hard V floor now says the tools hold the
  variety law for a slotted plan.
- **The search is the slot's.** Phase 4 shops each broll slot with
  `openvid_rank_for_slot` - the description verbatim, the hard filters
  (`motion_min`, `exclude_ids`) riding the request and enforced again
  on the page, every chosen id carried onto the next slot's exclude
  list so the variety law is held by the tool - and
  `broll_matching.md` gains the shopping-by-the-slot section beside its
  keyword laws. The tool reference documents both footage tools'
  arguments, defaults and gotchas.
- **The gate runs before the fetch.** The filled manifest - motion from
  the clip's own measurement, direction from its `camera`, scale and
  category from the slot's vocabulary, colour read off the contact
  sheet - goes to `footage_continuity`, and each flag's remedy is the
  work: re-shop the slot with the avoid hint, or take the downgrade and
  let the comp or the A-roll carry the span. `count: 0` is the clean
  answer; nothing is fetched until it is.
- **The revision keeps its wins.** Phase 7's loop now follows the
  revision gate: below the 0.65 ship line, exactly the slots the critic
  named re-shop (everything else stands), each attempt renders to its
  own `edit_v1`/`edit_v2`/`edit_v3.mp4`, and after two revisions the
  edit ships with the failures recorded per slot - shipping with a note
  beats not shipping. The skill's own 7 bar stays; the gate is the
  floor beneath it.

The README's version badge moves to 0.2.8-funcut.10 with the release it
names, and TESTING.md's count moves to the `564acdbe` snapshot that
release was cut from: **1725** run and passed with the same fourteen
skips, **8** documentation tests, **30** gRPC - a Rust total of
**1763**, sixty-two over the 2026-11-04 follow-up's 1701, all of them
the footage layer's.

## 47. The completion pass: the E303 that waited, named weather, camera stops, the read-back, and four true sentences

Four units from the completion mission of 2026-11-10, each landed with
its tests and its CI:

- **The collision that refused the whole bake** (chromium.rs). Two track
  keys less than half a millisecond apart round to one three-decimal
  time in the timeline mapping, and the engine refuses a timeline whose
  key times do not strictly increase (E303) - the whole bake, not the
  one key. The collision now collapses onto the later key, the value
  that holds at that instant, the same resolution the pulse merge
  applies when it folds beats into an authored track; a regression
  test holds the collapse, the winner and the strict increase.
- **Eleven named particle fields** (particles.rs, authoring.rs). The
  simulator was finished; the vocabulary was not named. `snow`, `rain`,
  `embers`, `sparks`, `dust`, `atmosphere`, `confetti`, `fireflies`,
  `energy`, `streaks` and `data` - each a whole `ParticleSystem` with
  its own seed, so the same preset is the same field on every machine.
  The `add-particles` operation takes `preset` beside a now-optional
  `system` whose shape is a patch: every field it names wins, every one
  it leaves out is the preset's, and a document that always gave the
  full system parses exactly as it did.
- **Camera paths** (camera.rs). A zoom pair is a two-waypoint path;
  `path` names three or more waypoints - push, hold, drift - each axis
  keyed by the stops that name it and interpolated between them, so the
  zoom can push while the pan waits. A waypoint's own curve eases the
  segment leaving it (`None` is linear, so a path of unnamed segments
  flows instead of stopping at every stop). Times run strictly uphill,
  the last waypoint is the move's own end, and a path beside any pair
  is refused outright.
- **The export reads its output back** (concat-export/lib.rs). The
  export was atomic, cancellable and left no temps behind - and the
  moment the rename landed, the run was declared a success without ever
  opening the file it had written. The last stage is now `verifying`:
  the output is probed, must carry a video stream, and must be the
  timeline's own length within half a second. A file that cannot be
  opened, one without a picture, or one whose duration is wrong is the
  failure it is, with both numbers, and the file is left in place for
  inspection.
- **Four true sentences** where four false ones were: MOTION.md's
  still-to-come no longer names the PNG-sequence export the exporter
  already has; the engine table says the native `CompEngine` impl is
  still to come (it is - the plumbing is real, no renderer stands
  behind it); the adapter's crate doc no longer claims a Lottie player
  exists; and the director phase list carries its 1c.

Test counts on the branch: `concat-motion` 451 run and passed (426 at
baseline plus this pass's 25), `motion-adapter` 42, `concat-export`'s
new read-back test green beside the suite. The completion mission's
own working record lives in the repository root's `AGENT_STATE.md`,
`IMPLEMENTATION_LEDGER.md`, `TEST_EVIDENCE.md`, `KNOWN_ISSUES.md` and
`SESSION_HANDOFF.md`.

## 48. The completion audit: one run at a time, and the release that is published

The 2026-11-16 completion audit looked for work that was wired but not wired
*properly* - the class the user calls "not wired properly" - rather than for
features. It found one.

**One run at a time.** The Forge page offers two ways to make a video: the
agent run (Start, the `forge run` harness driving the `funcut-director`
skill) and the unattended AUTO EDIT (the deterministic 12-stage
`concat-director` program). They are two layers of one pipeline, not two
pipelines - they share the sibling-project handoff - but nothing stopped both
from running at once. Both write the same sibling through the window's own
server, so a Start during an auto edit (or the reverse) put two writers on one
timeline. `src/crates/concat/src/panes/forge.rs` now refuses the second run,
names the run to stop (`forge.startBusy` / `forge.autoEditBusy`, added to all
26 locales), and greys the button; the policy is a small pure helper,
`other_run_refusal`, with a regression test. The 17-stage `Stage::ALL` is the
whole pipeline; the 12-stage program is the auto edit's slice of it, and the
five stages it omits - plan, gather, motion, preview, revise - are exactly the
judgement stages that need the agent.

**The release is published, and behind.** GitHub's release and tag APIs
confirm `v0.2.8-funcut.13` (2026-11-16) carries ten assets - the AppImage,
deb, rpm and pkg.tar.zst for x86_64 and aarch64, `manifest.json` and
`SHA256SUMS` - and that its tag `ebfd9e30` is an ancestor **28 commits behind**
current `main`. Every fix after the tag (the GSAP and Lottie parity shelves,
the pipeline's truths, the proxy fingerprint, the CLI fixes, the captions and
vowel-note fixes) rides on `main` and is not in the published bundles;
`v0.2.8-funcut.14` is owed for it. This corrects `KNOWN_ISSUES.md` item 9 and
`docs/FEATURES.md`, which had recorded the release as unverified.

> **Correction, 23 November 2026:** `.14` was tagged at `7ef266f` (headless
> AUTO EDIT and the sandbox path); `.15` adds the native 3D scene layer
> (`61057bb`) and is the complete latest tree. `.13` remains the last
> published release until the `.14` package jobs finish.

The audit's full classification of wired-and-proven, wired-but-unproven and
not-wired is in [`docs/COMPLETION-AUDIT-2026-11-16.md`](COMPLETION-AUDIT-2026-11-16.md).

## 49. The integration plan: two AUTO EDIT paths, the stock the button never shops, and four corrections

An audit arrived proposing that FUNCUT's biggest opportunity is not more
features but making the subsystems it already has work together through
the editor. Its central finding is right and its plan is in
[`docs/DIRECTOR-INTEGRATION-PLAN.md`](DIRECTOR-INTEGRATION-PLAN.md). Four
of its supporting facts are wrong against `main`, and they are recorded
here because a plan built on them builds the wrong thing.

**There are two AUTO EDIT paths, and they were conflated.** The Forge
**AUTO EDIT button** runs a fixed 12-stage program written in Rust
(`src/crates/concat-mcp/src/director_program.rs`); its whole tool
vocabulary is handoff, transcribe, voice signals, loudness, timeline read,
BGM and sound - **no stock tool, no OpenVid tool, no motion tool at all**.
The **`auto_director.py` watcher** is a different program: it polls
`media.import` and runs 20 phases, and it *does* shop stock (OpenVid only)
and *does* render motion (`motion_reel`). "AUTO EDIT does not use
Pexels/Pixabay" is true of both - but for the button it is not a missing
provider, it is a missing **stage**, and the two need different fixes.

**RISK-02 is closed, not open.** The older `BUG-AUDIT-FINAL.md` line that
`BgmTrack` "carries no license field at all" is stale: `BgmTrack.license`
exists (`concat-api/src/message.rs:1452`), `bgm.import` refuses a
MobyGratis track when the edit is monetized (`concat-api/src/lib.rs:2275`),
`plan_validate` blocks a monetized plan whose bed names a `lofi-` track
(`concat-mcp/src/tools.rs:3764`), and the runner shops a monetized bed on
FreePD only (`scripts/auto_director.py:572`).

**The named OxiMedia crates mostly do not exist.** The audit's expansion
table names `oximedia-scene`, `oximedia-shots`, `oximedia-search`,
`oximedia-proxy`, `oximedia-audiopost`, `oximedia-qc` and
`oximedia-color`; none is in `Cargo.lock` or the registry. The real crates
are `oximedia-{audio,audio-analysis,auto,codec,core,cv,edit,graph,graphics,image,io,lut,mir,mixer}`.

**OxiMedia is wired; the "entry point nothing called" line is half-false.**
`concat_motion::footage::suggest_footage` is reachable as the
`footage_plan_suggest` tool (`concat-mcp/src/tools.rs:4435`) and the
watcher calls it. The button does not.

One thing the audit missed, which reframes its top two items: the button's
omission is **deliberate**. Its own doc comment
(`director_program.rs:971`) says "The B-roll, grade and motion design stay
the Director agent's: those stages' registers are simply absent." The five
stages the 12-stage program drops - plan, gather, motion, preview, revise -
are the judgement stages the design reserved for the agent. Adding them
back to the unattended button is a product decision, not a bug fix.

The plan is a plan: nothing in it is implemented, and the "evidence" it
names is what each item must produce, not what it has.

## 50. The button builds the picture: the grade and the B-roll the one-click run never made

Section 49 named the gap and left it as a product decision: the Forge
**AUTO EDIT button**'s 12-stage program (`concat-mcp/src/director_program.rs`)
shopped no stock and laid no look, so its "one click" produced a
captioned, graded-less, footage-less export - a voiceover with titles -
and the B-roll, grade and motion the design reserved for the Director
agent never reached the timeline the window shows. The decision is now
made: the button builds the picture.

Two stages join the program, both standing on what the run already
measured, both warn-policy - a shelf that will not answer is a flaw the
edit ships with, not a run lost:

- **The grade** (the `timeline` stage, after the tighten): one
  `concat.teal-orange` layer over the **whole runtime**, the skill's own
  default recipe and its loudest trap avoided - the duration is read from
  the timeline the tighten just left, never left absent to fall back to
  the five-second default (`prompts/color_grading.md`'s "5-second trap").
  The layer lands above the picture, so it treats every lane beneath it.
- **The picture** (the `gather` stage): the narration's own gaps become
  B-roll slots. The planner (`broll_slots`) reads the spoken spans from
  the transcripts, takes each gap between one span's end and the next
  one's start that is long enough to hold a shot (1.2-8 s) and short
  enough to be one (8 s at most), and shops it with the tail of the words
  before it - the closest description the narration gives. Each slot is
  `stock_search` → `stock_import` on the configured Pexels/Pixabay live
  shelf (the provider's commercial-use licence travels in the import reply;
  AUTO EDIT never imports the research-only OpenVid index) →
  `addClipAtFirstFree` on the lowest free picture lane under the
  voiceover → one undoable batch that trims the clip to the gap,
  `frameClip`-fills it, gives it a 1.0 → 1.06 Ken Burns drift, and
  dissolves it in on `concat.dissolve`. If neither live provider has a
  configured key, the named missing-key refusal leaves the slot empty.

The result is what the one click was asked to be: the run now leaves a
**complete, editable cut on the timeline** - narration, B-roll, a look,
captions, music, accents - which the window opens at the end, so every
piece is a normal clip to tweak. The stages that still want a brain (the
plan's creative brief and the motion comps) remain the Director agent's;
the preview and the revise, once named as the agent's, are the button's
own as of section 52.

At the original OpenVid-based implementation commit, the target
machine recorded 136 tests plus format and Clippy passing. Those results
are historical, not validation of this change: this PR replaces the
research-dataset import with live Pexels/Pixabay imports and adds
regressions for licensed-hit selection and missing licence metadata.
Current-head CI is the evidence required for the replacement; no local
test run is claimed here.

## 51. The button moves its titles: the entrance the one-click run gives its own type

Section 50 built the picture and left the motion layer as the Director
agent's. The one motion a run can give itself without a designer is the
entrance on the titles it just placed, so the button now does that too -
a 15th stage, between the captions and the bed.

- **The entrance** (the `motion` stage, after the captions): every text
  clip the timeline now holds, long enough to hold an entrance (0.4 s+)
  and not already keyed, gets the skill's own house move in one undoable
  batch - the words rise a little and settle as they arrive (scale
  0.94 → 1.0, `offsetY` 0.05 → 0, on the ease-out curve
  `[0.16, 1.0, 0.3, 1.0]`). The keys are placed as **fractions of the
  title's own span** (`entrance_keys`), so a caption the tighten re-timed
  still enters where it now begins; the settle is held to the first
  0.35 s, clamped to the span, so a very short title is never keyed past
  its own end. A title the run already keyed is left alone - the pass
  reads the `keyframed` properties the timeline summary already names,
  and only the titles the captions stage landed carry the shape it looks
  for.

This is the type motion a one-click run can give itself. The **baked
motion comps** - a comp rendered through the Chromium sidecar and
composited over footage - still want the Director's eye (which preset,
which slot words, where in the beat) and stay its `motion` stage; the
run's own stage is the one that needs no brain.

Verified on the machine the fork targets: `cargo test -p concat-mcp`
(79 lib tests, including the new
`the_entrance_keys_the_titles_the_timeline_holds`), `cargo fmt --check`,
and `cargo clippy -p concat-mcp --all-targets -- -D warnings` all pass.

## 52. The button looks at its own cut: the preview before the render, and the revise that answers it

Sections 50 and 51 built the picture; the run still exported it without
ever looking at it. The watch scored the rendered file once, and nothing
acted on the score - a run could ship a cut the critic graded 4 and call
it finished. The button now samples the cut *before* the render is paid
for, and answers the critic's measured faults with targeted edits. Two
stages join the register, in the order the pipeline actually runs: the
**preview** and **revise** before the export; the watch remains after
verification.

- **The preview** (the `preview` stage, before the export): the open
  timeline is sampled and scored exactly as the watch samples the render -
  the same `watch_render` contact sheet, the same `craft_critique` - but
  against the project, not the export, because the export does not exist
  yet. The sheet is written under its own name
  (`auto-edit-sheet-preview.png`), so the watch's later sheet cannot
  overwrite the frames the preview scored. It is warn-policy: a cut that
  cannot be watched still exports, with the flaw recorded. Its craft pass
  is the first entry in the project's `craft-history.json`, the number the
  revise is measured against.
- **The revise** (the `revise` stage, before the export): the critic's own
  measurements, turned into one undoable `edit_apply` batch and nothing
  else. Three rules, each traceable to a number in the sheet and none of
  them a matter of taste:
  - **bars** in the frame (`letterboxedFrames / samples > 0.1`) become a
    `frameClip` *fill* on every picture that carries no scale ride
    already - titles, shapes, layers and motion comps are skipped, since
    a comp is authored at the frame size and a title's scale is its
    entrance;
  - **a black opening** (`blackFrames >= 1` and the first tile's
    `blackFraction > 0.5`) becomes a rippled head trim of the measured
    lead-in, capped at a quarter of the clip and half a second - a black
    frame is a fault, a fade is not;
  - **near-static cuts** (`staticTransitions / (samples-1) > 0.4` with at
    least three) become a 1.0 → 1.04 push-in keyed on every *other* shot,
    never on all of them - the same zoom on every cut is the robotic
    repetition the house rules forbid, and two shots that differ in
    energy read as a cut rather than as a still.

  A cut the sheet measured clean issues **no edit at all**: the stage's
  first `None` ends it, because a clean cut is a revise that succeeded,
  not one to re-watch. A revision that lands is followed by one re-watch
  and one re-critique of the same frames, which the craft journal records
  as a second pass with its own delta - the loop is proved by the journal,
  not claimed by the program. The render is *not* re-made: the edits land
  on the timeline the window holds and the project autosaves, so the cut
  the user opens is the revised one, and the run spends no second encode
  on a reframe.

The register is now seventeen stages, in the order the run drives them:
handoff, repair, transcribe, voice signals, understand, plan, timeline,
gather, captions, motion, music, sfx, **preview**, **revise**, export, verify, watch. The index-based assertions in
`the_auto_edit_program_is_the_watchers_spine_over_fixed_paths` moved with
it (the preview at 12, the revise at 13, the export at 14, the verify at
15, the watch at 16), and three tests pin the new behaviour: the preview samples the open
timeline and writes its own sheet, a clean cut revises nothing, and
`revise_commands` turns measured bars, a black opening and static cuts
into a fill, a bounded trim and a push-in on every other shot.

Verified: `cargo test -p concat-mcp --lib director_program` (20 tests
pass, the three new ones included), `cargo fmt -p concat-mcp`, and
`cargo clippy -p concat-mcp --all-targets -- -D warnings` all pass. The
test binary links against a shared ONNX Runtime
(`ORT_PREFER_DYNAMIC_LINK=1`), as CI does - a static one beside
sherpa-onnx's is the same protobuf twice and does not link.

## 54. The signal log stops claiming evidence it never spent

The one-click run writes a `signalLog` that names the signals behind each
decision, and `plan_validate` treats that log as the proof a plan was
written by reading the take. Two entries were asserting evidence no
decision in this program consumed, which is the exact failure the log
exists to prevent: a log that cannot lie is worth nothing if it lies.

**The graphic entry named `prosody`.** The title entrance is chosen by the
read's intensity - the emotion engine's number - and never by a pitch, a
rate or an energy peak. The entry now names `emotion`, the signal the
choice actually spent.

**The caption entry named `emphasisWords` and the stage never read it.**
`stressed_words` now reads `prosody.emphasisWords` from the take's own
`voice_signals` reply and the caption stage spends it: a caption carrying
one of the take's stressed words takes the accent even on a neutral line.
The accent is no longer only the mood's - the delivery moves it, which is
what the entry always promised. The reader takes `wordText` (the Rust
ear's field) or `word` (the Python prosody pass's), so a take read by
either producer hands its stress over rather than silently contributing
nothing.

Two tests pin it: `a_stressed_word_takes_the_caption_accent` and
`the_graphic_log_claims_only_the_signals_it_spent`. `cargo test -p
concat-mcp` is 111 passing, `cargo fmt --check` clean, `cargo clippy
--all-targets` clean on the crate.

## 55. The button stops believing an exit code

AUTO EDIT hands the edit to the Director, and the Director path reported
the run from the harness's exit code alone. An agent that ended its turn
without exporting still exits 0, so the pane opened the project and said
the edit had shipped - over a file nobody had opened, measured or scored.
The fixed spine never had this hole: its last stage probes the export
(`motion_probe`), gates the loudness reading and the words check, and the
receipt landed in 10b says what answered.

**The check is the spine's own, asked through the same toolbox.** The new
`concat-mcp/src/acceptance.rs` puts the same four questions to a finished
Director run - `motion_probe` (is the file readable), `measure_loudness`
(is the mix on target), `craft_critique` (what does the critic score it)
and `emotion` (does it say the words the edit placed) - through the pane's
`Toolbox` and the window `Backend`, so a call here means exactly what the
same call from an agent means. The replies go through `derive_gates`, so
the receipt is the same shape and the same rules whichever path produced
it.

**`exit 0` now starts a check, not a success.** `auto_director_ended`
spawns the check on a worker, and `DirectorChecked` carries the answer
back. `accepted` opens the project and says the edit shipped; anything
else keeps the sibling, names the gates that refused it, and offers Fix -
the edit is real, it just is not proven. Either way the receipt is written
as `auto-edit-receipt.json` beside the project, so the answer is
inspectable rather than a toast that faded.

**The surface is preflighted, and `motion_probe` is served.** The Director
could not have answered that check: `motion_probe` was left off the
director's allowlist, and it is the one tool that proves an export is a
readable file. It is now on the default surface - 106 of the 114 tools -
and `DIRECTOR_REQUIRED` names the twenty calls a run cannot finish
without. `director_ready` refuses the handover before anything is cut when
the server's surface does not serve one of them, because a run told to
verify its export meets a refusal mid-edit otherwise, and the edits it has
already applied stay on the sibling.

Four tests pin the pair: the three in `acceptance.rs`
(`the_check_asks_for_the_file_the_mix_the_picture_and_the_words`,
`every_check_is_a_tool_the_director_surface_serves`,
`a_failed_gate_rejects_and_a_missing_required_gate_is_incomplete`) and
`everything_a_run_cannot_finish_without_is_on_the_default_surface` in
`protocol.rs` - the last one because a required tool the default leaves
off would make the button refuse every run it starts.

`docs/AUTO_EDIT_AUDIT.md` is the phase-0 audit these fixes answer, with
the file and line for every claim and the two items the list got wrong
(`motion_inspect`/`motion_frame` were never excluded; the model-key
preflight already existed).

## 56. The signals that were read and never spent, and the two that were never read at all

The audit before this one counted families, not decisions: every family
had a reader somewhere, so the shelf looked finished. Reading the
readers against the producer found the other half of the problem. Two
paths asked for keys `voice_signals.py` does not write, so their signals
were empty on **every** real take while their code looked exercised:

- `bgm_decision` read `/bgm/decision`; the profile writes
  `bgm.recommendation`. The `skip` and `duck_only` rules could therefore
  never fire, and a take that already carried music still got a bed
  stacked on it - the one thing the forensic reading exists to prevent.
- `speaker_changes` read the `speaker.changes` array as bare numbers. It
  holds `{t, from, to}` objects, so the reading was always empty and the
  seam the profile calls a scene change never opened.

Both were masked by tests, and one of those tests is the reason to trust
the shape check more than the count: the bed test's fixture wrote
`bgm.decision`, so it passed against the bug. The fixture now uses the
producer's own key, and `the_profile_s_own_shape_is_what_is_read` builds
a reply from the real shape (`wholeTake`, `directorHints.bgm`,
`speaker.changes` as objects) so a rename on the producer side fails in
the suite instead of in a critic that quietly had nothing to say.

The families that were measured and spent by nothing now drive
decisions:

| Signal | What it decides now |
| --- | --- |
| `speechRate.wordsPerMinute` / `syllablesPerSec` | the caption hold, taking the longer of the two estimates: long words read slower than the word count says |
| `prosody.pitchSlopeSemitonesPerSec` | the delivery's direction: a line whose pitch rose hands its build to the cut after it |
| `forensic.fluxOnsetsSec` | a seam lands on a transient the take actually has |
| `speaker.turns` | the seam that falls on a turn edge |
| `forensic.noiseType` / `spectralFlatness` | what a denoise targets, and whether one fits at all |
| `sentence.type` + `prosody.finalRise` | an ask is separated from a rhetorical line, and its answer becomes the next visual |

**The brief carries numbers, not family names.** `craft_critique` used to
receive the arc and the emphasis words; a critic told "noiseFloor 0.80"
can say the bed was chosen well, but only a critic told "-38 dBFS, hiss"
can say it should have been quieter. The brief now has a `measured`
block: the take-wide forensic values, the loudness, the rhythm layers,
the speech ratio, the speaker-turn and question counts, the bed's own
verdict, and per-line spans (`wpm 120-190`, `pitch slope -2.1..+1.8
st/s`) rather than forty rows. Every value is one the profile returned;
an unmeasured family stays absent rather than being filled with a
default, so the critic can tell "measured quiet" from "never measured".
The strong-VLM prompt cap is raised from 1200 to 4000 characters so that
block survives, and the prompt says to cite the numbers and to leave an
unmeasured family alone.

**The Forge hand-off says how to spend it.** The AUTO EDIT director runs
its own reads, so it never received a pre-built brief; what it lacked was
the instruction. Its prompt now names the four blocks worth reading
(`decisionPolicy`, `signalConfidence.perSignal`, `directorHints`,
`wholeTake`) and pairs each family with the decision the policy gives it,
so a signal lands on a choice instead of a note. A family at confidence 0
is named as unmeasured and never cited.

Three tests pin the shape: `the_brief_carries_the_numbers_at_the_paths_the_profile_writes`
(reads the counts off `/speaker/turns`, `/directorHints/questions` and
`bgm.recommendation`), `the_profile_s_own_shape_is_what_is_read` in
`voice_read.rs`, and the extended
`the_critics_brief_cites_only_names_the_validator_accepts`, which now
also asserts that `decides` names `bgm` for `forensic`. The suite went
from 130 to 137 passing.


## 57. The family-level guard was not enough: a field can still go unspent

Section 56 fixed the families the program named but never spent. It did
not fix the layer below them, and the next audit found the gap: a family
can be listed as read, be named in the source, and still have its most
useful field dropped on the floor. `prosody` was in the read list, and
`prosody.pitchSlopeSemitonesPerSec` was being spent - but the profile's
other prosody reading, `pitchRangeSemitones`, was parsed into
`LineRead.pitch_range` and spent by nothing at all. `VoiceRead::performs`
was written to answer it, documented the profile's own 6-semitone bar,
and had no caller. So a whispered confession and a read-out of a phone
number were set with identical type.

**The pitch range now sets the caption.** A line whose range clears the
profile's 6-semitone bar is *performed*; below it, the line is
*reported*. A performed line takes weight 700 and a slightly larger size,
on the read's own theory - the delivery is carrying the feeling, so the
type may too. A reported line keeps the house setting even where its
emotion is intense, because there the words are doing the work. A line
whose range was never measured is `None`, which leaves the setting alone
rather than guessing, and a gated line (most of its words below the
confidence floor) stays plain so a misheard word never becomes the
loudest claim on screen. The caption entry logs `prosody.range`, so the
log and the type agree about why the line is set the way it is.

**The profile's own account of its gaps now reaches the brief.**
`degradations` - the producer's list of what it could not measure, in its
words: `ffmpeg absent: loudness unmeasured`, `silencedetect absent:
pauses unclassified` - was parsed into `VoiceRead.degradations` and read
by nothing. A family missing from `measured` could be missing because the
take had none or because the tool was absent, and no consumer could tell
the two apart. The digest now carries `notMeasured`, deduplicated across
takes and in the profile's own order, so the gap is stated rather than
silently absent.

**A field-level guard, because the family-level one cannot see this.**
`every_reading_inside_a_family_has_a_consumer` scans every `pub field:`
the reader declares and requires each to be named by the program, read
through a `voice_read` helper the program calls, or listed with the
reason the edit is better without it. It found five more on its first
run (`noise_floor_dbfs`, `noise_type`, `rhythm_layers`, `period_sec`,
`unsure_words`), all genuinely spent through helpers - `wants_bed`,
`noise_character`, `pulse_strength`, `unsure_between` - so the guard now
follows the helper to its caller. The four readings that remain unspent
are named with a reason: `spectral_centroid_hz`, `voicing_rate`,
`dynamic_range_db` and `cut_rule`, each restating something another
reading already decides. The scan asserts it found more than thirty
fields, so a drift in the parse fails the test instead of passing it
vacuously.

The suite went from 137 to 140 passing: `a_performed_line_is_set_heavier_than_a_reported_one`
pins wide, narrow and never-measured; `the_brief_says_what_the_profile_could_not_measure`
pins the deduplicated gap list; and the guard above fails when a new
field is added to the reader and spent by nothing.

**`fillers` named no decision.** The vocabulary and the decision map were
two lists kept in step by hand, and they had drifted: `fillers` is
stripped from every caption the plan sets, yet `decision_for` had no
entry for it, so `decides` never told the critic what it drove. It maps
to `caption` now, and
`every_vocabulary_family_names_the_decision_it_informs` holds the two
lists together: every family the vocabulary carries must name a decision
the log's own gate accepts, or be listed as deliberately unspent with a
reason. The suite is 141.

## 58. Keep the AI Director handoff locked through post-export acceptance

The AI Director process and its independent export acceptance are two
parts of one AUTO EDIT run. The process can exit successfully while the
acceptance worker is still probing the export, measuring loudness,
rendering the contact sheet, critiquing the frames and verifying the
narration against the sibling's voiceover mapping.

Previously the pane marked the run idle as soon as Forge exited. During
the acceptance worker's window, a second AUTO EDIT or Start Forge run
could replace the pane's active project/source. The first run's delayed
acceptance callback then read the pane's *new* project path and could
write its receipt beside, or open, the wrong sibling.

The pane now has a distinct `checking` state. Both editing entry points
treat running **or checking** as busy. The lock is released only when the
acceptance receipt arrives or the acceptance backend fails. Missing
project/export metadata and backend-open failures both release the lock
and surface an unaccepted result, rather than leaving the pane stuck.

A regression test pins all four states of the busy predicate. The test
was added in this change; it was not executed in this session.


## 59. Retry the AI Director on the sibling it already edited

The deterministic runner already resumes a failed run from its completed
stages. The AI Director has no deterministic Runner, so the old retry
guard did not match it: after a Director failure or an unaccepted export,
the next button press fell through to `build_voiceover_sibling` and made
a new project. That contradicted the UI's promise that the existing
sibling was retained for retry, and could discard the prior Director's
work.

The AI path now has its own retry branch. When the previous Director
attempt left a valid sibling, the next press re-launches Forge against
that same project and keeps its source mapping and export destination.
The retry is allowed only when the project document, voiceover mapping,
all copied source takes and export directory still exist. If any of
those prerequisites is missing, the code does not pretend it can safely
resume that sibling.

The regression test creates a real temporary sibling layout and verifies
that a complete handoff is retryable, while a missing mapping or source
take is not. The test was added in this change; it was not executed in
this session.


## 60. Do not show 100% before the AI export is accepted

The Director's twelfth phase is export, but AUTO EDIT still has an
independent acceptance pass after Forge exits: revalidate the saved plan,
probe the export, measure the mix, inspect the exported contact sheet,
critique it, and verify the narration mapping. The progress bar used to
jump to 100% as soon as Forge exited, before any of those gates answered.

The AI path now holds at 98% while acceptance is pending and reaches
100% only when the required gates return an accepted receipt. A rejected
or incomplete export remains visibly short of completion. A small
regression test pins both values. It was added but not executed in this
session.


## 61. Acceptance must not pass on partial or unavailable narration evidence

The first acceptance reader treated a malformed voiceover mapping as an
empty list of takes, and filtered malformed individual segments out of an
otherwise valid list. That made a partial comparison possible: the
acceptance pass could compare only the segments it happened to parse and
still report a passing words gate. Missing numeric fields were also
silently replaced with start/source-in zero and playback speed one.

The mapping reader now validates the complete segment list before it
builds any expected-take rows. Every segment must have a non-empty take
path, finite non-negative timeline and source-in positions, and a finite
positive playback speed. A supplied source-out must be finite and after
source-in. One malformed segment invalidates the whole mapping; no
partial verification is sent to the emotion verifier. The missing words
gate stays skipped and the receipt records the reason.

Acceptance tool failures are now different from measured failures. A
tool refusal, unavailable tool, or cancelled call is omitted from the
observed evidence, so its required gate is **skipped/incomplete** rather
than marked as a measured failure. A real reply that reports a bad result
still fails its gate. The acceptance worker checks its cancellation flag
before each independent call, and every active call receives the same
flag through its tool context.

Regression coverage was added for a malformed later segment invalidating
the whole mapping. These changes were committed to PR #182; tests and
formatting were not run in this session.


## 62. Stop the complete Forge process group, not only its parent

Both Forge launch paths previously supervised and killed only the direct
`forge` child. Forge can launch model/provider helpers and other
subprocesses. If one of those descendants inherited stdout or stderr and
outlived the parent, the output-reader threads could remain blocked at
EOF; their joins then prevented the pane from receiving its terminal
`Ended` event. A Cancel could appear to stop the run while the UI stayed
stuck.

Forge commands now start in a dedicated process group on Unix. The
supervisor sends SIGKILL to that group on cancellation or when polling
the child fails, with a direct-child kill fallback if group termination
fails. The regular Forge run and the AUTO EDIT Director launch both use
the same setup and termination helper. Non-Unix builds retain the
platform's direct-child kill behavior.

This closes the Unix descendant/pipe hang path. Windows process-tree
termination still needs a dedicated Job Object implementation; this
change does not claim that equivalent guarantee on Windows. The change
was committed to PR #182; compilation and platform tests were not run in
this session.

## 63. Keep the Stop control available during independent acceptance

Forge used to set AUTO EDIT to idle as soon as the Director child exited.
The independent acceptance pass could then continue probing, measuring
and rendering a contact sheet with no way for the user to stop it. The
button also changed away from its Stop state even though the run was not
finished.

The AI path now keeps its running/UI state active while acceptance is
pending and gives the acceptance worker its own shared cancellation
flag. The existing Stop action raises that flag; the acceptance caller
checks it before every independent tool call, and active tools receive
the same flag through their context. The UI returns to idle only when
the acceptance result or backend failure arrives. The process-exit
failure path explicitly releases the running state so Retry remains
available.

This is cooperative cancellation for the acceptance phase: a tool
already executing must honor the shared context flag to stop promptly.
The regression and UI behavior still require a full application build
and manual run; they were not executed in this session.

## 64. Reap inherited-pipe descendants after a normal Forge exit too

Process-group cancellation fixed the explicit Stop path, but the same
pipe-ownership failure could happen if Forge's parent exited normally
while a detached helper still held stdout or stderr open. The supervisor
would see the parent exit and then block forever joining the readers.

Both Forge supervisors now terminate any remaining members of their
private process group after the parent has been reaped and before they
join the output readers. This cleanup runs on normal exit as well as
cancellation, so the terminal UI event no longer depends on every helper
remembering to close inherited pipes.

Unix is covered by the process-group implementation. Non-Unix still
uses direct-child termination and does not yet have equivalent process
tree cleanup. Compilation and subprocess integration tests were not run.

## 65. Refuse an AUTO EDIT handoff when its export folder cannot be made

The sibling builder used to log a warning if it could not create the
sibling's export directory, but still returned a valid-looking
AutoEditSource. Forge would then be launched with an export path whose
parent did not exist; the run could spend time editing before discovering
that its required delivery destination was unavailable.

The AUTO EDIT sibling builder now treats export-directory creation as a
required handoff step. If it fails, the incomplete sibling is removed
(and cleanup failure is logged) and the run returns a clear error before
Forge or the deterministic pipeline starts. Non-AUTO EDIT Forge sibling
creation is unchanged.

Committed to PR #182; filesystem failure injection and application tests
were not run in this session.


## 66. A partial program is not held to the whole edit's acceptance

The runner had begun forcing `CompletedWithWarnings` whenever the
derived receipt was not accepted, for every program. That is right for
the AUTO EDIT spine, whose program is the whole edit and whose receipt
is the one the pane reads - but it also rewrote the outcome of the
runner's own partial programs: a resumed run, a two-stage probe, a
cancelled run. Thirteen mechanics tests failed because a program that
never claimed the whole edit was judged against it.

`EditProgram` now carries `enforce_acceptance`, false by default and set
by `enforcing_acceptance()` only in the AUTO EDIT program builder. The
spine still cannot report a clean completion while a required gate is
rejected or unmeasured; a partial program records the same receipt
without changing its outcome.

The acceptance sentence is now folded into the warnings before the
terminal progress detail is chosen, so a warned completion no longer
announces "the export is complete" in the event stream. The regression
test reads both the final state and the last event.

## 67. The fifty ears, spent whole - and one button each

The voice-signal reader measured fifty readings (the thirty-six the
profile already answered and the fourteen the fifty-ear pass added:
the safety and identity forensics, the band and pulse readings, the
speaker's utterance rhythm, the take's own pitch contour) while the
AUTO EDIT spent fewer of them than it parsed. The consumer guard that
should have caught this passed only because its helper-block scan ran
the last `pub fn` to the end of the file, counting every field the
private parse functions write as spent through a helper whose body
never names them.

The guard now ends each block at the method's own closing brace, and
the readings it immediately caught are wired to decisions, each with a
test: the strongest rhythm layer's own period sizes a seam's blend when
the derived dominant key never landed; the cut-style fallback chain
runs onsets' rate, then the VAD's utterance rhythm, then the flux mean
against the envelope it moved from; the speakers' own shares gate the
speaker-change seam, so a change point in a take one voice holds is a
clustering wobble rather than a turn; a tight take (its longest silence
under 0.9 s) is left whole by the dead-air tighten; the shimmer joins
the voice-quality gate; and the repair shopping list names the DC
blocker and the presence lift a muffled take asks for.

Every reading also has its button. `voice_signals` answers a catalogue
(action `catalog`): the fifty named signals, their families, what each
measures and why the edit wants it - and a `signals` filter over those
names extracts exactly the asked-for readings, running only the passes
they need (a filler read costs no ffmpeg pass and no Rust ear) and
answering a `requested` block with the reading, the ear that took it,
the family's confidence and its basis. The Forge page's signal lab is
built from that catalogue: thirteen families on a select, one button
per reading, and a card that answers a press with the value, the why,
the ear and the confidence - taken through the window's own server and
the same toolbox an agent's call means, on the timeline's own
voiceover, with the take transcribed first when it never was.

The dev build's Rust ear is found where the workspace actually puts it
(`src/target/<profile>/`, the script's grandparents) as well as the
repository root a root-workspace checkout uses, so a checkout that
builds `voice-signals` exercises the real ears in the selftest instead
of reporting them absent.

## 68. Three rules that judged a reading nobody measured

The continuity gate's own contract is that a reading the manifest does
not carry stands its rule down: a clip with no colour temperature is not
compared, and a clip with no motion figure is not called still. The
scale rule did not follow it. `ManifestClip::shot_scale` was a bare
`ShotScale` defaulting to `Medium`, so a manifest that never carried a
scale - which is every manifest the AUTO EDIT's gather stage sends, since
one contact-sheet frame measures warmth and nothing else - arrived as a
row of `Medium`s. The gate then flagged **every adjacent pair** as "two
of one scale in a row", recorded those flags in the run's evidence, and
made the stage re-run the whole continuity check once more because the
flag list was never empty. The field is now `Option<ShotScale>` with
`None` meaning unmeasured, exactly as `motion` and `color_temperature`
already meant it, and the rule matches on a measured pair. The
`footage_continuity` tool's wire shape accepts an absent or null
`shotScale`; a manifest that does measure scales still gets the flag.

The transition no-repeat rule had the same shape of hole on the seam
side. `seam_transition` picks the seam's move first (a chapter, a
speaker change, a question, a held beat, a phrase boundary) and falls
back to the mood's *alternate* when the last shot wore the same move.
But the alternate is chosen to differ from the mood's own first move, not
from a seam move that may be something else entirely - and on a neutral
read the alternate *is* the chapter seam's whip-pan, and on a joy read it
is the phrase seam's cross-pop. Two chapter openings in a row therefore
wore whip-pan twice, which is the one thing the rule exists to stop. The
fallback now takes the mood's primary move when the alternate is also the
move the last shot wore; the alternate and the primary never agree, so
one of the two always differs from `last`.

The Forge pane's `auto_director_ended` carried a second, verbatim copy of
its own cancellation block: the same `started`/`kill`/`fraction` reset
and the same `cancelled` branch, twice. The first copy returns, so the
second was dead code that read as two different endings - and a reader
editing one of them would have left the other behind.

The Python director had the same hole on the other side of the same
gate. `auto_director.py`'s `continuity_manifest` wrote
`"shotScale": visual.get("shotScale", "medium")`, and no plan segment has
ever carried a `shotScale` - the key appears nowhere else in the file - so
every manifest the director sent the gate was a row of `medium`s. Every
adjacent pair came back flagged, `attempt_replace` re-shopped each one,
and the second pass read the same fabricated row. The manifest omits the
key when the segment names no scale, exactly as it already omitted colour
and motion, and the self-test now fails if a clip arrives with a scale the
plan never named.

Tests: `an_unmeasured_scale_is_not_flagged_as_a_repeat` (both sides
unmeasured, and one side unmeasured),
`a_seam_never_repeats_the_last_shot_s_move` (a chapter seam whose move is
also the mood's alternate), and `auto_director.py --self-test`'s
"continuity manifest ok: a scale the plan never named is omitted" (which
fails against the old default with the fabricated `medium` named).

## 69. The dependency fetch that stopped on a truncated body

The Chromium lane went red on `signals/fifty-ears` at 12:13 on 2026-11-21
in its *dependency* step, four steps before any test ran:

```text
fetch.sh: onnxruntime-linux-x64 from https://sourceforge.net/.../onnxruntime-linux-x64-1.30.1.tgz/download
fetch.sh: onnxruntime-linux-x64 failed: HTTP 200, curl exit 18
  curl: curl: (18) transfer closed with 4135441 bytes remaining to read
```

HTTP 200, a body that stopped 4 MB short, and no second attempt. Steps 11
through 14 - the sherpa libraries, the sidecar, the motion tests, the
rendered example - were skipped, so the lane reported one red dependency
fetch as five failed steps and no evidence at all about the code.

`fetch.sh` retried HTTP 5xx, curl exit 28 (timeout) and curl exit 56
(recv failure). Exit 18 is the same class of failure as 56 and the most
common one a mirror actually produces: the connection closed mid-answer
after the status line had already said 200. It now rides the backoff with
18 (partial file), 52 (empty reply), 55 (send failure) and 92 (HTTP/2
stream), which is the whole set of ways a transfer dies between the
headers and the last byte.

Retrying more cannot let a bad artifact through, because the digest in
`deps.lock` is checked on every attempt and a mismatch is never retried: a
truncated body cannot match it, and a wrong release fails on attempt 1.

Verified against a local server that truncates its first response and
serves the whole body on the second: the old script failed at once with
`HTTP 200, curl exit 18`; the new one logged `attempt 1/8: HTTP 200, curl
exit 18 (partial file), retrying in 4s`, then verified the digest on
attempt 2. A wrong digest still fails on the first attempt, and a 4xx
still fails at once.
## 70. The detectors that never fired, made to fire

Three ears the catalogue had always claimed were dead in practice, and
one gate the edit read from a key the producer never wrote:

- The hum detector - both the classifier's and the repair chain's -
  quantised its mains candidates onto a 64 ms FFT's 15.6 Hz bins, so
  50 Hz and 60 Hz landed on the same truncated bin and no hum was ever
  found; the notch chain below it was dead code. A Goertzel pass at
  the exact candidates over the quietest half-second (~2 Hz
  resolution, guards 12 Hz either side, a family needs two harmonics)
  finds them now, and the repair selftest proves a baked 50 Hz hum is
  detected AND notched rather than merely survived.
- The reverb tail built its decay frames with `chunks(HOP).filter(len
  == WINDOW)` - a 512 hop never yields a 1024-sample chunk, so the
  filter kept nothing and every take's tail was `None`. Overlapping
  windows measure it, and a synthetic decaying room pins the RT60 the
  frames read near the 0.4 s the decay implies.
- The spectral rolloff answered the 95th percentile while the
  catalogue, the Rust reader's own doc and the muffled-take rule all
  name the 85th, and a digitally silent take reported a Nyquist
  rolloff - the brightest reading for the quietest take. The
  music-likelihood heuristic averaged regularity with density (either
  could carry the number alone); it multiplies now, with the flatness
  veto as before, and a hum harmonic alone no longer reads as mains
  without its fundamental's own guard passing first.
- The bed's skip gate and the plan's `musicSegments` signal read
  `musicPresent` from the take reply's top level - a key the producer
  writes elsewhere - so a take that already carried music was shopped
  a bed anyway. Both now read the decision the profile actually
  reached (`bgm.decision`'s `skip`, and the raw reply's own key), and
  the bed's duck skips exactly where the verdict said no bed.

The hook gained its pitch twin: the take's pitch contour reaches the
edit (`pitchContourHz`, parsed beside the RMS envelope), and a rise of
two semitones or more across the opening three seconds (`hook_lift`)
performed the hook whatever the level meter read - the hook's captions
carry the weight the rise earned, not only the loudness it was
measured at.

The catalogue's own honesty, held by tests: the formants quote their
own confidence row rather than their family's; the arc's confidence
is the emotion read's own standing, a 0 when no read was given instead
of the family default; a speaker ear that answered no method is an
absent ear, not a 0.7 one; the entities reading names its complement
source even when the Rust ear never ran; `wordsPerSec` joins the
speech-rate row; and the word-confidence gate's quiet-arm floor sits
18 LU under the take's own mean - the old floor, 6 LU over the
minimum, put it near digital silence for any take with a real pause,
and the arm never fired at all.

Beside those, the smaller guards the same pass pinned: `line_at` no
longer lets an untimed (zero-span) line shadow the line that really
holds the take's opening words; the derived pulse period holds to the
layer table's own 0.2-8 s bounds; an emphasis word without a measured
strength stays unmeasured rather than inheriting a half-strength; and
a bare utterance count answers the burst question at twice the paired
arm's bar. The spine and music-stage tests are re-pinned to the
collision gate and the bed's volume shape their stages now carry, and
clippy's own `div_ceil` lint is answered in kind.

## 71. The stage fixes the producers' shapes asked for

Seven fixes in the AUTO EDIT program, each found by cross-checking a
stage's reads against what its tools actually answer:

- The bed import carried no project folder: `bgm_import`'s request
  requires `path`, so every call died in the MCP layer before a
  backend saw it - the bed was never imported on any run that passed
  the music gates. The stage test pins the argument now, not just
  the tool name.
- The captions' entrance keyed offsetY to a bare 0.05 -> 0.0, but
  keys are absolute and a keyed property's constant is the engine's
  neutral zero - the placement band (0.22 portrait / 0.35 landscape)
  was discarded the moment the entrance landed and every caption
  rendered near the frame's centre. The entrance rises from and
  settles back to the band it was placed in.
- The plan's beat grid called `analyze_beats` - an async job whose
  handle carries no grid and whose finished output speaks `beatsMs` -
  so the `cutTimes` the planner reads were never produced and every
  monotony_run suggestion was dropped. `suggest_cuts` is the tool
  that answers `cutTimes` synchronously; the plan calls it.
- The accents pooled their emphasis peaks as bare file-seconds across
  takes, then re-derived the take by first-match - a peak measured at
  1.5 s of take B was placed and shopped through take A's clock.
  Every peak carries its own take; the caption emphasis sets are per
  take too.
- The critic's frame citations are the sheet's one-based labels; the
  fix lookup treated them as zero-based indices and landed one shot
  late. A boundary test fails under the old reading.
- The speech-act and claim confidences read keys their producers
  never write, so every speechActs/claims entry read 0.0. The act
  engine's own 0.75 for a cued act and the claim graph's strength
  answer.
- The picture-clip lane read `trackId` where the summary view writes
  `track` - always the empty string. Either name answers.

## 72. The keys the ears actually write

Eight sense-script fixes: the arc's shape is `arcShape` (the
`building` cut style was unreachable); the Goertzel hum probe clamps
both ends (a negative centre indexed the file's end as its quietest
half-second); the formants confidence gate probes the source's own
rate with ffprobe (the forensic block carries none, and the ear's
16 kHz handoff says nothing about the source's band); WhisperX words
are keyed by their original line index (one untimed line shifted
every later line's aligned words); prosody_style survives the ear's
null rows and reads its real fields, its formant branch aggregates
the per-line F1-F4 rows it always wanted, and f0RangeSemitones is
the octave span rather than a spread-over-mean that read negative
for every normal voice; audio_repair measures its floor at the
classifier's own 50 ms windows (a 250 ms max-window put the agate
threshold at soft-speech level on gated takes) and serves the codec
the output's own container accepts (pcm_s16le into an mp3 muxer
failed every non-WAV hand-in); and the craft critique's black-frame
trim scales by the reel's measured durationSeconds instead of a
hardcoded 30 s.

## 73. The Forge harness meets the real server

The harness read every project_get/timeline_read reply at the flat
keys the self-test's mocks happen to use - on the real wire the bin
always read empty, so the watcher never fired a single run, one-shot
runs re-imported their voiceover on a fresh lane every time, IDEM
reuse died, and plans naming existing clips were refused as absent.
The reads accept the shapes the server really sends, and the mocks
answer in the raw EditorView shape so the suite exercises the path
it used to mask. VERIFY-15's `detect_ai_voice` was a phantom
standalone name - it is a sense_captions member, permanently skipped
while a mock key pretended otherwise; the call goes through the
family tool. The music bed was the first search hit laid at full
length and never trimmed - a 180 s track under a 12 s cut rendered a
168 s black tail the run's own verification then refused; the pick
is the bed that fits and the placed bed is trimmed to the cut. A
Ctrl-C'd watcher exits 130 instead of masquerading as success, and
the stdio transport reaps its kill and closes both pipes.

## 74. The ear's availability and the entity's confidence

An absent speaker ear answers `utterances: 0` (the field is not
Option on the producer's side), so a take whose rhythm was never
read parsed as a measured "not punchy" - the ear's own `available`
flag gates the count now. Both entity producers write a
per-entity `confidence` nobody parsed; a 0.3-confidence MONEY read
still earned the stat card that claims exactness. The confidence is
parsed and spent: under 0.6 the stat and timeline cards step down
with the approximate ones.

## 75. The script aligned, the repair selected, the vetoes spent

The catalogue described five shapes of signal use - direct action,
veto, confidence modulator, repair selector, diagnostic - and the
spine implemented one. This pass closes the four gaps that were
left, and answers the question the script itself asked.

**The script and the voice are not the same input.** The text
signals (entities, sentence types, fillers, motifs, language) always
shared one code path - `_collect_lines` reads a transcript or a
script, never both - so a run that HAD the author's script threw it
away the moment a transcript existed. `voice_signals` now aligns
the two when both are given: monotonic sentence pairing, word-level
difflib, shared words confirmed (confidence floored at 0.85),
misheard words corrected to the script's spelling with the measured
timing kept, insertions and omissions counted, and a
`scriptAlignment` verdict in the reply. The corrected lines flow
through every ear, and `transcripts_of` spends them downstream:
the captions, the B-roll queries, the emotion read and the plan's
spoken lines all quote the author, not the recogniser. The AUTO
EDIT button carries the Forge page's script box (the Slint
callback, the message, the source struct and the program source all
grew the field), and the Director agent's prompt tells it to pass
the script to every call.

**The repair selector, closed.** The forensic signals that name the
right repair were measured, turned into prose by
`noise_character`, and then ignored: the spine ran
`enhance_speech` and a FORCED generic `remove_hiss_hum_rumble` on
every take. `audio_repair` grew `diagnose_take` (one pass: floor,
SNR, hum, hiss, rumble, DC offset, clipping, flatness, rolloff at
the same 85% the Rust ear uses, sibilance, loudness) and
`repair_by_diagnosis` (the ordered chain the numbers asked for: DC
blocker first, hum notches, the rumble door, the de-esser, a
presence lift INSTEAD of the denoise when the take is muffled, the
limiter when it clips). The AudioRepair lane now measures before
it repairs, and the diagnosis reply sits in the log where the
critic reads what the repair was chosen on.

**The vetoes spent.** A reverberant take (tail over 0.4 s) no
longer places tight-sync accents - the tail smears what the sync
would mark (the reverb veto, catalogue #44). A take whose SNR sits
under 15 dB lands its accents a fifth down (just under 2 dB), out
of the mud its floor would make of them (the SNR modulator, #26).
Both keep the honest `None` arm: unmeasured is not the same answer
as reverberant or noisy.

**The cut lands on the structure.** The coverage tiling snapped its
bounds to pauses alone; the snap candidates now run speaker change
(only when the shares say the take is a real conversation) over
pause over flux onset - a tile bound lands on the scene change, the
breath or the word's attack, never an arbitrary frame (#34, #46).
And the drift's cut-style fallback learned the one input it never
had: a take whose emotion arc climbs (last third over first by
0.25, four lines at least) is a `building` cut even when no rate or
flux reading said fast (#16, wired where the profile could not
derive it because the unattended spine hands the emotion read
late).

**The extraction, completed.** Entities carried only their surface
text; every entity now carries a parsed `value` and `unit`
(`$10,450` is 10450 USD, `45%` is 45 percent, `10 lakh` is
1000000, `₹2 crore` is 20000000 INR) and the char `span` the words
occupy (the Rust ear emits its own offsets, the Python enrichment
completes the rest) - the numbers a stat card or a chart can plot
rather than quote (#13). The rolloff catalogue text claimed 95%
where the code always computed 85%; the text now says what the
instrument measures. The captions' weight-800 arm learned the
catalogue's two-factor pairing: a line BOTH lifted and performed
carries one more notch of size (#4 + #18).

## 76. The readings the commit parsed, and the decisions that now spend them

The previous pass parsed more of the fifty-signal profile than the
edit spent. The three guards in `director_program.rs` were already
there; this pass closes the readings the second guard could still
see inside a family, and makes the remaining omissions explicit
rather than silent.

**The card shows the number, not the words.** `entity_card_words`
now formats the parsed `value` and `unit`: `$10,450`, `45%`,
`2026` (a year is not grouped as `2,026`), `10,450 USD`, and the
entity's own text when no value was parsed. The stat and timeline
cards were still quoting the recogniser's words while the profile
had already done the arithmetic.

**The loudness fallback.** `LineRead` parses `/loudness/meanLufsM`.
`VoiceRead::line_lift` uses the producer's `relativeLu` first and
completes a foreign reply with `meanLufsM - integratedLufs`, so a
line's lift survives when the producer did not subtract it. The
caption stage spends the same helper for its weight and size.

**The seam reads the silence and the sentence.** The coverage
transition now spends `pause.class`: a `scene_turn` gets a
whip-pan, a `dramatic` or `beat` keeps the dissolve, a `breath`
keeps the soft move, and `dead_air` remains the only class the
tighten cuts. It also spends `sentenceType`: an exclamation lands
on the crash-zoom, a fragment on the cross-pop. Captions carry the
same shape - exclamations one notch larger, fragments one smaller.

**The picture cuts where the voice breathes.** The coverage tiling
now snaps a bound to a phrase boundary after a speaker change and
before a pause, so a shot changes on the narration's own
breath-group. A tile over a line the confidence gate could not
hear, or one with almost no voice under it, shops a neutral
establishing shot instead of a misheard phrase. A repeated motif
shops its own phrase, so the visual callback returns with the
words that established it.

**Motion opens on the stress and holds on the performance.** A
card's `at` is the strongest `emphasis` word inside its line, not a
fixed offset. `pitchRangeSemitones` and the line's register lift
over the take lengthen the hold, and `wordsPerMinute` now supplies
a pace class when a foreign reply omitted `speechRate.pace`.

**Still deliberately unspent.** `formants` stays diagnostic.
`fillers` and `breath` edge-trims are not cut: the first has no
word end to cut against, and the second would shorten a breath the
profile says to preserve. Those are named reasons, not silent
drops.

## 77. The remaining shapes: veto, arc and the picture's own subjects

The fifty-signal guide names five use shapes. The program already
spent most of them; this pass closes the consumers that were still
only named in the log.

**Motion obeys the line's vetoes.** A card is refused when the
forensic ear called the voice unstable (`clean_voice == false`),
when `voicedRatio` says the line is barely voiced, or when the
confidence gate flagged two or more of its words. An unmeasured
line is not vetoed: only a reading that says the transcript is not
what was said refuses the card. The same gate now covers entity,
motif, question and claim cards, not only emotion cards.

**The arc and the pulse shape the hold.** `MotionSpec` carries the
line's `intensity` and the take's `pulse_period`. An intense beat
holds a little longer, a calm one lets go, and a pulsed take
rounds the hold onto its own beat instead of the frame grid.

**The cut lands on the stressed word.** The coverage snap's
candidate list gained the prosody ear's emphasis times, after the
phrase boundary and before the pause: a tile bound can now land on
the word the delivery leaned on. A real conversation's turn edges
join the speaker-change candidates even when the change detector
missed the seam.

**Stock shops the subject.** An entity inside a tile now supplies
the query before the motif or the narration's words: an `ORG`
shops its company footage, a `PER` a portrait, a `DATE` the era's
archive, a `GPE`/`LOC`/`FAC` its location. A number stays a stat
card's job, and an entity the NER rated under 0.5 is not a subject.

**Captions read the register and the rate.** A line whose
`pitchMeanHz` sits two semitones over the take's register earns the
same one-notch size bump as a level lift, and `caption_hold` now
sets a floor on the caption's actual duration, not only the signal
log's prose. The extension is capped at +0.4 s and again at the
next caption's own start, so a long word never runs into the line
that follows it.

## 78. The 3D scene layer: primitives without a browser

A comp can now carry a real 3D scene, drawn by the shipped native
compositor. The shape is deliberately three.js-like without a JavaScript
runtime: `NodeKind::Scene3D` holds a scene document of `box`, `plane`,
`sphere`, `cylinder` and `torus` meshes, per-object position, rotation,
scale, spin, colour, metalness, roughness and emissive, ambient,
directional and point lights, and a perspective camera that reuses the
comp's own `Camera3D` flight path (`at`, `x`, `y`, `z`, plus optional
pitch, yaw, roll and fov stops). Colours read as `#rrggbb` /
`#rrggbbaa` strings or as `{r,g,b,a}` objects.

Two authoring ops open it: `add-scene3d` (a named `showcase` or
`product` scene, or a complete scene) and `set-scene3d` (replace the
scene on an existing node). The preset library grew from 32 to 33 with
`funcut.scene3d.showcase`, and the authoring vocabulary from 28 to 30
ops. `dump_presets` writes the new comp, and
`examples/comps/funcut.scene3d.showcase.json` is checked in.

The renderer is a CPU rasteriser with a z-buffer and per-pixel Phong
shading; there is no GPU path and no browser. A triangle crossing the
near plane is clipped in homogeneous space, so a camera inside a mesh
does not fold the frame; point lights work at the origin; specular
highlights use the actual eye, not a fixed +z. Semi-transparent objects
are drawn in document order and do not write depth, which is the one
place order matters. The cost is measured, not guessed: the four-object
showcase renders a 1920x1080 frame in about 0.7 s on this CPU-only box,
so an 8 s / 30 fps scene is roughly 2.8 minutes; `samples: 2` costs
about four times that. Keep a scene to a few dozen objects at 1080p.

Engine routing is explicit. A comp whose only engine-specific feature
is a `scene3d` node resolves to native even when the Chromium sidecar is
installed. A comp that also carries markup keeps Chromium, and the bake
warns that Chromium cannot draw the scene rather than dropping it
silently.

## The sound planner, the pool and the model table

`sense_sound_model {action: "plan"}` is the Director's door: one call carrying the arc, the beats, the prosody emphasis, the pauses, the cuts, the motion hits and the BGM candidates, answered with a per-moment sound design that cites the signal behind every choice, the level measured against the voice, the silence windows, the evictions and the refusals.

- `sense_sound` and `sense_sound_model` are registered families (`sense.rs`), in the catalogue (`tools.rs`) and in the protocol's tool list, so the Director can reach the measurement layer and the model layer by name.
- The index runs a process pool (2 workers by default: 530 sounds in 91 s against 140 s serial) and degrades to serial with `poolError` when a pool cannot start.
- The five sound models are in the download registry with their sizes and SHA-256, split from the vision models by `ModelId::kind()`, and the sidecar reads the folder the sheet downloads into.
- The planner's four defects found by its first real run are now selftest assertions (21/21 with models, 10/10 without).

Not yet done: the settings sheet's sound-model section (the row data exists; the list is still built from the speech models), and the Director stage that calls `plan` and places its accents instead of shopping by keyword.


## 79. The web edition: the editor on GitHub Pages, with GitHub as the backend

The fork's editor is Linux-native Rust + Slint; this change gives it a browser
edition that lives in `web/`, deploys itself to GitHub Pages, and uses GitHub
itself as the whole backend — with a hybrid export where the person picks, per
render, between the browser and an Actions runner.

- **The app.** A zero-build static editor (`web/`): a multi-track timeline with
  drag, trim, split, duplicate, snapping and zoom; video, image, audio and text
  clips with transform, six colour filters, volume, entrance/exit animations;
  the `funcut.*` text and motion preset shelf (title card, lower third, the
  `.18` caption pop with its 0.82 → 1.055 → 1.0 back-out overshoot, stat card,
  chapter, end card); autosave, undo, and one project JSON everywhere. No npm
  dependency and no build step — what is committed is what runs.
- **GitHub is the backend.** Pages hosts the site; the REST Contents API is the
  project database (`web-projects/*.json`); Releases are the media store
  (source files in the `media-pool` release, rendered outputs in `render-N`
  releases); Actions is the render farm. The token a person pastes lives in
  that browser's `localStorage` only and travels only to `api.github.com` and
  `uploads.github.com` — a public Pages site never carries a secret.
- **The hybrid export.** Local: one real-time pass of the preview canvas through
  `captureStream` + WebAudio + `MediaRecorder` (MP4 where the browser records
  H.264, WebM otherwise) — offline, no GitHub connection needed at all. Cloud:
  `web/render/render_edl.py`, a pure-stdlib EDL → FFmpeg compiler (per-clip
  trim, eq chain, contain-fit, alpha fades, overlay `enable` windows, drawtext
  with plates and outline, `amix` audio, x264/VP9/GIF out), driven by the
  `Cloud Render` workflow and dispatched, watched and collected from the
  browser (upload → save → dispatch → poll → link).
- **The deploy.** The `Pages` workflow enables the Pages site itself on its
  first run (an idempotent `POST /repos/{repo}/pages` with
  `build_type: workflow`), then deploys `web/` through the official Pages
  actions; it re-runs on every push to `main` that touches `web/**`, and the
  one-click fallback for a refused first enable is written in its header.
- **Verified, not asserted.** `web/render/test_render.py` renders a
  three-track EDL through real FFmpeg into MP4, WebM and GIF and probes each
  output; the browser app was driven headlessly (clean boot, preset →
  timeline → inspector, playback, both export paths, the GitHub panels, and a
  pixel check of the composited caption). The honest limits are written where
  they live — the top of `render_edl.py` and
  [`docs/FUNCUT-WEB.md`](FUNCUT-WEB.md): cloud-side `zoom`/`pop` entrances
  degrade to fades, cloud text wrap is measured by average character width,
  and the local render is a real-time capture.

## 80. The retry seam, read off the other side's own tables

The audit of 2026-12-06 caught the Python watcher's `_is_retryable`
matching numeric markers by plain substring, so a permanent "clip
815024 not found" bought two useless retries (2 s + 4 s of sleep) on a
"502" sitting inside an id - while the Rust runner
(`concat-director/src/error.rs`) had already fixed exactly that with a
word-boundary match whose own comment claimed the watcher was "kept
word for word". It was not, and neither was the tool table: the Rust
side had grown five entries (`bgm_prepare`, `captions_animate`,
`motion_bake`, `project_open`, `project_save`) the watcher never got,
two of which the watcher itself spends (the BGM library's prepare, the
kinetic captions reel). The boundary match is ported, the five entries
are in, and the self-test now reads both tables out of `error.rs` and
fails on any drift between the two deciders - the third drift will be
a test failure, not a production surprise.

## 81. The minimal env keeps the keys the server itself reads

The watcher's `_server_env` rebuilds a deliberately minimal environment
for the spawned MCP server, but the filter only passed `FUNCUT_*`,
`CONCAT_*` and the two stock keys - so `HF_TOKEN`, the exact spelling
the Director skill's own phase 3 documents ("FUNCUT_EMOTION_API_KEY (or
HF_TOKEN)") and the second spelling `sense/emotion.py` resolves, never
reached the server unless the operator set `FUNCUT_KEEP_ENV=1`: the
sharpened multilingual emotion read silently never ran in watcher and
Forge deployments, and a corporate proxy's `SSL_CERT_FILE` /
`REQUESTS_CA_BUNDLE` were stripped the same way, turning every hosted
call into a certificate failure that reads like the server's own. The
four keys are passed through now (still only when set), and the
self-test holds the line in both directions: the keys survive the
filter, a caller's `PYTHONPATH` still does not.

## 82. Every read on the transport runs under a deadline

The watcher's `McpStdio._receive` iterated the server's stdout with no
deadline at all, so `initialize`, `tools/list` and every `tools/call`
could hang forever - only `export_wait` and `analysis_wait` carried
server-side timeouts, and an unattended Forge watch had no recovery
path from a dead or hung stdio. Every read now waits under
`select.select` with a generous budget (60 s for the handshake,
900 s for calls - deliberately wider than the 590 s server-side
budget the longest legitimate wait carries), and a deadline that fires
fails the run naming the stalled call. `FUNCUT_MCP_HANDSHAKE_TIMEOUT`
and `FUNCUT_MCP_TIMEOUT` (positive numbers) tune the two budgets per
deployment; a self-test spawns a genuinely silent child and holds the
line: the handshake refuses, named, not hung.

## 83. The wire is UTF-8 on every parent locale

The watcher spawned the MCP server with `text=True` and no encoding,
so the PARENT's locale decided how the server's bytes decoded - and
only the child got `LANG=C.UTF-8`. On a POSIX/ASCII parent, any
non-ASCII reply (a multilingual caption, a non-English transcript)
raised `UnicodeDecodeError`, which is not a `PipelineError`: it
escaped the retry logic and, in watch mode, surfaced as a raw
traceback. The transport decodes as UTF-8 with replacement now - the
JSON-RPC contract's own codec, never the locale's - and a self-test
reads a real `café` through a real pipe both ways, including under
`LC_ALL=C`.

## 84. A refused handshake no longer leaks the spawned server

`main()` called `transport.start()` outside the try/finally whose
`finally` closes the transport, so an initialize the server refused -
or a server that died mid-handshake - escaped the cleanup and left the
spawned `concat --mcp` child running with nobody to reap it: one leak
per failed attempt for every unattended Forge run. The handshake now
runs inside the try, and the self-test proves the pattern on a child
that reads the request and dies without answering: close() reaps it.

## 85. Watch failures were recorded all along - and the failures before any run stops cleanly now

The audit of 2026-12-06 claimed watch-mode failures were not recorded,
breaking the IDEM resume contract for unattended runs. Re-verified
against the whole file (the audit could not fetch `watch()`): the
claim is false. `watch()` records every failed run itself, both a
`PipelineError` and an unexpected exception, as a `failed` entry with
the run id and the stages the state file says completed - the exact
record the one-shot path writes, the exact evidence a resume reads.
The real gap was one call earlier: the watch's baseline `project_get`
before the loop escaped as a raw traceback, and so did a spawn or
handshake that never got going (a missing binary, a refused
initialize, a plan file that is not a plan). All of those stop with a
clean `STOP:` line and exit 1 now - no run record is invented for a
run that never began, and the log line is the record. Verified
end-to-end against a real spawned server that answers the handshake
and then hangs the baseline call.

## 86. The audio-repair retry is idempotent by construction - verified, and now guarded

The audit of 2026-12-06 claimed the audio-repair retry stacked
processing ("overwrite-in-place on the take ... cumulative processing
the DEG provenance then misrecords as a single chain"). Re-verified
against both implementations: the premise is false. Neither side ever
writes the take in place. The watcher's chain reads the untouched take
into `<stem>-enhanced.wav`, the enhanced file into
`<stem>-cleaned.wav`, and the loudness remedy into
`-normalized.mp4`; the Rust program's chain is the same shape with
its own intermediate paths (proven by the runner's own tests at
`runner.rs:2784ff`). A retry re-reads an input the call itself never
writes and overwrites the same out file once - there is no second
pass to stack, and the DEG-10 record stays a chain of one. The
self-test now guards the construction it stands on: a repair write
whose `out` equals its `audio` fails the test, so the idempotency
cannot be regressed away one refactor at a time.

## 87. The README and the Director skill, held to the catalogue's own counts

The audit of 2026-12-06 reported four different tool counts across the
docs - "109 tools (99 served by default)" in the README against the
SKILL's "113-tool surface (121-tool catalogue minus eight)". Re-counted
against the tree: the current docs agree. The README says 121 tools
(113 served to a director by default), the SKILL says the 113-tool
creative surface of the 121-tool catalogue, and both match
`.forge/mcp.toml`'s allowlists (121 in the paste-ready whole-catalogue
list, 113 in the active director surface, eight off by default) -
the same lists the Rust side's own test holds to `catalogue()` comma
for comma. The 109/99 figures are the fork's own history, kept
deliberately in the schema.rs guard's log. What was missing is the
guard: the Rust test covers docs/FUNCUT.md and the Forge architecture
doc only. The watcher's self-test now holds the README and the
Director skill to the same two numbers, so the next tool added cannot
ship with yesterday's counts.

## 88. The brief's companion aspects are answered, not dropped

The audit of 2026-12-06 suspected the runner did not implement the
brief's `aspects` companion exports at all (the runner is the one
file the audit could not fetch). Re-verified against the whole tree:
the Rust runner ships them - `companion_aspects`
(director_program.rs) reads the brief's ask and the platform pack
renders each companion as its own editable project copy, re-filled to
the new frame, skipped loudly when a copy cannot be made. What was
actually missing is on the watcher's side: a plan handed to the
Python watcher that asks for companions got the master frame and
never a word about the rest - a plan field dropped silently, against
the run's own "nothing dropped silently" contract. The watcher now
answers the ask out loud (a log line) and in the run record's plan
audit (`aspects 9:16/1:1 refused: this watcher ships the master frame
only - companions are the Rust runner's platform pack`), and the
self-test runs a plan that asks and holds the answer in the record.

## 89. The clip finder's docstring says what the code does again

`_clip_for_media`'s docstring still narrated the pre-SRC-10 behaviour
("Among the rest, the nearest start wins") while the code beneath it
accepts exact-start matches only (to the millisecond) and returns None
when none answers - the exact change SRC-10 made, with its own comment
saying why. A docstring that describes removed behaviour is an
invitation for the next maintainer to "fix" the code back to the bug.
The docstring now tells the whole SRC-10 story: exact start wins,
nothing else can, no answer is the caller's to handle loudly, and the
clip id only breaks ties among exact matches.

## 90. A refused tools/list fails the handshake, not the run

The pipeline's own contract - "The handshake fails fast, naming every
one that is missing, instead of letting the run die three phases
later inside a call the plan never could have made" - was contradicted
by `available_tools()` itself: on a tools/list the server refused, it
logged and assumed the FULL surface, converting a clean early refusal
into exactly the mid-run death the promise refuses to ship. A
tools/list refusal now stops the run at the handshake, naming the
refused call; the self-test drives a transport whose tools/list is
refused and holds the line: no assumed surface, no later call.

## 91. --poll answers a positive, finite number of seconds

`--poll` took any float and never checked it: `--poll 0` busy-looped
`project_get` - itself a retried call - against the server as fast as
the loop could turn, and a negative interval did the same with a
negative sleep. The argument is validated now (positive and finite;
NaN included), with the reason in the refusal's own words.

## 92. The audit's design risks, answered

The audit of 2026-12-06 named three structural risks. Answered here,
in the same order:

- **One 2 MB Rust file.** `director_program.rs` is 2,097,045 bytes -
  beyond review, hostile to incremental compilation and rust-analyzer,
  with the members-count guard pattern (family table, schema enum,
  modelId enum, magic number, all hand-synced) a symptom of
  invariants maintained by hand across one file. Splitting it into
  modules with the enums generated from one source is real work that
  belongs to its own change; nothing in this audit pass touched it,
  and the count guards keep holding the line until then.
- **Two parallel pipeline implementations.** The Python watcher and
  the Rust runner share a contract the comments claimed was "kept
  word for word" and had already drifted twice. The seam now carries
  its own guard: the watcher's self-test reads both tables out of
  error.rs and fails on any drift (ledger 80) - the third drift is a
  test failure, not a production surprise.
- **Phantom-skip.** VERIFY-15's detect_ai_voice was the permanently
  skipped check a mock pretended ran; that one is fixed (the call now
  rides sense_captions' family door and skips loudly with its reason
  when the door is absent). Re-audited the rest of the Verify stage
  the same way: no other permanently-skipped gate counted as present.
  The 06/07 numbering gap the audit flagged is deliberate - folded
  into 03 and 13 by PR #119 - and the module docstring now says so
  where it counts them (and catches up to 15 and 16, which the
  docstring had also missed).

## 93. The silence tighten can be asked to fire on a script-voiced take

The pause classifier called a pause dead air only over 2.5 s, and the
spine's tighten cuts nothing else. A script-voiced take (TTS) has tight,
even pauses and never holds one that long, so the tighten - and the
manual-feeling "remove silence" the AUTO EDIT promises - never fired on it.
The threshold is now asked for: `deadAirSec` in the voice-signals spec, in the
project's `creative-brief.json` (an `auto_edit` `brief` object carries it; the
take's folder is walked up to find the file), or `FUNCUT_DEAD_AIR_SEC` in the
editor's environment, lowers it for
sentence-boundary pauses (clamped to 0.9-2.5 s: the spine's own guard
leaves a take whole unless it holds a silence of 0.9 s, so a lower number
could cut nothing). The default stays 2.5 s, a mid-sentence dramatic hold
is never dead air at any setting, and the selftest holds all three.
Measured on a real 1.5 s gap: default `scene_turn` (kept); 1.2 `dead_air`
(cut), the same through a brief file beside the take. Not a GUI control yet.
