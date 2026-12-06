# IMPLEMENTATION_LEDGER.md — what is done, what is next

Legend: each unit is a coherent implementation with tests, committed and
pushed separately. Status: done / in-progress / planned / dropped(why).

## Addendum — 2026-12-03, the kaggle shelf (PR #309, branch `feat/kaggle-2026-12-03`)

A new top-level `kaggle/` directory: the notebook path the repo already
had (SANDBOX.md section 6) grown into the thing the notebook deserves.
`funcut_kaggle/` holds the engine room - `paths.py` (the two disks chosen
once: working keeps the install, scratch carries the cargo target and the
HF cache), `bootstrap.py` (release install through `install-linux.sh
--bin-dir`, plus the edge source build: the CI's own recipe with thin
LTO, pinned natives, staged libraries, Chromium beside the binary, and
sccache warmth under `/kaggle/working/.sccache`), `mcp.py` (the MCP
stdio client - the same wire `scripts/auto_director.py` speaks, tested
against a mock that speaks it back), `driver.py` (auto_edit with the
brief contract, export loops sliced at the wait call's own 590 s
ceiling, models, stock), `gpu.py` (the two T4s named and never fought
over), `imagen.py` (the Image Forge: Z-Image-Turbo, Apache-2.0,
component-split across both cards - transformer on one, text encoder
and VAE on the other; SDXL dual-pipeline fallback; Real-ESRGAN polish;
the storyboard that drafts one still per script beat into the project's
bin, the gather's first shelf), `vlm.py` (the shipped SmolVLM2 weights
on llama-server with `-ngl 99` through `FUNCUT_VLM_ENDPOINT`), `brand.py`
(the editor's own palette and type in a browser), `studio.py` (the
Gradio Studio: AUTO EDIT, IMAGE FORGE, DIRECTOR, EXPORT, MODELS, SYSTEM)
and `demo.py`. `funcut-kaggle.ipynb` is the three-cell notebook; it is
pushed to Kaggle as "FUNCUT Studio" (`kernel-metadata.json`). Nothing
outside `kaggle/` and this ledger is touched. FLUX was measured and set
aside (non-commercial, fp16-NaN on Turing); Qwen-Image does not fit;
Z-Image-Turbo is the pick and the licence says why. Status: done.

## Addendum — 2026-11-29 (later), the review pass (PR #250, `f8188c0c`)

Four commits over the final-pass tree, each found by review or by the
live E2E and each with its regression: **the words a verify reads**
(`fix(verify)`) - every job books the kind it is and `export.status`
takes `transcript: true`, because a whole run's later measurements of
a take were standing in for its transcription at the export's words
gate and every one-click edit died there; **the gather's probe and
the survey's maps** (`fix(spine)`) - the local-bin shelf's probe reads
the reply the server actually sends (it was dead code on both sides
of the seam, and the watcher's selftest mock encoded the wrong shape),
and the survey's scene cuts and silences are spent by the slot builder
they were measured for; **the window's corners** (`fix(window)`) - the
Director retry takes the spine's own same-intent guard, the autosave
floor is a standing tick started once (it could never fire as a
restarted timer), the export preflight refuses only for the selected
timeline's own files, fg-dim passes AA on the panels it sits on, and
the Music page's module doc names both shelves' licences; **the
ledgers** (`docs(letter)`) - the README answers `.17`, the letter's
Numbers are reconciled with the `.16` line's own count and carry the
corners pass, KNOWN_ISSUES is restructured and honest, MCP.md and the
shortcuts table match the tree. Status: done; the E2E that found the
first two now runs green end to end in the sandbox (all 24 stages,
exit 0, the MP4 read back).

## Addendum — 2026-11-29, the corners pass

The audits the user asked for kept coming - UI/UX, the export
pipeline, the persistence system - and their smallest-biggest fixes
landed with the same discipline: the title bar's status is localized
(26 keys, the last hard-coded English in the chrome), zoom-to-fit and
Escape-deselect are rebindable actions with View-menu rows, the
desktop timeline carries the empty-lanes hint the phone always had,
fg-dim passes AA on both themes, and the export sheet pre-flights the
media before the render slot is paid for. The window's autosave gained
the floor the audit asked for: a burst that never pauses now reaches
disk within ten seconds of the last write, whatever the debounce
says, and a native crash costs seconds instead of the sitting. A
fresh project's manifest is written atomically the way every save is
- a crash mid-create leaves no manifest or a whole one, never a
project born broken. The pane's own tests are CI's (the window crate
outgrows this box); the host's 226 run green here.

## Addendum — 2026-11-29, the seventy-six asked (PR #250's branch)

Branch `forge/all-signals-wired-2026-11-28`, continuing the spine's own
work: the script-voice gate now rides only the stage that speaks (a
narrated run's skip is not a failed stage); the four index-written
tests walk by stage name; the preflight queues the speaking voice's own
model for a script-only run; and the button asks all seventy-six
readings - the nine the material used to reason away are spent with the
decisions they earn (the spoken take scored and sealed, the diagnosis
ordering its own explicit clean, the kept bed identified for provenance
and its bar grid the trim's landing surface, the off-target export
normalised into the platform master the stage then proves, the imported
accent described before its placement is paid for, the cached
candidates ranked by measured shape where the CLAP ear cannot hear, and
the sound model's per-moment design asked before the first rank). The
licence gate the generate row documents is armed by the call as well as
the brief; the receipt vouches for the sealed voice and records the
bed's measured descriptor; the forge pane's script-only handover tells
the Director the truth about a sibling with no narration, its retry
keeps a spoken sibling, and the counts every guarded document states
are the tree's own again (twenty-two stages, thirty phases, eighty-three
family readings). The spine tests are CI's, as always on this box; the
Python gates (coverage `--require-button`, matrix, models) run green
locally. The audit's own second pass found three defects in the new
code before CI could - the design merge's shadowed `peaks` (a compile
error), the export machine's missing terminal advance (a derive that
never answered None), and the `#[test]` attributes the new
insertions had borrowed - all fixed with the music stage's
structure/energy regression added. The AI path's gates hardened the
same day: the handover refuses a dead transport, a read-only editor
and an unserved surface before the sibling is paid for; the phase
receipt matches whole words with tool-and-phrase evidence only; a
tail-wide phase gap names the stale-skill remedy; and failed or
cancelled Director runs write the report beside the edit.

## Addendum — 2026-11-27, the all-signals pass (PR #246)

Branch `audit/all-signals-2026-11-27`, one unit per commit, every
non-GUI file parsed with the pinned rustfmt and every Python gate run
local (selftests, `models.py --check`, `check-signal-matrix.py`,
`check-signal-coverage.py`, `locales.py --check`,
`auto_director.py --self-test`); the Rust suites are CI's, as always on
this box.

1. `ci`: a documentation-only pull request is decided by a `changes` job
   and skips the engine and analysis lanes by job-level `if` (never a
   workflow `paths` filter - that leaves the required checks pending);
   Chromium's pull_request takes `paths-ignore` and both its jobs pay for
   the same 16 GB swap the engine lane pays; the app lane's rust-cache
   saves on failure. The class: PRs #228 and #245, two docs-only trees,
   each paid the engine lane's cold two-and-a-half-hour price and one of
   the runners died mid-build - the red lanes this pass was born from.
2. `director`: the fan run on the one caller (no lanes) left every group
   reply in the log twice - the drive pushed each reply and the merge
   extended the same log again - and the log is what later derived
   stages read. The drive draws against a scratch log now, regression
   test included. A new warn-TOOLS policy (stage tool failures warned,
   gates held hard) is the plan stage's own stance: a plan the
   validator refuses stops the run now, as its comment always claimed.
   Every lane's failure rides as its own warning; lane progress names
   its lane ("lane 3/5: transcribe").
3. `forge/auto-edit`: every Director landing that keeps the sibling
   (unproven, check-failed, cancelled, failed) releases the server
   session before anything opens it - the missing release left the
   sibling refused as "open through a remote connection" and the window
   on the launch screen. The harness probe is bounded (30 s) and a
   failed probe is remembered as failed, not re-asked on every press. A
   cancelled fixed-spine run says retry. The headless `auto_edit` closes
   its project on every path (early refusal included), falls back to
   closing without a save when the save refuses, and drops the event
   receiver it never read. The sibling is reserved by an exclusive
   create (test included), not named after a check two concurrent runs
   can both pass.
4. `setup`: the preflight is a setup queue - the whisper base, the
   sound set, the picture set, the SFX set, and the critic's eye last
   (warn-tools, so a VLM that cannot set up is a warning and the
   critique falls back to its heuristic tier) - every model the spine
   spends, waited for before the edit starts. `models_download` learns
   `kind:"all"` (every missing model in one job, refusals named in the
   answer); Settings grows a "Download all models" button whose worker
   walks every missing row through the same progress messages, in 26
   languages. The e2e kind-refusal sentence is updated with it.
5. `signals`: the `visual_sync` ask carries the candidate's path and
   the movement half rides in as the onsets the contact sheet already
   measured (the ask could only refuse before); the two depth readers,
   the two aesthetic judges, the two gaze trackers, the two object
   trackers and the describe_scene quad all name whichever of their
   models is ready; `score_emphasis_type`'s reply carries the audio it
   read and the caption accent pass admits the typed words (the call
   was made by every run and read by nothing); an imperative earns the
   card the comment promised; the monetized word is threaded from the
   caller (`auto_edit`'s own argument, default false like `bgm.import`'s)
   instead of a hardcoded true that made the music model's bed a door
   no run could open; four test-drive regressions pin each fix.
6. `lanes`: the accents and the bed ride their own dedicated lanes -
   minted before the first placement, shared by every hit and every
   swap (the swap lands on the lane the bed it replaced rode). The
   gather, plan-bed and SFX test drives walk the mints now.
7. `stock`: the stills aisle - `stock_search` takes `kind:"photo"`
   (Pexels /v1/search, Pixabay's image API; two parsers; every hit says
   whether it is a still), the fetch and import read a still's head
   (JPEG/PNG/WebP) and keep its own extension, `images.pexels.com`
   joins the fetch allowlist, and a video page that fits nothing gets
   one still search before the gap is left empty. Fitting admits a
   still on orientation alone - a still holds its frame for the gap it
   fills. Parser and aisle tests included.
8. `orientation`: the pick keeps the project's own size tier (a 4K
   project picked vertical is born 4K); `aspect_of` grows 4:3, 3:4 and
   21:9; the Director handover prompt names THE FRAME in numbers; a
   square edit's style word says center like the band it places;
   `track_subject`'s metadata says read_only.
9. `watch`: the stage scores only its own sheet (a backward scan took
   any pngPath - stock thumbnails scored as the timeline); the critic's
   shift fix divides by the timeline's real frame; the emphasis
   thumbnails ask for the true frame size (not the quarter-size
   proxies); `preview_frame` joins the RENDER class; the
   open-project branch of `watch_render` never touches the soundtrack,
   and both the Watch stage and the acceptance now ask only for what
   that branch measures, with a note naming the call that measures a
   mix.

The docs PR #245's head (`b87758cb`) is cherry-picked onto this branch
(its counts held against the tree); PR #228's status table is stale
against a main that merged #226 and is closed pointing here. The five
code gaps the 27 Nov audit named are closed by the
`audit/gap-closures-2026-11-28` branch (PR #248): a continuity swap
walks only the candidates the gates approved (`SlotChoice.approved`,
the emotion gate's refusals survive the replacement path); the
recording-quality door's bed verdict gates the Music stage's own level
decision (audible floor sits 2 dB closer with a shallower duck, clean
floor whispers lower and deeper, ungraded keeps the act level); the
A-roll fills the frame deterministically at the Timeline stage from the
measured source dimensions the view's media rows carry (unmeasured
media keeps the Revise stage's measured fill); the local VLM's weights
are a model set behind `models.download` kind "vlm" (profiles
mini/image/minicpm) that rides the whole-registry "all" job beside the
sound and picture sets - resumable, digest-pinned, cancellable, into
the same `vlm/models/<profile>` folder the setup call reads, so
`local_vlm setup` only starts the server; the live-follow refresh
retains the selection's hold on the clips the refreshed document still
carries. The Director's thirty phases are now a receipt the pane
keeps and the acceptance gates (a phase the run's own output never
named refuses the receipt; the fixed spine's twenty-two stages skip the
gate with their own reason). Still open: the ~4,256-line translation
backlog the locales gate does not fail on stands.
# IMPLEMENTATION_LEDGER.md — what is done, what is next

Legend: each unit is a coherent implementation with tests, committed and
pushed separately. Status: done / in-progress / planned / dropped(why).



## Current state — the `.15` release (2026-11-23)

| Item | State | Evidence |
| --- | --- | --- |
| `.15` tree at `573a661` | all seven checks green | CI `45169594535`, Chromium `45169594539`, Build app `45169594545` |
| Native 3D scene layer | shipped in `.15` | commit `61057bb`; `NodeKind::Scene3D`, five geometries, three light types, camera path |
| `v0.2.8-funcut.15` | published, Latest | ten assets; checksums and manifest verified |
| Release workflow | fully green | Nix rerun and publish passed; release body restored |
| Test count | 2,325 | 2,286 workspace + 9 doc + 30 gRPC; 13 skipped |
| Branch protection | configured | three `ci.yml` checks required; `enforce_admins` on; PR approval not required |

The `.14` tag and its cancelled release run are superseded by `.15`.
Target-machine proxy/Chromium acceptance, VAAPI on real hardware, motion-clip
acceptance and a real AI Director brief-to-export run remain open in
`KNOWN_ISSUES.md`.

## Verified repository state at baseline `ab7c0704`

Working and CI-proven (7/7 checks green at baseline):

- Editor: multi-track editing, multi-timeline model + tab UI, undo/redo
  (depth 200, batch = one step), proxies on by default at ≥1080p (H.264
  veryfast CRF23 default, MJPEG opt-in), atomic exports with cancellation,
  codec capability probing, 109 MCP tools with full schema tests, director
  skill on the segment-based plan contract.
- Motion: comp document (10 node kinds, 5 curve families, tracks, slots,
  sub-comps 8 deep), Chromium sidecar binding (limits, breaker, cache with
  asset-bytes keys), sequences/reels with 6 choreographed transitions,
  pulse (audio-reactive bake), seeded noise/wobble, grade/looks/styles,
  critic loop with applicable fixes, 5-family lint, kinetic typography
  builder, captions pipeline, 10 chart kinds, particles (deterministic,
  baked), 2.5D camera (from/to + depths), 18 presets, farm + progress.
- Honest limitation, documented in-repo: Chromium 1.6.0 cannot draw paths,
  variable-font axes, or in-keyframe weights; the code measures and guards
  each refusal.

## Historical findings and current limitations

The original G1–G5 findings below are closed by PR #78 and the subsequent documentation/native-engine reconciliation; they are retained as history, not current blockers. PR #79 supplies the native `CompEngine`. The current product limitations are tracked in `KNOWN_ISSUES.md`.

| # | Finding | Current status | Evidence |
| --- | --- | --- | --- |
| G1 | E303 keyframe collision after millisecond rounding | **Fixed** | PR #78 regression test; `chromium.rs` keyframe normalization |
| G2 | Missing named particle presets | **Fixed** | PR #78 particle preset vocabulary and patch semantics |
| G3 | Camera limited to from/to | **Fixed** | PR #78 multi-waypoint camera paths and per-segment curves |
| G4 | Export output not verified after write | **Fixed** | PR #78 read-back probe and `verifying` stage |
| G5 | Stale motion/native-engine documentation | **Corrected** | PR #78 docs pass and PR #81 reconciliation |
| G6 | Native `CompEngine` implementation | **Implemented** | PR #79; `concat-motion/src/native/{mod.rs,scene.rs}` |
| G7 | Dead code: `BeatGrid`, `Value::Size`, and unread `BakeRequest.crf` | **Audit item; verify before removal** | `pulse.rs`, `track.rs`, `engine.rs` |

## Units

| Unit | What | Status | Commit (as merged) |
| --- | --- | --- | --- |
| 1 | PR #76 fmt fix, CI green, **merged** (`6dafbeee`, 7/7 checks) | done | `54e13922` |
| 2 | PR #73: verified fully re-landed via PR #74; no merge needed | done (no code) | — |
| 3 | State files (this set) | done, on main | `94ebfdde` (7/7) |
| A | Fix G1: E303 key dedup after ms rounding + regression test | **merged via PR #78** | `b4af211a` |
| C | Fix G2: particle presets (snow, rain, embers, sparks, dust, atmosphere, confetti, fireflies, energy, streaks, data) on `add-particles`, patch semantics | **merged via PR #78** | `649df220` |
| D | Fix G3: multi-waypoint camera paths, per-axis stops, per-segment curves | **merged via PR #78** | `82483657` |
| F | Fix G4: post-export output verification probe (`verifying` stage) | **merged via PR #78** | `4c431485` |
| G | Fix G5: docs truth pass (four corrected claims) | **merged via PR #78** | `829fcac3` |
| — | Ledger section 47 + state files + handoff | **merged via PR #78** | `1ce22147`, `68dbf225`, `4b9f8f81` |
| B | `motion_edit` MCP tool | dropped — `motion_bake` already persists ops-edited comps; 242k token cap has 119 tokens headroom; convenience not worth the guarded budget | — |
| I | Fix G6: native `CompEngine` impl | **merged via PR #79** | `de804c75` |
| J | Preserve decoded native still-image cache across bake frames | **merged via PR #80** | `dce1a750` |
| K | Explain and test mixed-markup safe refusal at selection time | **merged via PR #85** | `cf82462c` |
| L | Fail-closed Chromium installer checks + reproducible 1080p30 benchmark | **merged via PR #86** | `cc48ce81` |

**PR #79 merged at `de804c75`** after all five checks passed on its
head: native `CompEngine` (shapes, paths, text, stills, nested comps, masks,
mattes and supported effects). **PR #78 merged at `3adb448c`** after all five checks passed on its
head `4b9f8f81`: Format, locales and models; The analysis senses against
real fixtures; The dependency dance, pinned and green; Engine tests and
lints; The multi-layer example, rendered and inspected (the Chromium
sidecar lane — the motion units rendered through the real engine).

Dropped (with reasons):

- `export_cancel`/`project_close` in the director allowlist — deliberate,
  tested safety surface ("a harness must never call"), not a gap.
- VAAPI encode/decode wiring in the app — real gap on a Linux-only fork,
  but cannot be honestly validated without the hardware; recorded here
  rather than shipped untested.

## Units - the 2026-11-16 deep review

Branch `fix/deep-review-2026-11-16`, based on `81439cc3` (the PR #147
content, retargeted to main through PR #149 after the stacked-base
mishap recorded in AGENT_STATE.md). Seven parallel read-only reviews
(host; motion+chromium; media/render/export; mcp/director/server/api;
project/core/text/effects/vision/speech; the GUI crate; the director
harness Python + CI/packaging), each finding verified against the code
before a fix was written. No P0 crash on the Rust side; the two P0s
were in the director harness, where a dead anti-fabrication gate and a
self-feeding watcher shipped no editor bug but lied about evidence.

| Unit | What | Status |
| --- | --- | --- |
| H1 | `sounds::fetch_sound` and `magick::fetch` take a per-id turn (the bgm `turns` idiom), so the pane's worker and the API's call never share one `.partial`; regression test for the turn map | fixed + test |
| H2 | The Lo-Fi census bounds-checks the zip local header before slicing (a short 206 body no longer aborts the process under the shipping `panic = "abort"` profile) | fixed |
| H3 | `own_releases` pages on GitHub's own entry count, not the filtered list (the updater's pagination was latently short-paged) | fixed |
| M1 | Group children composite once (a child of a placed group is drawn by its group's layer, not again on its own row); a matte-source child of a group draws nothing inside it; two regression tests | fixed + tests |
| M2 | The resampled morph opens one outline and draws `LineTo`s (it emitted all-`MoveTo`s, so a morph between differing topologies vanished); assertions added to the existing test | fixed + test |
| M3 | SoftLight's dark arm uses the W3C factor `(1-Cb)` (it borrowed the light arm's `D(Cb)`); `soft_light` test pins the table | fixed + test |
| M4 | Chromatic aberration normalises by the farthest corner from the centre, not the bottom-right one | fixed |
| M5 | Bakes publish every frame through `part_path`/`publish` and unlink the stale manifest before rewriting frames (a cache hit can no longer count a half-written frame) | fixed |
| M6 | A positionless child of a positioned group rides the ancestor transform to the ancestor's origin, matching the Chromium timeline's folded placement; cross-engine regression test | fixed + test |
| E1 | `with_backdrops`' `opaque` word reads the flattener's `preserve_alpha` mark beside the stills and cutouts (a full-frame RGBA comp kept its chosen background instead of compositing clear-over-black); `alpha_clips` carried through `BuiltTimeline`; regression test through `preview_sources_of` | fixed + test |
| E2 | `Upscaler::run` waits on the device within `gpu::DEVICE_WAIT`, the bounded-wait doctrine the crate already enforces everywhere else | fixed |
| P1 | `track_subject`'s hint states the seconds-to-`0..=1` conversion for `keyframe_set` (the old hint silently collapsed every key past 1 s onto the clip's end) | fixed |
| P2 | `motion_probe`/`motion_inspect` catalogue descriptions match what the tools return (docs/MCP.md's own wording) | fixed |
| P3 | The durable idempotency ledger adopts its rows oldest-first (the file is newest-first; adopting in file order inverted the eviction ring after a restart); restart-ordering regression test | fixed + test |
| P4 | The over-long-line discard consumes bounded chunks exactly through the newline and answers before discarding (an unbounded `read_until` buffered whatever a client streamed and held the reply hostage) | fixed |
| R1 | `FillSlot` leaves detached sounds alone (a video fill doubled the picture, an audio fill deleted it); detach-then-fill regression test | fixed + test |
| R2 | `Package::resolve` holds every value to its parameter's own range and recovers non-finite to the default (the clamp `replacing` already kept for carried-over knobs), covering constants, keyed rides, audio chains and transitions | fixed + test |
| R3 | `decode_wav` refuses a fmt chunk whose bit depth it cannot scale (0 or >32 bits panicked debug builds and produced garbage scaling in release) | fixed |
| G1 | The lane waveform reads peaks in source seconds (`* clip.speed`), and the wave cache keys on speed | fixed |
| G2 | Mute writes the `muted` flag, not a volume constant a keyed clip ignores | fixed |
| G3 | `apply_within` flushes the pending inspector commit before taking the echo (a paste inside the 120 ms window dropped a released knob's edit) | fixed |
| G4 | The monitor's quality map clears on project open (every project's founding timeline is "TL1") | fixed |
| D1 | The forged-citation gate reads the reply's real `signal` key (reading `name` answered nothing, so the gate never fired) and refuses unanswered citations including the nothing-measured case; mocks re-pinned to the real shape | fixed + self-test |
| D2 | The watcher re-reads the bin after each run (it directed its own imports - the repaired take, the bed, the SFX - a second time) and records unexpected failures instead of dying | fixed |
| D3 | The kinetic-captions fallback unwraps `track_add`'s `createdId` (the reply dict always failed the branch) | fixed |
| D4 | The transcript is re-read onto the sped clip's timeline once, after the transcribe record, so captions, the planner's gaps, the duck and VERIFY-03 all work in the export's timebase; self-test assertions re-pinned | fixed + self-test |
| D5 | `slot_order` is rebuilt from the plan (a resumed run mixing reused and fresh slots crossed the transition/keyframe/removal index onto the wrong clip) | fixed |
| D6 | The bed's duck returns to unity at the last word's end, not at `at: 1.0` of a 180 s bed (the tail stayed mostly ducked); self-test pins `at < 1.0` | fixed + self-test |
| D7 | A graphic revision without a lane of its own reuses the old graphic's lane, read from the timeline before removal | fixed |
| D8 | A B-roll segment without numeric start/end is refused by name before the plan gate, not by a KeyError out of the watcher | fixed |
| I1 | `install_model` places tts bundles by the archive's own stem (`sherpa-onnx-pocket-...`, the engine's `POCKET_ID`; the row-id path meant Pocket TTS never landed and re-downloaded every rerun) and counts any `.onnx` | fixed |
| I2 | Chatterbox graphs land under `onnx/` where the engine's FILES table reads them | fixed |
| I3 | `fetch` sends the token to the fork's own release and raw URLs (models, manifests, indexes and fonts; a private fork refused them anonymously) | fixed |
| I4 | `scripts/ci/fetch.sh` aborts a stalled body (`--speed-limit/--speed-time`, curl exit 28, the retry's own case) | fixed |
| I5 | The nix link check picks the binary that exists and fails on ldd's own error (a missing binary passed vacuously) | fixed |
| I6 | `scripts/funcut-env.sh` no longer `set -euo pipefail`s the sourcing shell | fixed |
| I7 | The models workflow records digests even when a later fetch in the batch failed | fixed |
