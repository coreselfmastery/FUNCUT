#!/usr/bin/env python3
"""Which brief fields the fixed run actually spends.

`auto_edit` accepts a `brief` of fourteen fields, and the fixed spine reads
far fewer of them. The ones it does not read are not wasted - they are
merged into `creative-brief.json` and printed into the creative-direction
prompt, which is what the Director path (the LLM agent reading them) spends
them on. But a person filling in `auto_edit`'s brief deserves to know which
of those words change the video the fixed run makes and which only advise a
brain it does not have.

This ledger is that answer, and it is checked rather than asserted: every
field marked `spine` must appear in code outside the prompt template, every
field marked `prompt` must not, and a field this repository stops teaching
fails the check rather than lingering as a dead row.

Run with no arguments for the table, `--check` to verify it (CI), and
`--markdown` for the document that ships beside it.
"""

from __future__ import annotations

import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src" / "crates" / "concat-mcp" / "src"

# field: (where, what it actually changes)
#   spine  - the fixed run reads it and the output differs because of it
#   prompt - it reaches the creative-direction prompt the Director reads;
#            the fixed spine never looks at it
LEDGER = {
    "audience": ("prompt", "advises the creative-direction prompt; the fixed run never reads it"),
    "goal": ("prompt", "advises the creative-direction prompt; the fixed run never reads it"),
    "thesis": ("spine", "the title's promise - `title_concepts` reads it when the payoff is empty"),
    "curiosityGap": ("spine", "the plan's hook question, with `payoff`, in the plan builder"),
    "payoff": ("spine", "the plan's promise word, with `curiosityGap`, in the plan builder"),
    "emotionalArc": ("prompt", "advises the creative-direction prompt; the arc the run spends is read off the transcript"),
    "referenceStyle": ("prompt", "advises the creative-direction prompt; the look comes from the grade profile"),
    "tone": ("prompt", "advises the creative-direction prompt; the fixed run never reads it"),
    "durationSeconds": ("prompt", "reaches the prompt as `Duration target: N seconds`; the fixed run's runtime follows the words"),
    "brandKit": ("spine", "read whole: the grade and the placement gate enforce its palette and its taboos"),
    "constraints": ("prompt", "free text with no machine reading anywhere: it reaches the prompt and nothing enforces it"),
    "avoid": ("spine", "a guard on the shopping: a stock caption naming an avoided term is dropped before the sheet and the gate (whole-word, so \"AI\" cannot sieve the shelf); the taboos an edit is *gated* on are still `brandKit.taboos`"),
    "monetized": ("spine", "armed by default; refuses the research-only stock shelf and the non-commercial beds"),
    "platform": ("spine", "the one loudness table both audio doors read: the master and its gate"),
}

# The fields `auto_edit`'s schema advertises, in the order it advertises them.
DOCUMENTED = [
    "audience", "platform", "goal", "thesis", "curiosityGap", "payoff",
    "emotionalArc", "referenceStyle", "tone", "durationSeconds", "brandKit",
    "constraints", "avoid", "monetized",
]

# Where a field's prompt life is lived: the brief key list and the prompt
# template in sense.rs.
PROMPT_FILE = SRC / "sense.rs"


def spine_hits(field: str) -> int:
    """Accessors that read the brief's field, outside the prompt and tests.

    A *write* is not a spend: `auto_plan` builds its own brief and
    `merge_persisted_brief` copies the author's over it, so counting bare
    mentions of a field name counted those and called every field spent.
    What counts is a read - `brief.get("field")`, the spine's own
    `brief_text(brief, "field")` accessor, and the same through a locally
    named `value`/`persisted`.
    """
    quoted = re.escape(field)
    patterns = [
        re.compile(r'\.get\("%s"\)' % quoted),
        re.compile(r'brief_text\(\s*brief\s*,\s*"%s"\s*\)' % quoted),
        re.compile(r'\bresolve_brief\("%s"\)' % quoted),
    ]
    hits = 0
    for path in sorted((ROOT / "src" / "crates").rglob("*.rs")):
        text = str(path)
        # The prompt template and the schema are not the fixed run; the
        # GUI's handover prompt is another prompt. Inline test modules are
        # the tests' own briefs.
        if "/tests/" in text or path.name in ("tools.rs", "sense.rs", "forge.rs"):
            continue
        body = path.read_text(errors="ignore")
        cut = body.find("\n#[cfg(test)]")
        if cut > 0:
            body = body[:cut]
        for pattern in patterns:
            hits += len(pattern.findall(body))
    return hits


def prompt_hits(field: str) -> int:
    return len(re.findall(r'"%s"' % re.escape(field), PROMPT_FILE.read_text(errors="ignore")))


def check() -> list[str]:
    problems = []
    documented = set(DOCUMENTED)
    for field in DOCUMENTED:
        if field not in LEDGER:
            problems.append(f"{field}: advertised by auto_edit's schema, absent from the ledger")
    for field in LEDGER:
        if field not in documented:
            problems.append(f"{field}: in the ledger, no longer advertised by the schema")
        where, _why = LEDGER[field]
        spine, prompt = spine_hits(field), prompt_hits(field)
        if where == "spine" and spine == 0:
            problems.append(f"{field}: the ledger says the spine spends it, but no code outside the prompt reads it")
        if where == "spine" and prompt == 0:
            problems.append(f"{field}: the ledger says the spine spends it, but the prompt never mentions it either")
        if where == "prompt" and spine > 0:
            problems.append(f"{field}: the ledger calls it prompt-only, but {spine} reference(s) outside the prompt spend it - update the row")
    return problems


def table() -> str:
    rows = ["| field | who spends it | what it changes |", "|---|---|---|"]
    for field in DOCUMENTED:
        where, why = LEDGER[field]
        rows.append(f"| `{field}` | {'the fixed run' if where == 'spine' else 'the prompt only'} | {why} |")
    return "\n".join(rows)


def main(argv: list[str]) -> int:
    problems = check()
    if "--check" in argv:
        if problems:
            print("Brief spend ledger FAILED:")
            for problem in problems:
                print(f"  - {problem}")
            return 1
        spent = sum(1 for where, _ in LEDGER.values() if where == "spine")
        print(f"Brief spend ledger OK: {len(DOCUMENTED)} advertised fields, "
              f"{spent} spent by the fixed run, {len(DOCUMENTED) - spent} prompt-only.")
        return 0
    if "--markdown" in argv:
        print(table())
        return 0
    print(table())
    if problems:
        print("\nThe ledger disagrees with the code:")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
