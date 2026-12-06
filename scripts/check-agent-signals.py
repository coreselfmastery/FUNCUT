#!/usr/bin/env python3
"""check-agent-signals.py - what the layer that writes the edit can SEE.

The run measures seventy-one readings across fourteen families (the voice
profile's own catalogue). Several stages spend them: the tighten reads the
pauses, the caption stage reads the emphasis peaks, the gather reads the
noise. The question this script answers is a different one, and the one that
decided a whole round of fixes:

    does the MODEL that writes the plan and judges the cut ever receive
    these numbers as input?

A reading the layer cannot see is a reading it cannot use, whatever the
spine does with it. Every catalogue entry is therefore classified as

  value    - the number itself reaches the payload the layer is handed,
             under a named key;
  digest   - only the family's NAME and MEASURED CONFIDENCE reach it (the
             `signalEvidence` block), never the value;
  derived  - the entry is the profile's own prescription computed FROM
             other readings (the motion-design family), not an independent
             measurement - the spine executes it, the layer judges the
             result.

`--check` fails when a catalogue reading is left unclassified, when a
`value` row loses its key from the payload code, or when the counts drift
from the committed doc. `--markdown` rewrites docs/AGENT-SIGNALS.md.

Run: python3 scripts/check-agent-signals.py [--check|--markdown]
"""

import argparse
import importlib.util
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VOICE = ROOT / "src/crates/concat-mcp/sense/voice_signals.py"
PROGRAM = ROOT / "src/crates/concat-mcp/src/director_program.rs"
DOC = ROOT / "docs/AGENT-SIGNALS.md"

# reading -> ("value", payload key) | ("digest", why) | ("derived", why)
CLASSIFICATION = {
    # --- Loudness -------------------------------------------------------
    "loudness.integratedLufs": ("value", "integratedLufs"),
    "loudness.loudnessRangeLu": ("value", "loudnessRangeLu"),
    "loudness.truePeakDbfs": ("value", "truePeakDbfs"),
    "loudness.meanLufsM": ("digest", "per-line curve; the take's own level is the decision"),
    "loudness.relativeLu": ("digest", "per-line offset from the integrated level"),
    "loudness.momentaryLufs": ("digest", "hundreds of samples a second is a curve, not a brief"),
    # --- Pauses ---------------------------------------------------------
    "pauses.classes": ("value", "keptPauses"),
    "pauses.speechRatio": ("value", "speechRatio"),
    # --- Speech rate ----------------------------------------------------
    "speechRate.wordsPerMinute": ("value", "wordsPerMinute"),
    "speechRate.syllablesPerSec": ("value", "syllablesPerSec"),
    # --- Words ----------------------------------------------------------
    "words.confidence": ("digest", "per-word; the digest carries the family's confidence"),
    # --- Language -------------------------------------------------------
    "language.script": ("value", "font"),
    # --- Sentence -------------------------------------------------------
    "sentence.type": ("value", "sentenceTypes"),
    # --- Entities -------------------------------------------------------
    "entities.cards": ("value", "subjects"),
    # --- Motifs ---------------------------------------------------------
    "motifs.repeats": ("value", "motifs"),
    # --- Fillers --------------------------------------------------------
    "fillers.list": ("value", "fillers"),
    # --- Arc ------------------------------------------------------------
    "arc.emotion": ("value", "emotion"),
    # --- Prosody --------------------------------------------------------
    # The brief carried the bare words before the round that wired the
    # timing; now each peak's place and strength travel with it.
    "prosody.emphasisWords": ("value", "emphasisWords"),
    "prosody.pitchRangeSemitones": ("value", "pitchRangeSemitones"),
    "prosody.pitchMeanHz": ("digest", "the register the line sits in; the spans carry the movement"),
    "prosody.finalRise": ("digest", "a boolean per line; the spans carry the slope"),
    "prosody.voicedRatio": ("digest", "per-line; the take's speech ratio is the decision"),
    "prosody.rhythmLayers": ("value", "rhythmLayers"),
    "prosody.phrases": ("value", "phrases"),
    "prosody.pitchContourHz": ("digest", "a curve of hundreds of points"),
    # --- Forensics ------------------------------------------------------
    "forensic.noiseFloorDbfs": ("value", "noiseFloorDbfs"),
    "forensic.snrDb": ("value", "snrDb"),
    "forensic.noiseType": ("value", "noiseType"),
    "forensic.spectralFlatness": ("value", "spectralFlatness"),
    "forensic.formantsHz": ("digest", "voice quality; the repair chain spends it"),
    "forensic.hnrDb": ("digest", "voice quality; the repair chain spends it"),
    "forensic.jitter": ("digest", "voice quality; the repair chain spends it"),
    "forensic.shimmer": ("digest", "voice quality; the repair chain spends it"),
    "forensic.fluxMean": ("digest", "the onset count is the decision, and it is carried"),
    "forensic.fluxOnsetsSec": ("value", "fluxOnsets"),
    "forensic.rmsEnvelope": ("digest", "a curve"),
    "forensic.samplePeakDbfs": ("value", "samplePeakDbfs"),
    "forensic.clippingRatio": ("value", "clippingRatio"),
    "forensic.dcOffset": ("digest", "a repair input, not a creative one"),
    "forensic.humHz": ("digest", "the repair chain's hiss/hum/rumble step spends it"),
    "forensic.sibilanceRatio": ("digest", "the de-esser's input"),
    "forensic.spectralRolloffHz": ("digest", "a timbre number with no edit decision behind it"),
    "forensic.spectralBandwidthHz": ("digest", "a timbre number with no edit decision behind it"),
    "forensic.onsetRatePerMin": ("value", "onsetRatePerMin"),
    "forensic.reverbTailSec": ("value", "reverbTailSec"),
    "forensic.musicLikelihood": ("value", "musicLikelihood"),
    # --- Speakers -------------------------------------------------------
    "speaker.turns": ("value", "speakerTurns"),
    "speaker.longestSilenceSec": ("value", "longestSilenceSec"),
    "speaker.shares": ("digest", "how the talk time splits; the turn count is the decision"),
    "speaker.utterances": ("digest", "a count the turn count already carries"),
    "speaker.meanUtteranceSec": ("digest", "a count the turn count already carries"),
}
DERIVED_REASON = (
    "the profile's own prescription computed from the readings above "
    "(easing, pulse, grain, card timing); the spine executes it and the "
    "layer judges the result, so the raw row would be a derived echo"
)
DERIVED_PREFIXES = ("motion.",)


# What the layer can DECIDE, and the code that spends each decision. The
# mirror image of the reading ledger: a measurement the layer cannot see is
# a reading it cannot use, and a judgment nothing consumes is a decision the
# model is allowed to make and forbidden to have. Every field the enrich
# prompt asks for is listed here with the function that turns it into an
# edit; the check fails if that function stops being called.
POWERS = {
    "hook.rewritten": "title_concepts",
    "thesis": "title_concepts",
    "curiosityGap": "title_concepts",
    "payoff": "title_concepts",
    # The layer's own picks, read back from the judgment when the cards
    # are built - not the measured `comp_for_treatment` detector, which
    # answers a different question.
    "treatments": "judgment.treatments",
    "patternBreaks": "apply_llm_retention",
    "retentionNotes": "signal_log",
    "cuts": "apply_llm_cuts",
}


# The payload blocks the layer is handed whole, each with the local it is
# built into. A block is a reading the spine already spends; if its builder
# or its key goes missing the layer silently loses a sense. Listed rather
# than inferred because these three arrived in one round and a wrong
# insertion point (a block placed in a different function) compiles only if
# nothing checks that the definition precedes the key.
BLOCKS = {
    "shots": "shots",
    "splitEdits": "split_edits",
    "narrative": "narrative",
}

# The ask that must carry its requirement: the run's own emotional read is
# a MODEL read, so the emotion door is asked with `require`.
REQUIRED_ASKS = {
    'action\": \"extract': "require",
}


def audit_blocks():
    """Every payload block is built before the key that spends it."""
    text = PROGRAM.read_text()
    problems = []
    start = text.index("fn enrich_arguments(")
    end = text.index("\nfn ", start)
    body = text[start:end]
    for key, local in BLOCKS.items():
        if f'"{key}": {local}' not in body:
            problems.append(f"the layer's payload has no `{key}` block")
            continue
        declare = body.find(f"let {local} = ")
        spend = body.find(f'"{key}": {local}')
        if declare < 0:
            problems.append(f"`{key}` is spent but never built in enrich_arguments")
        elif declare > spend:
            problems.append(f"`{key}` is spent before it is built")
    # The run's own emotion ask requires a model.
    if '"require": "model"' not in text:
        problems.append("the run's emotion ask does not require a model")
    return problems


def catalogue():
    spec = importlib.util.spec_from_file_location("voice_signals", VOICE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.SIGNAL_CATALOGUE


def payload_source():
    text = PROGRAM.read_text()
    start = text.index("fn measured_values(log: &[Value]) -> Value {")
    end = text.index("\nfn ", start)
    # The payload is measured_values + signal_brief (the per-line spans) +
    # the enrich arguments, which name their own keys (subjects, lines,
    # emotion). All three are what the layer is handed.
    brief = text.index("fn signal_brief(log: &[Value]) -> Value {")
    brief_end = text.index("\nfn ", brief)
    enrich = text.index("fn enrich_arguments(")
    # The whole function, not a fixed window: the payload grew a shots,
    # a splitEdits and a narrative block, and a 6000-character slice began
    # to cut the payload off mid-object - a false "the key is gone" that
    # would have hidden a real one.
    enrich_end = text.index("\nfn ", enrich)
    return (text[start:end] + text[brief:brief_end]
            + text[enrich:enrich_end])


def classify(entry):
    name = entry["name"]
    if name in CLASSIFICATION:
        return CLASSIFICATION[name]
    for prefix in DERIVED_PREFIXES:
        if name.startswith(prefix):
            return ("derived", DERIVED_REASON)
    return None


def audit_powers():
    """Every decision the layer is asked for has a consumer that runs."""
    text = PROGRAM.read_text()
    # The test module calls every consumer it pins, so counting there would
    # let a dead call site pass as reached: the audit reads the production
    # half only, exactly as check-brief-spend.py does.
    cut = text.find("#[cfg(test)]")
    if cut != -1:
        text = text[:cut]
    problems, rows = [], []
    for field, consumer in POWERS.items():
        # A consumer is real when it is DEFINED and CALLED: a function that
        # exists and is never reached spends nothing.
        defined = f"fn {consumer}(" in text
        reached = defined and text.count(consumer) >= 2
        if consumer in ("signal_log", "judgment.treatments"):
            # Read straight out of the judgment: the retention note is
            # pushed into the run's signal log, the treatments become cards.
            field_name = "retentionNotes" if consumer == "signal_log" else "treatments"
            reached = f'get("{field_name}")' in text
            defined = reached
        if not (defined and reached):
            problems.append(
                f"{field}: the layer is asked for it but {consumer} is "
                + ("never called" if defined else "not in the tree")
            )
        rows.append((field, consumer))
    return rows, problems


def audit():
    source = payload_source()
    rows, problems = [], []
    for entry in catalogue():
        verdict = classify(entry)
        if verdict is None:
            problems.append(f"{entry['name']}: unclassified - is its value wired, "
                            "digested, or derived?")
            continue
        kind, detail = verdict
        if kind == "value" and f'"{detail}"' not in source:
            problems.append(f"{entry['name']}: payload key {detail!r} is not in the "
                            "enrich payload any more")
        rows.append((entry["name"], entry["family"], kind, detail,
                     entry.get("label", "")))
    return rows, problems


def markdown(rows, powers):
    counts = {kind: sum(1 for row in rows if row[2] == kind)
              for kind in ("value", "digest", "derived")}
    families = sorted({row[1] for row in rows})
    lines = [
        "# What the plan's layer can see",
        "",
        "Generated by `scripts/check-agent-signals.py` (`--markdown`); the check",
        "fails when a reading is unclassified or a `value` row loses its key.",
        "",
        f"**{len(rows)} readings across {len(families)} families: "
        f"{counts['value']} reach the layer as values, {counts['digest']} as a "
        f"family digest (name + measured confidence), {counts['derived']} are the "
        "profile's own prescriptions computed from the others.**",
        "",
        "A reading whose value never reaches the layer cannot steer the plan,",
        "whatever the spine does with it downstream. This table is the account",
        "of that boundary, so a signal that is measured and spent but invisible",
        "is a decision, never an accident.",
        "",
        "| Reading | Family | What the layer gets | Payload key / why not |",
        "| --- | --- | --- | --- |",
    ]
    for name, family, kind, detail, _label in rows:
        what = {"value": "the value", "digest": "name + confidence",
                "derived": "nothing (derived)"}[kind]
        lines.append(f"| `{name}` | {family} | {what} | {detail} |")
    lines += [
        "",
        "## What the layer can decide",
        "",
        "The other direction: every field the enrich prompt asks for, and the",
        "code that spends it. A judgment with no consumer is a decision the",
        "model is allowed to make and forbidden to have.",
        "",
        "| Field | Spent by |",
        "| --- | --- |",
    ]
    for field, consumer in powers:
        lines.append(f"| `{field}` | `{consumer}` |")
    return "\n".join(lines) + "\n", counts


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--markdown", action="store_true")
    args = parser.parse_args()
    rows, problems = audit()
    powers, power_problems = audit_powers()
    problems = problems + power_problems + audit_blocks()
    if problems:
        for problem in problems:
            print(f"FAIL {problem}")
        return 1
    doc, counts = markdown(rows, powers)
    if args.markdown:
        DOC.write_text(doc)
        print(f"wrote {DOC.relative_to(ROOT)}")
    if args.check and DOC.exists() and DOC.read_text() != doc:
        print(f"FAIL {DOC.relative_to(ROOT)} is stale: rerun with --markdown")
        return 1
    print(f"Agent signals OK: {len(rows)} readings, {counts['value']} reach the "
          f"layer as values, {counts['digest']} as digests, {counts['derived']} "
          f"derived; {len(powers)} layer decisions each have a consumer.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
