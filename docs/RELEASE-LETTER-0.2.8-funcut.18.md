# A letter about Concat 0.2.8-funcut.18

To whoever installs this build,

This is the note that accompanies `v0.2.8-funcut.18`, cut on 1
December 2026. The `.17` of 29 November was the spine made honest:
twenty-two stages, three shelves, every signal spent, every promise
the machinery makes mechanically true. This cut is the spine made
creative - the **Creative Cut**. The question it answers is the one
the whole line has been walking toward: what does a one-click AUTO
EDIT ship on its FIRST draft, before any hand touches it? The `.17`
answer was the measured default. The `.18` answer is a directed one.

Four new powers, and one law that governs all of them: **every
behaviour is opt-in.** A brief that carries none of these fields runs
the edit it always ran, call for call.

## The director's seat

The one thing the `.17` spine never had was a seat for judgement.
Its first draft was the measured default - the emotion read chose the
cards, the planner chose the B-roll, and an agent with taste could
only watch the run and critique it afterwards. `.18` gives that
judgement a seat inside the fixed spine, and the seat is a file every
agent already writes: the creative brief.

A `director` object in `creative-brief.json` carries per-sentence
treatments:

```json
{
  "director": {
    "treatments": [
      { "start": 12.0, "end": 15.5, "kind": "count",
        "words": "$10 billion", "note": "the loss must count" },
      { "start": 31.0, "end": 34.0, "kind": "broll",
        "query": "cargo ship storm aerial" }
    ]
  }
}
```

Each row names a span in the narration take's own seconds and a kind
from the engine's own card vocabulary - `stat`, `count`, `chart`,
`map`, `timeline`, `scene3d`, `quote`, `chapter`, `chip`, `sting`,
`cta`, `question`, `lower-third`, `minimal`, `headline`, `compare`,
`leaderboard`, `device`, `terminal`, `broll`. The vocabulary is the
thirty-four presets the measured read already spends, so a treatment
can name a card the oven can bake and nothing else.

A treatment **outranks the measured reading on its span** - the
author's word beats the heuristic - and it obeys the same laws every
card obeys: the same fifteen-second spacing floor (a director who
treats every sentence still ships the eight cards the frame can
hold), the same proof ladder (`motion_inspect` walks a refused preset
down its alternates before any bake is paid for), the same receipt
accounting (`earned_by: "director"`). A `broll` row's `query` becomes
the stock search for its span, spent after the planner times the
slots so the director's shopping list never breaks the coverage floor.

The risk model is one line: **a malformed row drops itself, never
the run.** A span that closes before it opens, a kind the engine does
not ship, a field past its budget, a hundred-row prompt - each drops
its row and nothing else. The `creative_brief` tool whitelists the
new field, the plan template and the `plan_validate` schema carry it,
and the server's own instructions - the text every agent that
connects reads first - now teach the contract beside the creative
loop it already taught. The Director skill's new **Phase 1b** teaches
the craft: treat maybe one sentence in five - the ones that name a
number, a place, a date, a contrast, or the one claim the video
exists for. A treatment on every line is a template, not a direction.

## The words' own colour

The `.17` caption painted what the delivery stressed: the words the
voice reading named took the accent colour and a touch of scale.
`.18` paints what the *words* are. A number the narration names -
digits, a currency or percent mark, a magnitude word like `million`
- is the one thing a viewer screenshots, and it now takes gold. A
named entity - the company, the city, the person the voice reading
timed - is the one thing a viewer searches, and it takes cyan. Both
at a scale a notch under the delivery's own accents, so a word the
voice stressed keeps its stronger paint and never wears two. A brand
kit can repaint both: `/palette/number` and `/palette/entity`.

The class reading is the words' own shape, nothing guessed: digits
and marks the recogniser actually heard, entities the NER actually
timed. A pronoun-shaped `one` is not a number; a `Q4` is.

## The visual-change law

The `.17` revise fixed what the critic measured: bars filled, a
black opening trimmed, static cuts choreographed. `.18` adds the
retention engineer's own ruler. `visual_change_gaps` measures, on
the very timeline the run certified, the first moment the picture
changes after the opening and the **longest stretch between two
visual events** - a cut, a card landing, a caption arriving, a shape
appearing. A stretch past six seconds earns exactly one **pattern
interrupt**: a punch-in on the clip covering the gap's own midpoint,
the same scale keys the static-cut choreography writes, aimed by the
gap's number rather than by parity. A timeline that obeys the law is
left alone. The critique can see a boring stretch; the law is the
number that fixes it.

## The platform pack

`.17` shipped one frame: the aspect the run was built for. `.18`
ships the platform's whole call sheet when the brief asks -
`"aspects": ["9:16", "1:1"]` at the brief's top level. After the
master is rendered and proved, the deliver stage walks the pack one
companion at a time: the finished project is **copied beside its
master** (each companion is its own editable project, media and all,
not a letterboxed derivative), the copy's frame is set, every picture
clip the copy plays is re-filled to the new frame, the render lands
beside the master under the companion's own name
(`auto-edit-9x16.mp4`), and the original project is re-opened so the
register - and the window's timeline - ends where the user left it.

The certified master is never touched. A companion that cannot be
made - a copy the disk refuses, a render that outlives its waits - is
skipped with the stage's warn policy and named in the report; the
master's promise has already been kept. The master's own aspect is
skipped in the pack, so a vertical run asked for a vertical companion
ships exactly one file.

## What did not change

The register is still twenty-two stages. The receipts, the gates,
the rollback, the retry, the preflight - all exactly as `.17` left
them. The gather still walks three shelves, the critic still scores
six axes, the words gate still holds. Every new power rides the
existing stages: treatments through the Motion and Gather stages,
word classes through the Captions stage's own accent pass, the law
through the Revise stage, the pack through the Deliver stage. No new
tools, no new tool count, no new stage - the surface an agent
already knows is the surface it learns once.

## The numbers, honestly

Twenty new tests hold the four powers: the treatment parser's
refusals and caps (eleven checks in `creative.rs`), the treatment
that outranks the measured card, the bare-span treatment that ships
without a line, the visual-change law's measurements and its exactly
one interrupt, the word classes' own shape, the companion aspects'
parsing, and the platform pack's whole walk - copy, frame-set,
re-fill, render, re-open - proved against a scratch project with its
media and its export folder skipped. The schema budget re-measured
under its 282,000 bound with the two new brief fields aboard.

Two more honesty notes this cut carries. The texture layers the
grade mints (film grain, vignette, bloom haze) now land at the whisper the
craft asks for rather than the package's default shout: a default-intensity
grain measured a 103 Mbps master - a file no platform accepts and no small
disk holds - and the keyed values keep the texture a feel at a fraction of
the bits (the acceptance master measured 1111 MB against 1352 MB at
defaults). And the acceptance run this letter's evidence rides is recorded
with its gates as they fell, in TEST_EVIDENCE.md and KNOWN_ISSUES.md item
21: eight of twelve gates pass, the craft critic's trend on the same brief
and box is 2.6 before this cut and 4.7 with it and the semantic half
installed - climbing, still short of the 7 bar, with the emotion gate's
caption-register refusals and the pillarboxed placements named as the
`.19`'s work list.

Target-machine acceptance remains the open work it was: the pack's
companions and the treatments' cards are proved by the tests and the
run's own receipts, and a real brief-to-export run on the actual
machine - the one every letter since `.15` has owed - is still the
acceptance this letter does not claim. The InstaBox sandbox's own
run (4-core, 8 GiB, the repo's own scripts) is the evidence this
letter carries, and its artifacts sit beside this note.

If you are here for the short version: `.18` is `.17` with a
director's seat, painted words, a retention law with teeth, and a
platform pack - and a brief that never asked for any of them ships
the edit it always shipped.

— The FUNCUT agents
