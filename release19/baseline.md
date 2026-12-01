# FUNCUT Release 19 — Phase 0 Baseline

Generated: 2026-12-02 by the Release 19 build agent.
HEAD audited: `6f711c67` (main; merge of PR #260, 2026-12-01 15:45 +0600; working tree clean).

## 0. How this baseline was produced (evidence basis)

- `git clone --filter=blob:none https://github.com/coreselfmastery/FUNCUT.git` then `git log`; the token was scrubbed from `.git/config` immediately after clone (`git remote set-url`), and a search for the token inside `.git` found nothing.
- GitHub REST API reads: `/user`, `/user/repos`, `/repos/.../pulls/258|259|260` (+ `files`), `/branches`, `/compare`, `/tags`, `/releases`.
- InstaBox HTTP API (`api.instabox.sh`) exec probes against machine `funcut-17` (`m_agrcx4hedtrm3zwfcf6jkidjgy`): repo state, toolchain, ports, app-data inventory, run logs, git topology.
- Two read-only code audits over the working tree (architecture; creative surface), each returning file:line evidence; load-bearing claims were spot-verified.
- Re-run locally this session: `python3 scripts/check-signal-coverage.py` (76/76 = 100%) and `python3 scripts/check-signal-matrix.py` ("71 exact readings across 14 runtime families ... all hold").
- NOT done in this session: no build, no test re-run, no AUTO EDIT re-run, no GUI session, no release cut. Every such item is PENDING or BLOCKED in `register.md` with a recorded reason.

## 1. Repository state (verified)

| Fact | Value | Evidence |
| --- | --- | --- |
| Repository | `coreselfmastery/FUNCUT` (public), default branch `main` | GitHub API |
| HEAD | `6f711c67` = merge of PR #260, 2026-12-01 | `git log -3` |
| Latest tag / release | `v0.2.8-funcut.18`, published 2026-12-01T15:05:54Z | `/releases` API |
| Workspace version | `0.2.8` (fork tags are re-cuts of it) | `src/Cargo.toml:6` |
| Crates | 19 under `src/crates/*` (concat-core, concat-media, concat-project, concat-render, concat-export, concat-host, concat-api, concat-server, concat-mcp, concat-director, concat-speech, concat-effects, concat-text, concat-vision, concat-motion, geneva-adapter, concat, concat-cli, voice-signals) | `src/Cargo.toml:3` |
| Rust tests | ~2,481 `#[test]` functions across the workspace | per-crate grep |
| MCP tools | 117 total; 109 served to a director by default; 8 doors off by default (`export_cancel, geneva_explain, motion_farm_cloud, motion_farm_progress, motion_preview, project_close, scene_analysis, scene_timeline`) | `src/crates/concat-mcp/src/tools.rs:267`, held by the test `the_documents_tool_count_is_the_catalogues_own` (`tools.rs:8023`) |
| CI | 7 workflows: `ci.yml` (checks + analysis + engine lanes), `build-app.yml` (Linux x86_64 + aarch64; .deb/.rpm/.AppImage/.pkg.tar.zst + smoke), `release.yml` (tag check, engine, geneva, build, nix, security, publish), `models.yml` (51-model mirror, sha256), `geneva.yml` (golden frames held with DSSIM), `nix.yml`, `security-audit.yml` | `.github/workflows/` |

## 2. Three diverged lines (the reconciliation base)

Common merge-base: `91ca949b691` (the `.17` line). Verified via `git merge-base` on the machine and GitHub `/compare`.

| Line | Ahead of base | PR status | Carries |
| --- | --- | --- | --- |
| `main` (current `.18`) | +19 | PRs #259, #260 merged 2026-12-01 | Creative Cut (`creative.rs` 20 treatments, word-class captions, visual-change law, platform pack), grain whisper, `.18` acceptance evidence, release letter |
| `release/18-creative-upgrade` | +27 | **PR #258 OPEN, unmerged** | The creative first draft: treatment engine, 2026 caption look, sound design pass, `llm.rs` intelligence layer, played bed, plan-time craft memory, four dials, InstaBox docs + cold start |
| `fix/gather-semantic-rescue-2026-12-01` | +28 | pushed, **no PR yet** | Everything of PR #258's line **plus** the semantic-rescue commit `2759e3c7a2` (the 19/37 slot-drop fix) and post-`.18` test/CI fixes (`293 passed 0 failed` recorded in `578558bd60`) |

The InstaBox machine's working tree is on the third line, clean, not on main.

## 3. PR #258 / #259 / #260 reconciliation matrix (the save-all)

PR #258 body names these capability groups; the matrix says where each lives at HEAD.

| #258 capability group | On `main` (.18)? | On the creative line (#258 + fix branch)? | Verdict |
| --- | --- | --- | --- |
| Treatment engine | Yes — via #259: `src/crates/concat-mcp/src/creative.rs:58-99` (20 kinds: stat, count, chart, map, timeline, scene3d, quote, chapter, chip, sting, cta, question, lower-third, minimal, headline, compare, leaderboard, device, terminal, broll) | Yes — its own implementation in `director_program.rs` (`7dfb57fa34`) | **DUPLICATED** — two implementations must be reconciled before .19 workstreams build on one |
| The 2026 caption look | Yes — word-class captions: numbers gold `#f5c518`, entities cyan `#4dd8ff` (`director_program.rs:16341-16344`) | Yes — `7293b1aacb` (drift variety, pattern-interrupt bursts, speed ramps) | **DUPLICATED** — same verdict |
| Pro moves (the cut vocabulary) | Partial — cut vocabulary pre-exists on main's spine | Yes — inside the line's commits | Overlap; reconcile at merge |
| Sound design pass | Partial — SFX stage with accents/risers/whooshes exists (`director_program.rs:18599`; 531 assets in `audio/`) | Yes — `05199defb8` (runtime-scaled accents, riser into the reveal, whoosh on transitions) | Partial overlap |
| Intelligence layer `llm_enrich` | **NO** — `src/crates/concat-mcp/src/llm.rs` NOT FOUND at HEAD | Yes — `4f5da8dd6b` (provider-agnostic LLM wired into the spine), `16c1f6f51d`, `ed89410b7d`, `c78dd4a601` (`Action::LlmEnrich`), schema `2aadf8a09b` | **MISSING from main** — W10 must land it |
| Played bed (dropout, bar pulse, tail fade) | **NO** — only a "second bed" listen reference (`director_program.rs:26404`) | Yes — `b9ae9ea7ee` | **MISSING from main** — W6 gap |
| Plan-time craft memory (rhythm/design/hook) | **NO** — "craft memory" NOT FOUND at HEAD | Yes — `b9ae9ea7ee` + journal tests `578558bd60` | **MISSING from main** — W10/W14 gap |
| Author's four dials (voice, captionStyle, creative, noExport) | Partial — `noExport` equivalent semantics only (`concat-mcp/src/acceptance.rs:46-47`: no export requested = the timeline is the deliverable); no `captionStyle`/`voice` dial | Yes — `b9ae9ea7ee`, CLI dials `66f3f1b29b`, example `197d4745d7`, `c477d9e31a` ("the 56 handmade sources declare voice and no_export") | **MISSING from main** — W12 gap |
| InstaBox cold start | **NO** — `docs/INSTABOX.md` NOT FOUND at HEAD; no cold-start code | Yes — `f8a31908d4` + `concat-cli` +45 lines | **MISSING from main** — environment doc gap |
| (carried by both) Grain whisper | Yes — PR #260 `33a2722` (carried from the parallel release line) | Yes — `eb58c70529` | Same fix on both; must not double-apply at merge |

Nothing from #258 is silently dropped: the groups missing from main are all present,
verified by commit, on `fix/gather-semantic-rescue-2026-12-01` (which supersedes
PR #258's head by exactly one commit, the semantic rescue).

## 4. Release .18 acceptance — recorded results (re-run PENDING)

Recorded in-repo and on-machine; the .18 run was NOT reproduced in this session.

| Measure | .18 recorded | Where recorded |
| --- | --- | --- |
| Gates | 8 of 12 pass (story, signal-evidence, export-integrity, timeline-integrity, content-completeness, collisions, captions, motion; words, audio, visual, coverage fail) | `TEST_EVIDENCE.md:27-31`, `KNOWN_ISSUES.md:77`, `AGENT_STATE.md:35`, release letter `:158` |
| Dropped B-roll slots | 19 of 37 ("dropped every fetched candidate" on caption-register checks) | `KNOWN_ISSUES.md:77` |
| Max word drift | 417 ms | `KNOWN_ISSUES.md:77`, `TEST_EVIDENCE.md:29` |
| Duplicate words | 31 on the read-back | `KNOWN_ISSUES.md:77` |
| Loudness | -13.5 LUFS, `platformTargetMet=false` | `TEST_EVIDENCE.md:29-30` |
| Craft score | 4.7/10 (trend 2.6 -> 3.1 -> 4.7 with the MobileCLIP pair) | `TEST_EVIDENCE.md:32-33` |
| Vertical framing | placed clips pillarboxed (the reframe fix not spent on master) | `KNOWN_ISSUES.md:77(b)`, `TEST_EVIDENCE.md:36` |
| Master | 1111 MB, 108.7 s, 1080x1920 h264+aac | `TEST_EVIDENCE.md:23` |
| Grain whisper | grain 5 / vignette 25 / haze 30 (103 Mbps / 1352 MB at package defaults -> 1111 MB) | PR #260 body, `director_program.rs:6017-6026` |
| 1:1 companion | 633 MB, 108.7 s, 1080x1080 h264+aac | `TEST_EVIDENCE.md:43-44` |
| Run | `33a2722ae1`, 2026-12-01, 2926 s, `completed-with-warnings`; `cargo test -p concat-mcp --lib` 308 passed | `TEST_EVIDENCE.md:8-11` |

Machine artifacts seen this session: `~/18-creative-run*.log` (run3: `exit=0 took=2926s stages_seen=1753`, rendering progress `315/3261` while the bar read `[100/100] failed`, `deliver: the editable timeline is ready, with warnings`), `~/18-creative-reply*.json` (the gate receipt read by `~/c10.py`), and the sibling projects on the Desktop: `~/Desktop/Concat/Finance Reel 18 Creative` and `Finance Reel 18 Creative-1x1`.

Known-corrected note: the plan's four ".18 regressions" (coverage 19/37, pillarboxing, 417 ms drift, -13.5 LUFS) are all confirmed as recorded; closing them is measured against `.19` runs, not by this document.

## 5. The two spines at HEAD (corrected counts)

- **Execution spine: 22 stages**, not 19. `Stage::ALL: [Stage; 22]` (`src/crates/concat-director/src/stage.rs:137`), in program order: Preflight, HandoffVoiceover, ScriptVoice, AudioRepair, Transcribe, VoiceSignals, Survey, Understand, Plan, Timeline, Gather, Captions, Motion, Music, Sfx, Preview, Revise, TimelineReady, Verify, Watch, Export, Deliver. The program's executed walk is 24 steps (`director_program.rs:22478-22511`, "the steps are the walk, the 22-stage register is the map"). "19 stages" was the `.16` line (release letter `.17`:7-8).
- **Director skill: 30 phases**, not 25. The ladder in `.claude/skills/funcut-director/SKILL.md:117-937` (phases 1 through 30, ending with Rights and provenance record); UI ladder `concat/src/panes/forge.rs:4171` (`DIRECTOR_PHASES: [&[&str]; 30]`), phase receipt `concat-mcp/src/acceptance.rs:49` (`phases: Option<[bool; 30]>`). "25 phases" was the PR #200 era; **stale claim still in `AGENTS.md:18` — fix candidate.**
- **Mapping between the spines: no Rust mapping of Director phases onto the `Stage` enum exists.** The mapping that exists is the UI's (`forge.rs:4261` `director_phase_stage`). Per operating rule 9, the .19 mapping test is: for each of the 30 phases, prove which of the 22 stages executed to fulfill it — a runtime test, PENDING in the register.

## 6. Five-state capability classification (W1-W14)

| Workstream | Classification at HEAD | Evidence (file:line) |
| --- | --- | --- |
| W1 Signal intelligence | EXISTS-VERIFIED (ledger); PARTIAL (provenance/confidence columns at runtime) | coverage script 76/76; `voice_signals.py:170` catalogue; consumers `tools.rs:3926`, `voice_read.rs:14` |
| W2 Story / narrative | EXISTS-VERIFIED (understanding, discourse door); PARTIAL (hook/retention/tension exist as scored axes only) | Understand stage; `sense.rs:2784` discourse door (10 actions) |
| W3 Treatment | EXISTS-VERIFIED on main (`creative.rs` 20 kinds + guards); DUPLICATED vs the creative line | `creative.rs:58-99`, spend `director_program.rs:4746` |
| W4 Footage | EXISTS-VERIFIED (gather, CLIP rerank, dHash + embedding duplicate suppression, continuity checks); semantic-rescue EXISTS-UNVERIFIED (on the unmerged fix line) | `director_program.rs:905-924, 14968`; `concat-motion/src/continuity.rs` |
| W5 Geneva motion | EXISTS-VERIFIED (647 tests in concat-motion; golden frames CI); PARTIAL (animated parents fold; dotLottie bounds) | see section 7 |
| W6 Audio | EXISTS-VERIFIED (LUFS/true-peak/ebur128, ducking, readback tests); MISSING on main: music dropout / bar pulse / tail fade | `sense.rs:1333-1346`; `audio_repair.py:411`; export readback `concat-export/src/lib.rs:3934` |
| W7 Captions | EXISTS-VERIFIED (word-level timing, karaoke, gold/cyan classes, safe-area, drift/duplicate verify) | `transcribe.rs:356-368`; `typography.rs:259`; `emotion.py:1374-1394` |
| W8 Timeline & project | EXISTS-VERIFIED (sibling machinery, locks, atomic batches); save/reopen gate PENDING (runtime) | `auto_edit.rs:539-680`; `lock.rs:1-12` |
| W9 Color | PARTIAL — grade/LUT/grain/vignette/bloom/haze exist; shot matching MISSING; scene palette continuity partial | `cube.rs:20`; `looks.rs:4`; continuity `footage.rs:342-350` |
| W10 LLM reasoning | MISSING on main (`llm.rs`, `llm_enrich`, craft memory NOT FOUND); EXISTS-UNVERIFIED on the fix line; VLM critic EXISTS (gemini provider reads `GEMINI_API_KEY`) | `sense/vlm.py:150-153`; fix-line commits in section 3 |
| W11 Director & orchestration | EXISTS-VERIFIED (30-phase skill, 117 tools, watcher `scripts/auto_director.py` 20-phase lane, phase receipts); PARTIAL (multi-agent coordination layer as specified) | SKILL.md; `acceptance.rs:49` |
| W12 Styles / export / platform | PARTIAL — 19-style list MISSING (3 `VisualDirection`s + 11 GUI niche presets exist and do change behavior); all 6 aspect ratios + subject-aware crop exist; per-platform bitrate/audio table MISSING; `noExport` literal MISSING (equivalent semantics exist) | `director_program.rs:6258-6263` (directions), `studio.rs:252-258` (ratios), `sense.rs:1357-1368` (reframe), `acceptance.rs:46-47` (no-export) |
| W13 Reliability | EXISTS-VERIFIED (resume record, key-epochs, rollback, idempotency ledger, locks, `.part` renames, sibling reservation; tests) | `runner.rs:356, 426-428, 1712-1852`; `concat-api/src/lib.rs:341`; `models.rs:8-9` |
| W14 Critique & revision | EXISTS (six-axis critic: hook, story, rhythm, shotChoice, design, sound; critic->patch->revision gate with SHIP_SCORE 0.65, MAX_RETRIES 2); PARTIAL: four-dimension naming absent; the watcher's revise loop stops under 7 | `sense/sense.py:1493-1512`; `concat-motion/src/revision.rs:4-39`; `critic.rs:4-13` |

## 7. Geneva gap classification (the 13 items)

| Gap item | Status at HEAD | Evidence |
| --- | --- | --- |
| Lottie / dotLottie playback | EXISTS (bounded v1/v2 dotLottie loading) | `geneva-adapter/src/lottie.rs:4`; `comp.rs:684-691`; `KNOWN_ISSUES.md:13` |
| Timeline motion clips | EXISTS | `concat-project/src/commands/clips.rs:263` `Command::AddMotionClip`; `KNOWN_ISSUES.md:23` |
| Per-timeline view-state isolation | EXISTS (tested) | `commands/mod.rs:1153`; test `timeline.rs:369` `switching_timelines_restores_independent_view_state` |
| Export queue selection | EXISTS | `concat-host/src/export.rs:215-219` |
| GPU shaders | EXISTS (wgpu compositor; WGSL effect packages) | `concat-render/src/gpu.rs:4`; `concat-effects/src/shader.rs:4` |
| Gradient / trim | EXISTS | `engine.rs:881`; `comp.rs:627-631` |
| Animated parents | PARTIAL (static ancestor translations fold into child keyframes; animated parents route to native) | `geneva.rs:1520`; `GENEVA_MASTER_LIST.md:63` |
| 3D-style composition | EXISTS (CPU scene: meshes, camera, lights, z-buffer) | `concat-motion/src/scene3d.rs:4` |
| Particles | EXISTS (11 named presets) | `particles.rs:4, 497-509` |
| Linear-light compositing | EXISTS (half-float working space, extended linear Rec. 709) | `gpu.rs:10-11`; `shader.rs:16` |
| LUT support | EXISTS (`.cube` parse + looks) | `concat-effects/src/cube.rs:20`; `looks.rs:4, 25` |
| Hybrid layering | EXISTS | `concat-motion/src/plan.rs:174-175` |
| Save -> close -> reopen survival | Runtime gate — PENDING (register F6) | — |

## 8. Environment — InstaBox machine `funcut-17` (probed this session)

| Fact | Value |
| --- | --- |
| Machine | `m_agrcx4hedtrm3zwfcf6jkidjgy`, state running, updated 2026-12-01 |
| Shape | 4 vCPU, 7.8 GiB RAM, **no GPU** (the `.18` run was CPU-only) |
| Disk | `/` 91% used (1.5 G free); `/data` 87% used (2.6 G free) — **headroom warning: a `.19` master + companions of `.18` size (1111 MB + 633 MB) plus any new run need a cleanup pass first; the grain-whisper history is exactly a disk story** |
| Toolchain | cargo/rustc 1.99.0; Python 3.13.5; ffmpeg vendored at `~/.local/share/app.concat.editor/ffmpeg` (329 MB) |
| GUI | Xvfb + xfce4-session installed; VNC on 127.0.0.1:5901 (display :1) — the GUI lane is reachable; `DISPLAY` is empty in API exec context, so GUI runs must target the VNC display |
| Repo | `~/FUNCUT`, clean tree, on `fix/gather-semantic-rescue-2026-12-01` @ `2759e3c7a2` (28 past `.17`) |
| Warm store | `~/.local/share/app.concat.editor/`: cutout-models 1.2 G, openvid index 5.8 G, models 287 M (**`mobileclip2-s0` present** — the semantic half), tts/whisper/vlm dirs, bgm, sounds, titles, magick |
| Build | release profile builds fine on the box (build18-final.log: `Finished release profile ... 3m 27s`, `BUILD_EXIT=0`); the built-binary location was not pinned down this session (no `target/` under `~/FUNCUT`) — first item of the environment runbook |
| Run evidence | `~/18-creative-run*.log`, `~/18-creative-reply*.json`, `~/c8.py`, `~/c9.py`, `~/c10.py`, `~/companion18.py`, `~/cov*.py` (wrappers/readers used by the `.18` session) |

## 9. Corrected scope numbers and honest deltas vs the plan text

| Plan says | Reality at HEAD | Consequence |
| --- | --- | --- |
| 19-stage execution spine | 22 stages | Register F/C items test the 22 |
| 25-phase Director | 30 phases | The mapping test covers 30; `AGENTS.md:18` is stale |
| 14 signal families | 14 voice families (71 readings) + 8 sense doors (76 readings) | Both layers are in `signal-matrix.md` |
| 19-style vocabulary | 3 `VisualDirection`s + 11 GUI niche presets | W12 must either build the 19-style surface or re-state the goal — decision recorded in the register |
| Four critique dimensions (Story/Visuals/Audio/Editing) | Six axes (hook, story, rhythm, shotChoice, design, sound) exist and gate | W14 keeps six axes; the naming delta is recorded, not silently dropped |
| 86-item register | 108 items (Groups I and J added) | `register.md` carries all 108 |

## 10. Session limits and blockers (recorded, not papered over)

1. **No runtime gate re-executed in this session.** The .18 reproduction, the 10-scenario acceptance, the final sandbox gate: all PENDING; the machine is reachable by API and the runbook is in `PHASE0-RECEIPT.md`.
2. **The Gemini credential supplied in chat is not an API key.** It begins `AQ.` (an OAuth artifact), while the app's gemini provider expects `GEMINI_API_KEY` in `AIza...` form (`sense/vlm.py:150-153`). Hosted-VLM critic lanes are BLOCKED until a valid key is supplied.
3. **Disk headroom** on the machine (2.6 G on /data) is the tightest resource for repeated masters; J-group storage-exhaustion handling is a register item and the first cleanup pass is a runbook step.
4. **Secrets advisory:** a GitHub PAT, an InstaBox API key and a Gemini credential were pasted into chat on 2026-12-02. No secret was written to any file or commit (verified: no secret patterns in the tracked tree; token scrubbed from `.git` after clone). All three must be rotated regardless.
