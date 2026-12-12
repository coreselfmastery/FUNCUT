# DIRECTOR-COMPLETION-TRACKER

> **Status, 2026-11-17:** the `.13` release's owed fixes have landed and
> `v0.2.8-funcut.14` is prepared. `main` head is now `3ea400ca` (PR #163).
> Merged since the last update: #153 (GSAP drawSVG trim windows), #159
> (the AUTO EDIT pipeline no longer ends before its work is done), #160
> (one Forge run may edit the project at a time), #161 (the completion
> audit), #162 (the `.14` letter), #163 (the director integration plan).
> The release is published but behind the tag: `v0.2.8-funcut.13`'s tag is
> an ancestor 28+ commits behind `main`; `.14` is owed for everything
> after it.
>
> **Status, 2026-11-23:** `v0.2.8-funcut.14` is tagged at `7ef266f`
> (headless AUTO EDIT and the sandbox path) and its release workflow passed
> the required CI lanes before the package jobs. `main` now carries the
> native CPU 3D scene layer (`61057bb`), so `v0.2.8-funcut.15` is the
> complete latest tree. `.13` remains the last published release until the
> `.14` assets finish.
>
> **The forward plan is now its own document:**
> [`docs/DIRECTOR-INTEGRATION-PLAN.md`](DIRECTOR-INTEGRATION-PLAN.md) - a
> file-by-file plan to connect the subsystems the editor already has
> (the button's missing stock/motion stages, the watcher's live-shelf
> fallback, Chromium linked clips, the export-vs-plan QC report), with a
> four-level evidence model. It also corrects four facts the earlier
> integration audit got wrong against the code.
>
> The entries below are the earlier session's own log and are kept for
> their reasoning; lines that name long-merged PRs (#108, #111, #112)
> describe the moment they were written, not the current state.

## The 2026-11-15 fix session — the bug list, worked through

The session brief was the complete bug audit (12 tiers). What landed on
`main`, in the order it landed; the engine crates were compiled and their
tests run locally against the pinned dependencies (`cargo check` and the
`concat-api`, `concat-host` proxy and catalogue tests green on this
machine; the GUI `concat` crate is CI's to build — TEST_EVIDENCE.md's
small-machine rule), and the Python senses ran their selftests green
after every change.

**Pull requests merged (the landing stack the release owed):**
- #134 — VERIFY-16, the export's missing audio stream named, not shipped.
- #133 — RISK-01/RISK-02/CONTRA, the licence gates enforced (resolved
  against the SCH-02 schema generator: the canonical template carries
  `creativeBrief.monetized`, both committed schemas regenerated and
  byte-checked, the catalogue budgets widened to 250,000/236,000).
- #138, #140, #142 — the director-tracker reconciliation, the proxy
  startup I/O gate recheck, the Chromium master-list reconciliation.
- #135 — the final bug audit and the UNVER-03 evidence (resolved against
  main: its "the build-env scripts are local-only" claims predate their
  being committed to the tree).
- #141 (cargo-audit workflow) left open on purpose: it fails on the 17
  RustSec advisories it exists to surface, and merging it adds a
  permanently red check until the lockfile is updated — its findings
  should drive a dependency-update session, not this release.

**P0 — ship blockers (one commit each):**
- The .deb/.rpm recommend `mesa-vulkan-drivers` (lavapipe): a GPU-less
  4-6 GB machine gets a working `preview_frame` out of the box — the
  whole AUTO EDIT loop depends on it. `52c37fa5`.
- The AppImage survives a machine without libfuse2: the installer checks
  FUSE and, where it is missing, installs a wrapper running the AppImage
  with `--appimage-extract-and-run`, with the notes saying how to get the
  direct start back. `4de52118`.
- A bad `--project` path is an error dialog naming the path and a
  non-zero exit, never an empty editor that reads as data loss.
  `67498955`.

**P1 — the pipeline's truths:**
- F-01: the bed is not the voiceover — `<project>/bgm/` is BGM however
  the timeline is drawn; a BGM-only project does not arm AUTO EDIT, and
  a bed beside a real take stays out of the voiceover lane. `5c716d4e`.
- F-04: the AUTO EDIT verify compares the export's re-transcribed words
  with the takes' own, placed on the timeline (`expectedTakes`/
  `actualPath`, fetched from the analysis registry), and gates on
  `verdict=pass` beside the loudness gate. `63eb9ce1` + `5c716d4e`.
- F-05/F-06/F-07: the idempotency answers are bounded (hash per key,
  view for the recent 64, ring capped at 4096) and durable
  (`<project>/.idempotency-ledger.json`, adopted on open), and an edit
  whose autosave cannot write says so on the reply's new `unsaved`
  field — for apply, setVideo, undo and redo alike. `f03be5f7`.

**P2 — the rest of the list:**
- `--help`/`-h` print and exit 0; a headless `--smoke` runs the checks
  that need no window; the `--mcp window` fresh-install refusal names
  the default; the three-day update check is opt-in, matching
  CODE_SIGNING.md's privacy policy; `concat_version` answers the fork's
  own `0.2.8-funcut.13`, not upstream's bare number. `017ad223`,
  `632bea77`.
- F-08/F-09: the proxy's name is the hash of the file's whole content,
  cached by size and mtime — the per-edit proxy validation is a stat per
  file instead of three 64 KiB reads per file per edit, and a change
  anywhere in the file names a new copy. F-14's stale H.264 comment fixed
  on the way. `8f5ee2d1`.
- F-10: `BeatGrid` deleted (no consumers); `BakeRequest.crf` left as it
  stands — the motion agent's `--encode` reads it as its fallback.
  `6952b617`.
- B2: the vowel-dispersion note is emitted when the formant ear is built
  (`if False` removed). B1: both caption paths skip the spans a plan
  flags `captions: false`. `9d7ca3fe`.
- The dead-code sweep: ~22 verified sites (pyflakes + context read),
  every sense selftest green after. `3d869461`.
- B5 (two broken doc links), README's 109/99 tool count. `932591b2`.
- The installer's wget fallback: the quoted wgetrc header was verified
  against a local echo server to send literal quotes — the token never
  authorized at all on the wget path; the file is now written unquoted
  for wget, quoted for curl. Beside P0-2 in `4de52118`.

**Still owed (unchanged by this session):** UNVER-01..05 and the real E2E
acceptance need the target laptop; the 30 undefined audit IDs and
DATA-01's second half need the owner's definitions; #141's RustSec
advisories need a dependency-update session; the CI engine job's 2-core
4 GB runner remains the fragile one (a swap or a split heavy-test job
would harden it — not attempted this session, to keep the release
diff reviewable).

## Current-main reconciliation — 2026-11-14

This recheck supersedes older Session 5/Session 6 statements below wherever they say the AUTO EDIT button is not integrated or the revise loop has not started. Those statements were accurate at their historical snapshot but are no longer true on current main.

**Current main:** `dd109b8d056c0b33c1fcf78fb5021078d71f89c7`.

### AI Director implementation state
### Remaining one-button workflow gap

The current Forge AUTO EDIT button is real and wired, but its program stages are `HandoffVoiceover`, `AudioRepair`, `Transcribe`, `VoiceSignals`, `Understand`, `Timeline`, `Export`, `Verify` and `Watch`. It does not run research/topic selection, script/plan generation, B-roll gathering, motion, captions, preview or the Python revision loop. The external Python helper requires a pre-authored plan. Therefore the product still lacks a single integrated brief-to-publishable-video path in the UI. Treat the runner/UI integration as implemented, but the requested end-to-end creative Director as **not implemented/accepted** until those stages are connected and a real project is completed.


- **Runner foundation — implemented:** PR #110 merged at `77392956859352c18924e728b1ccdaa286ac60f7`.
- **Window/MCP integration — implemented:** PR #118 merged at `621420fb696fe7c9f79b61c8ad963db820c79ffe`. Current source has `concat-mcp::director::BackendToolCaller`, `concat-mcp/Cargo.toml` depends on `concat-director`, and the Forge pane constructs `Runner` against the window's own toolbox/backend.
- **AUTO EDIT UI — integrated, limited scope:** `src/crates/concat/ui/workspace/forge-page.slint` contains the start/cancel control and progress pane; `src/crates/concat/src/panes/forge.rs` wires start, cancel, progress ticks, completion, failure and rollback state. However, the current `auto_edit_program` is a post-production workflow for an existing voiceover, not a brief-to-video creator.
- **Verify record — implemented:** PR #119 merged at `2eb5ff54492a7659469aecc2eafebecd410ee4d4` added the twelve original structured checks. PR #120 merged at `c8eeac7884235e2928fdedea504e71c1cee72cb9` added the later disclosure check and per-slot evidence; current main has VERIFY-01..05 and VERIFY-08..15 (13 checks). PR #134's VERIFY-16, the export's missing audio stream named rather than shipped, merged 2026-11-15 (`b96850ac`).
- **Python revision loop — implemented and self-tested, but not wired into the UI Runner:** `scripts/auto_director.py` runs up to two per-slot revision passes, gives B-roll and graphic slots separate revision renders, and records exhausted attempts. `--self-test` runs both `self_test()` and `revision_self_test()`; the exact-main Format/locales/models job ran that self-test successfully on main SHA `dd109b8...` (CI run [43620426031](https://github.com/coreselfmastery/FUNCUT/actions/runs/43620426031), job [132524671919](https://github.com/coreselfmastery/FUNCUT/actions/runs/43620426031/job/132524671919)). This is a separate Python path: the Forge `auto_edit_program` does not include `Stage::Plan`, `Gather`, `Motion`, `Captions`, `Preview` or `Revise`; its source comment assigns the creative layer to an external Director agent. The Python skill also says it consumes a Director-authored plan and does not invent the topic, script or edit plan.
- **Not accepted end-to-end:** no real brief-to-export project with real provider credentials, actual footage/voice, inspected final media, and observed cancel/rollback on the target antiX laptop has been recorded. The runner/UI being wired and mock/self-tests passing does not close UNVER-01..05.

### Current release checks

| Check | Evidence on `dd109b8...` |
| --- | --- |
| Chromium | Passed 2/2, run [43620426113](https://github.com/coreselfmastery/FUNCUT/actions/runs/43620426113) |
| Linux x86_64 + aarch64 packages and clean-distribution smoke | Passed 2/2, run [43620426059](https://github.com/coreselfmastery/FUNCUT/actions/runs/43620426059); artifacts uploaded, not a published release |
| Format/locales/models | Passed, run [43620426031](https://github.com/coreselfmastery/FUNCUT/actions/runs/43620426031) |
| Real-fixture analysis | Passed, same CI run |
| Engine tests/lints | Still running at this recheck |
| Nix build | Still running at this recheck |

The latest published release remains `v0.2.8-funcut.12` at `6f9ab45fb0916f44675f10769351d911e0e7f75b`; current main is 88 commits ahead. No release tag has been cut for current main.

### Current open PRs

- #130 SCH-02 generated plan schemas — open; timeout raised after an earlier schema-check compile exceeded five minutes; current CI/Chromium/Nix still running.
- #132 RES-03 queued-proxy gate recheck — open; format and real fixtures passed; engine and Chromium rendering still running.
- #133 RISK-01/02 monetized stock/BGM licensing gates — open; fail-closed license allow-list added; engine/Chromium/Nix still running.
- #134 VERIFY-16 audio-stream check — open; the self-test was moved to the FFmpeg-equipped analysis job after its first run failed without ffprobe; the new analysis self-test passed, engine/Chromium still running.
- #135 final bug-audit document — open; now has a current-main addendum.
- #136 P3-008 archive.org FreePD dependency note — open; format and real-fixture checks passed; engine/Chromium still running.
- #137 Chromium master-list current-main reconciliation — open; queued for CI.

None of these open PRs had a submitted approval in the latest review lists. All reported mergeable, but mergeability is not validation.

### Governance and reproducibility

- GitHub reports `main.protected = false`, required-status-check enforcement `off`, and no repository rulesets. The connected integration has no branch-protection write operation. An administrator must enable required checks and review protection.
- Dependabot updates Cargo and GitHub Actions weekly, but the six workflow files contain no dedicated `cargo audit`, OSV or equivalent vulnerability scan.
- `scripts/setup-build-env.sh` and `scripts/funcut-env.sh` return 404 on current main, while `TEST_EVIDENCE.md`, `AGENT_STATE.md` and `SESSION_HANDOFF.md` still point at absolute `/home/z/my-project/` paths. This is a reproducibility-documentation defect; the packaged CI build uses its own pinned dependency setup.

**Next exact tasks:** finish the current-main engine and Nix checks; finish PR #130/#132/#133/#134 exact-head validation; resolve the missing build-reproduction instructions; add an explicit vulnerability scan or document its approved alternative; obtain real antiX proxy/VAAPI measurements and a real AUTO EDIT acceptance run; only then cut a release from a fully green, protected main SHA.

## Session 5 close - 2026-11-14 (the landing half)

The third stretch of Session 5 settled the brief's merge-state question,
landed the whole in-flight stack on green, closed the release-readiness
audit, and posted the final set to issue #82. Live API throughout; no
page HTML trusted; no push to main.

- The brief's Step 0 question, settled by API before any landing: #118
  `621420fb`, #119 `2eb5ff54`, #120 `c8eeac78`, #122 `34a2a87b`, #123
  `242f763e` - all five MERGED, so the session's opening total stood at
  the brief's ~105 of 216 (the "~87" reading presumed #118/#120 unmerged
  and is wrong).
- The stack landed as a chain, not five independent merges: the branches
  were stacked (fix/silent-degradation into fix/provider-fallbacks into
  fix/data-resource-schema into feat/runner-idempotency into
  docs/contradiction-cleanup), so the merge of #127 as `5b4ee420`
  (parents `242f763e` + `d1f46af9`) carried #124-126's changes to main
  with it; GitHub auto-marked the stacked PRs merged at 10:51:53-55Z
  (#124's recorded merge commit `07c87f85`, #125/#126's `d5abac5b`).
  #128, all five checks green at head `fd0f61cb`, merged after it as
  `fb841d11` (parents `5b4ee420` + `fd0f61cb`). `main` at this writing =
  `fb841d11`; this PR lands on top of it.
- Bug IDs closed with the stack: #124 - DEG-01, DEG-03..10; #125 -
  FALL-01..03, FALL-06..10; #126 - DATA-01, DATA-04, SRC-10, FAIL-02,
  FAIL-03 (RES-02 verified safe - no sqlite3_interrupt call exists - and
  SRC-08/09/11/12 verified already enforced, so not new closures);
  #127 - IDEM-01..10; #128 - CONTRA-01..07 (three of the seven verified
  already-resolved on the branch). Still deferred, with next tasks in the
  first-half record below: SCH-02, RES-03. Arithmetic: the ~105 baseline
  plus the stack's 39 IDs (9 DEG + 8 FALL + 5 DATA/SRC/FAIL + 10 IDEM +
  7 CONTRA) is about 144 of 216 - reconcile against the issue #82
  checklist in Session 6.
- Release readiness, the brief's Step 6 (read-only; no release cut):
  `build-app.yml` builds and stages voice-signals for both x86_64 and
  aarch64; the Forge page's AUTO EDIT button and its 18 toast keys are
  present in all 26 locales (verified by grep this session, beside the
  continuation half's `locales.py --check`); the last published release
  is still `v0.2.8-funcut.12` (2026-11-12). The one gap KNOWN_ISSUES
  items 9 and 10 do not carry: the repo's own evidence docs point at
  `scripts/funcut-env.sh` (and `scripts/setup-build-env.sh`) by absolute
  machine-local path, and neither file exists in the tree - filed as
  KNOWN_ISSUES item 11 with this PR.
- Issue #82: the final landed set and the Session 6 task posted.

Session 6 starts with (the continuation section's list, minus the stack
that has now landed):

1. The hardware work no CI can do: UNVER-01..05 - a real
   brief-to-export run on the target laptop (the AUTO EDIT button on the
   window's own server, real provider calls, the export's real
   measurements, cancel/rollback observed), plus the target-machine
   proxy/VAAPI acceptance this tracker has carried.
2. The release cut only after that verification: KNOWN_ISSUES items 9
   and 10 name exactly what a cut still owes; the release channel is a
   `v*` tag push.

## Session 5, continued — 2026-11-14 (the session's second half)

The continuation session verified the first half's merges, landed the CI
fixes the stack needed, and opened the two task PRs the first half left
owed. Live API throughout; no page HTML trusted.

- `main` = `242f763e87d80f6355e55aa159c76dd4a9060277` at this writing —
  **PR #123 merged** (the first half's tracker follow-up: Task A landed,
  execution order from Task B), all five CI checks green at its head.
- All four first-half merge questions re-verified MERGED by API: #118
  `621420fb`, #119 `2eb5ff54`, #120 `c8eeac78`, #122 `34a2a87` — the
  ~105-of-216 total stands.
- CI fixes landed on the in-flight stack, each read from the failing
  job's own log:
  - **#124** head `319f4705` — the engine job's two speech-test
    failures: `dominant_script` answered Thai for a punctuation-only
    text (`max_by_key` returns the last of equals, Thai is the table's
    end), and the Japanese/Han arm answered both directions (kana under
    a zh hint is a real disagreement the PR's own test asserts).
  - **#125** head `07c87f85` (via `9dc7a0cc`) — the dependency dance's
    catalogue budget: the compressed audio block still read 247,665 over
    the 247,000 cap; the block went bone-dry and **the caps rose with
    history entries** (whole catalogue 247,000 → 248,000, director
    surface 233,000 → 234,000 — the audio block is the FALL-07..09
    contract, function not prose).
  - **#126** head `d5abac5b` — carries both fixes by stack merge.
- **PR #127** (`feat/runner-idempotency`, head `3c20eeab`) — IDEM-01..10,
  opened this half: the watcher's durable run state
  (`.auto-director-state.json`, per-stage evidence, live re-verification,
  downgrade replay), run-scoped exports under `runs/<run-id>/` with
  diffable `report.json`, the failure record's stagesDone; the Rust
  runner's completed-set (skip/re resume/fresh) and deterministic
  `edit_apply` idempotency keys; the server's optional `edit.apply`
  `idempotencyKey` with dedupe. Self-test green (53 calls then 20, twelve
  stages reused; resume places only the failed stage). First CI run was
  red (Stage lacked Ord, three rustfmt diffs, and a second-resolution
  run id that collided on the faster CI machine); all three fixed
  on-branch.
- **PR #128** (`docs/contradiction-cleanup`, head carries this tracker) —
  CONTRA-01..07: the live contradictions fixed (TTS-take repair contract,
  footage_plan_suggest in Phase 4, the 60 ms tolerance named, the
  automation boundary rewritten to what the runner does, the E2E chapter
  anchored to the acceptance it is not), three verified already-resolved.
  Rides with it: the Step-6 release-readiness entries (KNOWN_ISSUES
  items 9 and 10) and this tracker update.
- Issue #82: interim status posted (merged set, in-flight set, next
  exact task) at the half's start.
- **Step 6 (read-only, verified):** `build-app.yml` stages voice-signals
  for x86_64 AND aarch64; the Forge page with the AUTO EDIT button
  builds green on both arch checks; all 26 locales carry all 18
  `forge.autoEdit` toast keys (0 missing, 0 stale); the last release is
  still `v0.2.8-funcut.12`. No release cut, per instruction.

Next exact task (Session 6):

1. The stack this item listed has landed, on green - #124 through #128
   all merged (see the close section above; `main` `fb841d11` at the close
   record's writing). Nothing further rides those branches.
2. Then the hardware work, which no CI can do: UNVER-01..05 — a real
   brief-to-export run on the target laptop (the AUTO EDIT button on the
   window's own server, real provider calls, the export's real
   measurements, cancel/rollback observed), plus the target-machine
   proxy/VAAPI acceptance the tracker has carried.
3. Release prep once the above lands: the KNOWN_ISSUES items 9 and 10
   name exactly what a cut still owes; the release channel is a `v*` tag
   push.

## Session 5 — 2026-11-14 (first half; the continuation above supersedes its in-flight list)

Verified against the live API at session close:

- `main` = `34a2a87bc0e624f6d2ed402b22da70e5cc543168` (merge of PR #122),
  built on `621420fb` (PR #118) and `c8eeac78` (PR #120), which built on
  `1cbaac2b` (PR #117) and `2eb5ff54` (PR #119).
- Landed this session, by merge SHA:
  - PR #118 → `621420fb` — the AUTO EDIT button (P4-001/002): the runner
    wired to the window, progress/cancel/rollback, the terminal states.
    User-facing completion jumps from ~5% to ~60%.
  - PR #119 → `2eb5ff54` — verification expansion (VERIFY-01..05, 08..14):
    twelve structured checks + verification-report.json.
  - PR #120 → `c8eeac78` — the P1 leftovers (P1-004/005/009/010): per-slot
    planner evidence in the run signalLog, the nineteen-field plan audit,
    the driftless RationalTime second, kinetic captions.
  - PR #122 → `34a2a87b` — the tracker synced to the Session 4 state.
  - PR #121 closed as the older duplicate of #122, with a comment.
- In flight at close (heads verified, all based on current main lineage):
  - PR #124 (`fix/silent-degradation`, head `65804780`) — DEG-01,
    DEG-03..10: every degradation named in the run's own signalLog with
    `provenance: fallback`; entitiesAvailable on voice_signals; ranking
    tiers on every rerank reply; the critic tier/confidence line
    (CRAFT_TIER_CONFIDENCE); identify_music failure ≠ "no music";
    bgm_prepare retry + bounded poll; the MP4 head check on fetched clips
    (openvid_fetch/import); the transcribe languageMismatch flag; the
    int8 hiss cure recorded; SpeakResult names model + cpuFallback.
    First CI run was red (4 rustfmt diffs + two tool descriptions over
    the 200-character catalogue ceiling); fixed on-branch at `65804780`.
  - PR #125 (`fix/provider-fallbacks`, head `7103e2cd`) — FALL-01..03,
    06..10: the critic `tried` chain in every craft_critique reply;
    per-provider JSON adapters (groq/gemini/zai/openrouter → json_object,
    ollama → format, local/custom → grammar hybrid); the degenerate-score
    refusal extracted and self-tested; the lexicon emotion read recorded;
    whisperModel/mood/voice documented in the plan schema and consumed;
    identify_music authoritative over detect_music_segments, both
    readings recorded. Stacked on #124.
  - PR #126 (`fix/data-resource-schema`) — DATA-01/04, RES-02 (verified
    safe: no sqlite3_interrupt call exists), SRC-08/09/11/12 (verified
    already enforced: numeric-string exclude_ids, validate-before-get,
    computed maxDriftMs, the clip id type guard), SRC-10 (exact clip
    matching, the abs-min fallback removed), FAIL-02 (an unreadable
    render is re-exported once before the critique gives up), FAIL-03
    (VERIFY-15 ai-voice-disclosure in the Verify record, a disclosure
    reading that never proves), RUN_RECORD_SCHEMA on the run record.
    The plan schema's audio object is documented (voiceover:
    source/speed/glossary/model/voice/whisperModel; bgm:
    query/mood/trackId/duckDb).
- Deliberately deferred, with the next exact tasks:
  - SCH-02 — edit_plan.schema.json is still hand-maintained (the plan
    schema is written as `json!` in `src/crates/concat-mcp/src/tools.rs`
    around the `plan_validate` schema function, not generated from Rust
    types). Next task: scaffold a generator (or schemars-style pass) over
    the plan's Rust-side validation surface, plus a CI drift test that
    refuses a hand edit the types do not back.
  - RES-03 — startup I/O serialization: `Api::with_dirs` spawns nothing
    (verified); the openvid index warms lazily on first use and proxy
    generation happens on import. The interleaving to serialize lives in
    the server/app layer, not the API constructor. Next task: map the
    proxy.rs callers against the index warm path and order them.
- Untouched this session, still owed: IDEM-01..10 (runner idempotency),
  CONTRA-01..07 (docs contradiction cleanup), the real brief-to-export
  acceptance run, target-machine proxy/VAAPI acceptance.


## Session 4 — 2026-11-14 (superseded by the Session 5 header above)

Session 4 of the completion work, run against the live API under the session
brief's rules (Rule 0 token check passed; no force-push; one task = one
branch = one PR; merge only on green).

- `main` = `80d98b6985c17e045d061bd4568ef3698b2cf7f6` at session start
  (re-confirmed, the merge of PR #111), and `1cbaac2b3d7b34a9bd59515e96481d5246414608`
  after PR #117 merged below.
- PR #117 (docs/tracker-session3-2026-11-14) — CI green (Chromium + all five
  CI jobs), merged 2026-11-14T06:44:31Z as `1cbaac2b3d7b34a9bd59515e96481d5246414608`.
  The Session 3 reconciliation this file carried is now on main.
- PR #118 (feat/auto-edit-button, the AUTO EDIT button - Session 3's Task A,
  P4-001/002) — shepherded, not written: three CI-fix commits landed on its
  branch during the session (clippy `doc_lazy_continuation` +
  `type_complexity` in `src/crates/concat/src/panes/forge.rs`, fixed by the
  branch's own author as `e4d298f5`, then head `9f710c2d`); the session's
  CI status comments are on the PR. At session close its CI was still
  running with **no failed steps** (Chromium green, 2 of 5 CI jobs green,
  clippy mid-run on a queue-delayed runner); merging it on green is the
  next session's first action, and the branch stays untouched until then.
- Step 2 (VERIFY-01..05, 08..14): a duplicate implementation was stood
  down WITHOUT pushing when PR #119 (fix/verification-contract, head
  `00fc26ba`, written by the parallel session) proved the same twelve
  checks (all five checks green at last read). Findings from the duplicate
  are posted on the PR: codec/fps live only in the raw `project.get`
  media entries and `media.probe` (never in the summary view), the checks
  belong in the 600 s timeout tier, the watcher's phase-order assertion
  and `SELF_TEST_REPLIES` must carry a new verify-phase call, and an
  environment that cannot run a check answers an explicit skip with its
  reason - never a silent pass.
- Step 3 (P1 leftovers): PR #120 (fix/p1-leftovers, head `ee05c4ae`,
  parallel session) - two check-runs red at last read (`The dependency
  dance, pinned and green`, `The multi-layer example, rendered and
  inspected`); left to its owner per the no-touch rule.
- Step 8 (PR #105, read-only): verified merged (2026-11-13, merge
  `ef8a4c64`); the rerank capability ask is on main and unit-tested
  (`openvid_rank_for_slot` asks `openvid.status` before fetching any
  frame - tools.rs, the two-call test); the PR body records cold
  `openvid_search` at 0.2 s on an evicted page cache, inside the 10 s
  line. This session's sandbox has no Rust toolchain or app binary, so
  the cold load was not re-measured here; nothing failed, so no
  KNOWN_ISSUES entry was filed.
- Issue #82: status posted twice (session start, then the correction
  naming #119/#120 as the owners of Steps 2-3).

Progress log:

- [2026-11-14] Session 4: preconditions re-verified; #117 merged on green;
  #118 shepherded through three CI fixes and left on green-then-merge;
  Step 2 duplicate stood down in favour of #119 with findings posted;
  Step 3's red checks reported; PR #105 verified read-only.

Next exact task:

1. Merge PR #118 the moment its five checks are green (first action of
   the next session; branch untouched until then).
2. Merge PR #119 on its green (its owner, or this session's successor).
3. Fix PR #120's two red check-runs on its own branch (`The dependency
   dance, pinned and green`, `The multi-layer example, rendered and
   inspected`), then merge on green.
4. Step 4 - silent degradation (DEG-01, 03..10), branch
   `fix/silent-degradation`. Code paths located: the reading profile's
   `entities` slot (voice_signals.py, the `"entities": None` profile
   row) gets an `entitiesAvailable` flag distinguishing "no entities
   found" from "NER missing"; the openvid rank's rerank block already
   records `applied: false` with a reason (tools.rs, the
   `semantic_rerank` fallback) and needs the explicit `keyword-tier`
   ranking name; `bgm_prepare` (tools.rs) needs the dying-server case;
   `openvid_fetch` partial-download validation; the watcher's BGM gate
   (auto_director.py, the `detect_music_segments` phase) needs
   `identify_music` failure to stop meaning "no music". Every
   degradation writes provenance=fallback in the signalLog.
5. Steps 5-7 and 9 as ordered in the Session 3 list, unchanged.

Fresh repository state for this reconciliation, verified against the API and
a fresh clone:

- `main` = `80d98b6985c17e045d061bd4568ef3698b2cf7f6`, the merge of PR #111
  (Kokoro classifier floor window, P3-004).
- Merged into main, in order, all verified by merge-commit SHA:
  - PR #110 → `77392956859352c18924e728b1ccdaa286ac60f7` — the
    `concat-director` runner crate (P0-015..021, P2-001..010, RUN-01..17,
    CONC-01/02).
  - PR #115 → `e14cb278…` — slot contract unified (P0-001/002), closing the
    plan/executor mismatch that PR #112 had been opened for.
  - PR #116 → `a5971920…` — the revise loop (P1-006/007, INT-04/06,
    PLAN-05, FALL-04).
  - PR #111 → `80d98b69…` — the recording noise floor measured across
    short pauses (P3-004).
  - PR #113 and #114 (Chromium and tracker doc reconciliation) also merged.
- Session 1's ~30 Python fixes are intact on main.
- PR #112 is **closed** (duplicate of the merged #115). PR #108 is
  **closed** (superseded by the merged #111). Both closures were posted
  with comments naming their replacements.
- `funcut-env.sh` is **NOT FOUND** on main (verified by `git ls-files` on a
  fresh clone); no environment script of that name exists in the tree.
- The runner crate is **wired**: PR #118 (merged as `621420fb`) landed the
  `concat_mcp::director` seam (the Backend → ToolCaller adapter), the
  AUTO EDIT button on the Forge page with its progress/cancel surface
  and terminal-state toasts, `export.status` by path, and the wait's
  dead-job refusal. A parallel session shared the CI loop on the same
  branch; the head that merged is `9f710c2d`.
- No credential material or credential-store paths belong in this
  repository or tracker. Use the connected GitHub integration or an
  approved secret manager; never paste tokens into repository files.

## Current execution order

2. Verification expansion: the 11 missing Verify-stage checks (VERIFY-01..05,
   08..14), branch `fix/verification-contract`.
3. P1 leftovers (P1-004, 005, 009, 010), branch `fix/p1-leftovers`.
4. Silent degradation (DEG-01, 03..10), branch `fix/silent-degradation`.
5. Provider fallbacks (FALL-01..03, 06..10), branch `fix/provider-fallbacks`.
6. Data/resource/schema (DATA, RES-02/03, SCH-02, FAIL-02/03, SRC-08..12),
   branch `fix/data-resource-schema`.
7. Runner idempotency (IDEM-01..10), branch `feat/runner-idempotency`.
8. Verify PR #105 (OpenVid cold load) and #111 (Kokoro classifier) on a
   real run.
9. CONTRA-01..07 contradiction cleanup, branch `docs/contradiction-cleanup`.
10. Complete the real brief-to-export AI Director acceptance run and inspect
    the resulting media.
11. Complete target-machine 1080p proxy and real Intel/AMD VAAPI acceptance.
12. Publish only after all required checks, reviews, packaging and release
    evidence are green.

Progress log:

- [2026-11-14] Session 3 opened: preconditions verified (token, main SHA,
  merge CI), PR #112 and #108 closed with comments, this tracker brought up
  to the real state.
- [2026-11-14] Task 0 merged: the tracker reconciliation is PR #117,
  `1cbaac2b`.
- [2026-11-14] Task A merged: the AUTO EDIT button is PR #118, `621420fb` -
  the seam, the button, the progress pane, the toasts, `export.status` by
  path, and the wait's dead-job refusal. Two CI flakes were re-run (a pip
  wheel shard and a runner that died building the window crate); the code
  fixes the engine job asked for landed across the session and a parallel
  one sharing the branch.
- [2026-11-13] PR #110 merged; PR #112 opened for the plan/executor
  contract mismatch (later made redundant by #115); PR #113 opened for
  Chromium evidence.
- [2026-11-13] Session 2 reconciliation recorded below.

---

# Session 2 record (2026-11-13) — superseded, preserved verbatim below

The state this record describes was true at its writing; every open item it
lists was since resolved (see the Session 3 header above for what actually
landed).

## Session 2 — 2026-11-13 (status at that writing)

- `main` = `77392956859352c18924e728b1ccdaa286ac60f7`, merge of PR #110.
- PR #110 added the `concat-director` runner crate. Its Chromium workflow passed both jobs; CI format/locales/models and real-fixture analysis passed while engine tests/lints were still running; Nix was still building at this snapshot. The push-triggered Build app run for this exact main commit was not discoverable through the connected workflow-run interface.
- The runner crate is **not wired** into `concat-mcp` or the editor UI. No AUTO EDIT button or integrated progress/cancel surface is present.
- The revise loop is **not implemented**: `scripts/auto_director.py` still stops when the craft score is below 7 instead of revising and re-watching.
- PR #108 remains open on an old base. PR #111 is its replacement based on current main; close #108 only after #111 passes.
- PR #112 aligns `plan_validate` with executor requirements. Current head: `d682198cafbf3380c78773f1951e6997e5f4b862`; its previous CI attempt exposed a missing storyboard in the canonical example and rustfmt differences, which were fixed in follow-up commits. The new exact-head CI/Chromium runs are pending.
- PR #113 reconciles the Chromium master list to current main. Current head: `bf481d1d7302895230340f001907b966a3b797fd`; CI/Chromium are pending.
- No credential material or credential-store paths belong in this repository or tracker. Use the connected GitHub integration or an approved secret manager; never paste tokens into repository files.

## Session 2 execution order (all since done or closed)

1. Finish and validate PR #112; fix every exact-head CI/Chromium failure.
2. Finish PR #111; close stale PR #108 only after the replacement is green.
3. Implement the WATCH → per-slot revise (maximum two attempts) → re-WATCH loop, with explicit warning outcomes and regression tests.
4. Wire `concat-director` into the MCP backend and editor UI, including progress, cancellation, rollback and terminal states.
5. Complete the real brief-to-export AI Director acceptance run and inspect the resulting media.
6. Complete target-machine 1080p proxy and real Intel/AMD VAAPI acceptance.
7. Publish only after all required checks, reviews, packaging and release evidence are green.

Session 2 progress log:

- [2026-11-13] PR #110 merged as `77392956859352c18924e728b1ccdaa286ac60f7`; its full CI and Nix validation were still running at the latest poll.
- [2026-11-13] PR #112 opened for the plan/executor contract mismatch; first CI run found and exposed a canonical example that was not executable, plus rustfmt differences. Both were corrected in follow-up commits; fresh checks pending.
- [2026-11-13] PR #113 opened to update Chromium's current-main validation evidence.

---

# Session 1 record (2026-11-13/14) — preserved verbatim below

Session of 2026-11-13/14. This file did not exist in the repo; committed
as `docs/DIRECTOR-COMPLETION-TRACKER.md` with the concat-director PR.

## Baseline at session start

- `main` = `ca7142e9` (merge of PR #109, merged 2026-11-13T15:54:24Z). HEAD
  confirmed by fresh clone.
- Merge-commit CI on `ca7142e9` was STILL RUNNING at last observation
  (~17:35 UTC). Exact run table for the merge commit: Chromium #607
  SUCCESS, Build app #87 SUCCESS, Models passing; CI #751 (id
  43457293479, created 15:54:26Z) IN PROGRESS - its engine job has a
  75-minute budget, so still in normal range. The ci.yml badge reads
  "failing" but that is the PRE-repair run #750 (GitHub badges show the
  last COMPLETED run while a newer one is in flight; proved: build-app's
  badge said "passing" while #87 was still in progress). Main is NOT
  known-red and NOT known-green on #751 yet. RE-VERIFY #751's conclusion
  before building on main; if it failed, read the failing job's log
  first and stay revert-only per the rules.
- PR #105 (fix/openvid-cold-load, "the rerank asks whether it can run
  before it fetches"): **MERGED** 2026-11-13T10:25:43Z, merge SHA
  `ef8a4c64`. P3-001's fix has landed; still needs a real-run verification
  (cold index on a long-lived session).
- PR #108 (fix/recording-quality-floor-window, "the floor is measured
  where the pauses are"): **OPEN**, untouched, as required. Closes P3-004
  when merged. Do not touch its files.
- PR #109: merged = main's HEAD. Confirmed.

## Historical access limitation

The previous automation sandbox did not have a usable authenticated GitHub write path. That limitation is historical and superseded by the current connected GitHub integration. No tokens, credential-store paths, account permissions or local credential locations are recorded in this repository.

## Task B - concat-director crate: MERGED, NOT INTEGRATED

- PR #110 merged as `77392956859352c18924e728b1ccdaa286ac60f7`; head `91c5754f1cd7102a6206541af7b8cc0e24ea8c0b`.
- The crate adds the runner's stage program, retry classification, progress events, cancellation and rollback state. It is a foundation, not a working product entry point.
- `concat-mcp/Cargo.toml` and `concat/Cargo.toml` do not depend on `concat-director`; the MCP backend and Forge/editor UI do not call `Runner`. There is no AUTO EDIT button yet.
- PR #110 validation snapshot: Chromium passed 2/2; CI format/locales/models and real-fixture analysis passed, engine tests/lints were in progress; Nix build was in progress. Build app for the merge commit was not independently verified through the connected workflow-run interface.
- Do not describe the AI Director as integrated or end-to-end ready until the runner is wired, the revise loop is implemented, and a real project is accepted through final export.

## Task C - revise loop: NOT STARTED (deferred)

- Current behavior: scripts/auto_director.py:1879-1883 raises
  PipelineError "rendered cut scored {score}/10; revision is required
  before publishing" when craft score < 7; docstring lines 68-69 say the
  same. (The prompt's "line 51-52" numbering was stale.)
- What exists to build on: `craft_critique`'s reply already carries
  `overall`, `scores{}`, `notes[]`, `tier`, `confidence` (see the selftest
  mock at auto_director.py:2180-2181); `watch_render` returns notes
  (1857-1859); continuity replace machinery with `exclude_ids` +
  `attempt_replace(slot_id, avoid)` already exists at auto_director.py:1126+
  - the revise loop's B-roll re-shop can reuse its shape. Max 2 revisions;
  per-slot notes addressed individually; ship CompletedWithWarnings (the
  runner type from Task B exists for the Rust side later).

## Task D - real E2E: NOT RUN (deferred)

Needs the pipeline runnable end to end (Kokoro TTS, real clips, the
14-point verification, runs/<timestamp>/report.json). Also needs a working
credential for any follow-up commits (KNOWN_ISSUES entries for failures).

## Quick verifications done this session (read-only)

- P0-014 (sounds_search): CONFIRMED wired - ENRICHMENT_TOOLS +
  RETRYABLE_TOOLS membership (auto_director.py:113-114, 130), SFX phase
  planning (616-618), execution with served-gate (1584-1602). No action.
- FAIL-02 (watch_render failure): current behavior confirmed - a
  watch_render refusal is retried per the retryable contract, then STOPS
  the run with the tool's words (auto_director.py:316-334, 1845-1856); it
  is not converted to a low craft score. Whether it should count as a
  failed critique (feeding the revise loop) is Task C's design decision.
- SCH-02: the canonical edit-plan schema is hand-maintained (see Step 3
  above) - not generated from Rust. Confirmed open.

## Environment notes

- Local Rust builds were not run in the current automation sandbox; use exact-head GitHub CI for source validation.
- Target-laptop proxy measurements and real Intel/AMD VAAPI tests require the actual hardware; hosted CI is not a substitute.
- Keep all credentials outside the repository and do not include private paths or account details in handoff notes.

## Next exact task

The forward work is the workstreams in
[`docs/DIRECTOR-INTEGRATION-PLAN.md`](DIRECTOR-INTEGRATION-PLAN.md), in
priority order:

1. Workstream A - the AUTO EDIT button gathers live stock (P0).
2. Workstream C - the watcher falls back to the cleared shelf when
   monetized (P0).
3. Workstream E - the export-vs-plan QC report (P0).
4. Workstream B - the button renders motion (P1).
5. Workstream D - Chromium linked motion clips (P1).
6. Workstream F - one OxiMedia crate, with a measured benefit (P2).

Independent of the plan, the release blocker still owed: run a real AI
Director project from brief through final export on the target laptop and
inspect the output, then measure 1080p long-GOP proxy behaviour and test
VAAPI on real hardware. Hosted CI is not a substitute for either.
