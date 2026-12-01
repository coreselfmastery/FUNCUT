# FUNCUT Release 19 — Signal Matrix (Phase 0)

Two layers of measured signal feed the creative system; both are inventoried here.

## 1. The voice-signal catalogue — 14 families, 71 named readings

Defined in `src/crates/concat-mcp/sense/voice_signals.py:170` (`SIGNAL_CATALOGUE`); the
Rust extractor is the `voice-signals` crate (prosody, forensic, speaker, text ears).

| Family | Readings | Notable readings |
| --- | --- | --- |
| forensic (+formants) | 21 | the largest family: forensic-audio reads (noise, hum, clipping, artifacts) |
| motion design | 20 | motion-relevant reads off the voiceover |
| prosody | 8 | emphasis words, rhythm layers |
| loudness | 6 | integrated LUFS, true peak |
| speaker | 5 | speaker traits |
| speech rate | 2 | |
| pauses | 2 | |
| words / language / sentence / entities / motifs / fillers / arc | 1 each | |

Total: **71** (held by `python3 scripts/check-signal-matrix.py` — "Signal matrix OK:
71 exact readings across 14 runtime families; SKILL.md claims, door routing, sound-door
docs and README counts all hold").

## 2. The sense doors — 8 doors, 76 readings the spine asks for

Door registry: `src/crates/concat-mcp/src/sense.rs:2784` (`SENSE_FAMILIES`) —
discourse (10 actions), voice quality (6), prosody style (6), audio repair (8), sound
(4), sound model (5), captions (5), visual (42 declared actions).

The coverage ledger counts the readings AUTO EDIT actually asks for (re-run this
session, `python3 scripts/check-signal-coverage.py`):

```
sense readings: 76
asked by AUTO EDIT: 76  (100%)
reasoned not applicable: 0
covered: 76  (100%)
missing: 0

OK visual_sense   34/34 asked  missing: -
OK sound_sense     3/ 3 asked  missing: -
OK sound_model     4/ 4 asked  missing: -
OK voice_quality   6/ 6 asked  missing: -
OK prosody_style   6/ 6 asked  missing: -
OK captions        5/ 5 asked  missing: -
OK audio_repair    8/ 8 asked  missing: -
OK discourse      10/10 asked  missing: -
```

CI runs the same script with `--require-button`, so an unledgered gap fails the lane.

## 3. The consumption path (signal -> interpretation -> decision -> timeline action)

| Step | Where | Evidence |
| --- | --- | --- |
| Registry / vocabulary | `SIGNAL_VOCABULARY` — the families the profile answers and the decision policy reads | `src/crates/concat-mcp/src/tools.rs:3926` |
| Plan gate | `plan_validate` checks the vocabulary | `tools.rs:4011`, `tools.rs:4019` |
| The reader | the one place a reply is turned into decision inputs | `src/crates/concat-mcp/src/voice_read.rs:14` |
| The spend | the spine consumes readings stage by stage (e.g. `prosody.emphasisWords` at `director_program.rs:3334`; the verify stage's loudness entry at `:8837`) | `director_program.rs` |
| Doors | 8 sense tool families, 42 visual actions declared | `sense.rs:2784` |

## 4. Gaps for W1 / Group I (recorded, not papered over)

1. **Provenance and confidence per reading** are not yet audited at runtime (I2) —
   the catalogue and ledger exist; a live run must show each reading's source and
   confidence reaching its consumer.
2. **Signal -> decision tracing in a live run** (I5/I6) — static wiring is proven by
   the coverage ledger; the trace test is a runtime register item.
3. **Model-absent paths** (B9) — the machine store is warm (`mobileclip2-s0`,
   cutout-models, openvid index); the absent-model fallback behavior was not
   exercised this session.
4. The plan's "14 families" turns out to be the voice layer only; the door layer
   (76 readings) is the second half of the inventory and is included above so the
   Group I audit covers both.
