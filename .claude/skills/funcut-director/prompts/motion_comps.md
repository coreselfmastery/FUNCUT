# Motion comps — the design layer, in a director's plan

Read this when the edit needs **design**, not just footage: a lower third, a caption comp, a stat
card, a chart building on, a logo sting, a subscribe card, a backdrop, a before/after split. Design is
what makes a cut feel authored; footage, grades and transitions cannot fake it.

The mechanical reference — every operation, every curve, every preset — is the **`motion` skill**
(`.claude/skills/motion/SKILL.md`) and `docs/MOTION.md`; the tools are `motion_presets`,
`motion_inspect`, `motion_frame`, `motion_bake` and `captions_animate` (see
`prompts/tool_reference.md`), and the `concat-motion-agent` CLI speaks the same vocabulary for
harnesses that can run it. This page is how comps fit into an edit: when to reach for them, what to
say, and how to check.

---

## 1. Reach for comps in this order — and know you may go further

**The density floor: one designed beat per section and at least one per 15 s of runtime.**
Every number, percentage, comparison or process in the narration becomes a comp — in finance,
science, sport, education, health, coding, culture, any domain at all. One number is
`add-counter`; a comparison or a ranking is `add-chart {kind: "bar"}`; a trend is `add-chart
{kind: "line"|"area"}`; shares of a whole are `add-chart {kind: "donut"}`; a big claim beside a
contrast is `funcut.compare.split`; a stack of three is `funcut.stats.triptych`. The chart ops
take the data itself — `{label, value}` pairs, any domain — and draw it as native nodes, so the
geometry is the data's, never a text card's. Never a plain text card for a number.

1. **A library preset that is already close.** Eighteen exist; filling a slot is three fields and the
   result will look designed. **Edit it anyway** — its copy, its timing, one element removed.
2. **A preset plus operations** — retime it, re-word it, slide it, re-colour it, delete what this edit
   does not need, `pop` what should arrive with weight.
3. **A comp you author as a document** — every node kind, mask with feather and invert, blur and
   shadow effects, nine blend modes, gradients, dash draw-on, five curve families. The presets were
   written this way; two worked examples ship in `src/crates/concat-motion/examples/comps/`
   (`cypher.opener`, `cypher.spectrum`), and the data graphics ship six more (`data.chart.bars`,
   `data.chart.line`, `data.chart.donut`, `data.counter`, `data.particles`, `data.camera` — see
   `docs/MOTION.md`'s "Data graphics"). This is the option that gives a film a look nothing else in
   the product can copy.
4. **Primitives** (`add-group`, `add-rect`, `add-text`, `set-track`) for a kicker, a rule, a label —
   small things, not a whole design. And the **generated layer** for what data drives:
   `add-chart`, `add-counter`, `add-particles` (a seeded ember field, confetti, dust — any
   atmosphere a beat asks for) and `set-camera` (a push-in over the layers a beat lands on) build
   whole node families from one object.

Never rebuild in primitives what a preset already does. Never place a full-frame opaque backdrop over
footage unless you mean to replace the picture. **Never ship the first idea** — see §2's five
decisions.

---

## 2. The loop

```
five decisions  →  ROUTE  →  inspect  →  one sentence of intent  →  one edit batch  →  three frames  →  bake at cut size  →  SHEET+CRITIQUE  →  place
```

**ROUTE — card or scene, decided before it is designed.** The router is deterministic and it is the
default: under 5 s is a **card** (one comp, one idea — there is no time for a second layer); a **hook**
or a **CTA** stays a card until 8 s (both are read at a glance); 5–15 s is a **scene** (a stack of
layers, each on its own clock, at parallax depth); over 15 s is a **nested** composition — an act,
scenes within — except a hook and a CTA, which stay one scene however long the slot is. In Rust,
`concat_motion::route::route(duration_secs, beat_type)` (the beat types are the emotion read's acts:
hook/setup/tension/turn/reveal/proof/cta); the answer comes with the rule that fired as its reason,
and you may override it only with a reason you can say out loud
(`Decision::overridden(Routing::Scene, "…")` is the shape). Choosing by vibe is how a 4-second beat
becomes a five-layer scene nobody can read; the router exists so that cannot happen quietly.

**Five decisions, before the first operation** (the whole of `motion` §4):

1. **The idea** — one sentence the piece proves. *"Here are the eighteen presets"* is not one.
2. **One accent colour**, present in every scene, over under ~10% of the frame.
3. **Two faces** — one display (700–900, tight), one workhorse (300–500, open). Never three.
4. **A rhythm map** — the scene lengths written out before any JSON, and no four in a row the same.
5. **An exit** for everything that arrives, or a cut that knows about it.

- **inspect** first, always — node ids and slot labels come from the document, not from memory. Every
  operation that names a missing node or slot is refused, and says which.
- **intent**: one sentence per comp — *"name card slides in at 3.5 s over 0.7 s on a spring, out at
  7.2 s"*. Two comps competing for one corner is the usual amateur tell.
- **one batch**: all-or-nothing and validated, so a half-built comp cannot reach the timeline.
- **three frames**, not thirty: mid-entrance, settled, mid-exit.
- **bake** at the size you cut at.
- **place** it where the edit can use it. For a FULL-FRAME comp (stats, stings, chapters,
  backdrops, terminals, compares): `motion_bake {encode: true}`, then `media_import` +
  `clip_add`. For a TRANSPARENT overlay (lower thirds, kinetic captions, wordmarks) do **not**
  ship an opaque reel that covers the footage. Take `dir` and `hash` from `motion_bake` and call
  `motion_overlay {project, hash, plate: "<the b-roll clip's media file>", at: 1.2, fps: 30}` —
  it composites the RGBA PNG sequence over the real shot with the alpha honoured, then
  `media_import` + `clip_add` the H.264 result. The codecs themselves carry no alpha (VP9/WebM
  `AlphaMode` is not reliable), so compositing is where transparency is honoured. The bake's
  PNG sequence is untouched, so one comp can be re-composited over several plates.
  `captions_animate`'s output is a full-frame caption reel by default — route it through
  `motion_overlay` too when captions must sit over your footage.

---

## 3. Where comps belong in the pipeline

| Phase | What a comp does |
| --- | --- |
| hook (first 2 s) | the wordmark sting, or one number popping on a downbeat |
| chapters | one chip per section, landing on the downbeat (`analysis.beats`) |
| talking head | lower third after the first full sentence — never on the cut |
| B-roll | a segment-timed caption comp in the bottom third; use measured cue intervals, not estimated word times |
| data | chart bars or a counting number, one figure per shot, revealed not dumped |
| CTA / outro | subscribe card, held long enough to read twice |

A comp that repeats every few seconds is a rhythm, not a template: keep the same entrance curve and
stagger (60–120 ms) across all of them so they read as one system.

---

## 4. Three worked plans

### 4a. Transcript → captions (segment timing by default)

`transcribe` returns `{start,end,text}` segments, not individual word start/end
times. For the default workflow, use each measured cue interval with
`captions_add`, or build one static/phrase-level comp over that same interval.
Do not split a cue into estimated word times and call it word-synced.

For genuinely word-highlighted motion comps, proceed only when accurate
per-word timestamps are available from a separate aligner or are manually
measured and verified against the audio:

```
1. obtain and check word-level {word,start,end} data against the source audio
2. inspect funcut.caption.kinetic → node "caption", slot "Transcript line"
3. one comp clip per readable phrase:
   {"op":"set-words","node":"caption","words":[[w,s,e], …]}
   {"op":"set-word-confidence","node":"caption","confidences":[0.97,null,…]}
   - two-element [word, start] holds until the next word
   - a null end on the last word holds to the end of the comp
4. frame at actual word boundaries; verify the highlight follows the audio
5. bake, place bottom third, 10% margin, clear of faces
```

2.5–3.5 words/second is a comfortable reading pace; past 4 is difficult.
When only cue-level timing exists, preserve the cue's measured interval rather
than distributing fabricated per-word timestamps.

### 4b. A lower third over an interview

```
1. inspect funcut.lower-third.glass → slot "Name", node "card"
2. edit, one batch:
   set-slot  Name = "Ada Lovelace"     ← the slot targets the sample text; set-text is for
                                         plain text nodes and is refused on the card's markup
   move      card → start 3.5          ← after the first full sentence, not on the cut
   retime    card → 4.0                ← long enough to read the name twice
   fade-in   card 0.5 s EMPHASIS
   slide-to  card x=… y=… 0.7 s
3. frame at 4.2 s and 7.4 s — readable, and clear of the lower-third-safe area?
```

### 4c. Beat-driven stat reveal

```
1. analysis.beats → downbeats
2. one stat card per 4 beats; cards sharing a row stagger 90 ms apart
3. set-track on each card's "scale": [[0, 0.9, SPRING], [0.5, 1.0, null]]
4. bars grow with STEPS when a number counts, EMPHASIS when it is a single figure
```

---

## 5. A reel is an argument, not a playlist

When the deliverable is a title package, a showreel or an explainer, plan it at the **sequence** level
and render it in one pass (`concat-motion-agent reel storyboard.json -o reel.mp4`, the MCP
`motion_reel` tool with the same storyboard inline, or `sequence::Sequence` in Rust):

- **cold open** in the first 1.5 s: a word, a number, or a movement that promises something;
- **three chapters**, each opened by the same chip on a downbeat — repetition is what makes a package
  read as one system;
- **one near-static beat** in five, so the movement has something to be movement against;
- **one idea per scene**: a scene that shows a card, a chart and a caption is three scenes fighting;
- **multi-layer scenes where depth earns it**: a scene's `layers` stack plates under the comp and
  `above: true` overlays (grain at `opacity` 0.08, a `screen` light leak, a `multiply` vignette)
  over it, each with its own `zoom`/`pan`/`start` — differing drift between layers is the depth;
  identical drift on every layer is a slideshow;
- **the same curve family and stagger** across repeated elements (60–120 ms), and a *different* family
  for the thing that must feel unlike them;
- **an ending that lands**, then silence: the last frame should be the one you would freeze.

Measured reference: `examples/comps/showreel-v3.json` — seventeen scenes, twelve presets plus the two
hand-authored comps, 54.6 s of 1080p30 in 1638 frames, rendered in 121 s on two cores. Copy its shape.

---

## 6. 3D, camera and bone rigs — the power the presets do not show

Chromium is not only 2D cards. A comp document can carry a **3D camera** and a
**bone rig**, and those are the moves that make a designed beat feel filmed
rather than pasted:

- **`set-camera`** bakes a push, pan, roll or a multi-waypoint move into every
  root layer. `depths` gives layers nearer and further than the camera plane
  (`0.1..=3.0`), so a stack at `0.5`, `1.0` and `2.0` reads as real parallax.
  Use it for a product turn, a fly-through, a title reveal or a hero push.
  The camera moves **root** layers; group children ride their parent.
- **`NodeKind::Camera`** with a `Camera3D` rig and optional depth of field is
  the document-level version when the comp needs a true perspective. See
  `data.camera` in `docs/MOTION.md` for a worked document.
- **`NodeKind::Rig`** with `bones` articulates a character or object; animate
  the bones, not a flat scale. A rig is authored in the comp JSON, so start
  from a preset/example, `motion_inspect` it, then edit the bone tracks.
- **`parallax`** on storyboard layers is the cheap 2.5D depth: three layers at
  `0.5`, `1.0`, `2.0` drift at three rates. Identical drift on every layer is
  a slideshow; differing drift is depth.
- **`data.particles`** is atmosphere (embers, dust, confetti, sparks) and
  **`funcut.backdrop.mesh`** is a lit mesh backdrop; both are native, so they
  bake without the sidecar.

The design rule: 3D must serve the beat. A camera fly-through over a stat
card is a gimmick; a camera move that reveals the number the voice just said
is a shot. If the sidecar is missing, a markup-requiring comp is refused with
the install instructions; report that, do not fake depth with a flat scale.

### Vertical 3D

A 9:16 reel has a narrow horizontal field: lateral camera moves lose their
read. Prefer vertical push-ins, slow drifts and rotations around the subject's
axis; keep the subject in the middle 60%; and compose the comp at the reel's
own frame size, never a 16:9 bake cropped later.

### From measured signals to Chromium moves

A comp is designed against measurements, not defaults — each voice or
visual signal maps onto a Chromium instruction, and the mapping is doctrine:

| The measured signal | The Chromium instruction |
| --- | --- |
| emphasis words (`prosody.emphasisWords`) | time text entrances — the pop lands on the stressed word, not the sentence's start |
| pitch contour (`prosody.pitchContourHz`) | sets intensity: a rising line earns a spring entrance, a falling one a settle |
| optical-flow direction (`sense_visual` `measure_motion` / `camera_motion`) | elements move the way the shot travels — a card slides with the pan, never against it |
| `depth_map` (Depth Anything) | layered parallax: the subject separated from its background, `set-camera` `depths` doing the rest |
| `subject_mask` (FastSAM) | subject-focused motion: the push, the glow or the reveal follows the masked subject |
| saliency (`sense_visual` `saliency`) | text and graphics stay out of the focal region — the eye is already there |
| composition thirds | position elements on the measured thirds, not the frame centre by default |
| motion peaks (`motion.peakAt`) | time scene entrances on the peak — the entrance rides movement the viewer is already watching |
| downbeats and SFX transients | synchronize entrances: a card that arrives with the hit reads as one event |
| `track_subject` | crop keyframes for follow motion — the frame keeps the subject the comp points at |

Two rules the table implies. A **still clip earns controlled camera
movement** — a `set-camera` push, a drift, a parallax stack; an
**already-moving clip keeps its own motion** — never stack a Ken Burns
push on a pan; the smear doubles and the frame fights itself. And a
measured signal outranks a preset default: if the saliency peak sits
right of centre, the caption goes left of it, whatever the preset's
position says.

## 7. Verification

- Three frames per comp: mid-entrance, settled, mid-exit. A comp that is right at 2 s and wrong at
  6 s is a bug you have not seen yet.
- `needs_markup: true` needs the Chromium sidecar; without it the bake is **refused with the
  reason and the install instructions** (native cannot draw markup, so it never pretends to) —
  install the sidecar rather than trusting any other picture. A comp with no markup bakes on
  `native` when the sidecar is missing; read the bake manifest's warnings either way.
- A comp that renders empty is either a transparent background (correct for an overlay) or a node
  whose `start` is later than the frame you looked at.
- Backdrops are the expensive bake (full-frame gradients). Bake once at cut size and reuse.
- Chromium skips rather than fakes: a gradient in a shape's `fill` becomes one colour with a warning, a
  `path` node and a `shadow` effect are native-only, `conic-gradient` draws nothing. Gradients, radial
  light, glass and gradient-clipped type belong in **markup**; masks and soft light belong on **shapes**.
- The mapping is tested: every preset maps onto a Chromium timeline with zero warnings, so a warning in a
  bake is about *your* comp, not the library.
- Determinism: the same frames rendered twice are byte-identical. If two renders differ, something in
  the comp is reading time or randomness it should not.
