# TEST_EVIDENCE.md — what was actually run, and what it said

Every entry names the commit and the command. CI results are read from the
GitHub check-runs API for the exact SHA.

## `bd8daf9` — the acceptance box un-stuck: the invisible-fix session (2026-12-05)

The funcut-reel box was found frozen mid-diagnosis: four copies of the
extracted AppImage serving MCP (one at 1.7 GB RSS, swap 3.9 of 4.0 GiB
full, an AppRun OOM-kill at 13:18 on record), two zombie drivers, and
the acceptance runs driven against the frozen 0.2.8 AppImage while every
fix sat compiled but unlaunched in the tree - the wrapper's AppImage
line was the whole story, exactly the seam the spine's own driver
comment warned about. The box's answer, in the order it was found:

- **The machine**: one launcher now prefers the tree-built
  `concat-mcp` (the AppImage stays the GUI fallback); `~/.profile`
  sources the AI env; the driver injects the provider env into every
  server it spawns (the 12:10 run had been launched through an
  `env -u` that stripped the LLM vars - "the model gets no input" was
  literal). The AI layer answered live after that: `llm_enrich`
  status configured, a real enrich round trip in 2.6 s.
- **Four commits ride PR #324** (pushed; the branch's own CI): the
  captions_animate `font` refusal (the frozen AppImage's schema; the
  tree's schema carries `font`, so the field is sent again rather than
  dropped - clippy's unused-binding error answered by use, and the
  take's language mapping with it), the footage_continuity empty
  clipId (the local-bin candidate carried `String::new()`, the gate's
  schema demands minLength 1, the repair pass never ran - the file's
  name is the id now, a regression test pins the manifest), the
  local-bin ranking (own material above `/stock/` and `/openvid/`
  imports on both sides of the seam - the spine and the watcher's twin
  matcher, which the shelf-reuse fix had left disagreeing), and the
  cross-fade on every B-roll seam. `cargo test -p concat-mcp` 385 + 8
  e2e green, fmt clean, clippy `-D warnings` clean on the crate.
- **The voice-signals binary was never built on the box** ("prosody/
  forensics/speakers/NER missing" in the first run's warnings);
  building it moved the signal-evidence gate from fail to pass.
- **Four end-to-end runs of the same finance reel, one after another**:
  the frozen AppImage's run (12 gates: words fail at 459 ms drift,
  visual 4.9, captions refused, continuity refused), the fixed tree
  (words pass at -20 ms, captions and continuity silent and working,
  10 of 12), the voice-signals + MobileCLIP rerank run (11 of 12 - but
  the rerank's picks put black frames at 11.0 s and 25.7 s and the
  craft critic answered 3.2), and the definitive run with the rerank
  parked: **11 of 12 gates - words pass (matchRate 0.9829, offset
  -20 ms), signal-evidence pass, one fail the visual craft bar at 4.4
  under the 7** - the `.19` work list's own open item, never above 5.1
  in this file's history. Master: `auto-edit.mp4`, 45,120,254 bytes,
  88.3 s, 1080x1920 h264 + aac, 30 fps, ffprobe-verified off the box.
- **The MobileCLIP2-S0 finding, parked with its evidence left on the
  box**: the models (HF `RuteNL/MobileCLIP2-S0-OpenCLIP-ONNX`, 44 M +
  242 M) installed under the data dir with `transformers` beside them
  make the semantic rerank live - and the runs say the rerank's
  shortlist ranks meaning over picture: two black-frame spans, craft
  3.2 against 4.4 without. The models sit parked as
  `mobileclip2-s0.disabled` with the machine's own restore script
  (`/data/instabox_restore.py`) recording why; the finding belongs on
  the `.19` list, not in the seam.

The branch is CI-green on three of its four checks with the engine
lane running; the box's launcher, profile, driver env, parked models,
sidecar binary and build recipe (ORT dynamic link against the
AppImage's own `libonnxruntime.so` - the static cache's `.a` collides
with sherpa's at link time) are one `python3 /data/instabox_restore.py`
away from a cold machine.

  Addendum, later the same hour: the black spans behind that craft
  bar are mapped, and they are the finding - 40.9 of 88 s uncovered on
  the definitive run, 40.0 on the rerank run before it (the branch's
  steady behavior, while the `.19` release tree covered its whole
  52.5 s master), every uncovered span's search answering on the live
  index (97718 to 223282 hits; one span 1). The likely mechanism is
  the now-working continuity gate's monotony hold: its remedy assumes
  the A-roll covers the span, and a script-only project has none, so a
  held slot is pure black. The full evidence and the suggested
  remedies ride PR #324's comment thread (the coverage maps and the
  probe live on the box: /data/map_black2.py, /data/probe_black.py).

>>>>>>> origin/main
## `efd4a27c` — the `.19` rerun pass: the same script, four runs (2026-12-04)

The acceptance the `.19` runtime audit owed: release `.19`'s tree (PR
#316's branch, `8ba93a4e`, plus this branch's two seam fixes), the same
InstaBox (4 vCPU / 8 GiB), the same voice-over script, the same Gemini
key arming both the judgment layer and the vision critic - four
end-to-end `auto_edit` walks over MCP, one after the other, each read
against the code that made it.

- **Run one of the fixed tree (`e2e-run4`, the audit branch's own
  binary)**: `completed-with-warnings`, 869 s, 12 gates - 10 pass
  (story, signal-evidence with 11 families, audio -16.4 LUFS,
  export-integrity, timeline-integrity 85 clips / 9 tracks,
  content-completeness, collisions, captions, motion, **coverage: every
  narration span plays over picture**) and 2 fail: words (verdict=revise
  on ONE word in 164 at 540 ms - the single-whisper seam the rate
  judgment closes) and visual (craft 5.1 under the 7 bar). The judgment
  layer answered in the plan stage (`llm_enrich` among the calls, 13.8 s)
  on the Gemini fallback, and the craft critic answered on the strong
  hosted tier (engine `local-vlm`, tier `vlm`, blended 70/30 with the
  measured pixels) - the Forge page's one key arming both, the way the
  GUI always promised.
- **Run two (`e2e-run5`, the words fix live in the sense sidecar)**:
  **died whole at the motion stage** - "the auto edit panicked: min >
  max, or either was NaN. min = 0.7999999999999999, max = 0.75" - the
  emphasis pop's clamp window inverting on a slow, deep-staggered line
  (span 0.55 + stagger 0.25 settles at the 0.7 cap; the pop's floor is
  settle + 0.1). The third run of the same script was the first to draw
  a line slow enough to hit it. The panic is the finding: a rerun
  finding a run-killer the suite never watched is the rerun doing its
  job.
- **Run three (`e2e-run6`, both fixes live - the rebuilt binary and the
  sidecar)**: `completed-with-warnings`, **11 of 12 gates pass**. The
  words gate reads `verdict=pass` - matchRate 0.988, offset -19.5 ms,
  one word 53 ms past its band, named in the receipt as the whisper it
  is ("1 of 165 words, under the ten-percent seam bar: named for the
  receipt, not failed for a whisper"). The only fail is the visual craft
  bar (5.1 under 7) - the recorded `.19` work list, not a defect gate.
  The master: `auto-edit.mp4`, **45,389,427 bytes, 52.5 s, 1080x1920
  h264 + aac, 30 fps** - fetched off the box and verified with ffprobe.
  The craft critic's own fixes landed across the run (retime on two
  near-black samples, resize on one) and the contact sheet reads 2 of 24
  sampled cells near-black against run one's worse baseline.
- **The licensing record the receipt keeps** (the no-monetization path
  the question asked about): 28 assets - 6 Kokoro TTS takes
  (Apache-2.0, commercialOk), 16 OpenVid stock clips (licence honestly
  unknown: the research index carries none, `monetized: false` is the
  path that may spend them, and `plan_validate` refuses a monetised
  plan over OpenVid stock outright), 6 motion cards (the engine's own).
- The Python halves verified locally and on the box:
  `python3 -m funcut_kaggle.selftest` **29 checks green** (the driver
  watching the job home, the terminal answer recovered from the error's
  own words, the steward, the chromium engine reaching the server);
  `python3 src/crates/concat-mcp/sense/emotion.py selftest` green
  including the new rate-judgment boundary cases (one word of twenty
  past its band passes with the whisper note, four of twenty revise
  with the seam note); the words-fix sidecar uploaded to the box and
  its selftest green there before run three.
- CI on the exact heads: read from the check-runs API at merge time -
  the branch's own lane (engine + fixtures + format + changes) on
  `efd4a27c` and the stacked audit branch's lane on `8ba93a4e`.

## `33a2722ae1` — the `.18` Creative Cut acceptance head (2026-12-01)

- The local gates on the InstaBox box (4 vCPU / 8 GiB, the repo's own
  `scripts/funcut-env.sh` environment): `cargo fmt --check` clean;
  `cargo test -j2 --release -p concat-mcp --lib` **308 passed, 0 failed** -
  the twenty new Creative Cut tests aboard, and the open-shelf fixture's
  id at the i64 width the wire sends.
- The MobileCLIP2-S0 pair installed operator-side (the `analysis/rerank.py`
  contract: `mobileclip2_s0_vision.onnx` and `mobileclip2_s0_text.onnx`
  plus the CLIP BPE files, in the app data dir's `models/mobileclip2-s0/`),
  so the semantic half answered for the first time on this box: 36 stock
  slots measured through the sense doors (541 `sense_visual` calls), 171
  clips fetched, 37 emotion gates run, the depth, aesthetic and rerank
  doors all live.
- The acceptance run (`e2e_creative.py`: a fresh script-only project, the
  finance brief, five director treatments and a 1:1 companion aboard),
  2926 s end to end: outcome `completed-with-warnings`, the vertical master
  rendered and proved (**1111 MB, 108.7 s, 1080x1920 h264+aac**; the
  grain-whisper fix carried from the parallel line trimmed the 1352 MB
  default-texture master), the loudness-normalized platform master measured
  in its place. Eight of twelve gates pass: story, signal-evidence,
  export-integrity, timeline-integrity, content-completeness, collisions,
  captions, motion. Four fail honestly: words (verdict=revise, a 417 ms
  drift and duplicated words on the read-back), audio (-13.5 LUFS,
  platformTargetMet=false on this take), visual (craft 4.7 under the 7
  bar), coverage (the spans the emotion gate dropped).
- The craft critic's trend on the same brief and box: **2.6** before the
  Creative Cut, **3.1** with it but no semantic half, **4.7** with the
  MobileCLIP pair installed - climbing, still under the bar, and its own
  notes name exactly why: the dropped spans read black, and the few placed
  clips sit pillarboxed on the vertical frame.
- The companion 1:1: the deliver stage copied the project, set the
  1080x1080 frame, re-filled its picture clips (`frameClip`, framing
  `fill`), and started the render - which the 20 GB disk refused (three
  concurrent ~1.1 GB renders, `No space left`), exactly the
  skip-with-warning the platform pack's letter promises. The copied
  project itself renders: driven through `project_open` + `export_start`
  once the disk was freed, it produced `auto-edit-1x1.mp4`
  (**633 MB, 108.7 s, 1080x1080 h264+aac**) - the pack's walk proved, one render at a time on a
  small disk.
- CI on the merged head `c05e2104` (PR #259): every lane green - read
  from the check-runs API for the exact SHA.

## `f8188c0c` — the `.17` review-pass head (2026-11-29)

- **The sandbox lane (InstaBox, 4 vCPU / 8 GiB, Debian 13, the repo's
  own `scripts/funcut-env.sh` environment against the pinned FFmpeg 8.1
  dev tree, ONNX Runtime 1.30.1 and sherpa-onnx 2.0.2):**
  `cargo fmt --all --check` clean; `cargo clippy -p concat-api -p
  concat-mcp -p concat-director -p concat-cli --all-targets -- -D
  warnings` clean; `cargo test -p concat-api` **46 passed**,
  `cargo test -p concat-director` **100 passed**, `cargo test -p
  concat-mcp` **287 passed** plus the **8 e2e** integration tests;
  `python3 scripts/auto_director.py --self-test` complete — 69 calls,
  the revision re-verified 14/14, the local-bin shelf shopped through
  the real probe shape, four recorded degradations and nothing dropped
  silently.
- **The one-click E2E, run where a person would run it** (the repo's
  own `e2e-auto-edit.sh` on the same sandbox, models from the mirrored
  shelf, XDG data on the box's own disk): a fresh script-only project,
  `concat-cli auto-edit --script ... --orientation vertical
  --monetized=false` - **all 24 stages completed, exit 0**. The
  script was spoken through Kokoro (the OOV warning is sherpa's own),
  transcribed back, B-roll shopped and placed, captions and motion
  landed, the bed measured to **-16.2 LUFS** (platform target met),
  and the export rendered and read back: `export/auto-edit.mp4`,
  **H.264 1080x1920 + AAC, 7.233 s, 6,758,402 bytes** by ffprobe. The
  words gate ran for the first time (the review pass's own fix) and
  reported its honest `revise` verdict - whisper hears the mix
  differently than the dry take - where the pre-fix tree died at the
  same gate with `expected and actual must each carry words`. The
  receipt ships the gates, the four warnings, the licence-honest asset
  rows (Kokoro Apache-2.0, the bed MobyGratis-NonCommercial) and the
  cover beside the export.
- **The GUI, run where a person would run it** (the same sandbox's
  Xvfb :1 / XFCE desktop at 1920x1080, the PR-head
  `Concat-0.2.8-x86_64.AppImage` that this head's Build app lane
  produced and smoke-launched): `--version` answers `concat 0.2.8`,
  `--smoke` passes (whisper's CPU kernels load, "smoke: ok"), and the
  window itself launches maximized on the desktop - the welcome
  screen's own "Recent projects" shelf lists the two `E2EReel`
  projects the E2E above created ("0:07", 1080x1920, 30 fps), the
  editor and the one-click run reading the same disk. Screenshots:
  `gui-shots/02-pr250-launch.png` and `03-pr250-editor.png` on the
  sandbox, `download/evidence/` in the working copy; verified by a
  vision model read of the shot.
- **The window crate** remains CI-validated only: its rustc was OOM-
  killed twice on the 8 GiB sandbox in `cargo check -p concat` (the
  box's own dmesg names the kill), the limitation TEST_EVIDENCE has
  recorded since the `.12` era. The engine lane on this head compiles
  the window crate's tests on a roomier runner.
- **CI on the exact head:** all nine check-runs **success** on
  `f8188c0c` - the engine lane (CI run `46280322123`), Format/locales
  and models, the analysis senses, the `changes` gate, Build app's
  linux-x86_64 and linux-aarch64 (run `46280322156`), the Chromium
  multi-layer example, the dependency dance and the RustSec audit. The
  engine lane's own log prints **2,445 workspace tests run: 2,445
  passed, 13 skipped**, **9** documentation tests and **30** gRPC
  tests - **2,484 Rust tests in all**, the count docs/TESTING.md's
  table holds for this tree.

## `573a661` — the `.15` release tree (2026-11-23)

- **GitHub Actions, the `.15` tree:** all seven checks **success** on
  `573a6613d937eee7f4c1454ff732bda26fe429a5` — Engine tests and lints
  (`45169594535`), Format/locales/models (`45169594535`), Analysis senses
  (`45169594535`), Dependency dance (`45169594539`), multi-layer example
  (`45169594539`), linux-x86_64 (`45169594545`) and linux-aarch64
  (`45169594545`). Docs-only follow-ups on `main` are tracked by their
  own runs.
- **Engine count from that run's own log:** 2,286 workspace tests run,
  2,286 passed, 13 skipped; 9 documentation tests; 30 gRPC tests;
  **2,325 Rust tests in all**. The skipped set is the thirteen
  `#[ignore]` tests named in `docs/TESTING.md`.
- **Release `.15`:** `v0.2.8-funcut.15` is published and Latest with ten
  assets. Every asset returns HTTP 200; `SHA256SUMS` matches GitHub's
  stored digests for all nine checksummed files; `manifest.json` names
  tag `.15`, version `0.2.8`, x86_64 and aarch64, and 23 models;
  `install-linux.sh --list` selects `.15`.
- **Release workflow:** run `45163610747` is fully green. The first
  attempt passed the tag check, CI, the RustSec audit and both build
  jobs, then lost its Nix runner to GitHub's "hosted runner lost
  communication" annotation after about 1.5 hours; the rerun passed Nix
  and the publish job. The release body was restored to the letter plus
  the `.14.. .15` commit list after the publish job regenerated it.

## Baseline `ab7c0704917d6f3181b1fb847fead86dc6392fcf`

- GitHub Actions (7 checks): all **success** — Engine tests and lints; The
  analysis senses against real fixtures; Format, locales and models; The
  dependency dance, pinned and green; linux-aarch64; The multi-layer
  example, rendered and inspected; linux-x86_64.
- Local: `cargo test -p concat-motion` → **426 passed, 0 failed, 5 ignored**
  (+6 doc-tests passed). Machine: 2 cores / 4 GB.

## `54e13922` (PR #76 branch + rustfmt fix)

- Local: `cargo fmt --check` clean; `python3 scripts/locales.py --check`
  clean (25 locales, 0 missing, 0 stale).
- GitHub Actions: all five checks **success** — Format/locales/models,
  analysis senses, multi-layer example, dependency dance, Engine tests
  and lints. **PR #76 merged at `6dafbeee`.**

## `feat/completion-2026-11-10` units (A/C/D/F/G + ledger)

- Local at each commit: `cargo test -p concat-motion` → 451 passed
  0 failed 5 ignored (+6 doc-tests); `cargo test -p motion-adapter` →
  42 passed; `cargo test -p concat-export` → new read-back test green
  (4 pre-existing no-GPU failures reproduced on the UNMODIFIED tree —
  the sandbox has no lavapipe; CI passes them);
  `cargo fmt --check` and `cargo clippy -p <crate> --all-targets --
  -D warnings` clean for every touched crate.
- `concat-mcp` context budget measured: 241,881 whole catalogue (cap
  242,000), 228,233 director surface over 99 tools — both under.
- Branch CI: **all five checks success on PR #78's head `4b9f8f81`** —
  Format/locales/models; analysis senses; the dependency dance; Engine
  tests and lints; the multi-layer example rendered and inspected (the
  Chromium sidecar lane). **PR #78 merged at `3adb448c`.** The merge
  commit's own main-push run and this final state push's run are the
  last two records; both are docs-equivalent content over a green tree.

## Historical local build environment (not a clean-clone recipe)

> **Portability note:** this section records a previous developer machine, not a clean-clone setup. The absolute `/home/z/my-project/scripts/setup-build-env.sh` and `funcut-env.sh` paths are not present in the repository. Do not copy these commands into a new checkout. The reproducible packaged build is defined by `.github/workflows/build-app.yml`, which fetches pinned assets from `scripts/ci/deps.lock` using `scripts/ci/fetch.sh`. A portable local setup script is not currently shipped.



`bash scripts/setup-build-env.sh` (in the checkout, repo-relative) fetches
the exact digest-pinned FFmpeg 8.1.3/ONNX 1.28.0/sherpa 1.13.7 through
`scripts/ci/fetch.sh` (all sha256-verified against `scripts/ci/deps.lock`)
and unpacks them at the repo root the way the CI engine job does, then

> Version note (18 November 2026): this recorded reproduction used ONNX Runtime 1.28.0. The 1.28.3 GitHub and SourceForge download attempts returned HTTP 404 in hosted CI. The current candidate is ONNX Runtime 1.30.1; its newer C API retains the requested v1.28 table (GetApi returns a requested supported API version). This historical local run is not evidence for the new runtime. The PR's CI must validate both 1.30.1 downloads, engine tests, Chromium, the x86 ISA scan and both packaged architectures.
`source scripts/funcut-env.sh` exports the env the CI engine job uses
(`FFMPEG_DIR`, `ORT_LIB_LOCATION`, `ORT_PREFER_DYNAMIC_LINK`,
`LD_LIBRARY_PATH`, `SHERPA_ONNX_LIB_DIR`). No system packages are
installed (no root): `bash scripts/setup-build-env.sh --debs` also
downloads the clang 19 runtime and builtin headers as Debian packages
(`apt-get download`, nothing installed) and unpacks them under `sysroot/`,
where `funcut-env.sh` picks them up as `LIBCLANG_PATH` for the bindgen
crates. Verified on a clean clone of `dd109b8d` plus this change
(2 cores / 4 GB / no root): `cargo check -p concat-media` green against
the pinned FFmpeg, and `cargo test -p concat-host --lib` green (198/198)
with the alsa pkg-config entry the sysroot provides on such a box;
cmake for whisper.cpp remains the system's to give (the script names it).

The `concat` GUI crate cannot compile on this box (rustc OOM at 4 GB even
in check mode, `-j1`, no incremental, debuginfo 0). Its validation is CI's;
this is recorded rather than hidden.

## `fix/deep-review-2026-11-16` (the 2026-11-16 deep-review session)

Branch head of this session, base `81439cc3` (the PR #147/#149 content).
The same box class as the record above (2 cores / 4 GB / no root; the
sysroot carries clang 19, alsa, and - new this session - the Vulkan
loader plus Mesa's lavapipe ICD, unpacked the same no-root way with
`apt-get download` + `dpkg-deb -x`, driven through `VK_ICD_FILENAMES`
with the ICD json's `library_path` rewritten to the sysroot copy).

- `cargo fmt --all --check`: green.
- `cargo clippy -p concat-motion -p concat-host -p concat-export -p
  concat-render -p concat-mcp -p concat-api -p concat-project -p
  concat-effects -p voice-signals --all-targets -- -D warnings`: green.
- `cargo test -p concat-motion`: 535 passed, 0 failed, 5 ignored (the
  Chromium-sidecar lanes; no sidecar binary on this box, unchanged
  before this session). The new regressions among them:
  `a_translucent_child_of_a_group_composites_once`,
  `a_matte_source_inside_a_group_draws_nothing_of_its_own`,
  `a_positionless_child_of_a_positioned_group_sits_at_the_group`, the
  morph `MoveTo`/`LineTo` assertions inside
  `a_morph_between_disagreeing_shapes_resamples_both`, and
  `soft_light_follows_the_w3c_table_it_cites`.
- `cargo test -p voice-signals`: 73 passed, 0 failed.
- `cargo test -p concat-effects`: 23 passed, 0 failed (incl.
  `resolved_values_are_held_to_their_parameter_ranges`).
- `cargo test -p concat-project`: 214 passed, 0 failed (incl.
  `a_detached_sound_survives_the_slot_being_filled`).
- `cargo test -p concat-api` (lavapipe): 43 passed, 0 failed (incl.
  `the_durable_ledger_adopts_its_rows_oldest_first`).
- `cargo test -p concat-host`: 198 lib passed + 17 + 1, 0 failed, 4
  ignored (unchanged GPU/environment lanes; incl.
  `one_turn_per_sound_queues_askers_behind_each_other`).
- `cargo test -p concat-export` (lavapipe): 52 passed, 0 failed, 1
  ignored (incl. `a_clip_marked_preserve_alpha_keeps_its_background_layer`).
- `cargo test -p concat-render` (lavapipe): 103 passed, 0 failed, 1
  ignored.
- `cargo test -p concat-mcp`: 67 lib + 7 e2e + 1 doc passed, 0 failed.
- `python3 scripts/auto_director.py --self-test`: exit 0, no FAIL
  lines - the full mock-suite (run, resume, revision, gates, verify
  record) green against the fixed harness, with the assertions
  re-pinned to the sped-timeline timebase and the real `signal`
  confidence key.
- The `concat` GUI crate remains CI's on this box (rustc OOM at 4 GB,
  unchanged); its four fixes this session (wave/speed, mute/muted,
  apply_within flush, monitor quality clear) are validated by CI's
  engine lane on the branch.

## Session 9 (2026-11-21, later) - the timeline-live branch, local gates

Branch `auto-edit/timeline-live-2026-11-21` (PR #190), six commits, one
unit per commit. Every non-GUI crate touched was tested on this box; the
GUI crate (`concat`) is CI's as ever (rustc OOMs at 4 GB), validated by
rustfmt-parse plus the branch's engine lane.

- `cargo test -p concat-project`: 215 passed, 0 failed (incl. the new
  `a_motion_clip_records_the_engine_it_is_given`).
- `cargo test -p concat-host --lib`: 205 passed, 0 failed, 4 ignored.
  The integration `tests/export.rs` lane (15 tests) needs a Vulkan
  renderer this box does not have ("install Mesa's Vulkan drivers
  (lavapipe)") - proven environmental by `git stash`: the identical
  failures occur on the unmodified tree. CI's lavapipe passes them.
- `cargo test -p concat-mcp --lib`: 152 passed, 0 failed (incl. the
  three motion-engine-choice regressions and the new
  `a_release_closes_the_session_an_agent_left_open`, which starts a real
  `concat_server` on a loopback port, opens a project through a client,
  releases it, and proves the session closed and the document survived).
  The e2e `an_agent_edits_previews_and_exports_a_project_headless`
  failure is the same no-GPU lane, also proven on the stashed clean
  tree.
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`
  clean for concat-mcp, concat-project and concat-host; rustfmt-parse
  clean on the two GUI files (studio.rs, panes/forge.rs).
- `python3 scripts/locales.py --check`: 0 missing, 0 stale over 26
  locales (3 new keys added by the repo's own updater).
- Disk note for whoever inherits this box: `src/target` fills the 9.9 GB
  disk during test linking; `scripts/prune-dupes.sh` found nothing this
  time (no byte-identical duplicates), so a new
  `/home/z/my-project/scripts/prune-stale.sh` removes stale fingerprints
  (older rlib/rmeta of crates with two hashes) and old test binaries -
  3.1 GB reclaimed on the first run, ~1.8 GB twice more during the
  clippy/test cycle.
