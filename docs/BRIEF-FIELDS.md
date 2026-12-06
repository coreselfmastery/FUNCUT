# The brief fields, and who spends them

`auto_edit` accepts a `brief` of fourteen fields. The fixed run - the spine
that actually cuts, places, grades and masters the video - reads seven of
them. The other seven are merged into `creative-brief.json` and printed into
the creative-direction prompt, which is where the **Director** path (an LLM
agent reading the skill) spends them. Neither is wasted; but a person
filling in `auto_edit`'s brief deserves to know which words change the
video the fixed run makes and which only advise a brain it does not have.

This table is checked, not asserted: `scripts/check-brief-spend.py --check`
fails when a field marked *the fixed run* has no reader in the code, or when
a field marked *prompt only* grows one. It is a CI step.

| field | who spends it | what it changes |
|---|---|---|
| `audience` | the prompt only | advises the creative-direction prompt; the fixed run never reads it |
| `platform` | the fixed run | the one loudness table both audio doors read: the master and its gate |
| `goal` | the prompt only | advises the creative-direction prompt; the fixed run never reads it |
| `thesis` | the fixed run | the title's promise - `title_concepts` reads it when the payoff is empty |
| `curiosityGap` | the fixed run | the plan's hook question, with `payoff`, in the plan builder |
| `payoff` | the fixed run | the plan's promise word, with `curiosityGap`, in the plan builder |
| `emotionalArc` | the prompt only | advises the creative-direction prompt; the arc the run spends is read off the transcript |
| `referenceStyle` | the prompt only | advises the creative-direction prompt; the look comes from the grade profile |
| `tone` | the prompt only | advises the creative-direction prompt; the fixed run never reads it |
| `durationSeconds` | the prompt only | reaches the prompt as `Duration target: N seconds`; the fixed run's runtime follows the words |
| `brandKit` | the fixed run | read whole: the grade and the placement gate enforce its palette and its taboos |
| `constraints` | the prompt only | free text with no machine reading anywhere: it reaches the prompt and nothing enforces it |
| `avoid` | the fixed run | a guard on the shopping: a stock caption naming an avoided term is dropped before the sheet and the gate (whole-word, so "AI" cannot sieve the shelf); the taboos an edit is *gated* on are still `brandKit.taboos` |
| `monetized` | the fixed run | armed by default; refuses the research-only stock shelf and the non-commercial beds |

## What this means in practice

- **`platform`** decides the loudness master and the gate that judges it
  (`youtube`/`reels`/`tiktok` -14, `podcast` -16, `broadcast` -23, ...).
  Before this was wired, every run was mastered to -14 whatever the brief
  said, and the gate agreed because it measured against the same -14.
- **`payoff` / `curiosityGap` / `thesis`** reach the plan's hook, its
  promise and its title options.
- **`brandKit`** is read whole: the grade follows its palette and the
  placement gate refuses its taboos.
- **`monetized`** is armed by default and refuses the research-only stock
  shelf and the non-commercial beds.
- The remaining eight advise the creative-direction prompt. If you are
  running the fixed spine and want one of them to change the pixels, that
  is a wiring job, not a wording job - and the ledger row is where it
  starts.
