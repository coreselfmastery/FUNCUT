# FUNCUT Release 19 — Acceptance Register (108 items)

Status legend (evidence rule in force — no PASS without a command + output or a file path):

- **PASS** — done, with evidence attached.
- **FAIL** — attempted, and it failed (none yet; nothing runtime has been attempted).
- **BLOCKED** — an external dependency is missing; the blocker is named.
- **PENDING** — not yet attempted; where it must run, and why not yet, is stated.

Phase 0 summary: **6 PASS, 0 FAIL, 1 BLOCKED, 101 PENDING.** This is the honest
starting state; the register is re-scored after every phase.

## A. Repository and CI (13)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| A1 | Formatting / lint | PENDING | cargo absent from the audit sandbox; the machine has cargo-fmt (`/usr/local/bin`); the CI `checks` lane enforces it — run there |
| A2 | Rust workspace build | PENDING | historically green on the box (`build18-final.log`: `BUILD_EXIT=0`, 3m 27s); not re-run this session |
| A3 | Python selftests | PENDING | selftest-style modules (`sense/*.py` TOOLS tables, `scripts/auto_director.py --self-test`); not run |
| A4 | Docs | PENDING | doc set exists (`docs/`, README xN locales); doc-lint lane not run. Finding: `AGENTS.md:18` still claims a 25-phase pipeline (reality: 30) — fix candidate |
| A5 | gRPC | PENDING | `concat-server` serves JSON-RPC; gRPC behind a feature; not exercised |
| A6 | Schema generation | PENDING | plan/edit schemas exist (`concat-mcp/schema/`); regen check not run |
| A7 | Model registry and digests | PENDING | static: `models/manifest.toml` — 51 models (cutout 33, chatterbox 9, tts 3, whisper 6), each with sha256; download-integrity refusal code verified (`concat-host/src/models.rs:21-25`); a live download+verify not run |
| A8 | Localization and models | PENDING | CI `checks` lane covers locale/model tables; not run |
| A9 | Dependency and security | PENDING | `security-audit.yml` (RustSec, "No advisories are ignored"); not run |
| A10 | Linux x86_64 build+package | PENDING | `build-app.yml` lane (deb/rpm/AppImage/pkg.tar.zst + smoke) exists; not run |
| A11 | Linux ARM64 build+package | PENDING | same lane, aarch64 matrix; not run |
| A12 | Geneva CI and golden frames | PENDING | `geneva.yml` holds golden frames with DSSIM; not run |
| A13 | Release workflow and publication gates | PENDING | `release.yml` jobs (check/engine/geneva/build/nix/security/publish; CI must pass on the tag); must pass on the `.19` tag |

## B. Signal intelligence (9)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| B1 | All voice families | PENDING | 14 families defined (`voice_signals.py:170`); runtime family tests not run |
| B2 | All sound families | PENDING | sound/soundmodel doors exist; not exercised |
| B3 | All visual families | PENDING | visual door (42 actions declared); not exercised |
| B4 | 14-family matrix reconciled | **PASS** | `python3 scripts/check-signal-matrix.py` -> "Signal matrix OK: 71 exact readings across 14 runtime families ... all hold" (re-run 2026-12-02) |
| B5 | Every reading has a consumer or exclusion | **PASS** | `python3 scripts/check-signal-coverage.py` -> "sense readings: 76 / asked by AUTO EDIT: 76 (100%) / missing: 0" (re-run 2026-12-02); CI holds it with `--require-button` |
| B6 | Confidence and provenance | PENDING | per-reading provenance/confidence not audited at runtime |
| B7 | Signal -> decision tracing | PENDING | wiring proven statically; the live trace test needs a run |
| B8 | Real audio/video fixtures | PENDING | fixtures exist (`audio/` 531 assets, analysis dir); run not done |
| B9 | Model-present and model-absent | PENDING | store is warm (`mobileclip2-s0`, cutout 1.2 G, openvid 5.8 G); absent-path fallback not exercised |

## C. Creative Director (10)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| C1 | The Director phases exercised | PENDING | 30 phases at HEAD (SKILL.md:117-937; `acceptance.rs:49` `[bool; 30]`); runtime exercise pending |
| C2 | The creative moves reconciled | PENDING | the skill's move inventory must be enumerated and counted at run time (not yet done) |
| C3 | Narrative understanding | PENDING | Understand stage + discourse door exist; live test pending |
| C4 | Hook and retention | PENDING | hook is a scored axis; live test pending |
| C5 | Sentence-level treatment | PENDING | `creative.rs` 20 kinds + guards; live test pending |
| C6 | Brief controls (four dials) | PENDING | missing on main, present on the fix line (`b9ae9ea7ee`, `66f3f1b29b`, `c477d9e31a`) — merge decision first |
| C7 | LLM enrichment | **BLOCKED** | (1) `llm.rs` exists only on the fix line (not on main); (2) the supplied Gemini credential is an `AQ.` OAuth artifact, not an `AIza...` key — a valid provider key is required |
| C8 | Craft memory | PENDING | missing on main; journal + tests on the fix line (`b9ae9ea7ee`, `578558bd60`) — merge first |
| C9 | Revision loop | PENDING | Rust spine: critic -> patch -> revision gate (SHIP_SCORE 0.65, MAX_RETRIES 2); live test pending |
| C10 | Multi-agent coordination | PENDING | not exercised |

## D. Media and motion (12)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| D1 | Local gathering | PENDING | code exists; run pending |
| D2 | OpenVid | PENDING | index warm on the box (5.8 G); run pending |
| D3 | Licensed stock | PENDING | Pexels/Pixabay (`concat-host/src/stock.rs:4`); keys/live run pending |
| D4 | Photos | PENDING | `StockKind::Photo`; run pending |
| D5 | CLIP / semantic ranking | PENDING | MobileCLIP2 present; semantic-rescue fix only on the fix line (`2759e3c7a2`) |
| D6 | Continuity | PENDING | checks exist (`concat-motion/src/continuity.rs`); run pending |
| D7 | Duplicate suppression | PENDING | dHash + embedding suppression exists; run pending |
| D8 | Geneva composition | PENDING | comps exist; live round pending |
| D9 | Motion and keyframes | PENDING | exists; run pending |
| D10 | Lottie and motion-clip round-trip | PENDING | bounded v1/v2 dotLottie; run pending |
| D11 | Typography and captions | PENDING | exists; run pending |
| D12 | Transitions and color | PENDING | exists; run pending |

## E. Audio (10)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| E1 | Voice cleanup | PENDING | `audio_repair.py` chains exist; run pending |
| E2 | Word alignment | PENDING | whisper word timestamps; run pending |
| E3 | Music selection | PENDING | BGM search/model exist; run pending |
| E4 | Music arrangement (dropout / bar pulse / tail fade) | PENDING | missing on main; on the fix line (`b9ae9ea7ee`) — merge first |
| E5 | Crossfade | PENDING | exists; run pending |
| E6 | SFX generation | PENDING | sfx-small/large models; run pending |
| E7 | Measured SFX placement | PENDING | accent-on-transient placement exists; run pending |
| E8 | Ducking | PENDING | duck_db path exists; run pending |
| E9 | Loudness and true peak | PENDING | measure_loudness / ebur128 path exists; run pending |
| E10 | Encoded-file readback | PENDING | readback-before-done exists (`concat-export/src/lib.rs:3934`); run pending |

## F. Timeline and project (10)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| F1 | All tracks assembled | PENDING | run pending |
| F2 | Correct placement | PENDING | run pending |
| F3 | Links resolved | PENDING | run pending |
| F4 | Captions and audio synced | PENDING | run pending |
| F5 | Editable motion comps | PENDING | run pending |
| F6 | Save and reopen | PENDING | **the editable-timeline gate** — VNC display :1 on the box is the lane |
| F7 | Original preserved | PENDING | sibling machinery verified statically (`auto_edit.rs:539-680`); byte-identical hash check is the runtime proof |
| F8 | Sibling integrity | PENDING | reservation + NOT_COPIED verified statically; runtime proof pending |
| F9 | No-export workflow | PENDING | acceptance semantics exist; dial missing on main |
| F10 | Preview | PENDING | run pending |

## G. End-to-end (12)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| G1 | InstaBox cold start | PENDING | cold-start code only on the fix line — merge first |
| G2 | Fresh model install | PENDING | mirror + digest refusal verified statically; live install pending |
| G3 | Fresh GUI run | PENDING | Xvfb/xfce + VNC :1 available on the box |
| G4 | Complete AUTO EDIT | PENDING | ~50 min per the `.18` run (2926 s); scheduled next phase |
| G5 | Cancellation and retry | PENDING | run pending |
| G6 | 1080p vertical master | PENDING | run pending |
| G7 | 16:9 master | PENDING | run pending |
| G8 | 1:1 companion | PENDING | run pending |
| G9 | 9:16 companion | PENDING | run pending |
| G10 | Export integrity | PENDING | run pending |
| G11 | Four `.18` regressions closed | PENDING | targets recorded in `baseline.md` section 4; the semantic-rescue fix for 19/37 sits unmerged on the fix line |
| G12 | Craft >= 7/10, independent review | PENDING | the local six-axis critic needs no hosted key; the hosted VLM critic lane is BLOCKED (invalid Gemini credential) |

## H. Target hardware (10)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| H1 | antiX install | PENDING | antiX hardware not present this session; the box is the CI/Acceptance machine, not the antiX target |
| H2 | X11 GUI | PENDING | Xvfb/xfce + VNC :1 verified on the box; antiX run pending |
| H3 | Proxy generation | PENDING | run pending |
| H4 | Long-GOP scrubbing | PENDING | plan's recorded baseline: 3-5 fps, 200-400 ms lag; measure the baseline first, then the delta |
| H5 | 1080p preview | PENDING | run pending |
| H6 | Geneva playback | PENDING | run pending |
| H7 | Memory and CPU measured | PENDING | machine baseline recorded (7.8 GiB, 4 vCPU, CPU-only); per-run deltas pending |
| H8 | Disk usage | PENDING | machine baseline recorded (`/` 91% (1.5 G free), `/data` 87% (2.6 G free)); cleanup pass is runbook step 1 |
| H9 | 1080p export | PENDING | run pending |
| H10 | Long timeline stability | PENDING | run pending |

## I. Signal-consumption audit (10; covers Section 21)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| I1 | Every signal registered | **PASS** | `check-signal-matrix.py`: 71 readings / 14 families; coverage ledger 76 door readings — command re-run 2026-12-02 |
| I2 | Provenance and confidence per reading | PENDING | runtime audit pending |
| I3 | Consumer or documented exclusion for every reading | **PASS** | `check-signal-coverage.py`: 76/76 asked (100%), missing 0, "every reading either spent by the spine or named with why it does not apply" |
| I4 | Every consumer tested | PENDING | runtime |
| I5 | Every decision traceable to its readings | PENDING | runtime trace test |
| I6 | Every fallback recorded | PENDING | runtime |
| I7 | Every unavailable model explained | PENDING | runtime |
| I8 | No measured result discarded | **PASS** | the coverage ledger is exactly that guarantee; each run's receipt re-validates it |
| I9 | No invented measurement (LLM grounding) | PENDING | runtime discipline check during LLM/VLM steps |
| I10 | Matrix published | **PASS** | this file set: `release19/signal-matrix.md` + this register |

## J. Reliability and regressions (12; covers Section 22)

| # | Item | Status | Evidence / reason |
| --- | --- | --- | --- |
| J1 | Deadlock test | PENDING | prior deadlock analyses exist (`analysis/openvid-search-deadlock-2026-11-30.md`); test not run |
| J2 | Cancellation leaves clean state | PENDING | rollback code verified statically (`runner.rs:1712-1852`); runtime test pending |
| J3 | Resume from mid-pipeline | PENDING | resume record + key-epochs verified statically; runtime test pending |
| J4 | Rollback correctness | PENDING | same as J2/J3 — runtime |
| J5 | Sibling isolation proven byte-identical original | PENDING | static machinery verified; hash-before/hash-after is the runtime proof |
| J6 | Path containment | PENDING | media-path rewriting verified statically (`auto_edit.rs:656-680`); runtime test pending |
| J7 | Model-download integrity | PENDING | digest refusal + `.part` rename verified statically; live download pending |
| J8 | Silent-audio and empty-file detection | PENDING | run pending |
| J9 | Export recovery | PENDING | run pending |
| J10 | Structured logs and run receipts | PENDING | receipt machinery exists; live receipts pending |
| J11 | Storage-exhaustion handling | PENDING | live constraint already: 2.6 G free on `/data`; cleanup pass is runbook step 1 |
| J12 | Progress reporting accuracy | PENDING | finding to verify: run3 log shows `[100/100] failed rendering 315/3261` (bar at 100% while frame 315 of 3261) — recorded, must be reproduced or refuted |

**Total: 108 items — 6 PASS, 0 FAIL, 1 BLOCKED, 101 PENDING.**
