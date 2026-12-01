# Release 19 working folder

Phase 0 (baseline and reconciliation) artifacts for the Release 19 push. The register
below is the single source of truth for what is done, what is pending, and what is
blocked, with an evidence link for every claim.

| File | What it is |
| --- | --- |
| `baseline.md` | Phase 0 baseline: repository state, the three diverged lines, the PR #258/#259/#260 reconciliation matrix, the two spines, capability classification, environment facts. |
| `signal-matrix.md` | The signal inventory: 14 voice families (71 readings) plus the 8 sense doors (76 readings), consumers, coverage evidence. |
| `register.md` | The 108-item acceptance register with per-item status and evidence. Execution order lives there. |
| `PHASE0-RECEIPT.md` | The Phase 0 receipt per the reporting contract: attempted items, blockers, the secrets advisory, and the next-phase runbook. |

Status at the time of writing: **Phase 0 complete (static + machine probes), zero
runtime gates re-executed yet.** The plan's own rule applies: nothing is marked PASS
without a command + output or a file path, and no failure is papered over.

Ground rules carried in from the execution prompt (still in force):

1. Secrets never touch the repo; keys were supplied in chat and must be rotated.
2. Evidence over claims; a named phase is not proof.
3. No silent skips; every gap carries a recorded reason.
4. No invented measurements; the LLM reasons over measured evidence only.
5. Commit cadence; save early.
6. Never block on CI.
7. Idempotent and resumable.
8. Sibling-project isolation; the original stays byte-identical.
9. Two spines, do not conflate: the execution spine (22 stages at HEAD) and the
   Director skill (30 phases at HEAD) are distinct surfaces.
