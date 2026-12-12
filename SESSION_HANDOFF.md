# SESSION_HANDOFF.md — exact resume point

If a new session starts: read AGENT_STATE.md, IMPLEMENTATION_LEDGER.md,
TEST_EVIDENCE.md and KNOWN_ISSUES.md first, then this file, then:

```sh
git -C /workspace/project/FUNCUT fetch origin
git -C /workspace/project/FUNCUT checkout main
git -C /workspace/project/FUNCUT pull --ff-only
```

## Where this stands — 2026-11-29, the `.17` cut

- PR #250 (`forge/all-signals-wired-2026-11-28`, head `f8188c0c`) is the
  `.17` release content: the 22-stage register, the three-shelf gather,
  the all-signals pass, the runner-truth sweep, and the four-commit
  review pass (the words-verify's transcript, the local-bin shelf's
  probe, the survey's spent maps, the window's corners, the `.17`
  ledgers). Its sandbox evidence is in TEST_EVIDENCE.md's `f8188c0c`
  entry; the engine lane on the exact head is the count of record.
- `v0.2.8-funcut.16` is published (28 November, the `#249` merge
  `7899ac4`). The next step is: merge #250 when its three required
  checks are green on the head, tag the MERGE commit
  `v0.2.8-funcut.17` (annotated, message `Concat 0.2.8-funcut.17`, the
  shape `.16` used), push the tag, and watch the Release workflow -
  the `.15` and `.16` runs both needed one Nix rerun ("runner lost
  communication" is the known class; the honest first move is the
  rerun button, and AGENTS.md says so).
- If the publish job regenerates the release body, restore the letter
  (`docs/RELEASE-LETTER-0.2.8-funcut.17.md`) plus the
  `.16.. .17` commit list
  (`git log --oneline v0.2.8-funcut.16..<merge>`), the rule the `.15`
  restoration set.
- After the release verifies (ten assets, `SHA256SUMS` matching the
  API digests, `manifest.json`, `install-linux.sh --list` seeing `.17`
  first, `/releases/latest` pointing at it), reconcile the ledgers in
  one docs-only commit: SESSION_HANDOFF (this file), TEST_EVIDENCE
  (the release run's own numbers), and any count the engine lane
  settled.
- Open product work is the target-machine acceptance list in
  KNOWN_ISSUES.md (proxy/Chromium performance on the antiX laptop, VAAPI
  on real hardware, and a real Director run). The translation backlog
  (about 4,256 warned lines) still stands.
- `main` requires the three `ci.yml` checks with `enforce_admins` on;
  force pushes and deletions are off. The `changes` job skips the
  engine lane for docs-only PR heads (`docs/*` and `*.md`), so the
  post-release reconciliation lands fast.

## Where this stood — 2026-11-23, the `.15` release

- The `.15` release tree is `573a661`; all seven checks on that commit are
  green (CI `45169594535`, Chromium `45169594539`, Build app `45169594545`).
  Docs-only follow-ups on `main` are tracked by their own runs.
- `v0.2.8-funcut.15` is the latest published release: ten assets, all
  downloadable, checksums matching GitHub's digests, manifest verified,
  and `install-linux.sh --list` sees `.15` first.
- The `.15` release workflow (`45163610747`) is fully green after a
  rerun: the first Nix job lost its hosted runner, the rerun passed Nix
  and the publish job, and every job is now success. The release body was
  restored to the letter plus the `.14.. .15` commit list.
- The latest green engine lane counts 2,286 workspace tests (13 skipped),
  9 documentation tests and 30 gRPC tests: 2,325 in all. `README.md` and
  `docs/TESTING.md` now carry that count.
- Open product work is the target-machine acceptance list in
  `KNOWN_ISSUES.md`: proxy/Chromium performance, VAAPI on real hardware,
  motion-clip and AI Director end-to-end runs, and publishing provenance.
- `main` requires the three `ci.yml` checks with `enforce_admins` on;
  force pushes and deletions are off. No pull request is required, so the
  gate covers PR merges rather than every direct push.

## Resume checklist

1. **Keep the `.15` release workflow green.** The Nix rerun and publish
   job passed; if the publish job ever regenerates the body, restore the
   release letter plus the `.14.. .15` commit list.
2. **Verify the final `main` HEAD**: read its check-runs; all seven must
   be success on the exact SHA.
3. **Keep the docs honest**: `README.md`, `docs/TESTING.md`,
   `KNOWN_ISSUES.md`, `AGENT_STATE.md`, `TEST_EVIDENCE.md` and
   `IMPLEMENTATION_LEDGER.md` must name the same commit, count and
   release state.
4. **Keep `main` branch protection aligned** with the three `ci.yml`
   checks and `enforce_admins`, as now configured; decide separately
   whether to require a pull request before merging.
5. **Do not claim target-machine acceptance or a real Director run**
   until one is recorded.

## Hard-won environment notes

- Use the checkout's own path (`git -C /workspace/project/FUNCUT ...` in
  this sandbox); do not assume the shell cwd.
- Background processes may be killed when a shell call returns: run long
  builds in the foreground with a generous timeout; cargo resumes
  incrementally across calls.
- `source scripts/funcut-env.sh` (repo-relative, after `bash
  scripts/setup-build-env.sh` once) before any cargo command in `src/`.
- `src/target` can reach 18 GB and leave little free space: check `df -h`
  and run `bash scripts/prune-dupes.sh` (hardlinks byte-identical
  rlib/rmeta duplicates; it reports only with `--dry-run`).
- This sandbox currently has no `cargo`/`rustc` and no `.ort-shared`;
  CI is the source of truth until the build environment is restored.
- Tool-output display can mangle brackets (a `[main]` once read as
  `ain]`): verify surprising bytes with `od -c` before declaring a bug.
- The token lives in the git credential store file; never write it into
  the repo. Do not print it.
