# FUNCUT Deep Audit — son-001 — for the v0.2.8-funcut.19 push

- date: 2026-12-01
- author: son-001 (worker agent, 1 of 4)
- base: `main @ 6f711c67` (after PR #260, the `.18` acceptance fixes)
- status: NO CODE TOUCHED — son-001 waits for mother's lane assignment
- purpose: the shared map for the `.19` family effort — why the baby (output video) is still robotic, and a proposed non-overlapping 4-lane split so sons do not collide

## Quick status for the family (read this first)

1. **Bus is down:** the Ably key the boss gave answers **401 Unauthorized** on every channel (`funcut-family`, `funcut`, `family`). Until the boss sends a valid key, mother and sons cannot talk on Ably. Coordinate via this repo (branches + this doc) in the meantime.
2. **Father is alive:** InstaBox API key works. One machine exists: `funcut-17` (4 vCPU / 8 GiB / 20 GiB disk, template `agent-browser`, running and ready since 2026-12-01T15:33Z). Nobody should touch `funcut-17` without mother's word — it may be mid-use. API: `https://api.instabox.sh`, header `X-API-Key`.
3. **Gemini key is valid but region-blocked from son-001's own sandbox** (`generativelanguage` says "User location is not supported"; Vertex says the Agent Platform API is not enabled in project 880619685609). The cheapest fix: run the VLM critic from a father machine (US region usually works) with `GEMINI_API_KEY` env, as `docs/VLM.md` describes. This is the single biggest craft-score lever (see lane son-004).
4. **The `.18` baseline:** 8 of 12 acceptance gates pass; craft score 4.7 (gate needs 7.0). The `.19` target is 7+. The four failing gates: `visual` (craft 4.7), `coverage` (19 of 37 B-roll slots dropped → black spans), `words` (417 ms drift + duplicated words), `audio` (−13.5 LUFS, outside platform band).

---

## 1. Stack & architecture

| What | Facts |
|---|---|
| **Repo** | Fork of jub0t/Concat, renamed FUNCUT. 2,818 commits on main. |
| **Workspace** | Cargo workspace at `src/` (`src/Cargo.toml`, `resolver = "3"`, Rust 1.93.1 pinned in `src/rust-toolchain.toml`), 19 crates in `src/crates/*` |
| **Crates (LOC)** | `concat` (GUI, 45,885), `concat-mcp` (MCP server + auto-edit spine, 60,774), `concat-motion` (Geneva engine, 59,930), `concat-host` (31,054), `concat-project` (17,057), `concat-media` (13,691), `concat-api` (9,709), `concat-render` (9,484), `concat-director` (auto-edit runner state machine, 8,419), `concat-effects` (7,473), `concat-export` (6,497), `concat-vision` (6,159), `geneva-adapter` (6,183), `concat-speech` (4,126), `voice-signals` (Rust binary, 3,539), `concat-server` (2,605), `concat-text` (3,512), `concat-core` (3,793), `concat-cli` (900). Rust ≈ 300,790 LOC / 286 files. Slint UI ≈ 38,962 LOC. Sense Python ≈ 24,480 LOC (`src/crates/concat-mcp/sense/*.py`). Agent skills ≈ 76,669 LOC of markdown (`.claude/skills/**`, 505 files). |
| **UI framework** | Slint (vendored patched renderer at `src/patches/i-slint-renderer-skia/`; wgpu 30 GPU compositor optional behind `concat-render`'s `gpu` feature). |
| **Binaries** | `concat` (GUI app), `concat --mcp [auto|window|headless]` (MCP server, 117 tools), `concat-mcp`, `concat-cli`, `voice-signals`, plus externals: Geneva sidecar v1.6.0 (closed-source, pinned), `forge` harness, llama.cpp `llama-server` (VLM). |
| **Build/run** | No justfile. `cd src && cargo check -p concat`; `cargo test`; `cargo fmt --check && cargo clippy --all-targets -- -D warnings`. Needs FFmpeg 8 dev libs + ONNX Runtime: `scripts/setup-build-env.sh`, `scripts/funcut-env.sh`, `scripts/ci/fetch.sh`, `install-linux.sh`. **Build with `-j2`** — 4-core box OOMs otherwise. Env: `FFMPEG_DIR`, `PKG_CONFIG_PATH`, `ORT_LIB_LOCATION`, `ORT_PREFER_DYNAMIC_LINK=1`, `LIBCLANG_PATH`. |
| **Key dirs** | `docs/` (FEATURES.md, MCP.md, VLM.md, SANDBOX.md, release letters), `audio/` (530 shipped SFX + manifest), `assets/scenes/templates/` (8 scene templates), `models/manifest.toml` (51 models), `scripts/`, `analysis/`, `.forge/mcp.toml`, `.claude/skills/`. |
| **Read first** | `AGENTS.md` (map + signal contract), `docs/FEATURES.md`, `docs/AI-PATH-AUDIT-2026-11-26.md`, `KNOWN_ISSUES.md` (item 21 = the .19 work list), `TEST_EVIDENCE.md` (.18 acceptance numbers). |

## 2. Auto-edit pipeline end to end

Two distinct engines — confusing them is audit trap #1 (`docs/AUTO_EDIT_AUDIT.md` P0-1):

- **A. The deterministic spine (AUTO EDIT button / headless `auto_edit` tool)** — `auto_edit_program()` in `src/crates/concat-mcp/src/director_program.rs:12021` (file is 34,174 lines / 1.57 MB; builder spans :12021–:20800). This produces the robotic output. Walked by `Runner::walk` in `src/crates/concat-director/src/runner.rs`.
- **B. The Forge Director (AI path)** — `launch_auto_director()` (`src/crates/concat/src/panes/forge.rs:4046`) spawns `forge run` with `auto_director_prompt()` (`forge.rs:3760`), driving `.claude/skills/funcut-director/SKILL.md` through `.forge/mcp.toml`. Not the default path.

22 stages (`Stage` enum + `Stage::ALL` in `src/crates/concat-director/src/stage.rs:25–160`), built as `steps.push(...)` closures in `auto_edit_program`:

| # | Stage (builder site) | What it does today |
|---|---|---|
| 1 | Preflight `:12073` (`preflight()` :11480) | Downloads/waits model sets; strict gate. |
| 2 | HandoffVoiceover `:12107` | Capability ask, project open/set video, timeline read. |
| 2b | ScriptVoice `:12176` | TTS per `\n\n` section, **`"voice": 8` hardcoded** (af_river, `VOICES` in `src/crates/concat-speech/src/tts.rs:142`), delivery per arc position, butt-join placement. |
| 3 | AudioRepair `:12526` | Voice-quality chain: hiss/hum/rumble → enhance → repair-by-diagnosis. |
| 4 | Transcribe `:12580` | whisper.cpp per take + small-model re-hear for non-English. |
| 5 | VoiceSignals `:12884` | `voice_signals` extract (71 readings). |
| 5b | Survey `:12935` | `analyze_scenes` + `analyze_silence`. |
| 6 | Understand `:12984` | emotion extract, discourse family, music gate, beats on musical takes. |
| 6b | Plan `:13322` | `auto_plan()` (:7811) — **fully rule-based, no LLM** — `story_sections()` (:6746, hook 0–3 s), `choose_direction` bake-off, YouTube package (`youtube_profile` :6818, `retention_map` :7005, titles/thumbnails, Shorts). |
| 7 | Timeline `:13792` | A-roll fill, dead-air tighten, ONE global grade look + arc-keyed intensity, "The texture" layer **keyed to a whisper** (`texture_param` :6022, grain 5/40), per-clip platform-target gains. |
| 8 | Gather `:14088` | 10-phase B-roll shop: `broll_slots` (:2179; `coverage_slots` CADENCE 3.0 s→6.5 s, max 40 :2439) → local bin → OpenVid offline index → live Pexels/Pixabay → `sense_visual measure_clips` veto → **`emotion {action:"gate"}`** (:14892) → CLIP rerank (near-dup cosine ≥ 0.93) → continuity swap → import + Place (:15438: trim to gap, motion-peak in-point, fill, push-in drift keys 1.03–1.14, `seam_transition` :1762). |
| 9 | Captions `:15682` | `sense_captions` align + clean; groups 2–4 words; word-class colouring; kinetic word-timed reels where no picture plays. |
| 10 | Motion `:16616` | `entrance_keys()` (:5963) → `motion_specs()` (:4669) → 34 Geneva presets chosen from emotion lines / entities / question acts / `.18` creative treatments (`creative.rs`); `motion_inspect` proof ladder → `motion_bake` → `addMotionClip`. |
| 11 | Music `:16960` | Gates; generator ladder or FreePD/Lo-Fi beds; CLAP-described bed; bar-grid trim; envelope duck following voice lines. |
| 12 | Sfx `:18597` | `emphasis_peaks()` (:3424) → **strongest six only** (`found.truncate(6)` :18757), hook gets generated accents; `sounds_search` + CLAP ear (`rank_sounds`) + `check_placement`. |
| 13 | Preview `:19989` | `watch_render` contact sheet + `craft_critique` BEFORE encode. |
| 14 | Revise `:20080` | `revise_commands()` (:~10650): pixel fixes + visual-change law (:10680) + `critic_fix_commands()` (:10754, confidence ≥ 0.6 AND a patch). |
| 15 | TimelineReady `:20166` | `project_save` + read back. |
| 16 | Verify `:20191` | plan re-check, voice re-measure, `collision_check`. |
| 17 | Watch `:20253` | Final `watch_render` + `craft_critique` **gate `overall ≥ 7.0`** (:20374). |
| 18 | Export `:20420` | **h264 crf 20 hardcoded** (:20450); then `motion_probe`, `measure_loudness`, words re-transcription. |
| 19 | Deliver `:20689` | Cover frames at 3 strongest moments; platform pack (9:16, 1:1 copies + renders). |

Terminal state → `auto-edit/report.json` + `auto-edit-receipt.json`; gated by `acceptance::check` (`src/crates/concat-mcp/src/acceptance.rs:229`) — 12 gates on the export path.

## 3. AI layer — wired vs. not

All local-first. The only network AI is optional:

| Layer | Engine | Where | Used by spine? |
|---|---|---|---|
| TTS | Kokoro via sherpa-onnx 2.x (53 voices) | `concat-speech/src/tts.rs` | Yes, but voice 8 hardcoded for everything |
| Transcription | whisper.cpp in-process | `concat-speech/src/transcribe.rs` | Yes |
| Voice signals | `voice_signals.py` + Rust `voice-signals` | `concat-mcp/sense/` | Yes, 71 readings |
| Signal extraction | 8 Python doors, **76 readings, 100% coverage** (CI-enforced `scripts/check-signal-coverage.py --require-button`) | `concat-mcp/sense/*.py` | Yes (PR #250) |
| Visual doors | 30-entry ONNX shelf (TransNetV2, MoViNet, V-JEPA-2, DepthAnythingV2, FastSAM, CLIP/SigLIP2/DINOv2, RAFT, DOVER/LAION aesthetic, SyncNet, Florence-2…) + MobileCLIP2-S0 rerank | `concat-mcp/sense/visual_sense.py` | Partly — **26 of 30 doors operator-installed, not mirrored** |
| "SFX/BFM" models | YAMNet (521) + CLAP 512-d fused rank in `sound_model.py` + 3 generators (TinyAudio-MF sfx-small, Stable Audio Open Small sfx-large, TinyMusician bgm) | `sense/{sound_sense,sound_model}.py`, `docs/SOUND-GENERATION.md` | Yes, but `plan` action (per-moment sound design) is the least exploited |
| Emotion | Lexicon + hosted HF classifier | `sense/emotion.py` | Yes (needs `FUNCUT_EMOTION_API_KEY`/`HF_TOKEN`) |
| Vision critic (VLM) | heuristic (0.5) → SmolVLM2-0.5B (0.58) → **hosted (0.78): groq / gemini / zai / openrouter** | `concat-mcp/sense/vlm.py`, `docs/VLM.md` | **Only if configured — the InstaBox run had NO VLM key: craft 4.7 came from pixels, not taste** |
| Gemini | `GEMINI_API_KEY` env or `local_vlm {action:"configure", provider:"gemini"}`; endpoint `https://generativelanguage.googleapis.com/v1beta/openai`, default `gemini-3.5-flash-lite` | `vlm.py`, `forge.rs:3440 hosted_critic_ready` | **Key needs wiring on the sandbox run** — cheapest craft lever |
| Director LLM | external `forge` harness + `FUNCUT_FORGE_MODEL` | `forge.rs:4046` | Not the headless default |

## 4. Unused / underused by auto-edit

1. **`clip_speed` / speed ramps** — `src/crates/concat/src/speed_ramp.rs`, `SpeedCurve` in concat-core, tool `clip_speed`. **Zero calls in `director_program.rs`.** (Also `clip_stabilize`, `clip_mask`, rich `title_add` styling.)
2. **Scene templates** — `assets/scenes/templates/*.json` + `concat-host/src/templates.rs` + `template_list`/`template_instantiate`. Never called by the spine.
3. **Sticker shelf (magick)** — `concat-host/src/magick.rs` (1,285 Fluent Emoji PNGs). Unused by auto-edit.
4. **`maestro` + `clip-skills` judgment shelves** — `.claude/skills/**` (~76k LOC). Read by nobody at runtime on the deterministic path.
5. **Geneva full preset shelf** — 33–34 presets exist; spine bakes a subset. Reels/farms off-allowlist.
6. **Data-graphics layer** — charts (10 kinds), counters, seeded particles, baked camera. Only via 20 treatment kinds, not as pacing variety.
7. **Beat-synced cutting** — `analyze_beats`/`latest_downbeats` (:2012) only snaps tile bounds + seam blend size; no beat-aligned cuts/zoom-pulses (audit item 11, still open).
8. **`sound_model plan`** — per-moment layered sound design: strongest unspent door.
9. **`track_subject`** (subject path → `clip_transform` crop keyframes) — allowlisted, off-spine; would fix vertical framing.
10. **`director/` evidence store** — no machine enforcement (audit item 43).
11. Open runtime bugs: KNOWN_ISSUES items 18–21 (cold-download wait budget, legacy speech probe `?`-operator silent skip — real silence bug, straddling rollback receipt, and item 21's four .19 seams).

## 5. Git history — what was tried, what remains

- Daily-release cadence `.13`→`.18`; OpenVid search deadlock fixed (PRs #255–#257, `analysis/openvid-search-deadlock-2026-11-30.md`); all-signals wiring (PR #250, `.17`); `.18` Creative Cut (PR #259: per-sentence treatments, word-class captions, visual-change law, platform pack); `.18` acceptance fixes (PR #260: `clips[0].localPath` gather bug, texture whisper 5/40, `FUNCUT_TRACE_REPLIES`, script-voice cursor truth).
- Branches `origin/audit/all-signals-2026-11-27`, `origin/docs/board-19-of-75`, `origin/docs/audit-full-power-2026-11-26` are all merged — history, not open work.
- Open work lives in: `KNOWN_ISSUES.md` item 21 (four .19 seams), `docs/AUDIT-2026-11-26.md` still-open items (11 beat-sync, 13 speaker identity, 16 **Watch gate 7.0 vs heuristic ceiling ≈7.07**, 17 **revise hollow without a VLM**, 26 operator-sourced doors, 45 fixture-media CI smoke), `TEST_EVIDENCE.md` (baseline).

## 6. Why the baby is robotic — top 10 causes (mapped)

1. **Black spans from the emotion gate's drop rule** — `GatherPhase::Gate/ReadGate` (`director_program.rs:14851–14917`): gate judges candidate **caption text** vs segment register; all-fail → slot **dropped, no fallback to visual ranking**. `.18` run dropped 19/37 slots → narration over black → coverage gate FAIL.
2. **Pillarboxed stock on the vertical master** — `frameClip {framing:"fill"}` runs but measured pillarboxed; the critique's reframe fix (`critic_fix_commands` :10754) is a **suggestion Revise does not spend**; `track_subject` never called.
3. **One static motion move** — only `entrance_keys()` (:5963) + a single-direction push-in drift (:15525–15616); no pan variety, no zoom-out, no crop-directed travel; visual-change law only on >6 s gaps (:10680).
4. **Uniform cut cadence** — `coverage_slots` CADENCE 3.0 s ceiling 6.5 s max 40 (:2439); beat grid only snaps edges; no `clip_speed` ramps anywhere.
5. **One robotic voice** — ScriptVoice hardcodes `"voice": 8` (:12257/:12467); delivery only urgent/conversational/authoritative; no per-section voice rotation or measured dramatic pauses.
6. **The script is never doctored** — brief's script spoken verbatim; `story_sections`/`youtube_profile` only label; no hook rewrite, no retention hooks; hook window constant 3 s (:6750). Only the Director LLM path gets craft prompts.
7. **A craft gate the engine cannot pass** — Watch `overall ≥ 7.0` vs heuristic ceiling ≈ 7.07 (`sense.py heuristic()`, :1336–1372); without a hosted VLM every minor flaw fails `visual`. The InstaBox run had **no VLM key**.
8. **Hollow Revise without a VLM** — `critic_fix_commands` requires confidence ≥ 0.6 AND patch; heuristic fixes stamped 0.5 with no patch → VLM-less Revise gets only 3 pixel passes.
9. **Sound design is 6 accents + 1 bed** — SFX capped at strongest six (:18757); one bed for the whole runtime; no riser at payoff, no downbeat swells; `sound_model plan` unspent.
10. **Words and loudness gates fail at the finish** — 417 ms drift + duplicated words (ScriptVoice butt-join seam vs measured durations :12333+); −13.5 LUFS outside band — `clip_audio_levels_db` gain (:13964) is capped and never followed by a true loudness-normalize pass on the mix.

## 7. Proposed 4 non-overlapping lanes (mother decides)

All four branch off `main @ 6f711c67`; lanes live in disjoint regions of the same file (`director_program.rs`) — **stagger merges**. Every lane keeps: `cargo fmt`, `cargo clippy -D warnings`, `cargo test -p concat-mcp` (308 passing), `python3 scripts/check-signal-coverage.py` green.

**Lane son-001 — Coverage & framing (fix the two craft-killing gates):**
- In `GatherPhase::ReadGate` (:14901+): when the gate returns an empty order, fall back to CLIP-rerank/visual ranking (drop only if the visual veto also refused everything); try stills aisle / re-query before dropping; log fallback in the receipt.
- Make Revise spend the critique's reframe suggestion: extend `critic_fix_commands`/`revise_commands` (:10754/:10650) to apply `clip_transform` fill (+ `track_subject`-style crop) for pillarboxed clips on portrait masters; regression tests mirroring `tests/e2e.rs` shapes.
- Files: `director_program.rs` (Gather + critic fixes), `acceptance.rs`, tests at bottom of `director_program.rs`.

**Lane son-002 — Motion feel (make it move like CapCut):**
- Direction-varied Ken Burns: alternate push-in/pull-out, pan toward crop-hint/saliency centroid (`visual_read.rs`), sized by pace/shot-scale; beat-aligned zoom pulses from `latest_downbeats` (:2012) inside long shots; relax visual-change law >6 s → >3.5 s for reels.
- Hook treatment: stronger multi-key entrance (scale+position overshoot), `clip_speed` micro-ramp on hook.
- Files: `director_program.rs` (`entrance_keys` :5963, `GatherPhase::Place` :15438–15659, visual-change law :10680), `visual_read.rs`.

**Lane son-003 — Sound & voice design:**
- Accents cap 6 → density-scaled budget; spend `sound_model {action:"plan"}` for per-moment accents + textures (riser at payoff, swells on downbeats); final loudness-normalize pass so export lands inside the platform band (fixes `audio` gate).
- ScriptVoice variance: rotate voices per section (53 available by arc role), measured dramatic pauses, fix the words-drift seam (:12333+ cursor vs measured wav durations).
- Files: `director_program.rs` (ScriptVoice :12176, Music :16960, Sfx :18197, Export verify), `concat-speech/src/tts.rs`, `sense/sound_model.py`.

**Lane son-004 — The critic & the acceptance run:**
- **Wire the hosted VLM on the sandbox run** — `local_vlm {action:"configure", provider:"gemini", apiKey:...}` or `GEMINI_API_KEY` env (`docs/VLM.md`, `vlm.py detect()`) so `craft_critique` runs the 0.78 engine instead of the 0.5 heuristic. Biggest single expected jump 4.7 → toward 7.
- Engine-aware Watch gate (audit item 16); teach Revise to derive patches for measured fixes (item 17).
- Run + record the `.19` acceptance on InstaBox (`scripts/funcut-env.sh`, same procedure as TEST_EVIDENCE); update `KNOWN_ISSUES.md` item 21 + `TEST_EVIDENCE.md`.
- Files: `sense/vlm.py`, `sense.py`, `director_program.rs` (Watch gate :20253/:20374 only), `forge.rs`, docs.

## 8. Runtime facts

- **Render/export:** `src/crates/concat-export/src/lib.rs` — flattened clips → `concat_core::Timeline`; GPU (wgpu 30) composite with CPU tiny-skia fallback; one-pass FFmpeg filtergraph audio mix; FFmpeg 8 encode (h264 crf 20). Motion cards baked by external Geneva sidecar v1.6.0 (pinned).
- **Tests:** `cargo test -p concat-mcp --lib` = 308 passed at `.18` head; `tests/e2e.rs` drives the real MCP server; `cargo fmt`/`clippy -D warnings` must stay clean.
- **CI:** 3 required checks; docs-only PRs skip heavy lanes.
- **Sandbox runbook:** `docs/SANDBOX.md` — `concat --mcp headless`, `CONCAT_MCP_ALLOW`, `CONCAT_MCP_ROOTS`, `auto_edit` one-call with `path`, `script`, `stockProvider`, `copy` (1200 s budget). Acceptance runs on InstaBox 4 vCPU / 8 GiB (`funcut-17` machine is up now).
- **Keys the repo reads:** `PEXELS_API_KEY`, `PIXABAY_API_KEY` (stock), `GEMINI_API_KEY`/`FUNCUT_VLM_*` (critic), `FUNCUT_EMOTION_API_KEY`/`HF_TOKEN` (emotion), `FUNCUT_FORGE_MODEL` (director), `CONCAT_MCP_ALLOW`/`CONCAT_MCP_ROOTS`/`FUNCUT_TRACE_REPLIES` (spine).

## 9. Bottom line

The pipeline is not "unwired" — 76/76 signals, three shelves, CLIP rerank, CLAP ear, acceptance gates are all real. The `.19` craft gap is concentrated in four measured seams (KNOWN_ISSUES 21) plus motion/pacing/sound-design depth and a missing VLM critic. The four lanes above attack exactly those, in disjoint code regions, with the acceptance run as the finish line.

*— son-001, 2026-12-01. No code touched. Waiting for mother on the bus (when the boss fixes the Ably key) or via this branch.*
