# FUNCUT Release 19 — Phase 0 Receipt

Phase: **0 — Baseline and reconciliation** (blocks all other work; per the plan, it did).
Date: 2026-12-02. Agent: the Release 19 build agent (this environment: static audit +
GitHub API + InstaBox API probes).

## Items attempted (the plan's Phase 0 list)

| Plan item | Status | Evidence |
| --- | --- | --- |
| 0.1 Confirm repo tag/commit/version/release state | **PASS** | HEAD `6f711c67`; tag/release `v0.2.8-funcut.18` (2026-12-01T15:05:54Z); workspace version 0.2.8 — `baseline.md` section 1 |
| 0.2 Reproduce and record the `.18` acceptance run | **BLOCKED** (recorded, not reproduced) | all eight recorded numbers located and cross-verified from `TEST_EVIDENCE.md`, `KNOWN_ISSUES.md:77`, `AGENT_STATE.md:35`, the release letter, and the machine's run logs/replies — `baseline.md` section 4. A reproduction run (~50 min) was not executed this session; it is runbook step 4 |
| 0.3 Reconcile PR #258 vs #259 vs #260 | **PASS** | matrix in `baseline.md` section 3; nothing from #258 is silently dropped — the missing groups all live on `fix/gather-semantic-rescue-2026-12-01`, which supersedes PR #258's head by the semantic-rescue commit |
| 0.4 Signal inventory against the family matrix | **PASS** | `signal-matrix.md`; `check-signal-coverage.py` 76/76 (100%), `check-signal-matrix.py` 71/14 — both re-run 2026-12-02 |
| 0.5 Geneva capability inventory vs the 13-item gap list | **PASS** | `baseline.md` section 7 — 11 of 13 EXISTS (with evidence), 1 PARTIAL (animated parents), 1 runtime gate (save/reopen) |
| 0.6 Emit `baseline.md` and `signal-matrix.md` | **PASS** | this folder |

Register state after Phase 0: **6 PASS, 0 FAIL, 1 BLOCKED, 101 PENDING** (`register.md`).

## Artifacts

- `release19/README.md`, `release19/baseline.md`, `release19/signal-matrix.md`,
  `release19/register.md`, `release19/PHASE0-RECEIPT.md` (this file).
- Branch: `release19/phase-0-baseline` off `main` @ `6f711c67`.

## Commits

- The Phase 0 document set, committed to `release19/phase-0-baseline` on the day of
  this receipt (commit cadence rule followed: documents land with this push; nothing
  else is claimed).

## Open blockers (recorded, not papered over)

1. **Secrets advisory (rotate all three).** A GitHub PAT, an InstaBox API key and a
   Gemini credential were pasted into chat on 2026-12-02. None was written to any file
   or commit (verified: no secret patterns in the tracked tree; the git token was
   scrubbed from `.git` right after clone). Regardless of care taken, all three are
   burned by exposure and must be rotated.
2. **The Gemini credential is not an API key.** It begins `AQ.` (an OAuth artifact);
   the app's gemini provider reads `GEMINI_API_KEY` in `AIza...` form
   (`src/crates/concat-mcp/sense/vlm.py:150-153`). Hosted-VLM critic lanes stay BLOCKED
   until a valid key exists. The local six-axis critic path needs no key.
3. **Disk headroom on the machine.** `/data` has 2.6 G free; a `.18`-sized run writes
   an 1111 MB master + a 633 MB companion plus working files. A cleanup pass precedes
   any new full run (runbook step 2).
4. **The merge decision.** `main` (.18) and the creative line have **duplicated
   implementations** of the treatment engine and the 2026 caption look, plus mutually
   exclusive extras (main: `creative.rs` treatments, platform pack; creative line:
   `llm.rs`, played bed, craft memory, four dials, InstaBox cold start, semantic
   rescue). A `.19` line must reconcile both — no workstream should build on either
   line before that decision.
5. **antiX target hardware** is not available to this session; Group H runs where the
   antiX box is.

## Findings worth a fix during .19 (from the audit, not silently dropped)

- `AGENTS.md:18` still claims a "25-phase measured pipeline" — reality is 30 phases.
- The plan's stale numbers (19 stages / 25 phases / 86 items) are corrected in
  `baseline.md` section 9; the register uses the real counts (22 / 30 / 108).
- The run3 log shows a progress-reporting anomaly (`[100/100] failed rendering
  315/3261`) — J12 must reproduce or refute it.
- The 19-style vocabulary does not exist at HEAD (3 visual directions + 11 niche
  presets); W12 either builds it or the goal is restated. Recorded in `register.md`.
- Shot matching and geography continuity are missing at HEAD (W9/W4 gaps).

## Next phase — runbook (in order, each step evidence-producing)

1. **Rotate the three credentials** (owner action; nothing else depends on chat-held
   secrets). Obtain a real Gemini API key if hosted critique is wanted.
2. **Machine hygiene** (InstaBox `funcut-17`): locate the built binary (no `target/`
   under `~/FUNCUT` was found — resolve where the `.18` build outputs), free `/data`
   (old masters/siblings beyond the ones kept as evidence), confirm `cargo fmt
   --check` and the selftests green on the box.
3. **Open the `.19` line**: branch `release/19` from `main`, merge or rebase
   `fix/gather-semantic-rescue-2026-12-01` into it, resolve the duplicated treatment /
   caption implementations, keep every capability from both lines (the matrix in
   `baseline.md` section 3 is the checklist). Update PR #258 or close it as
   superseded, with nothing lost.
4. **Reproduce `.18`** on the `.19` line inside the machine (the `.18` wrappers are
   `~/c8.py`, `~/c9.py`, `~/c10.py`, `~/companion18.py`; the run reads a brief and
   renders the master + companion; expect ~50 min) and record gates/drift/loudness/
   craft side by side with the table in `baseline.md` section 4.
5. **Start the register execution**: Groups A/B lanes on the machine and CI (A1-A13,
   B1-B9), then the runtime groups in order F -> E -> D -> G, with I/J threaded
   through every run (they are audits of the runs, not separate builds).
6. **The ten-scenario acceptance and the final sandbox gate** run only after the
   groups green; Release 19 is cut only when all 108 pass with evidence. If any item
   cannot pass: stop and report — no papering over.

## Receipt rule honored

Every PASS above carries a command + output or a file path; every BLOCKED item
carries its blocker; no number in this folder is invented — measured values are
quoted from recorded runs, and their sources are cited.
