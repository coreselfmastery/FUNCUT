# The 2026-12-03 audit-completion pass — what was done, what remains

> Scope: the v0.2.8-funcut.18 Master Audit (209 findings, 10-pass, 2026-12-02).
> Base: the audit's anchor tree `6f711c6` (tag v0.2.8-funcut.18). This page
> records what the 30 commits between `6f711c6` and `02641648` already
> closed, what this pass (2026-12-03) closes on top, and what the master
> list still holds open — the honest register the next pass picks up from.

## 1. Closed before this pass (6f711c6..02641648)

| Finding | What landed |
| --- | --- |
| A8-1, A8-2 (P0 legal) | 8951f58a: the likeness shelf shuts and research stock is an explicit opt-in; f8458c59: the non-commercial music shelf pinned shut for monetized runs; 113189d8: `openvid.search` excludes sources, `openvid.import` refuses the licence-less default |
| A5-1 / A1-1 (P0 pillarbox) | dfab9963: the fill law reaches the drift-keyed clip |
| A5-2 (P0 grain) | 0a76b60e + 3c3b009a + 67e2ce22: band-limited value noise at 2/40 across the film-grain package, the shared helper and the six display-library packages |
| A2-1, A2-2 (P0 software-GPU) | 506d56fb: `adapter_is_software`, Quarter tier cap ≤960×540, the worker's `Picture::Pixels` road, the once-only plain-words toast; 7bfd9097: the toast localized in all 26 locales |
| A5-5, A5-6 (export dial) | 936efb6c: CRF 18 / preset slow on the AUTO EDIT and the GUI sheet (Vbr by default) |
| A3-4, A3-5 (words gate) | 8e52961c + 2e5bfe38 + 2d82fe4d + 40735f30 + 3135d830: the measured tolerance band, hallucination-loop collapse at the source, `suppress_nst` on, the schema's words match the code's |
| A8-6, A8-7 (captions) | 7c3f4413: word-group pop-ins timed to the measured words; 416e864b: maxWidth/stroke/plate quality floor |
| A8-8 (music variety) | 80e46bf9: per-project seeded bed order |
| A2-3, A2-4, A2-5 (playback path) | playhead-scalar publishes, the stamp-guarded keyframe model, publish-tiered handlers |
| A1-19 | the stage register's order documented against the program's |
| A9 (retry table, half) | the table names tools again (38 entries) |

## 2. Closed by this pass

| Finding | Fix | Where |
| --- | --- | --- |
| **A8-3 / A1-2 (P0 black spans)** | The gather's rescue ladder: a gate that answered with an empty order no longer drops the beat — the visually-best already-scored candidate the gate refused takes it (the .18 acceptance's exact 19-of-37 killer); every dead-end page spends ONE planner re-query from the line's own alternates (tried queries tracked and skipped); the last rung is the designed coverage card in the motion stage, obeying the spacing floor, low-band under captions | concat-mcp/src/director_program.rs |
| **A1-12 (2.0 s cap)** | No flat coverage-reach cap: the bounds are the file's own end and the lane's own room | director_program.rs `coverage_repair` |
| **A3-1** | VoiceSignals joins the warn-policy stages — the spine's last hard-fail refusal degrades the run instead of killing it after the preflight minutes | director_program.rs |
| **A8-20** | The channel's own shelf memory: used-clips.json read at the walk's start, written at its end, capped at 400 ids | director_program.rs |
| **A3-3** | The loudness band's one corrective re-normalize: a band miss inside one bounded gain (±3 LU) re-encodes from the mix once; the peak shave keeps its priority when the band landed | sense/audio_repair.py |
| **A5-3 (P1)** | Downscale lanczos / upscale bilinear, decided against the rotated coded size, guard scale included | concat-media/src/decode.rs |
| **A5-13 (P1)** | The encoder opens a 2-second GOP (`gop_size(fps)`, clamped 12..1200) | concat-media/src/encode.rs |
| **A5-9 (P2)** | Ordered 4×4 Bayer dither (±½ LSB, zero-centred, after the transfer) at the 8-bit resolve — and the same plate in the CPU oracle, so the parity suite compares two paths that dither alike | concat-render/src/gpu.rs, reference.rs |
| **A4-1 (P1)** | A magnetic ripple never overlaps a secondary lane: shifts applied lane by lane in timeline order, each moving clip bounded by the shifted predecessor's end | concat-project/src/commands/clips.rs |
| **A4-2 (P1)** | SetClipSource's bound pays the speed (the curve's peak under a curve) — the AI read path's entrance alignment | clips.rs |
| **A4-3 (P2)** | Reattach restores every stream's filters: one edited stream survives whole, identical copies restore once, multiple edits concatenate in stream order | commands/audio.rs |
| **A7-1 (P1)** | The Forge script box is a ScrollView at 220px — a 2,000-word script can be scrolled and edited | ui/workspace/forge-page.slint |
| **A7-2 (P1)** | Provider keys mask (`InputType.password`) with a per-field show/hide toggle; the stored value never changes | forge-page.slint |
| **A7-13 / A7-31 (P1)** | "Stage 7 of 22" spelled out above the sentence, a 200px bar, all 26 locales | forge-page.slint, forge.rs, studio.rs |
| **A7-4 (P1)** | Escape closes the floating Voiceover card like every other floating card | ui/app.slint |
| **A7-5 (P1)** | The window title says FUNCUT | app.slint |
| **A7-3 (P1)** | Batch import failures aggregate: every failed file named with its reason, capped at five +N more | media_bin.rs, host.rs, panes/mod.rs |
| **A2-10 (P2)** | Hover composites through the proxy (the scrub arm) and throttles to ~30/s | studio.rs, panes/monitor.rs |
| **A9 (retry seam)** | `sense_visual` / `sense_sound` / `sense_sound_model` join RETRYABLE_TOOLS on both sides of the seam (Rust + auto_director.py) | concat-director/src/error.rs, scripts/auto_director.py |
| **A9-2** | Forge's `call_timeout_secs` 1200 → 3600, aligned with the spine's one-hour budget | .forge/mcp.toml |

Tests added or re-pinned: the rescue rungs (the requery unit test, the gate-rejection fall-back, the coverage card, the coverage-repair file-bound stretch), the ledger round-trip, the GOP table, the lanczos/upscale split, the ripple's no-overlap lane, the in-point's speed bound, the reattach filter survival, the hover throttle, the retry-table doors, the loudness corrective decisions (selftest), the warn-policy register, the locale inventory (26 files, `scripts/locales.py --check` 0 missing / 0 stale).

Local verification: `cargo test` green for concat-mcp (321), concat-project (220), concat-media (153), concat-render (103), concat-director (101); `cargo clippy --all-targets -- -D warnings` green for the same five; `cargo fmt --check` clean; the sense selftests green where the sandbox has the dependencies (emotion/sound_model selftests fail on the base tree too — they need the analysis requirements, which CI installs). The `concat` GUI crate itself exceeds this box's memory (its `.slint` files compiled clean through build.rs; the rustc type-check is CI's, per AGENTS.md).

## 3. Still open from the master audit (the next pass's list)

- **A5-4 (P1)** — mipmapped/anisotropic sampling for pushed-in layer quads. The pool textures are render targets fed by GPU passes; a mip chain needs a post-write blit per pooled texture, which must be developed against a real adapter (this box has none). Design sketch: pool textures with `mip_level_count = log2(max(w,h))+1` capped at 5, one full-screen blit per level after each pool write, the layer sampler at `mipmap_filter: Linear` + `anisotropy_clamp: 4`.
- **A5-8 (P1)** — motion comps re-framed in companion renders (the platform pack re-fills only video/image clips).
- **A3-6 / A1-6 (P2)** — mid-run degradation events (the warnings are recorded at stage boundaries now; the live AutoEditProgress surface still has no warnings field).
- **A3-9 / A1-10 (P2)** — signal caching by content hash across stages and runs.
- **A1-4 (P1)** — one mid-gather tool failure ends the stage with the remaining slots unfilled (per-slot skip-and-warn).
- **A9 job model / resume / read-back / paddingMs / audioOnly (P1/P2)** — `auto_edit_status` / `jobs_list` / `job_cancel`, `resumeFrom` on the tool and `--resume` on the CLI, keyframe values in `timeline_read` (`detail:"keys"` or `clip_get`), `export_start {audioOnly:true}`, `clip_cut_spans {paddingMs}`. The spine itself already shrinks by 80 ms; the passthroughs are the agent-facing half.
- **Phase 2 wiring** — caption style packs (the engine's karaoke is 80% of Submagic's moat), voice identity (channel voice / clones in the brand kit), sticker pass on emphasis peaks, SFX budget scaling, semantic recall v1.
- **Phase 5–6** — audio window-decode, async artwork restore (the JPEG decode half), drag-echo caching, dock persistence (A7-8), markers / J-K-L / keyboard trim / multi-selection trim (A4-11), roll/slip/slide, per-glyph text animators, real bar race, chart axis labels, blend modes 10–30, 3D AA.

The master document's own bar for "done" stands: Phase 0–3 gates green, Phase 4 core shipped, the acceptance suite 12 of 12 with craft ≥ 7. The P0 class is now closed on paper; the .19 acceptance run is the proof that counts.
