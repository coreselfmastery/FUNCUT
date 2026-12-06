# RELEASE 18 MASTER PLAN — The Creative First Draft

Status: SHIPPED (P1–P5, P7–P9 complete; P6 shipped as dropout + bar
pulse + tail fade — the second-bed crossfade is named as the `.19` ask
in the letter's Honesty section; P10's tag lands after the merge). This
document is the contract `0.2.8-funcut.18` was built to.
Distilled from: full repo exploration (4 deep maps), 2026 market research, and the
creator's 11-area demand list (script, voice, visuals, motion, editing, SFX, music,
captions, visual intelligence, retention, finishing).

Deviations from the plan, named: `captionStyle` offers `auto | pop |
classic` rather than `karaoke` — the kinetic word-timed reel stays
bounded to picture-less spans because covering real shots with an
opaque reel is a defect the bound exists to stop; and P8's craft-memory
axes are read wherever the critic wrote them (a first run has none,
which is the honest answer).

## The honest diagnosis of `.17`

The spine is a mature, measured, gated machine — and creatively starved.
Exact numbers from the code:

| Area | Today (.17) | Verdict |
|---|---|---|
| LLM intelligence | **Zero LLM calls** in headless auto_edit. All local heuristics. | The single biggest gap. |
| Visual treatment | One code path: coverage tiling (3s cadence) + emotion queries. No per-sentence semantics. Numbers/dates/quotes/places mostly unexploited. | Random-ish stock. |
| Dead spans | Gather failure = "drop the beat" → picture-less span for faceless runs. | Black/dead video moments. |
| Motion cards | `MOST = 8` cards, 15s spacing, 6 evidence rules. A 10-min video gets 8 cards. | Sparse. Boring. |
| New presets | 33 presets exist; auto-edit touches ~10. No explainer-steps, no cheap animated backdrop, no end card at close (cta.endcard unused by spine). | Unused shelf. |
| Captions | 2-4 word groups, Hanken Grotesk, #ffd400 accent, entrance keys. No ALL-CAPS viral style, no word-pop, no emoji, one font. | 2024 look. |
| Speed | `setClipSpeed`/`SetClipSpeedCurve` **never called** by the spine. No speed ramps. | Unused editor power. |
| Effects | 327 packages; spine uses 2 (grade + texture). No zoom-punch, glitch bursts, light leaks, grain-as-effect. | 325 packages asleep. |
| Keyframes | Only scale/opacity/offsetY/volume. No rotation, no offsetX. | Partial. |
| SFX | 6 peaks max, vocal events measured but unspent, no transition whooshes, no risers-into-reveals. | Thin. |
| Beat sync | Beats measured; downbeats are the LAST-priority snap bound. No beat-locked cuts. | Data unused. |
| Music | One bed, ducking good; no section energy changes, no strategic dropout before reveals. | Flat. |
| Retention | Hook section + watch gate ≥7.0 exist. No pattern-interrupt cadence in execution, no craft-history feedback loop. | Mechanical. |
| Learning | craft-history.json written but never read. | No memory. |
| Faceless specifics | Kinetic captions only on picture-less spans. No emoji, no per-word pop, no karaoke chips. | Weak shorts game. |

## The 18 upgrade — ten phases, each a commit

### P1. Treatment engine — per-sentence visual storytelling intelligence
New module `treatments.rs` in concat-mcp. For every transcript line, detect:
- **Number/percent/money** (regex + NER) → `ticker.count` counter / `chart.progress` / `stats.triptych`
- **Year/date/decade** → `timeline.horizontal` milestone or `chapter.numbered`
- **Place (GPE)** → `map.pin-route` (exists) + aerial stock query
- **Person/Org** → `lower-third` (exists) + close-up stock query
- **Direct quote** → `quote.pull` (exists)
- **Question** → `caption.kinetic` question card (exists) — more aggressive
- **Contrast/comparison** ("vs", "before/after", "but") → `compare.split` (exists, unused by spine)
- **List/sequence** ("first… second…", "3 things") → `chapter.agenda` / new `explainer.steps`
- **Process/how-it-works** → new `explainer.steps` preset
- **Power word / superlative** ("biggest", "never", "nobody") → kinetic word sting
- **Emotion burst** (intensity ≥0.75) → effect burst + zoom punch instead of plain stock
Output: `Treatment` per line. Wired into `motion_specs()` (new evidence source, ranked) AND
`broll_slots()` (treatment enriches query with shot-scale vocabulary: "close-up", "aerial",
"macro", "slow motion"). Shot variety rule: no same shotScale twice in a row.

### P2. Dead-span fallback + motion density
- Gather drop → **never a dead span**: emit a motion backdrop card (kinetic word on gradient
  backdrop — new cheap preset `backdrop.word`) or `backdrop.mesh` on short videos.
- Motion density: `MOST = 8` → dynamic `max(8, runtime/12)` capped 40 for cards,
  spacing 15s → 8s same-band on punchy deliveries, cross-band 5s → 3s.
- New presets (Rust, presets.rs): `funcut.explainer.steps` (numbered step diagram,
  staggered), `funcut.backdrop.word` (kinetic word on animated gradient — cheap),
  `funcut.cta.endcard` wiring at final section (preset exists, spine never places it).
- Performance guard: mesh/3D presets only when runtime < 240s; long videos get cheap presets.

### P3. Caption overhaul — the 2026 viral look
- New `captionStyle` plan/brief field: `classic` (today) | `pop` (new default for hook +
  shorts) | `karaoke`.
- `pop`: textCase Upper on hook/impact lines, fontWeight 800, strokeWidth 0.0035 +
  shadow on, stressed word gets color accent + fontScale 1.25 + per-group entrance
  spring pop keys (scale 0.8→1.06→1.0 bezier overshoot), emoji preserved from script.
- Kinetic reels: use `Entrance::ScaleIn` with bounce curve for pop style; char-stagger
  for hook first line. Extend `captions_animate` with `entrance`/`stagger`/`curve`
  pass-through (params already exist in typography.rs; wire them).
- Safe-area: portrait captions to 0.78 frame height zone (clear of Shorts UI).

### P4. Editing techniques — the pro polish
- **Speed ramps**: `SetClipSpeedCurve` on the hook clip (1.0→1.15 snap) and on
  impact moments (brief 0.85 slow-mo over emphasis peak, back to 1.0). Speed only on
  B-roll picture (narration untouched).
- **Effect bursts** (pattern interrupts): on cadence (every ~12-18s, aligned to snap
  bounds) apply one of `zoom-blur-punch`, `flash-social`, `glitch-warp`, `light-leak-warm`,
  `speed-lines` via `ClipPatch.video_effects` with `SetEffectKey` intensity envelope;
  rotate, never repeat twice in a row; tied to emotion temperature.
- **Freeze frame**: strongest emphasis peak of the whole take (top-1) gets a
  0.6s `FreezeFrame` + zoom punch + impact SFX.
- **Finishing layer**: vignette filter + film grain at low intensity as a second
  layer clip (grade look already layered; add `concat.vignette` + `concat.film-grain`
  with intensity keys following the emotion arc).
- **Push-in variety**: alternate scale-in / scale-out / lateral drift (offsetX keys —
  new keyframe property use) / rotation micro-tilt on static stock.

### P5. Sound design expansion
- Peaks 6 → 12 (scaled by runtime).
- **Event SFX**: every whip-pan/crash-zoom/snap-zoom transition gets a whoosh;
  every reveal act gets a riser placed 1.2-1.8s before the reveal moment;
  chapter cards get a UI chime; `impact` on the top emphasis peaks.
- **Ambience**: establishing shot at video open gets a 3-6s ambient bed (ambience
  category) under the hook.
- **Strategic dropout**: music gain → −34dB for 0.8s before the #1 reveal, snap back.
- Vocal events (laughs/sighs measured by detect_vocal_events) retire SFX there instead
  of doubling.

### P6. Music engine
- Downbeat snap priority: raise above onsets (below phrase boundaries).
- Beat-pulse: subtle zoom keys (1.0→1.012) on grade layer at downbeats when energy high
  (punchy delivery only, every 2nd downbeat, capped 40 keys).
- Section energy: at story `turn`, if runtime > 120s and a second bed fits licence,
  crossfade to a higher-energy bed for the turn→payoff arc.
- Fade-out: last 2.5s music + bed fade to −∞ (exists partly; make explicit).

### P7. LLM intelligence layer (provider-agnostic)
- New optional stage **Enrich** between Understand and Plan.
- Client: OpenAI-compatible `/chat/completions` (works with zai/groq/gemini/openrouter/
  anyproxy); config via `FUNCUT_LLM_BASE_URL`, `FUNCUT_LLM_API_KEY`, `FUNCUT_LLM_MODEL`
  or `creative-brief.json.llm{baseUrl,apiKey,model}`. No key → stage skips with a named
  reason (honest, like every other optional rung).
- What it does (full context, no token skimping — the "bigger context window" demand):
  sends transcript + emotion lines + measured signals + treatment candidates, asks for
  strict JSON: polished hook lines (punchier first 3-5s), curiosityGap/thesis/payoff,
  per-line treatment confirmations/overrides, b-roll query suggestions, pattern-break
  placements, retention risks. Output validated by schema before use; every accepted
  LLM decision lands in `signalLog` with `confidence` and `note: "llm-enrich"`.
- Timeouts + single retry + graceful degradation. Never blocks: LLM failure = local plan.

### P8. Retention engineering + craft learning loop
- Read `craft-history.json` at Plan time: if previous `shotChoice` < 6.5 → widen shot
  variety + raise motion density; `rhythm` < 6.5 → tighten cadence 2.6s; `design` < 6.5 →
  more cards + effect bursts; `hook` < 6.5 → stronger hook treatment (zoom + freeze +
  riser). Log the adaptation in signalLog.
- Pattern interrupts (P4 bursts) follow `patternBreaks` from plan (runtime/12-18s).
- Mid-video re-hooks: at runtime/2 ± snap bound, if no chapter card within 20s, force one.

### P9. Agent ergonomics (instabox-first)
- `docs/INSTABOX.md`: the complete recipe (machine create, install, models, one-call
  auto_edit with script + orientation + monetized, retrieve export, critique loop).
- `auto_edit` params grow: `voice` (int), `captionStyle`, `creative` ("max"|"balanced"|
  "safe" — gates P2/P4/P5 aggressiveness), `noExport` (bool — timeline only).
- README: quickstart for agents at the top of AUTO EDIT section.
- Ensure headless receipt names the exported file + covers every stage (already mostly true).

### P10. Release
- Version `0.2.8-funcut.18`, release letter `docs/RELEASE-LETTER-0.2.8-funcut.18.md`,
  README "What's new", ledger updates, KNOWN_ISSUES reconcile, CI green, PR + merge.

## Non-goals (this release)
- No new ONNX models, no GPU work, no GUI redesign, no translation of new strings
  beyond the locale extraction CI requires (all new user-visible strings localized).
- No change to the signal contract guards: every new reading gets a consumer or a named
  reason; every new decision logs to signalLog.
