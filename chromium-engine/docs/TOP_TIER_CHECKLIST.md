# FUNCUT — The Top-Tier Editor Checklist
## What a best-in-class video editor does, what FUNCUT has, and what the Chromium engine unlocks

> The audit-driven inventory. Every line names where it lives in FUNCUT today,
> what the Chromium motion engine adds, and what is honestly still owed.
> Green = shipped. Yellow = unlocked by the Chromium engine (wiring exists).
> Red = the honest gaps, named.

---

## 1 · The creative surface (what editors can compose)

| # | Capability | Status | Where |
|---|---|---|---|
| 1 | GPU effect library | ✅ 123 effects (44 families: stylize 24, cinematic 23, retro/film 23, glitch 13, light/glow 16, particles 16, distort 17, viral-zoom 12, slice 10, shape-reveal 10…) | `concat-effects`, 327 WGSL packages |
| 2 | GPU transitions | ✅ 122 two-input transitions (whip, zoom-blur, datamosh, portal, kaleido, venetian, clock-wipe, light-leak…) | `concat-effects` |
| 3 | Look filters + LUTs | ✅ 57 look filters, .cube LUT infra (teal-orange, noir, film stocks) | `concat-effects`, `concat-core/shader.rs` |
| 4 | Kinetic typography | ✅ word/char stagger, 7 entrances, variable-font weight flex | `concat-motion/typography.rs` + Chromium scenes |
| 5 | Karaoke word-timed captions | ✅ per-word highlight, accent colors, confidence gate | `captions.rs`, `caption-pop` scene |
| 6 | Beat/pulse sync | ✅ rhythm layers, spectral-flux onsets, beat grids | `voice-signals`, `pulse.rs` |
| 7 | Emotion-driven easing | ✅ (new) arc shape → spring/ease-out/linear curves | motion read, this branch |
| 8 | Emphasis pops at measured moments | ✅ (new) prosody emphasis → timed scale pops | motion read, this branch |
| 9 | Pitch-direction entrances | ✅ (new) rising line enters from below, falling settles | motion read, this branch |
| 10 | 3D CSS transforms / perspective | 🟡 Chromium renders full CSS 3D; scene wiring owed | `runtime.js` (html clips already can) |
| 11 | SVG path masks, text-on-path, write-on | 🟡 Chromium renders SVG natively; node types owed | engine |
| 12 | Free-form JS comps (Remotion model) | 🟡 `html` clips + `chromium.onFrame` + frozen clock exist; AI authoring surface owed | `runtime.js` |
| 13 | Green screen / rotoscope / stabilize | ✅ cutout RVM+ISNet, slimsam, stabilize | `concat-vision` |
| 14 | Speed ramps | ✅ curve 1/16–16x, preserve-pitch | `clip_speed` |
| 15 | Blend modes / mattes / masks | ✅ 9 blends, rect/ellipse masks, feather | timeline model |
| 16 | Optical-flow slow motion | ❌ frame-resample only | — |
| 17 | Puppet/mesh warp | ❌ (liquify-smear approximates; feDisplacementMap possible in Chromium) | — |

## 2 · The AI director (the "no templates, max creativity" part)

| # | Capability | Status |
|---|---|---|
| 1 | One-click auto-edit, 22 deterministic stages | ✅ Preflight→Deliver, every stage MCP tool calls, fully undoable |
| 2 | 35 signal families measured before a cut (147 named readings) | ✅ voice/picture/sound/discourse; CI guards enforce spending |
| 3 | 20 motion-design readings composing card entrances | ✅ (new) 19 of 20 now spent on real keyframes |
| 4 | Creative brief gate (audience/thesis/curiosityGap/payoff/emotionalArc) | ✅ plan refuses `creativeReady:false` without it |
| 5 | 20 treatment kinds the AI or author assigns per sentence (stat, chart, map, scene3d, quote, chapter, compare, leaderboard, device, terminal, broll…) | ✅ 33 presets, all reachable from plans (fixed this branch) |
| 6 | 3 personality styles (Calm/Punchy/Editorial) × 7 colour temps × 7 visual-motion presets | ✅ |
| 7 | Self-critique loop (six-axis score, concrete revisions, at least one re-watch) | ✅ craft_critique + Revise stage |
| 8 | Word-confidence gate (never celebrate a misheard word) | ✅ (new, spent on motion too) |
| 9 | Per-part re-direction via chat ("change this card") | ✅ (new) motion_bake clipId + timeline_read comp refs |
| 10 | 32 premium HTML/CSS/JS scenes the AI drives with plain JSON | ✅ engine `scene list` catalog; director wiring is the .20 follow-up |

## 3 · The stock + motion + sound pipeline (one timeline)

| # | Capability | Status |
|---|---|---|
| 1 | 937,957 keyless stock clips (OpenVid), BM25+CLIP rerank, contact-sheet veto, near-dup suppression | ✅ |
| 2 | Pexels + Pixabay live shelves (keyed), licence-gated, likeness shelf shut for faceless edits | ✅ |
| 3 | Monetized/research legal gates (research stock is explicit opt-in) | ✅ |
| 4 | Stock + motion + captions + sfx on separate lanes, one timeline, collision-checked | ✅ |
| 5 | Keyless machine never aborts the gather (per-slot fallback) | ✅ (new) |
| 6 | Rate-limited fetches retry instead of costing the run | ✅ (new) |
| 7 | 530 CC0 SFX, emphasis-synced placement | ✅ |
| 8 | CC0/FreePD + MobyGratis music shelves, project-seeded variety, duration-fit rules | ✅ (Surprise sort now query-seeded) |
| 9 | Music ducks under the voice by the arc's own profile | ✅ |
| 10 | Master limiter in the mix (no digital overs) | ✅ (new) |

## 4 · The machines (your two worlds)

| # | Capability | Status |
|---|---|---|
| 1 | PC without GPU: software Vulkan (lavapipe) fallback, half-res proxies, RAM-scaled caches | ✅ (measured 2.94 fps 1080p on 2 threads; playable at proxy) |
| 2 | PC with GPU: NVENC/VAAPI/QSV/AMF encoders, wgpu composite | ✅ |
| 3 | Kaggle dual-T4: full stack installs itself, one cell, NVENC HEVC master + h264 | ✅ (kernel v2, proven payloads) |
| 4 | Kaggle output = the editable PROJECT (zip with comps + bakes), not just a video | ✅ (kernel v2) |
| 5 | PC ← project zip: File→Open the folder, relink by basename, keep polishing | ✅ |
| 6 | One-command setup (`setup-funcut.sh`): editor + models + engine + env | ✅ (new) |
| 7 | Determinism: same comp + same history = byte-identical frames | ✅ (frozen clock, WAAPI seek, font prewarm) |

## 5 · Languages

| # | Capability | Status |
|---|---|---|
| 1 | UI in 26 locales, 1,234 keys, CI-gated parity | ✅ |
| 2 | Whisper multilingual (auto-detect), base+small auto-download | ✅ |
| 3 | CJK/Thai/Myanmar/Khmer word segmentation (karaoke works) | ✅ (new) |
| 4 | Captions in any script (per-script font fallback, engine font set) | ✅ (new) |
| 5 | Kinetic captions in any script (font param + bundled family) | ✅ (new) |
| 6 | TTS voices: English (24) + Chinese (8), Kokoro int8 | ✅ (zh voice auto-selected, new) |
| 7 | TTS for Hindi/Arabic/Bengali/Japanese/Korean… | ❌ voice banks cover en/zh; voiceover input mode covers every language (whisper transcribes 99) |
| 8 | RTL + complex shaping (Arabic/Hebrew/Indic) | ✅ native engine (rustybuzz+bidi); ✅ Chromium engine (new font set) |

## 6 · The honest gaps (named, for .20+)

1. **Scene tracks in the director** — the 32-scene catalog is agent-promptable but the director's Motion stage still composes from the 33 native presets. The seam is designed (scene verb + JSON catalog); the wiring is the next PR.
2. **Word-level plan captions** — the plan's `syncMode: segment` keeps karaoke to the captions stage; the director cannot ask for word-sync directly.
3. **Per-sound SFX loudness normalization** — fixed −9/−12/−15 buckets today; measuring each file's LUFS is a small, honest upgrade.
4. **OpenVid fetch on the UI thread** — the window can freeze on a large fetch; the headless paths are unaffected.
5. **Optical-flow slow-mo, puppet warp** — the two effects top-tier suites carry that neither engine has.
6. **TTS beyond English/Chinese** — Piper-style multilingual banks would close it; voiceover mode is today's answer.
7. **Forge chat conversation memory** — each run is a fresh sibling; a session resume is a design decision, not a bug.
