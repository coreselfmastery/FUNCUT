# Geneva master list — historical Geneva register

> **Migration status — 8 December 2026:** This document is preserved as the historical Geneva acceptance register. PR #342 proposes replacing the Geneva sidecar with Chromium; that migration is not yet release-accepted. The historical Geneva checkboxes below are not evidence that Chromium satisfies the same requirements. Keep every requirement open until its replacement implementation, regression test, and current-head CI/manual evidence are mapped explicitly. The current main branch still uses the legacy Geneva workflow naming while its rendered-example jobs exercise Chromium; see [PR #342](https://github.com/coreselfmastery/FUNCUT/pull/342).

> Counts and the canonical feature inventory live in
> [docs/FEATURES.md](docs/FEATURES.md). This page carries Geneva's own
> dated detail.

**Last reconciled:** 28 November 2026  
**Repository:** `coreselfmastery/FUNCUT`  
**Canonical implementation:** `src/crates/concat-motion`  
**Sidecar contract:** Geneva 1.6.0, pinned by the installer and CI dependency lock  
**Purpose:** Geneva's own current status page; the canonical whole-repo inventory is [docs/FEATURES.md](docs/FEATURES.md). The 1 November four-pillar audit remains historical evidence; its original “Findings register” and “What remains” sections are superseded by its 3 November postscript and this page.

## Executive status

Geneva is a substantial, integrated motion-rendering path, not a placeholder. The four pillars—Creative, Performance, Reliability and Agent—are implemented in the repository. The ten findings in the original 1 November register are recorded as closed in the 3 November postscript. The current Geneva workflow also exercises the real sidecar, rendered output, scene-quality floors and golden-frame comparisons.

**Do not interpret this as proof that every FUNCUT release requirement is complete.** This page is scoped to Geneva. It does not certify the separate full AI Director workflow, target-laptop performance, or the editor's general release readiness.

**Historical exact-main validation on `bd1de9d073e5ba198bffe1c837dcee806db0f777` (24 November 2026).** This commit merges PR #209. The exact-main CI run [45394932229](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932229) passed all three jobs: Format/locales/models, real-fixture analysis and Engine tests/lints. The Build app run [45394932347](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932347) passed Linux x86_64 and aarch64 builds, packaging and clean-distribution smoke tests. The Geneva run [45394932160](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932160) passed both the multi-layer rendered/inspected example and the pinned dependency-dance job. The release workflow run [45395003098](https://github.com/coreselfmastery/FUNCUT/actions/runs/45395003098) ran on this same commit for tag `v0.2.8-funcut.15`; tag validation, all three CI jobs, both Geneva jobs, both Linux package jobs, Nix, RustSec and Publish release all completed successfully. GitHub reports 18 check-runs on this SHA, all successful. This is CI and release-pipeline evidence; it is not a substitute for real target-hardware or real-project acceptance.

The branch API reports `main` protected and currently exposes these required status-check contexts with `enforcement_level=everyone`: `Format, locales and models`, `The analysis senses against real fixtures`, and `Engine tests and lints`. The detailed branch-protection endpoint was not readable through the connected GitHub access, so approval/conversation-resolution rules are not independently certified here.

## 1. Creative pillar — implemented

- [x] Motion vocabulary: named easing curves, spring curves and stepped timing.
- [x] Typography and kinetic text, including word/character staggering and karaoke timing.
- [x] Transition vocabulary: whip pan, zoom-through, inverse zoom, rack focus, velocity match and staggered exits.
- [x] Audio-driven motion with beat timing and authored-track-aware values.
- [x] Seeded procedural motion (Drift, Fluid and bounded Particles); deterministic seeds, no unseeded randomness in these render modules.
- [x] Nested compositions, scoped assets and repeated placements.
- [x] Principles lint and preset self-audit.
- [x] Storyboard/sequence planning with warnings for clamped or skipped choreography.

**Evidence:** `curve.rs`, `principles.rs`, `typography.rs`, `transition.rs`, `pulse.rs`, `noise.rs`, `sequence.rs`, `comp.rs`; detailed module-level evidence is in `audit/2026-11-01/geneva-four-pillars.md`.

## 2. Performance pillar — implemented

- [x] Content-sensitive cache identity includes comp data and referenced asset bytes.
- [x] Asset hashing streams in bounded chunks rather than loading large media files into memory.
- [x] Nested-scene/reel cache identity includes the scene inputs and nested asset content.
- [x] Cache publication uses unique temporary paths and atomic rename; manifest is the completion sentinel.
- [x] Cache budget and LRU eviction are bounded/configurable; stale interrupted work is swept.
- [x] Ranged/farm rendering uses independently staged parts and joins without re-encoding where the render can be split.
- [x] A render that cannot be safely split is refused with a diagnostic rather than silently producing a wrong result.

**Important operational truth:** a Geneva cache hit still requires the live sidecar to answer its version query. The cache avoids rendering; it is not a sidecar-free offline renderer. This is intentional and documented in the source.

**Evidence:** `geneva.rs`, `cache.rs`, `hash.rs`, `reel.rs`, `sequence.rs`, and `docs/PERFORMANCE.md`.

## 3. Reliability pillar — implemented, with known boundaries

- [x] Input/schema validation before rendering; missing assets are refused with actionable diagnostics.
- [x] Sidecar calls have bounded timeouts and a circuit breaker.
- [x] Stable diagnostic codes and fix guidance are returned to callers.
- [x] Deterministic seeded motion and repeat-render checks.
- [x] Atomic cache publication and interrupted-cache cleanup.
- [x] Scene-quality regression: ten reference scenes rendered and held to recorded quality floors.
- [x] Golden-frame regression: committed board rendered at fixed instants and compared with DSSIM; a repeated frame is checked for identical bytes.
- [x] CI asserts rendered example reports, frame dimensions/content and output existence instead of treating process exit alone as proof.

**Known boundaries, not silently “fixed”:**
- Shape gradients are reduced to a representative colour by the Geneva bridge. PR #84 is merged to `main` (merge commit `c45ac873`). Non-markup comps now route to native; mixed markup comps with native-only features are refused rather than silently degraded. True Geneva support for those mixed cases remains a separate feature.
- `absolute_position` folds static ancestor translations into child positions, including children with no own position. The follow-on `translated_position_track` path now applies the same accumulated offset to every animated child position keyframe (12 November 2026). Animated parent transforms and inherited scale/rotation still route to native because those cases require hierarchy-aware composition.
- Geneva's PNG-sequence output carries alpha. The `alpha` request field is retained in cache/manifest identity, but does not change Geneva's RGBA pixels.
- A missing sidecar can fall back to the native compositor only for content that native supports. Native fallback is not equivalent to Geneva markup/CSS rendering.
- A golden update is a reviewed change: do not refresh reference images merely to silence a failing visual regression.

## 4. Agent pillar — implemented

- [x] MCP-facing motion operations expose probing/planning/preview/bake/reel capabilities through the motion stack.
- [x] Critique output can carry validated, bounded patch operations.
- [x] The agent CLI has a `fix` path that applies valid patch operations, uses prose fallback where appropriate, skips unapplicable fixes with a reason, and reports remaining problems.
- [x] The sense/critic bridge validates patch shape and does not invent numeric patch values from unmeasured visual guesses.
- [x] Tool descriptions document the supported critique/edit/fix workflow.

**Interface distinction:** the apply-fix implementation is the agent CLI's `fix` verb, paired with the existing edit path. A separate MCP tool named `motion_fix` was deliberately not added because it would duplicate that existing door. Do not list the absence of a separately named MCP action as an unimplemented engine feature.

## 5. Original ten findings — disposition

The historical audit's 3 November postscript records all ten as closed. The source tree was rechecked on 11 November for the key implementation paths.

| # | Original finding | Current disposition |
|---:|---|---|
| 1 | Cache hit requires live sidecar | **Closed as an intentional contract**; comment documents version lookup before cache use. |
| 2 | Two definitions of bake key | **Closed**; obsolete `Comp::cache_key` removed; manifest hash + assets comparison is authoritative. |
| 3 | Ranged bakes shared a staging path | **Closed**; per-writer unique `cache::part_path`. |
| 4 | Explicit scene `at` bypassed overlap warning | **Closed**; plan warns when authored placement defeats a requested cross; preserves the author's placement. |
| 5 | Sequence duration disagreed with choreography | **Closed**; layout and plan use the same overlap arithmetic. |
| 6 | Single-frame render leaked scratch directory | **Closed**; frame is copied to output/deterministic temp destination and scratch is cleaned. |
| 7 | Geneva alpha flag looked like a rendering promise | **Closed as documentation/contract clarification**; Geneva always emits RGBA PNG frames. |
| 8 | Retired-directory naming could collide/mangle paths | **Closed**; publish path uses unique temporary part + rename; no retired directory scheme. |
| 9 | Interrupted bake directories escaped eviction | **Closed**; stale no-manifest work and stale part files are swept; recent in-flight work is protected. |
| 10 | Sidecar discovery ignored executable permission | **Closed**; discovery selects runnable candidates and has a regression test. |

The detailed rationale and regression-test names are retained in the historical audit's “Postscript — the register, closed: 3 November 2026”. If a future code change reopens one of these behaviours, reopen the row and add a regression test; do not erase the history.

## 6. CI and acceptance evidence

The canonical workflow is `.github/workflows/geneva.yml`. It has two jobs:

1. **The multi-layer example, rendered and inspected:** installs the pinned sidecar, runs `cargo test -p concat-motion`, plans and renders the multi-layer reel, asserts the report, inspects frames/styles, runs the ten-scene quality regression and runs the golden-frame DSSIM suite.
2. **The dependency dance, pinned and green:** provisions pinned native dependencies, tests `concat-motion`, `concat-core` and `concat-mcp`, then renders the example under the full dependency environment.

**Observed evidence at this reconciliation:**
- PR #81's five required checks all completed successfully on head `1035fb68`; PR #81 merged as `66cc89d2`.
- PR #83's five required checks all completed successfully on head `9fc16e79`; PR #83 merged as `e3114ca8` after its branch was reconciled with the then-current `main`.
- PR #84 merged as `c45ac873`. Its main-commit Geneva rendered-example and dependency-dance jobs both passed in run `42979489279`. Both Linux x86_64 and aarch64 build jobs passed. The general Rust engine/clippy job remained in progress at the last poll; verify it before calling the whole merged commit fully green.
- PR #85 passed all five CI checks on head `d8877703` and merged as `cf82462c`; its selection-time refusal explanation and regression test are now on `main`.
- PR #80 passed all five PR CI checks and merged as `dce1a750`; its native still-image bake-cache fix is on `main`.
- PR #86 passed all five PR CI checks, including the hosted 1080p30 benchmark smoke and workspace clippy, then merged as `cc48ce81`. The installer refuses an unverified sidecar when no SHA-256 tool is available; hosted benchmark correctness is not antiX laptop performance evidence.
- PR #88 merged to `main` as `56bde7c85e9fedc817092e2fdad59a3c19aeb09f`: per-timeline zoom, horizontal/vertical scroll, tool, snap, lane sizing, playhead and clip selection are cached/restored, with switching/removal regression tests. The exact merge commit is validated separately below: main CI passed 3/3 jobs, Geneva passed 2/2 jobs, and Build app passed Linux x86_64 and aarch64.
- PR #80 passed all five PR CI checks and merged as `dce1a750`; native still-image pixels are cached across bake frames, with a regression test proving the cache avoids rereading the source.
- PR #81 and PR #83 are historical merged prerequisites. The current main baseline is the later PR #88 merge `56bde7c85e9fedc817092e2fdad59a3c19aeb09f`; fresh checks on that exact merge commit remain a release-gate item.

**12 November 2026 follow-up refresh (supersedes the older main snapshots above):** `main` is `cbcf821e465c265aef26071be3350fe239619aaf`. Geneva passed both jobs in run `43236482716`; Build app passed Linux x86_64 and aarch64 in run `43236482829`, including package and clean-distribution smoke tests; Nix passed `nix build` and binary-link validation in run `43236482693`. General CI run `43236482894`: Format/locales/models and real-fixture analysis passed; workspace Clippy passed, but test-binary compilation was still running at the last poll, with unit tests, documentation examples and gRPC checks not yet started. PR #101 merged as this main commit and corrected the Nix swap threshold and codegen-unit setting after the earlier Nix failure on `a29f44ad`. The current main commit's release workflow has not run: the release tracker subsequently records `v0.2.8-funcut.12` at `6f9ab45fb0916f44675f10769351d911e0e7f75b`; current `main` is 27 commits ahead, so that release does not certify the current main tree. The release asset listing could not be independently verified through the connected tools. Treat earlier SHA/check links as historical evidence only.



**12 November 2026 follow-on implementation:** after PR #99, `main` advanced through the proxy-scrub and proxy-codec improvements and the Geneva follow-on commit `7497922b93dbff68c9cd4fef04ee7f13b4364023`, which offsets animated child position keyframes by their static ancestor translations. This closes that specific flattened-timeline gap. Animated parent transforms and inherited scale/rotation remain unsupported. The older CI snapshot above is evidence for its recorded SHA only; it is not a validation claim for these later commits.

**17 November 2026 historical follow-up:** PR #166's head `154f8f802211177e625e140026735819ff2ac33e` completed the full CI and Geneva workflows; the exact-main evidence for that snapshot is retained above as historical validation. It is superseded by the 18 November current-main runs and must not be used to claim the current dependency setup is green.

**18–19 November 2026 follow-up:** PR #167 merged as `08c77063c361a8e91a0b83b0897ed8a211c8ecd4`, then PR #169 merged as `f13305fc1931e88d79bafd4112118fd0f9b8c19c`. PR #169's head passed all three CI jobs, both Geneva jobs, and both Linux package architectures (runs [44364031838](https://github.com/coreselfmastery/FUNCUT/actions/runs/44364031838), [44364031575](https://github.com/coreselfmastery/FUNCUT/actions/runs/44364031575), [44364031794](https://github.com/coreselfmastery/FUNCUT/actions/runs/44364031794)). The 1.28.0 HTTP 404 is resolved in the merged dependency pins. Exact-main push-triggered runs on merge SHA `f13305fc` were not retrievable through the connected workflow interface, so do not call the merge SHA independently validated.

**19–20 November 2026 follow-up:** PR #170 merged as `e54e767562c7c0c963436be95149feb4d6a74e0f`, carrying full-result-page stock selection, measured-duration refusal, per-take footage planning, explicit no-B-roll handling, and preview/revise before export. PR #172 (the AUTO EDIT Director handoff and voice-signal evidence) and PR #173 (the `sherpa-onnx` 2.x migration that clears the RustSec gate) have both since merged, along with #175 and #176. The old main's seven check-runs were six successes and one real-fixture analysis cancellation at `timeout-minutes: 15`; PR #176 raised that limit to 30 minutes, and the job has passed in under two and a half minutes on PR heads since.

## 7. Remaining work — Geneva scope

No item from the original ten-finding register is currently listed as open. The following are the remaining validation/roadmap boundaries, not claims that the closed findings are still broken:

- [x] Historical 12 November baseline `cbcf821e465c265aef26071be3350fe239619aaf`: Geneva, Nix and Linux x86_64/aarch64 packaging passed on that exact SHA; general CI's format/locales/models and real-fixture jobs passed, with engine tests still running at the last poll. This is historical evidence, not current-main validation.
- [x] Historical 23 November snapshot (`fa68c059`): superseded by the exact-main reconciliations in Sections 11–12. Its target-machine and real Director acceptance gaps remain open.
- [x] Historical scene-quality and golden-frame gates passed on the 12 November baseline in Geneva run `43236482716`; keep these mandatory on every relevant future change and review any intentional golden/quality-floor update.
- [x] PR #169's head passed both Geneva jobs, including dependency-dance, rendered examples, scene-quality floors and golden-frame DSSIM in [run 44364031575](https://github.com/coreselfmastery/FUNCUT/actions/runs/44364031575); exact-main push validation remains unverified.
- [ ] Run and record representative timing/memory measurements on the target low-memory Linux machine for realistic 1080p motion workloads. PR #86 is merged: the reproducible cold 1080p30 Geneva benchmark records machine, sidecar version, wall time, output size and sampled process-tree RSS. Hosted CI proves correctness, not target-device speed; a real antiX run remains required.
- [x] Mixed markup comps that also use native-only shape gradients, mattes, effects, paths or masks are refused by Geneva bake/frame instead of being silently degraded; PR #84 shipped the safe refusal and native fallback for non-markup comps. PR #85 added the selection-time explanation and regression test; it merged as `cf82462c`.
- [ ] Optional future feature: implement true Geneva rendering support for those mixed markup/native-only cases. This is a feature-parity enhancement, not a silent-degradation blocker while the refusal remains in place.
- [ ] Decide whether mixed markup needs full inherited transform parity; static ancestor translations and animated child position keyframes under those static translations are now folded into child positions (PR #92 and follow-on commit `7497922b`). Animated parent transforms and inherited scale/rotation still require native fallback or future Geneva composition work. The native fallback cannot be used for HTML/CSS comps.
- [x] PR #84 makes `needs_markup()` recursive so nested HTML sub-comps do not incorrectly fall back to native when the sidecar is missing; regression coverage is included.
- [ ] If offline cache use without the sidecar is desired, change the version/key contract deliberately and test compatibility; current behaviour intentionally requires the sidecar.
- [ ] Keep Geneva 1.6.0 pin, checksum, installer, package contents and supported platform binaries aligned whenever the sidecar is upgraded.
- [x] PR #86 merged as `cc48ce81`: the optional sidecar install fails closed when neither `sha256sum` nor `shasum` is available, and CI checks installer syntax and pin parity.

## 8. Separate FUNCUT work — not Geneva blockers

These must remain on the broader FUNCUT release tracker, not be misreported as Geneva defects:

- Native Lottie/dotLottie playback — PR #91 merged as `4a65a7b0`; bounded JSON/dotLottie playback and explicit unsupported-feature diagnostics are implemented. This is not full After Effects/Bodymovin parity.
- Timeline Motion clips — PR #97 merged as `ea589c73`; the Motion page and validated AddMotionClip command are on main. The PR reports metadata preservation, undo/redo, save/reopen regression coverage, preview and final-export bake paths. Real-project acceptance should still be included in the broader AI Director/export validation.
- Per-timeline view-state isolation — PR #88 merged as `56bde7c8`.
- Export queue and explicit timeline picker — PR #96 merged as `30a91b06`.
- Linux VAAPI encode integration — PR #95 merged as `48cdcd89`; real Intel/AMD hardware validation remains outstanding.
- 1080p proxy performance measurements on the actual antiX laptop, including H.264 versus MJPEG tradeoffs.
- Full AI Director brief-to-final-export acceptance.

## 9. Definition of Geneva-ready

Geneva is ready for a release candidate only when the following evidence is current on the same main commit:

- [x] Historical 12 November baseline `cbcf821e465c265aef26071be3350fe239619aaf`: Geneva example/dependency-dance, Nix and Linux x86_64/aarch64 package smoke checks passed on that exact SHA. General CI format/locales/models and real-fixture jobs passed; engine tests were still in progress at that historical poll.
- [x] Historical 23 November snapshot (`fa68c059`): superseded by the exact-main reconciliations in Sections 11–12. Its target-machine and real Director acceptance gaps remain open.
- [x] Historical Nix/RustSec snapshot on `c8505e02` is superseded by the 24 November release-run evidence in Section 11. The latest audit recorded 11 allowed unmaintained/yanked warnings; the current-main exact-SHA coverage is updated in Section 12.
- [x] Historical scene-quality and golden-frame checks passed on the 12 November baseline in Geneva run [43236482716](https://github.com/coreselfmastery/FUNCUT/actions/runs/43236482716).
- [x] PR #169's head scene-quality and golden-frame reports are retained in Geneva [run 44364031575](https://github.com/coreselfmastery/FUNCUT/actions/runs/44364031575); these are PR-head reports, not exact-main push evidence.
- [x] Mixed markup comps that contain native-only features are explicitly refused with a useful diagnostic; PR #85's selection-time explanation and regression test merged as `cf82462c`.
- [x] The pinned sidecar installed and was discovered in the Linux x86_64 and aarch64 package builds on the historical 12 November baseline (run [43236482829](https://github.com/coreselfmastery/FUNCUT/actions/runs/43236482829)); these artifacts do not validate the current main SHA.
- [ ] Target-machine timing/memory evidence is attached, or release notes clearly state that only hosted correctness—not target-device performance—has been validated.
- [x] The `v0.2.8-funcut.14` tag is pushed at `7ef266f` (2026-11-23) and its release workflow passed the required CI lanes before the package jobs; `.13` remains the last published release until those jobs finish. `main` now carries the native CPU 3D scene layer (`61057bb`), so `.15` is the complete latest tree. Target-hardware acceptance and a real Director project run remain open, and the release notes say so.

## 10. Exact-main reconciliation — 23 November 2026

The original ten Geneva audit findings remain closed; the items above are validation and roadmap boundaries, not silently reopened defects.

| Gate | Current evidence | Status |
| --- | --- | --- |
| Creative / rendered examples | PR #200 head Geneva run [45036672897](https://github.com/coreselfmastery/FUNCUT/actions/runs/45036672897) and exact-main Geneva run [45047192665](https://github.com/coreselfmastery/FUNCUT/actions/runs/45047192665); the exact-main multi-layer example and dependency-dance jobs both passed. | CI-verified on main |
| Format, locales and models | Exact-main CI run [45047192734](https://github.com/coreselfmastery/FUNCUT/actions/runs/45047192734), job passed. | CI-verified on main |
| Real-fixture analysis | Exact-main CI run [45047192734](https://github.com/coreselfmastery/FUNCUT/actions/runs/45047192734), job passed, including the Auto Director safety self-test and analysis fixtures. | CI-verified on main |
| Engine tests and lints | Exact-main CI run [45047192734](https://github.com/coreselfmastery/FUNCUT/actions/runs/45047192734): 2,246 workspace tests passed, 13 skipped and one slow; gRPC tests 30/30 passed; workspace and gRPC Clippy, documentation examples and generated-plan schema checks passed. | CI-verified on main |
| Linux x86_64 / ARM64 packages | Exact-main Build app run [45047192666](https://github.com/coreselfmastery/FUNCUT/actions/runs/45047192666), both architecture jobs passed. | CI-verified on main |
| Nix package | Latest successful Nix run [45007325513](https://github.com/coreselfmastery/FUNCUT/actions/runs/45007325513) used `c8505e021f72824bfe5f6a08dda141522b2db690`, not the current merge SHA. PR #202 runs Nix on updated head `53213b2dcec42ab323ef6f87ea14fab4aac36c71` in [run 45053366736](https://github.com/coreselfmastery/FUNCUT/actions/runs/45053366736); it is still in progress. | Not verified on current main yet |
| RustSec | Latest successful audit [45007325573](https://github.com/coreselfmastery/FUNCUT/actions/runs/45007325573) used `c8505e021f72824bfe5f6a08dda141522b2db690` and had 11 allowed maintenance/yank warnings. Fresh audit [45052190027](https://github.com/coreselfmastery/FUNCUT/actions/runs/45052190027) on the prior PR #202 head failed on `RUSTSEC-2026-0592` (`url 2.5.8`, patched in `2.5.9`). Updated head `53213b2dcec42ab323ef6f87ea14fab4aac36c71` passed RustSec in [run 45053366735](https://github.com/coreselfmastery/FUNCUT/actions/runs/45053366735); 11 allowed warnings remain (nine unmaintained crates, two yanked versions). The fix is not yet merged or validated on main. | PR-head audit passes; main still blocked pending merge and exact-main run |
| Target hardware | No real antiX/low-memory-machine Geneva timing or memory run is attached. | Not verified |
| 1080p long-GOP proxy scrubbing | Source implements desktop proxies on by default, scrub proxies on by default, MJPEG as default codec, a 250 ms scrub linger and an original-frame refresh after a paused scrub. ReaderPool unit tests cover proxy selection/fallback; no measured interactive 1080p long-GOP benchmark on the target machine is recorded. | Implemented and unit-tested; product performance not verified |
| Full AI Director acceptance | PR #200 adds the creative contract and independent acceptance; its PR-head CI passed all seven checks. The real-fixture safety self-test is not a real brief-to-export project on the target machine. | Implemented and CI-tested; E4 product acceptance not verified |

**Historical merge-control finding (23 November):** that API snapshot reported `enforcement_level=off` and no required contexts. The later 24 November branch response, retained in the executive status above and Section 12, reports `main` protected with three required contexts and enforcement level `everyone`. The detailed protection endpoint returns 403 through this connection, so approval, admin, conversation-resolution and force-push/delete rules are not independently confirmed here.

**Historical release finding (before `.15`):** `.13` was then the latest verified published tag. Section 11 records the later `.15` publication; target-machine and real-project acceptance remain open.
**Status rule:** never mark the whole FUNCUT product “ready” from this Geneva checklist alone. This page certifies only the Geneva motion-rendering subsystem and its stated boundaries.


## 11. Exact-main reconciliation — 24 November 2026

This is the 24 November snapshot. Section 12 is the newer exact-main reconciliation; earlier SHAs and run links remain historical evidence only.

| Gate | Exact evidence on `bd1de9d073e5ba198bffe1c837dcee806db0f777` | Status |
| --- | --- | --- |
| Geneva sidecar, motion tests and dependency environment | Geneva run [45394932160](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932160), both jobs passed. | CI-verified on main |
| Rendered multi-layer example, scene-quality floors and golden-frame DSSIM | The “multi-layer example, rendered and inspected” job in [45394932160](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932160) passed all steps. | CI-verified on main |
| Format, locales, models and signal self-tests | CI run [45394932229](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932229), job passed. | CI-verified on main |
| Real-fixture analysis and Director safety self-test | CI run [45394932229](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932229), job passed. This is fixture/self-test coverage, not a real Director production. | CI-verified on main |
| Workspace tests, Clippy, docs and gRPC | Engine job in [45394932229](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932229) completed successfully, including workspace tests, workspace/gRPC Clippy, doctests, plan-schema check and gRPC tests. | CI-verified on main |
| Linux x86_64 and aarch64 packages | Build app run [45394932347](https://github.com/coreselfmastery/FUNCUT/actions/runs/45394932347), both architecture jobs passed package and clean-distribution smoke steps. | CI-verified on main |
| Nix package and binary links | Release run [45395003098](https://github.com/coreselfmastery/FUNCUT/actions/runs/45395003098), Nix job passed on the same SHA. | CI-verified on main |
| RustSec dependency audit | Release run [45395003098](https://github.com/coreselfmastery/FUNCUT/actions/runs/45395003098), audit step passed on the same SHA. | CI-verified on main |
| Release assembly | Release run [45395003098](https://github.com/coreselfmastery/FUNCUT/actions/runs/45395003098), manifest, checksums, desktop-entry check, notes and publish steps passed. The published `v0.2.8-funcut.15` release lists ten assets. | CI-verified / published |
| Required main checks | Branch API exposes the three required contexts listed above with enforcement level `everyone`. | API-verified |
| Target-machine timing and memory | No real antiX/laptop Geneva timing or memory capture is attached. Hosted render benchmarks do not establish target-device speed. | Not verified |
| 1080p long-GOP proxy scrubbing | Proxy defaults and the 250 ms pause/original-frame restoration path are implemented and unit-tested; no measured interactive target-laptop before/after result is attached. | Implemented and unit-tested; product performance not verified |
| Full AI Director production | Real-media brief/script through footage, motion, sound, editable timeline and final export still needs an end-to-end acceptance run. | Not verified |
| Motion-clip editing acceptance | Metadata edit, save/reopen, in-page preview and final-export round-trip acceptance remain open in `KNOWN_ISSUES.md`. | Not verified |

The Geneva implementation boundaries remain unchanged: mixed markup/native-only cases are refused rather than silently degraded; animated parent transforms and inherited scale/rotation are not fully represented by the Geneva bridge; the sidecar is still required for its version/cache contract. These are documented limitations, not silently completed features. Keep the native fallback/refusal behaviour and its tests intact.

## 12. Exact-main reconciliation — 25 November 2026

**Current main:** `9a6d7874d1dda0af0557296b6732b87a1bd8a25b` (merge of PR #220, head `f08aa4e29fa9a4ba973e0d4a2d30029d8156c0cf`). This section supersedes current-main and release-status claims in Sections 7, 9, 10 and 11. The statuses below are the observed state at this reconciliation; in-progress jobs are not green.

| Gate | Exact evidence on `9a6d7874` | Status |
| --- | --- | --- |
| Format, locales and model inventory | CI run [45665365086](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365086), job `Format, locales and models` passed. Log: locale check passed with 4,251 untranslated English-equivalent lines warned (not failed); `scripts/models.py --check` reports 51 models / 5.06 GB; the visual-sense self-test and release-gate checks passed. | CI-verified on main |
| Real-fixture analysis and Director safety | CI run [45665365086](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365086), real-fixture job passed. The `auto_director.py --self-test` rendered synthetic projects and exercised refusal, retry/revision and speech-verification scenarios; it is not a real user project with configured external providers. | CI-verified; E4 acceptance not verified |
| Engine tests and lints | First attempt [job 139385976608](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365086/job/139385976608) ended when the hosted runner shut down (exit 143) during test-binary build; no Rust compiler or test failure was reported. Retry [job 139410444366](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365086/job/139410444366) is active at workspace Clippy; test build, workspace tests, doctests, plan-schema and gRPC checks remain pending. | Retry in progress; not green |
| Geneva sidecar, motion tests and dependency environment | Geneva run [45665365144](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365144), both jobs passed. | CI-verified on main |
| Rendered example, scene-quality and golden frames | The Geneva multi-layer job in [45665365144](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365144) rendered and inspected the example; all golden frames held at DSSIM 0.00000. Its cold hosted 1080p30 benchmark reported 38.546 s render time, 760.3 MiB sampled process-tree RSS and a 4,337,591-byte output on GitHub's Ubuntu runner. This is a renderer benchmark, not an interactive antiX scrubbing benchmark. | CI-verified on hosted runner |
| Linux aarch64 package | Build app run [45665365184](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365184), ARM64 job passed build, package creation and clean-distribution `concat --version` / `concat --smoke` checks. | CI-verified on main |
| Linux x86_64 package | Build app job [139385977733](https://github.com/coreselfmastery/FUNCUT/actions/runs/45665365184/job/139385977733) completed build, Geneva sidecar, staging, smoke test, x86_64 instruction-set scan, Arch/Linux package creation and clean-distribution smoke. | CI-verified on main |
| Nix package | No Nix run was triggered for this main push because `nix.yml` is path-filtered and the merge did not touch its watched inputs. The latest exact-main release evidence is the 24 November `.15` release run [45395003098](https://github.com/coreselfmastery/FUNCUT/actions/runs/45395003098) on the preceding main SHA, not `9a6d7874`. | Not re-run on current SHA |
| RustSec dependency audit | No audit run was triggered for this main push because `security-audit.yml` is path-filtered. The 24 November `.15` release run [45395003098](https://github.com/coreselfmastery/FUNCUT/actions/runs/45395003098) passed on the preceding main SHA. Its prior standalone audit reported 11 allowed unmaintained/yanked warnings; it did not suppress vulnerability findings. | Not re-run on current SHA; warnings remain triaged |
| App release | Latest published app release is [`v0.2.8-funcut.15`](https://github.com/coreselfmastery/FUNCUT/releases/tag/v0.2.8-funcut.15), published 23 November with ten assets. The Release workflow is tag-triggered; no app release has been built/published for `9a6d7874`. | Published release is older than current main |
| Model mirror | Manual `Mirror models` run [45644419485](https://github.com/coreselfmastery/FUNCUT/actions/runs/45644419485) passed on branch head `284fb0f0`; `models-v1` contains 51 uploaded assets, all with SHA-256 digests (5,061,118,164 bytes total). The current main format job independently checks the 51-row manifest. | CI-verified mirror; current manifest checked |
| Required main checks | The branch API reports `main` protected and exposes the three required contexts: Format/locales/models, real-fixture analysis and Engine tests/lints, with enforcement level `everyone`. The detailed protection endpoint returned 403 to this connection, so approval/conversation-resolution settings were not independently re-read. | Partially API-verified |
| Geneva boundaries | Mixed markup/native-only cases remain explicitly refused rather than silently degraded; animated parent transforms and inherited scale/rotation are not fully represented by the bridge; the live sidecar version query remains part of the cache contract. | Implemented guardrails; feature boundaries remain |
| Target laptop / 1080p long-GOP | Proxy defaults, MJPEG proxy codec, pause linger and original-frame restoration are implemented and unit-tested. No measured interactive long-GOP before/after run on the actual antiX laptop is attached. | Product acceptance not verified |
| Full AI Director production | The Director skill now includes `sense_visual`, `sense_sound` and `sense_sound_model` planning/measurement workflows, with 117 catalogue tools / 109 served and signal-consumer guards. CI synthetic safety tests pass, but no real brief/script + voiceover + providers + footage + motion + audio + editable timeline + inspected export acceptance is recorded. | Integrated/source-tested; E4 not verified |
| Motion-clip round trip | AddMotionClip and the Motion page are implemented; real-project metadata edit, save/reopen, preview and final-export acceptance remain open. | Not verified |
| Hardware acceleration | NVDEC/VAAPI/NVENC selection and fallback code exist; actual Intel/AMD/NVIDIA hardware behavior and performance remain unverified. | Not verified |
| Model provenance | `models-v1` mirror assets are digest-pinned; 26 of the 30 visual-shelf entries remain operator-sourced and are pinned on first download rather than having an independently verified upstream digest. | Partially verified; provenance follow-up open |

**Geneva scope conclusion:** the Geneva CI/render path is green on this exact main SHA. That does not close target-machine performance, complete AI Director production, motion-clip round-trip or hardware acceptance. Do not mark FUNCUT release-ready until those E4 gates have evidence.

## 13. Exact-main reconciliation — 28 November 2026

This is the current review of `main` as of 28 November. It supersedes the
current-main status in earlier sections; their older SHAs and links remain
historical evidence. The main commit itself is dated 26 November.

**Current main:** `da544297c4a1f33f8e29defa0301ad0ee9f011e5` (merge of PR #243).
Exact-main push workflows: CI [45895570099](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570099),
Geneva [45895570075](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570075),
Build app [45895570052](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570052).
All seven check-runs completed successfully on this SHA.

| Gate | Exact evidence on `da544297` | Status |
| --- | --- | --- |
| Format, locales and model inventory | CI run [45895570099](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570099): `cargo fmt --check` passed; locale check passed with 4,256 English-identical lines warned (not failed); `scripts/models.py --check` reported 51 models / 5.06 GB on `models-v1`. | CI-verified on main |
| Signal matrix and sense self-tests | The same CI job passed the matrix and sense self-tests. It reports 76 sense readings and 67 requested by AUTO EDIT (88%); nine are not requested by the spine. **Important:** current main invokes `scripts/check-signal-coverage.py` without `--require-button`, so the job enforces catalogue/matrix drift but does not fail on those nine unrequested actions. PR #246 proposes the stricter `--require-button` ledger; that PR is not merged as of this reconciliation. | CI-verified for matrix/self-tests; full button-consumption gate not enforced on main |
| Real-fixture analysis | CI job [140168493501](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570099/job/140168493501) passed. The synthetic Director acceptance self-test recorded 14/14 verification checks, 17 plan actions executed and two skipped, two revision passes and three renders. It deliberately exercised a low-confidence heuristic critic and recorded warnings. This is synthetic fixture/safety evidence, not a real user's brief-to-export production. | CI-verified fixtures; real-project acceptance not verified |
| Engine tests and lints | CI job [140168493574](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570099/job/140168493574) completed 2,368 workspace tests passed, 13 skipped, one slow; workspace/gRPC Clippy, docs/schema checks passed; gRPC tests 30/30 passed. | CI-verified on main |
| Geneva motion stack and dependency environment | Geneva run [45895570075](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570075), both jobs passed: 640 motion-stack tests and 641 in the pinned dependency environment, each with five ignored tests. | CI-verified on main |
| Geneva rendered example and golden frames | The multi-layer rendered/inspected job in [45895570075](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570075) produced a 4,337,591-byte output; all golden frames held at worst DSSIM 0.00000. The cold hosted 1080p30 render measured 28.833 seconds and 759.7 MiB sampled process-tree RSS. This is hosted rendering evidence, not interactive target-laptop scrubbing. | CI-verified on hosted runner |
| Linux x86_64 and aarch64 packages | Build app run [45895570052](https://github.com/coreselfmastery/FUNCUT/actions/runs/45895570052): both architecture jobs passed build, package and clean-distribution smoke checks. | CI-verified on main |
| Nix package | No Nix run was triggered for this main SHA because `nix.yml` is path-filtered and the merge did not change its watched inputs. PR #246 changes the Nix workflow and its Nix run is separate PR-head evidence, not current-main evidence. | Not re-run on current main |
| RustSec | No dependency-audit run was triggered for this main SHA because `security-audit.yml` is path-filtered. PR #246's audit is PR-head evidence only. The last published-release audit is on an older SHA. | Not re-run on current main |
| Model mirror | The last manual mirror run [45644419485](https://github.com/coreselfmastery/FUNCUT/actions/runs/45644419485) passed on branch head `284fb0f0`, publishing 51 digest-pinned assets to `models-v1`; current main independently checks the 51-row manifest. | Mirror CI-verified on its recorded branch; manifest CI-verified on main |
| App release | Latest published release remains [`v0.2.8-funcut.15`](https://github.com/coreselfmastery/FUNCUT/releases/tag/v0.2.8-funcut.15), on the older SHA `bd1de9d073e5ba198bffe1c837dcee806db0f777`. No release/tag artifacts have been published for `da544297`. | Published release is older than current main |
| Required main checks | The branch API reports `main` protected with the three required contexts: Format/locales/models, real-fixture analysis and Engine tests/lints, enforcement level `everyone`. The detailed branch-protection endpoint remains unavailable to the connected integration (403), so approval/admin/conversation-resolution rules are not independently certified. | Partially API-verified |

**Separate open work as of this reconciliation:** PR #246 (`audit/all-signals-2026-11-27`) is the only open PR at the time of review. Its original head `67148b6b` has been updated during this run with a licensing-safe default for the new headless `auto_edit` tool; the resulting checks are not yet complete. Its Geneva/Nix/security and other PR-head results must not be substituted for exact-main evidence. The PR changes many files and has no formal review submission; keep it open until its complete checks, patch review and merge requirements are satisfied.

**Separate FUNCUT release requirements still open:**

- No real Forge AI Director production has yet demonstrated a real narration/script and media project through asset selection, motion, captions, music/SFX, editable timeline landing, independent acceptance and final export without manual recovery.
- No interactive 1080p long-GOP scrubbing benchmark on the target antiX laptop is attached. Proxy defaults, MJPEG proxy selection and paused original-frame restoration are implemented and unit-tested, but actual proxy generation, seek latency, pause restoration, memory and sustained playback remain unverified. Do not claim a speedup without repeatable measurements.
- Motion-clip command/page implementation exists; real-project metadata editing, save/reopen, in-page preview and final-export round-trip acceptance remain open.
- Per-clip stock licensing/provenance, applicable person/property releases and provider-terms checks remain incomplete for monetized publishing.
- VAAPI/NVDEC behavior and fallback still need physical Intel/AMD/NVIDIA hardware validation.
- Native Lottie/dotLottie support is bounded playback with explicit unsupported-feature diagnostics, not full After Effects/Bodymovin parity.

The original ten Geneva findings remain closed. The documented Geneva boundaries in Section 3 remain in force: mixed markup/native-only cases are refused rather than silently degraded, animated parent transforms and inherited scale/rotation are not fully represented by the Geneva bridge, and the pinned sidecar remains required for its version/cache contract. This section does not certify overall FUNCUT release readiness.

### Same-day postscript — PR #246 merged

Later on 28 November, PR #246 (`audit/all-signals-2026-11-27`) merged as
`13295fa3` ("Merge pull request #246 from coreselfmastery/audit/all-signals-2026-11-27").
The `da544297` evidence above remains the last completed exact-main push
record; the merge commit's own push workflows were still running when this
was written. The merged PR-head checks on `ce495ed6` (whose tree is identical
to the merge, since `main` had not moved past the PR's base) all completed:
CI run [46097714534](https://github.com/coreselfmastery/FUNCUT/actions/runs/46097714534)
passed `Format, locales and models`, the real-fixture analysis and
`Engine tests and lints`; Geneva run [46097714538](https://github.com/coreselfmastery/FUNCUT/actions/runs/46097714538),
Build app run [46097714557](https://github.com/coreselfmastery/FUNCUT/actions/runs/46097714557)
and the dependency security audit run [46097714550](https://github.com/coreselfmastery/FUNCUT/actions/runs/46097714550)
all passed. The branch's Nix run stayed queued and is not a required check.
An independent machine verification on the same tree (format, check, clippy,
263 crate tests, coverage, matrix, self-test and plan-schema) also passed
before the merge.

Two consequences for the rows above:

- The signal ledger is now enforced on `main`: `scripts/check-signal-coverage.py`
  runs with `--require-button`, and the merged main reports 76 sense readings,
  67 asked by the AUTO EDIT spine, 9 reasoned not applicable in the ledger's
  `NOT_APPLICABLE` table, covered 76/76, missing 0. The "full
  button-consumption gate not enforced on main" status in the table above
  applied to `da544297` and is superseded by the merge.
- The CI workflow now detects documentation-only pull requests and skips its
  two heavy lanes for them, so a documentation change no longer pays the
  engine lane's price. This pull request is the first to ride that path.

## 14. Exact-main reconciliation — 28 November 2026, after PR #249

This section supersedes the exact-main status in Section 13. Earlier SHAs
and workflow links remain historical evidence; they are not evidence for
the current main commit.

**Current main:** `7899ac4f3db18dfcb3257f8209536ffab8bf6450`, merge of PR #249.
The exact-main push runs are CI
[46157140892](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140892),
Geneva
[46157140888](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140888),
and Build app
[46157140914](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140914).

### Exact-main workflow evidence

| Gate | Evidence on `7899ac4` | Status |
| --- | --- | --- |
| Format, locales and models | CI job [141054493871](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140892/job/141054493871): `cargo fmt --check` passed; 25 locale files each have 1,226 lines, zero missing and zero stale; 4,256 English-identical lines are a warning, not a failure; `scripts/models.py --check` reports 51 models / 5.06 GB on `models-v1`. | CI-verified on main |
| Signal inventory and consumption ledger | The matrix check reports 71 exact readings across 14 runtime families. `scripts/check-signal-coverage.py --require-button` reports 76/76 covered, missing 0: 67 are requested by the spine and nine have explicit `NOT_APPLICABLE` dispositions. The nine are `describe_sound`, `rank_sounds`, `sound_model.plan`, `evaluate_tts_quality`, `seal_voice`, `analyze_music_structure`, `identify_music`, `normalize_loudness`, and `remove_hiss_hum_rumble`. **76/76 ledger coverage does not mean all 76 are executed:** nine are deliberately not requested by this spine. | CI-verified ledger; nine explicitly not applicable |
| Release-gate configuration | The same job passed `scripts/ci/check-release-gates.py`, which reports CI, Geneva, Linux packages, Nix and RustSec gates present. This is a configuration check; it does **not** prove that Nix or RustSec ran on this SHA. | CI-verified configuration only |
| Real-fixture analysis | CI job [141054494742](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140892/job/141054494742) ended `ALL TESTS PASSED`. It includes synthetic Director/verification fixtures and deliberate negative cases (for example, transcript-sync refusal); it is not a real user's brief-to-export production. | CI-verified fixtures; production acceptance not verified |
| Engine tests and lints | CI job [141054492989](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140892/job/141054492989) was still in progress at the latest fetch: workspace Clippy was running; test build, tests, documentation examples, schema checks and gRPC checks were still pending. The job-log endpoint returned GitHub `BlobNotFound` (404) while the job remained in progress. This is not recorded as a failure or a pass. The 2,368-test result in Section 13 belongs to the older `da544297` SHA, not this main commit. | In progress; current-main result not yet verified |
| Geneva motion stack and dependency environment | Geneva run [46157140888](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140888): 640 motion-stack tests passed / 5 ignored; 641 tests passed in the pinned dependency environment / 5 ignored. | CI-verified on main |
| Geneva rendered example and golden frames | The multi-layer example rendered 4,337,591 bytes with zero errors. The cold hosted 1080p30 benchmark measured 37.852 seconds and 759.2 MiB sampled process-tree RSS. All six golden instants held at worst DSSIM 0.00000. This is hosted render evidence, not target-laptop interactive performance. | CI-verified on hosted runner |
| Linux x86_64 and aarch64 packages | Build app run [46157140914](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140914): both architecture jobs built packages and AppImages, passed clean-distribution smoke checks, and uploaded artifacts. [x86_64 artifact](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140914/artifacts/15268418142) (796,729,978 bytes); [aarch64 artifact](https://github.com/coreselfmastery/FUNCUT/actions/runs/46157140914/artifacts/15269176901) (739,744,397 bytes). The ARM64 Debian container had no audio device and both runners used software graphics; smoke still passed. | CI-verified packaging and smoke; physical devices not verified |
| Nix package | No Nix run was triggered for this main SHA. The release-gate script above only checks that the Nix gate exists. | Not run on current main |
| RustSec | No Security Audit run was triggered for this main SHA. PR #246's audit passed on its own tree, but that is not an exact-main audit after PRs #247–#249. | Not run on current main |
| Model mirror | The main manifest check passed and says 51 models / 5.06 GB on `models-v1`. The last manual mirror run remains [45644419485](https://github.com/coreselfmastery/FUNCUT/actions/runs/45644419485), on branch head `284fb0f0`, not this main SHA. | Manifest CI-verified; mirror not rerun on current main |
| App release | The latest published tag remains [`v0.2.8-funcut.15`](https://github.com/coreselfmastery/FUNCUT/releases/tag/v0.2.8-funcut.15), on an older commit. No release artifacts are published for `7899ac4`. | Current main not released |

The CI workflow's `changes` job is skipped on a push event by design; it is
not a failed check. The repository currently has seven workflow definitions:
`build-app.yml`, `ci.yml`, `geneva.yml`, `models.yml`, `nix.yml`,
`release.yml`, and `security-audit.yml`. Nix and Security are path-filtered;
a green static release-gate check must not be reported as a completed Nix or
RustSec run.

### Original ten Geneva findings — implementation, test and current evidence

| # | Implementation | Regression evidence | Current disposition |
|---:|---|---|---|
| 1 | `geneva.rs` asks the live sidecar for its version before consulting the bake cache; this is an intentional versioned-cache contract. | `a_matching_manifest_short_circuits_and_every_mismatch_misses`; `the_version_is_read_under_the_same_limits`. No isolated “cache hit with missing sidecar” test was found. | Implemented and CI-verified; live-sidecar requirement intentional; direct refusal test remains a small coverage gap. |
| 2 | `Comp::cache_key` was removed; `asset_fingerprint` plus the manifest's hash/assets fields are authoritative. | `a_changed_logo_under_the_same_name_is_a_changed_bake`; `the_assets_key_reads_the_bytes_not_the_names`; `the_bake_assets_key_covers_a_sub_comps_files`. | Implemented and CI-verified. |
| 3 | `cache::part_path` gives each ranged asset staging writer a unique part path. | `staged_paths_cannot_collide_on_a_shared_file_name`. | Implemented and CI-verified. |
| 4 | `sequence::layout` and plan warnings preserve authored `at` while reporting when it defeats a requested overlap. | `an_authored_at_that_flattens_a_choreographed_cut_is_said`. | Implemented and CI-verified. |
| 5 | `Sequence::duration()` uses the same `layout()` arithmetic as the plan, including overlapping cuts. | Existing overlap tests: `a_cut_longer_than_its_scene_is_said_not_rendered_short` and `a_cut_that_fits_its_scene_says_nothing`. A direct duration assertion is added on the documentation/acceptance branch for this reconciliation; it is not yet CI-verified on main. | Implementation present; direct regression pending PR validation. |
| 6 | `Geneva::frame` and the agent's `frame` command copy the frame to the requested or deterministic temporary destination and clean scratch. | No dedicated scratch-lifecycle unit test was found in the agent CLI; the Geneva render/golden suite does not prove this cleanup path. | Implemented by inspection; scratch cleanup remains not independently test-verified. |
| 7 | `BakeRequest::alpha` is documented as metadata for Geneva, which always writes RGBA PNG frames. | `a_comp_becomes_a_timeline_with_a_png_sequence_and_alpha`. | Implemented, documented and CI-verified. |
| 8 | `publish_bake` uses unique temporary parts and atomic rename; the retired-directory scheme is gone. | `a_published_copy_lands_whole_and_leaves_no_part_behind`; `staged_paths_cannot_collide_on_a_shared_file_name`. | Implemented and CI-verified. |
| 9 | `cache::sweep` counts stale no-manifest work and stale part files while protecting recent in-flight work. | `the_sweep_clears_junk_before_evicting_anything_useful`; `the_comps_sweep_evicts_the_stale_bake_and_keeps_the_fresh_one`; `the_comps_sweep_clears_orphans_and_leaves_the_in_flight_bake`. | Implemented and CI-verified. |
| 10 | `Geneva::runnable` and `Geneva::pick` choose executable sidecar candidates. | `discovery_skips_a_candidate_that_cannot_be_run`. | Implemented and CI-verified. |

The current Geneva jobs above ran the complete motion-stack suite on this
main SHA. Findings 1 and 6 retain the explicitly named test gaps; neither is
silently promoted to a stronger claim than its evidence supports.

### PRs, issues and release boundary

Since the previous reconciliation, PR #247 (Geneva evidence), PR #248
(AUTO EDIT refusal/bed gates), and PR #249 (VLM setup proxy) merged as
`22b8a13ea80d264d1f3836a199eba0f3718df72b`,
`8e989b401c1b6c9d5120dbd2ce088a557725e5ef`, and
`7899ac4f3db18dfcb3257f8209536ffab8bf6450`, respectively. The only open
PR at this reconciliation is #250, based on `7899ac4`, head
`4b20d6a41aaeac5bfee19621e8c961e47a95257e`, 38 files, 20 commits,
2,277 additions and 341 deletions. It has no formal review submission.
Its exact-head CI, Geneva and Build app runs
[46171580360](https://github.com/coreselfmastery/FUNCUT/actions/runs/46171580360),
[46171580374](https://github.com/coreselfmastery/FUNCUT/actions/runs/46171580374),
and [46171580388](https://github.com/coreselfmastery/FUNCUT/actions/runs/46171580388)
were pending at this fetch; no jobs had been assigned yet. Do not treat its
new stages or its branch-only fixes as merged or validated. The open-issues
query returned zero issues.

**Overall FUNCUT acceptance remains open:** a real Forge AI Director-only
brief-to-export production, the antiX 1080p long-GOP proxy/scrub/pause-return
benchmark, motion-clip metadata/save/reopen/preview/export round-trip,
physical VAAPI/NVDEC/NVENC testing, complete monetized publishing rights
checks, and a release built and validated from the final integrated main
SHA are not yet evidenced. The Geneva boundaries in Section 3 remain:
mixed markup/native-only compositions are explicitly refused, animated
parent transforms and inherited scale/rotation are not fully represented,
and the pinned sidecar remains required by its version/cache contract.


## 15. Exact-main reconciliation — 29 November 2026

This section supersedes the current-main, open-PR and release statements in Section 14. Earlier SHA and run records remain historical evidence only.

**Current main:** `988305565ad0a80a9da1b30618707093ae6dc6da`, merge of PR #252. The annotated tag `v0.2.8-funcut.17` points to this exact commit (tag object `2c6e50ca342d1e8313ee27988277bf9f3043d28d`). Release run [46287070294](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287070294) is in progress; no release publication is claimed.

### Exact-main workflow evidence

| Gate | Evidence on `988305565ad0` | Status |
|---|---|---|
| Tag validation | Release job [141422029739](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287070294/job/141422029739) accepted `v0.2.8-funcut.17` as matching the workspace version. | CI-verified |
| Format, locales, models and signal ledger | Release CI job [141422074134](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287070294/job/141422074134) passed. The log includes `cargo fmt --check`, locale/model consistency, signal matrix and `check-signal-coverage.py --require-button`, release-gate configuration, and voice, discourse, prosody, sound, visual, captions and audio-repair self-tests. | CI-verified |
| Real-fixture analysis | Release CI job [141422074419](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287070294/job/141422074419) completed successfully, including the Auto Director safety self-test and generated real-fixture analysis media. This remains a fixture suite, not a real user's production project. | CI-verified fixtures |
| Engine tests and lints | Release CI job [141422074436](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287070294/job/141422074436): workspace Clippy with warnings denied passed; test-binary compilation was still in progress at this reconciliation. Workspace tests, doctests, schema checks and gRPC checks had not yet started. | In progress; not green |
| Geneva motion stack and dependency environment | Geneva run [46287055747](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287055747): rendered-example job reports 641 tests passed / 5 ignored; dependency-environment job reports 642 passed / 5 ignored. | CI-verified |
| Geneva rendered example and golden frames | The example rendered 4,337,591 bytes with zero errors. Cold hosted 1080p30 benchmark: 46.488 seconds and 760.4 MiB sampled process-tree RSS. All six golden instants held at worst DSSIM 0.00000. This is hosted rendering evidence, not interactive antiX laptop performance. | CI-verified on hosted runner |
| Linux x86_64 and aarch64 packages | Build app run [46287055727](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287055727): both architecture jobs passed build, staging, package and clean-distribution smoke steps; x86_64 instruction-set scan passed. | CI-verified packaging |
| Nix package | The `.17` release workflow has a Nix job gated on the exact-tag Engine job; it had not started while Engine remained in progress. The preceding main SHA `907ca2bb7824` has Nix run [46285807052](https://github.com/coreselfmastery/FUNCUT/actions/runs/46285807052) still in progress, so it is not substituted for exact-tag evidence. | Not yet verified on tag |
| RustSec dependency audit | The `.17` release workflow's Security job is gated on Engine and had not started. A successful audit on the preceding SHA is not treated as an exact-tag result. | Not yet verified on tag |
| Model mirror | The exact-main format/model check passed and the manifest reports 51 models / approximately 5.06 GB. The manual Mirror models workflow was not rerun on this SHA. | Manifest CI-verified; mirror not rerun |
| App release | Tag `v0.2.8-funcut.17` exists at the exact main SHA, but Release run [46287070294](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287070294) is still in progress and no `.17` release assets are published yet. | In progress; not published |

The exact-main push CI run [46287055698](https://github.com/coreselfmastery/FUNCUT/actions/runs/46287055698) is pending with no jobs assigned because the preceding main push run [46285807001](https://github.com/coreselfmastery/FUNCUT/actions/runs/46285807001) still has its Engine test-binary build in progress. `ci.yml` uses a per-ref queue with `cancel-in-progress: false` and `queue: max`; this is queued work, not a failed job. The Release workflow independently runs the reusable CI workflow against the exact `.17` tag and is currently the exact-tag Engine evidence.

The seven workflow definitions on main are `build-app.yml`, `ci.yml`, `geneva.yml`, `models.yml`, `nix.yml`, `release.yml`, and `security-audit.yml`. Nix and Security are path-filtered for ordinary pushes/PRs; the Release workflow explicitly calls both on the selected tag after Engine succeeds. The Mirror models workflow is manual and separate from app release publication.

### Original ten Geneva findings — current evidence and remaining test gaps

The implementation/test/disposition mapping in Section 14 remains the complete register for the original ten findings. The current exact-main Geneva run above re-executes the motion-stack suite, dependency-dance suite, rendered example, scene-quality floors and golden-frame checks. Keep the two explicitly named coverage gaps visible: finding 1 has no isolated test for a cache hit when the sidecar is missing; finding 6 has no dedicated agent-CLI scratch-directory lifecycle test. Finding 5's direct duration assertion was described as added on an acceptance branch and is not yet independently verified on main. Do not promote these to stronger test claims without a current test.

The Geneva boundaries remain deliberate and visible: mixed markup/native-only compositions are refused rather than silently degraded; animated parent transforms and inherited scale/rotation are not fully represented by the bridge; Geneva cache use requires the live pinned sidecar version query; and its alpha request field is metadata while the sidecar emits RGBA PNGs. Full parity for those cases is not claimed.

### PRs, issues and separate product acceptance

The only open product-code pull request at this reconciliation is [PR #253](https://github.com/coreselfmastery/FUNCUT/pull/253), `fix(director): fail ScriptVoice on a duration-less legacy probe`, based on main `988305565ad0`, head `a0dab506f421b441b3b73ed6a00d34e5e044c8e8`, three files, 181 additions and 34 deletions. It has no formal review submission; GitHub reports it open and mergeable. This current-main reconciliation is itself submitted as documentation-only [PR #254](https://github.com/coreselfmastery/FUNCUT/pull/254). It changes no application code and is not product acceptance evidence.

The earlier head `4d7b56922b4eea55641bda85b92747ae7ac6c9ab` failed both Build app architecture jobs at `director_program.rs:11967`: the ScriptVoice closure now returns `Result<Option<ToolCall>, ToolError>`, but one `track_add` branch still returned `Option<ToolCall>`. Commit `a0dab506f421b441b3b73ed6a00d34e5e044c8e8` wraps that call in `Ok(Some(...))`. The new-head Build app run [46292498890](https://github.com/coreselfmastery/FUNCUT/actions/runs/46292498890) has both Linux architectures in progress; the new-head CI run [46292498888](https://github.com/coreselfmastery/FUNCUT/actions/runs/46292498888) and Geneva run [46292498856](https://github.com/coreselfmastery/FUNCUT/actions/runs/46292498856) were pending with no jobs assigned at this fetch. The old-head failure is historical and is not presented as a failure of the corrected head.

The open-issues query returned zero issues. The separate FUNCUT release gates remain open: real Forge AI Director-only brief-to-export acceptance, target antiX 1080p long-GOP proxy/scrub/pause-return measurements, motion-clip metadata/save/reopen/preview/export round-trip, physical VAAPI/NVDEC/NVENC validation, monetized publishing provenance/terms and applicable release checks, and a release whose CI, Nix, RustSec and package artifacts all complete on the exact final main SHA. A scripted 24-stage CLI AUTO EDIT sandbox run documented in the `.17` evidence is useful manual evidence, but it does not substitute for the separate Forge AI Director-only acceptance or target-hardware tests.


## 16. Exact-main reconciliation — 1 December 2026

This section supersedes Section 15's current-main, pull-request, workflow and release statements. Earlier SHA/run records remain historical evidence only.

**Current main:** `6f711c67346e83ee1790b56c92af142b37b44c84` (merge of PR #260). The annotated tag [`v0.2.8-funcut.18`](https://github.com/coreselfmastery/FUNCUT/releases/tag/v0.2.8-funcut.18) points to this exact commit (tag object `59b375ae0abc60269a9ed9d67b76fbaaf6a4a9a1`). Release published 2026-12-01 15:05:54 UTC; ten assets are present.

### Exact-main workflow evidence

The exact-main check-runs API returned **20 checks: 18 success, 2 skipped, 0 failed, 0 queued or in progress**. The two `changes` jobs are skipped by design on the push/tag events.

| Gate | Exact evidence | Status |
|---|---|---|
| CI: formatting, locales, models and signal ledger | [CI run 46619665194](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665194), job [142569698565](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665194/job/142569698565). `cargo fmt --check`, shell syntax, pin checks, locale/model checks, signal matrix, release-gate configuration and all listed sense self-tests passed. | CI-verified |
| Locale coverage | 26 locale files, 1,234 lines each, zero missing and zero stale. **4,256 lines remain word-for-word English**; the check warns but does not fail. | CI-verified structure; translation completion remains open |
| Model inventory | `scripts/models.py --check`: 51 model assets, approximately 5.06 GB, manifest reports `models-v1`. The release manifest also names 51 models. The manual mirror workflow was not separately rerun for this tag. | Manifest CI-verified; no new manual mirror run |
| Signal coverage | `check-signal-coverage.py --require-button`: 76 readings, 76 asked by AUTO EDIT, 76 covered, zero missing. Every family in the ledger passes. | CI-verified |
| Engine tests and lints | [CI job 142569699023](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665194/job/142569699023): workspace Clippy with `-D warnings` passed; **2,468 workspace tests passed, 13 skipped, 2 slow**; 9 documentation tests passed; gRPC Clippy passed and 30 gRPC tests passed; generated plan-schema check passed. | CI-verified |
| Real-fixture analysis | [CI job 142569699522](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665194/job/142569699522) completed with `ALL TESTS PASSED`, including Auto Director safety and generated analysis media. Deliberate missing licensed-BGM/library scenarios are recorded as degraded/refused rather than silently treated as successful music placement. This is a fixture suite, not a user's full production project. | CI-verified fixtures |
| Geneva dependency environment | [Geneva job 142545769646](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665121/job/142545769646): 642 passed, 0 failed, 5 ignored. | CI-verified |
| Geneva rendered example | [Geneva job 142545770494](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665121/job/142545770494): 641 passed, 0 failed, 5 ignored. Rendered output 4,337,591 bytes, 0 errors, 0 warnings and 1 note. | CI-verified |
| Geneva benchmark and golden frames | Cold hosted 1080p30 render: 38.746 seconds; sampled process-tree peak RSS 760.3 MiB. All six golden instants held; worst DSSIM 0.00000. This measures the Geneva renderer on a hosted runner, not interactive editor scrubbing or the antiX laptop. | CI-verified hosted render only |
| Linux x86_64 and aarch64 packages | [Build app run 46619665369](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665369): jobs [142553364366](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665369/job/142553364366) and [142553364912](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619665369/job/142553364912) passed build, staging, AppImage, deb/rpm/Arch packaging and clean-distribution smoke tests. The x86_64 ISA scan passed; the aarch64-only-inapplicable x86 scan was skipped. Optional AppStream metadata warnings remain. | CI-verified packaging |
| Nix package | Exact-tag Release job [142690997197](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619714499/job/142690997197) passed lock/flake checks, build and binary-link checks. The optimized Nix build took about 66m30s. | CI-verified on exact tag |
| RustSec | Exact-tag Release job [142691000385](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619714499/job/142691000385) passed against 940 locked dependencies. It reported 11 allowed warnings: nine unmaintained crates and two yanked crates; no unallowlisted advisory failed the gate. Keep those warnings under dependency maintenance review. | CI-verified with explicit allowlist |
| Release publication | [Release run 46619714499](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619714499), publish job [142739667278](https://github.com/coreselfmastery/FUNCUT/actions/runs/46619714499/job/142739667278) generated `manifest.json` (1 platform, 51 models), generated `SHA256SUMS`, checked the x86_64 AppImage desktop entry/icon, and uploaded 10 assets. GitHub's release API exposes SHA-256 digests for each asset. This reconciliation did not download every binary or independently recompute the uploaded `SHA256SUMS` file. | Published and workflow-verified; independent download verification not performed |

The seven workflow definitions remain `build-app.yml`, `ci.yml`, `geneva.yml`, `models.yml`, `nix.yml`, `release.yml` and `security-audit.yml`. No new workflow was added for `.18`. Nix and Security are path-filtered on ordinary pushes/PRs; the Release workflow explicitly executes them for the selected tag after the exact-tag Engine gate. The model mirror remains a separate manual workflow.

### Original ten Geneva findings — current disposition

The complete implementation/test/disposition mapping in Section 14 remains the canonical register. The exact-main Geneva jobs above reran the motion-stack, dependency environment, rendered example, scene-quality and golden-frame checks. Preserve the explicitly named coverage gaps: finding 1 still lacks an isolated cache-hit/missing-sidecar refusal test; finding 5's direct duration assertion is not verified on this main SHA; finding 6 still lacks a dedicated agent-CLI scratch-directory lifecycle test. Do not silently upgrade these three findings to fully regression-tested.

The known Geneva boundaries remain: mixed markup/native-only compositions are explicitly refused rather than silently degraded; animated parent transforms and inherited scale/rotation are not fully represented by the bridge; the pinned sidecar's live version query is part of the cache contract; and the alpha request field is metadata while the sidecar emits RGBA PNGs. Full parity for these cases is not claimed.

### Pull requests and issues

The open-issues query returned zero GitHub issues. The only open product-code pull request is [PR #258 — Release 18: the creative first draft](https://github.com/coreselfmastery/FUNCUT/pull/258); this documentation reconciliation is [PR #261](https://github.com/coreselfmastery/FUNCUT/pull/261). latest head `4bb0c26c31eab446a2cb16131a6c944fed4ebbc4`, base `6f711c67346e83ee1790b56c92af142b37b44c84`, 30 commits, 24 files, 3,658 additions and 363 deletions. It is **30 commits ahead and 19 behind**, diverged, and GitHub reports it not mergeable. No formal approval exists. A comment review was added at the latest head (review `6136444557`) to record an LLM-output wiring gap.

PR #258's latest head has no check-runs. Its previous head `578558bd` has Format and real-fixture jobs passed, Geneva's 641/642 suites passed, Nix passed, and RustSec passed; its Engine rerun is still in progress. Those results belong to the superseded head, not `4bb0c26c`, and must not be attributed to the latest code. The first Engine attempt ended without an accessible log (`BlobNotFound`); the rerun is on the old SHA.

The latest PR head adds an optional OpenAI-compatible `llm_enrich` layer and creative brief controls. A bounded fix on that branch now passes the authored `creative-brief.json` into the LLM context and preserves the run's explicit monetization choice, with a regression test. Commits: `39f9193c6b0381b22635f45e2399b444d24e1427`, `2f85573f350c30a5a2f325fca0ed0bc5c878efdc`, `4bb0c26c31eab446a2cb16131a6c944fed4ebbc4`. These commits have not been CI-verified.

One material integration gap remains in PR #258: `llm.rs` asks for and validates `treatments`, `patternBreaks` and `retentionNotes`, but the plan builder currently consumes only `thesis`, `curiosityGap`, `payoff` and `hook.rewritten`. The other model outputs are dropped before plan validation and do not yet change segment/stock/motion choices. Wire them through to bounded plan fields and downstream actions with tests, or narrow the advertised contract. The PR is titled `.18` even though `.18` is already published; it needs a safe rebase/split and a `.19` scope before integration.

### Separate FUNCUT product acceptance — not Geneva completion

The real-machine `.18` acceptance recorded in `TEST_EVIDENCE.md` (`33a2722ae1`, 2026-12-01) is **8 of 12 gates passed** on an InstaBox 4-vCPU/8-GiB machine. MobileCLIP2-S0 was installed; 36 stock slots were measured through 541 `sense_visual` calls, 171 clips were fetched, and 37 emotion gates ran. The 1080x1920 master rendered (1,111 MB, 108.7 seconds), but the acceptance completed with warnings and four failed gates:

1. **Coverage:** 19 of 37 slots dropped every fetched candidate because the gather's emotion gate compares caption-register words while the semantic half scores frames; narration plays over picture gaps.
2. **Visual framing:** placed clips remain pillarboxed on the vertical master; the critic's `clip_transform`/fill suggestion is not yet spent by the master revise stage.
3. **Words:** read-back verification returns `revise`, with 417 ms worst drift and 31 duplicated words at a clip/audio boundary.
4. **Audio:** this take measured -13.5 LUFS and `platformTargetMet=false`; normalization landed close to, but outside, the platform band.

The craft score improved from 2.6 before the Creative Cut to 4.7 with semantic reranking, but remains below the 7.0 acceptance bar. The 1:1 companion initially skipped rendering on the 20-GB disk because three roughly 1.1-GB renders competed for space; after freeing space and rendering sequentially, the copied 1080x1080 project produced a 633-MB output. Preserve the disk-pressure warning as an operational constraint.

These are product-level acceptance gaps, not Geneva failures. The remaining release-readiness requirements still include a real Forge AI Director-only brief-to-export run; target antiX 1080p long-GOP proxy generation, scrub latency, proxy selection and paused-original-frame restoration measurements; motion-clip metadata/save/reopen/preview/export round-trip; physical VAAPI/NVDEC/NVENC validation; monetized stock provenance/provider terms and applicable releases; and a release built and validated from the final integrated main SHA. The hosted Geneva render above is not an editor-scrubbing benchmark. Do not repeat an 8–12x proxy improvement claim without repeatable target-hardware measurements.

**Current conclusion:** `.18` is published and its CI/package pipeline is green, but the editor is not yet genuinely release-ready. The four real-machine acceptance failures and the separate Forge, proxy, motion-clip and hardware gates remain open.
## 17. Chromium migration reconciliation — 8 December 2026

**Status: proposed; not release-accepted.** PR #342 (`2d06680b85c3133651e9f4f64e993e8cc2f19da0`) proposes Chromium as the sole motion engine and deletes this register. This file is restored here to preserve the historical requirements and validation record. It does not assert feature parity.

| Historical pillar / requirement | Chromium evidence presently available | Acceptance status |
|---|---|---|
| Creative: comps, typography, transitions, audio-driven motion, nested scenes | PR #342 describes the engine/API migration; its Chromium workflow's rendered multi-layer example and scene-quality/golden checks passed on the branch's recorded run. | Partially evidenced; full requirement-by-requirement mapping and supported-node parity not established |
| Performance: content-sensitive cache, bounded memory, atomic publication, ranged/farm rendering | Existing source/workflow coverage is being renamed/migrated; no current-head target-machine benchmark evidence supplied. | Not accepted; target 1080p workload and cache behavior must be revalidated |
| Reliability: validation, timeouts, deterministic output, cache recovery, quality/golden regression | Chromium rendered-example and dependency-dance jobs passed on main SHA `96614e47a440c6bd1dc89c176b1bfe2c83310f49`; PR #342's CI and Nix workflows failed. | Partial CI evidence only; migration head not green |
| Agent: inspect, preview, bake, reel, critique and apply-fix workflow | PR #342 renames the explanation tool and routes motion tools to Chromium; full Director-to-edit-to-export acceptance is not established by the motion workflow. | Not accepted end to end |
| Lottie and dotLottie import/playback/export round-trip | Native Lottie support is recorded in the historical register; no new Chromium migration round-trip evidence was identified. | Not verified on the proposed final engine |
| Project compatibility and persistence | PR #342 describes a legacy `geneva` deserialization alias and canonical re-save as `chromium`. | Implementation claim; migration round-trip test evidence must be checked on a green current head |
| Self-contained Linux packaging | PR #342 changes packaging to ship the Chromium engine tree. Main's existing x86_64/aarch64 package jobs pass, but those jobs predate PR #342's package changes. | Not verified for the proposed migration head |

### Required evidence before retiring this register

1. Restore this register (or move it intact to a clearly named historical file) and keep this migration table linked from the new canonical motion-engine status page.
2. Map every historical checkbox and every known boundary to a Chromium implementation path, a named regression test, and a successful check on the final migration head. Keep unsupported cases explicitly unsupported/refused.
3. Obtain successful CI, Chromium rendered-example, Nix, dependency-security, Linux x86_64 and ARM64 package/smoke results on the same migration commit.
4. Test Lottie/dotLottie import, project save/reopen, preview, and final export as a round-trip using the Chromium engine where applicable.
5. Record real antiX target-machine 1080p long-GOP scrubbing, proxy default/selection, and paused-original-frame restoration measurements separately from hosted render benchmarks.
6. Preserve the four-pillar historical audit and all known boundaries; do not convert a rename or passing unrelated workflow into a completed acceptance item.

**Current exact-main reference:** `96614e47a440c6bd1dc89c176b1bfe2c83310f49`. On that SHA the required CI jobs (format/locales/models, real-fixture analysis, engine tests/lints), both Linux package jobs, and both Chromium-rendering jobs inside the legacy-named Geneva workflow passed. This is evidence for main before PR #342, not evidence for the migration branch.

**Current PR #342 blockers:** its latest retrieved head is `2d06680b85c3133651e9f4f64e993e8cc2f19da0`; CI and Nix concluded failure, while Chromium, Build app and dependency-security concluded success. The failed CI job's downloadable log was unavailable through the connector during this audit. Do not merge until the failures are diagnosed and rerun successfully.