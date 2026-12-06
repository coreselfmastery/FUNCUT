"""emotion.py — the emotional read of the voiceover.

The director pipeline had eyes (`sense.py`) and hands (the MCP tools), but
the edit was driven by structure alone: sections, pacing floors, variety
laws. This module adds the missing sense — what each line of the voiceover
FEELS like, measured from the words themselves, and what that feeling
demands of every layer downstream:

    line of narration -> emotion, intensity, act, hormone
                      -> easing curve, colour temperature, sfx register,
                         BGM duck depth, TTS delivery, pacing hint,
                         stock-query vocabulary
    all lines         -> the arc (shape, variety, score, warnings)

Two engines, both honest about what they are:

- `lexicon` (always available, zero dependencies): a curated stem lexicon
  over the seven edit labels, with negation windows, amplifiers,
  hedges, caps and punctuation intensity. English-only - confidence 0.55.
  A bag of words is a real signal, not a model.
- `model` (the read, whenever one is armed): the CONNECTED chat model the
  run already talks to - `apiBase` + `chatModel` on the call, else the
  `FUNCUT_LLM_*` / `OPENAI_*` exports, else the Forge page's
  `GEMINI_API_KEY` on the provider's OpenAI-compatible root, the same door
  `src/llm.rs` walks - is asked for the emotion and intensity of every
  line in one call, validated against the seven and refused if it strays.
  Failing that, the `tabularisai/multilingual-emotion-classification`
  classifier (XLM-RoBERTa, 23 languages) via the HuggingFace Inference API.
  When a model answers it carries 75% of the weight and the lexicon 25%
  (confidence 0.85); `lexicon: false` or `require: model` gives the model's
  read undiluted, and a run with a model armed is never silently answered
  by the lexicon - it fails with the reason instead.

The "hormone" field is a creative shorthand (adrenaline, cortisol,
dopamine, serotonin, oxytocin, endorphin) for the state a beat puts the
viewer in. It is a mnemonic for pacing and sound decisions, not physiology,
and the docs say so.

Commands (same `--spec` contract as sense.py, one JSON object on stdout):

    extract   lines -> per-line emotion report + the arc
    brand     validate a brand guide and apply it to lines/segments
    gate      placement gate: does a stock candidate match emotion/act/brand?
    verify    does the exported render's transcript match the edit?
    template  a ready-to-edit brand guide
    selftest  deterministic assertions, no fixtures, no network

Run directly (`python3 emotion.py extract --spec '{...}'`) or through
sense.py's `emotion` command, which is how the MCP tool reaches it.
"""

import json
import os
import re
import sys
import urllib.error
import urllib.request

# ---------------------------------------------------------------------------
# The seven labels the edit speaks: every layer downstream (the PROFILE,
# the plan schema, the gate's registers) is written in these, so the hosted
# model's eleven labels are folded onto them before anything else sees a
# score.
# ---------------------------------------------------------------------------

EMOTIONS = ("anger", "disgust", "fear", "joy", "neutral", "sadness", "surprise")

ACTS = ("hook", "setup", "tension", "turn", "reveal", "proof", "cta")

HORMONES = ("adrenaline", "cortisol", "dopamine", "endorphin", "oxytocin", "serotonin")

# The multilingual model: XLM-RoBERTa fine-tuned across 23 languages
# (English, Chinese, Spanish, Hindi, Arabic, Bengali, Portuguese, Russian,
# Japanese, German, Indonesian, Tamil, Vietnamese, Korean, French, Turkish,
# Italian, Polish, Ukrainian, Urdu, Dutch, Punjabi, Swahili), 11 labels.
# It reads the narration in whatever language it was actually written in -
# an English-only model was the fork's blind spot.
DEFAULT_MODEL = "tabularisai/multilingual-emotion-classification"

# The label set the hosted model emits, and where each folds onto the
# edit's seven. The four extras are shades, not new registers: contempt
# rides the disgust grade, frustration the anger cut, gratitude and love
# the joy lift (love at calm arousal lands on oxytocin via _hormone_for,
# which is the state the edit wants anyway).
MODEL_LABELS = (
    "anger", "contempt", "disgust", "fear", "frustration",
    "gratitude", "joy", "love", "neutral", "sadness", "surprise",
)
MODEL_LABEL_MAP = {
    "anger": "anger",
    "contempt": "disgust",
    "disgust": "disgust",
    "fear": "fear",
    "frustration": "anger",
    "gratitude": "joy",
    "joy": "joy",
    "love": "joy",
    "neutral": "neutral",
    "sadness": "sadness",
    "surprise": "surprise",
}

# The hosted call batches lines; past this many one POST grows heavy for
# the free tier, so the extract walks the transcript in chunks.
MODEL_BATCH = 64

# Free-tier endpoints for the model, in try order. The router is the current
# form; the legacy api-inference host still answers for text-classification
# and costs one retry when a region has not migrated.
HF_ENDPOINTS = (
    "https://router.huggingface.co/hf-inference/models/{model}",
    "https://api-inference.huggingface.co/models/{model}",
)

# ---------------------------------------------------------------------------
# The lexicon. Stems, not words: "furi" covers fury/furious/furiously, and a
# stem only matches a token of at least four characters so short stems do not
# eat unrelated words. Phrases are matched against the normalised token
# stream with t-contractions merged ("wont believe" - "won't" becomes one
# token, so the verb "won" is never mistaken for a negation).
# ---------------------------------------------------------------------------

_LEXICON = {
    "anger": """
        anger angry angers rage raging rages fury furious furiously outrag
        outraged outrageous mad madder irate livid hostile hate hated hating
        hateful despise despised resentful resentment bitter bitterly spite
        vengeful revenge wrath seething indignant tantrum pissed annoy
        annoying annoyed irritating irritated irritate infuriating infuriated
        aggravating aggravated betray betrayed treacher treachery corrupt
        corruptd greed greedy unjust unfair rigged scam fraud liar lying cheat
        cheating stolen steal
    """,
    "disgust": """
        disgust disgusted disgusting disgusts gross grossed revolting revolts
        repulsive nauseating nauseated nauseous sickening sickened icky yuck
        eww grimy filthy foul putrid vile crude distasteful repugnant revulsion
        revolting spoil spoilt rotted rotten decay maggot slimy sludge squalid
        squalor vomit puke retch stench stinky smelly unsanitary unhygienic
    """,
    "fear": """
        fear fears feared afraid scared scary frighten frightened frightening
        terrifying terrified terror terrors horror horrified horrifying panic
        panicked panicking dread dreaded dreading anxious anxiety anxiously
        worried worrying worry worries nervous nervously uneasy unease
        apprehensive alarmed alarming startled startling spooked spooky
        paranoid paranoia threat threatened threatening threaten threatens
        danger dangers dangerous dangerously risky risk risks risking creepy
        creeped chilling unsettle unsettling unnerve unnerving nightmare
        nightmares phobia phobias tremble trembling trembled shaky quiver
        quivering desperate desperation hopeless trapped stalked
        stalking lurking lurker drown drowned drowning collapse collapses
        collapsed collapsing wreckage inferno blaze
    """,
    "joy": """
        joy joyful joys happy happier happiest happiness delight delighted
        delightful delights glad gladly thrilled thrilling thrillingly love
        loved loving lovely loves adore adores adored wonderful wonderfully
        amazing amazingly awesome awesomely great greatest fantastic
        fantastical incredible incredibly brilliant brilliantly fabulous
        euphoric ecstatic ecstasy bliss blissful cheerful cheer cheerful
        cheering cheered celebrate celebrating celebration celebrated laugh
        laughs laughing laughed hilarious hilarity fun funny funnier smiling
        smile smiles grinned grin enjoy enjoys enjoyed enjoying gratitude
        grateful thankfully thankful proud pride proudly satisfied
        satisfaction satisfied hopeful hopefully hope bright brighter sunnier
        sunny sweet sweeter cozy comfy beautiful beautifully gorgeous
        magnificen magnificent magnificent winning win wins triumph
        triumphed triumphal succeed success successful succeeded succeed
        glorious heartwarming wholesome magic magical relief relieved
    """,
    "sadness": """
        sad sadder saddest sadness unhappy unhappily sorrow sorrowful
        sorrowfully grief grieving grieved mourn mourning mourned mournful
        heartbroken heartbreak heartbroke depressed depressing depression
        lonely loneliness lonelier isolated isolating empty emptiness
        emptying despair despairing despaired miserable misery miseries
        crying cries cried cry tears tear weep weeping wept anguish anguished
        gloom gloomy melancholy blue blues regret regrets regretful
        regretting disappointed disappointing disappoints disappoint
        losses losing hurt hurts hurting aching ached ache broken
        defeat defeated defeatedly resigned resigning resignation sigh sighed
        sighing fade fading faded forgotten forget misses missed
        missing gone goodbye goodbyes farewell
    """,
    "surprise": """
        surprise surprised surprises surprising shocked shocking shocks
        astonished astonishing astounded astounding stunned stun stuns
        unexpected unexpectantly suddenly sudden abrupt abruptly whoa wow
        unbelievable unbelieveably incredulous disbelief jolt jolted jolting
        plot twist twists reveal revealed revealing revelation revealed
        bam boom wham gasp gasped gasping freakish freaked odder odd
        strangely strange curiously curious mysterious mysteriously nowhere
        startlingly unbeknownst
        flip flipped flipside underdog upsets upset overturn overturned
    """,
}

# Multi-word phrases per emotion, matched on the normalised stream.
_PHRASES = {
    "anger": ("cant stand", "sick of", "fed up", "enough is enough", "how dare"),
    "disgust": ("gross out", "makes me sick", "turns your stomach",),
    "fear": ("scared to death", "keeps me up", "worried sick", "heart racing",
             "hold your breath", "on edge"),
    "joy": ("cant wait", "best ever", "love it", "on top of the world",
            "over the moon", "dream come true", "thank you"),
    "sadness": ("miss you", "miss them", "miss him", "miss her", "left behind",
                "never came back", "all alone", "gone forever", "no one left"),
    "surprise": ("cant believe", "wont believe", "will not believe",
                 "cannot believe", "could not believe", "no way", "plot twist",
                 "turns out", "here s the thing", "guess what",
                 "who would have thought", "hard to believe",
                 "believe it or not", "out of nowhere",
                 "did not see that coming", "did not see it coming",
                 "never saw it coming", "nobody saw it coming",
                 "hold on", "wait for it", "the truth is"),
}

# Words that raise or lower the felt intensity of whatever surrounds them.
_AMPLIFIERS = """
    very really extremely incredibly absolutely totally completely utterly
    super insanely massively hugely phenomenally unimaginably unfathomably
    ridiculously absurdly impossibly devastatingly painfully hyper mega
""".split()

# Words that cool a line down regardless of its label: a calm, grateful
# morning is low-arousal joy even with a clean lexical hit. They damp the
# arousal estimate directly (never below 0.4 of it), because intensity and
# arousal are different axes - a whisper can be certain.
_CALMERS = """
    calm calmly quiet quietly peace peaceful peacefully serene serenity
    gentle gently soft softly slow slowly slower still stillness mellow
    soothing soothingly relaxed relaxing unwind resting rested hush
""".split()

_HEDGES = """
    maybe perhaps might could seems seem appears somewhat slightly kind sorta
    arguably possibly likely apparently reportedly supposedly relatively
    fairly reasonably moderately a bit
""".split()

# Contractions whose split form collides with a real word: normalised text
# turns "won't" into "won t", where "won" is both the verb (a joy hit) and
# a negation fragment. The stream merge makes each a single token again.
_CONTRACTION_TAILS = frozenset((
    "won", "can", "don", "doesn", "didn", "isn", "aren", "wasn", "weren",
    "wouldn", "couldn", "shouldn", "hasn", "haven", "ain", "mustn", "needn",
    "daren", "shan",
))


# One negation form per contraction, as the merged stream spells it. No bare
# fragments ("won", "don", "t"): after the merge they no longer occur, and
# kept, they would negate real words ("they won, believe me").
_NEGATIONS = """
    not no never none cannot cant wont dont doesnt didnt isnt arent wasnt
    werent wouldnt couldnt shouldnt hasnt havent aint without hardly barely
    nothing nobody nowhere
""".split()

# ---------------------------------------------------------------------------
# What each emotion demands of the edit. `easing` carries BOTH a name a
# person reads and the exact authoring-JSON form concat-motion's `curve`
# field takes (see curve.rs: serde tag "kind", kebab-case). `colour` is a
# direction plus the stock LUT-family hint, not a claim about any package.
# ---------------------------------------------------------------------------

_EASINGS = {
    "ease-in": {"kind": "bezier", "x1": 0.42, "y1": 0.0, "x2": 1.0, "y2": 1.0},
    "ease-out": {"kind": "bezier", "x1": 0.0, "y1": 0.0, "x2": 0.58, "y2": 1.0},
    "ease-in-out": {"kind": "bezier", "x1": 0.42, "y1": 0.0, "x2": 0.58, "y2": 1.0},
    "emphasis": {"kind": "bezier", "x1": 0.16, "y1": 1.0, "x2": 0.3, "y2": 1.0},
    "snap-in": {"kind": "bezier", "x1": 0.7, "y1": 0.0, "x2": 1.0, "y2": 0.3},
    "spring": {"kind": "spring", "stiffness": 170.0, "damping": 26.0, "mass": 1.0},
    "spring-pop": {"kind": "spring", "stiffness": 260.0, "damping": 15.0, "mass": 1.0},
}

PROFILE = {
    "anger": {
        "valence": -0.7, "arousal": 0.9,
        "easing": "snap-in", "colour": {"temperature": "hot", "gradeHint": "pushed contrast, amber-red bias, crushed blacks"},
        "sfxType": "impact-heavy (hard hits, distorted risers)",
        "delivery": "urgent", "pacing": "energetic 16-24 cuts/min",
        "vocabulary": ("fire storm clash confrontation smoke shattered red heat",
                       "protest crowd impact explosion burning"),
    },
    "disgust": {
        "valence": -0.6, "arousal": 0.5,
        "easing": "ease-in", "colour": {"temperature": "sickly", "gradeHint": "green-yellow cast, low saturation"},
        "sfxType": "texture (squelch, wet, close-mic)",
        "delivery": "conversational", "pacing": "standard 10-16 cuts/min",
        "vocabulary": ("murky swamp sludge grimy texture",
                       "landfill trash polluted rotting decay"),
    },
    "fear": {
        "valence": -0.7, "arousal": 0.85,
        "easing": "ease-in", "colour": {"temperature": "cold", "gradeHint": "teal-blue bias, crushed blacks, low key"},
        "sfxType": "low drone, creaks, reversed swells",
        "delivery": "urgent", "pacing": "energetic 16-24 cuts/min",
        "vocabulary": ("dark shadow night fog maze alone",
                       "abyss cliff heights empty corridor dense forest"),
    },
    "joy": {
        "valence": 0.8, "arousal": 0.7,
        "easing": "ease-out", "colour": {"temperature": "warm", "gradeHint": "golden hour bias, lifted blacks, saturated highs"},
        "sfxType": "bright chime, pop, uplifting swell",
        "delivery": "conversational", "pacing": "standard 10-16 cuts/min",
        "vocabulary": ("sunlight sunrise meadow bloom celebration",
                       "confetti smiles friends golden beach dancing"),
    },
    "neutral": {
        "valence": 0.0, "arousal": 0.3,
        "easing": "ease-in-out", "colour": {"temperature": "balanced", "gradeHint": "the brand guide's base grade, no extra push"},
        "sfxType": "minimal tick/click (data sounds only)",
        "delivery": "authoritative", "pacing": "standard 10-16 cuts/min",
        "vocabulary": ("clean minimal desk diagram aerial",
                       "wide landscape city data screen"),
    },
    "sadness": {
        "valence": -0.6, "arousal": 0.25,
        "easing": "ease-out", "colour": {"temperature": "cool", "gradeHint": "desaturated blue-grey, soft roll-off"},
        "sfxType": "soft pad, single piano note, room tone",
        "delivery": "calm", "pacing": "calm 6-10 cuts/min",
        "vocabulary": ("rain window grey autumn wilted",
                       "empty street single figure faded cold mist"),
    },
    "surprise": {
        "valence": 0.2, "arousal": 0.8,
        "easing": "spring-pop", "colour": {"temperature": "split", "gradeHint": "teal-orange pushed, contrast pop on the reveal"},
        "sfxType": "hit + beat of silence (stinger)",
        "delivery": "awed", "pacing": "hype 24+ cuts/min on the burst, then hold",
        "vocabulary": ("burst flash reveal door opening light beam",
                       "zoom pop double-take confetti"),
    },
}

# How each act prefers to be shot. The gate checks stock candidates against
# these registers; the plan uses them as query scaffolding.
ACT_PROFILE = {
    "hook": {
        "shot": ("extreme close-up", "dramatic reveal", "striking high-contrast"),
        "duckDb": -15.0, "note": "the voice is naked; the hook must be heard",
    },
    "setup": {
        "shot": ("wide establishing", "slow pan", "context", "map"),
        "duckDb": -12.0, "note": "standard duck under speech",
    },
    "tension": {
        "shot": ("tight abstract", "shallow focus", "motion blur", "hand-held"),
        "duckDb": -12.0, "note": "tight duck; clarity over mood",
    },
    "turn": {
        "shot": ("pivot", "crossroads", "split screen", "mirror"),
        "duckDb": -12.0, "note": "the music can lean in as the argument turns",
    },
    "reveal": {
        "shot": ("bright clear hero", "macro detail", "sunrise", "lit subject"),
        "duckDb": -9.0, "note": "let the bed ride: the reveal is felt, not narrated",
    },
    "proof": {
        "shot": ("chart", "data screen", "lab", "document", "demonstration"),
        "duckDb": -12.0, "note": "standard duck; numbers must be legible",
    },
    "cta": {
        "shot": ("direct address", "smiling person", "gesture", "bright simple"),
        "duckDb": -10.0, "note": "bed comes up behind the ask",
    },
}

# Lexical markers for the act classifier, strongest first: an explicit CTA
# beats position, and an explicit reveal beats a mid-piece default.
_ACT_MARKERS = (
    ("cta", ("subscribe", "follow", "comment", "link in bio", "link below",
             "check the", "share this", "next video", "see you in")),
    ("reveal", ("turns out", "the truth is", "here s the thing", "the answer",
                "what they found", "that s why", "so that s", "the reason is",
                "it was there all along", "the secret")),
    ("turn", ("but", "however", "until", "then one day", "everything changed",
              "that changed", "nobody expected", "what if", "instead")),
    ("proof", ("study", "studies", "data", "research", "numbers", "percent",
               "scientists", "experiment", "measured", "survey", "report",
               "in fact", "the evidence")),
    ("setup", ("imagine", "think about", "consider", "picture this",
               "to understand", "it starts with", "first", "it began",
               "back in", "every day", "here s how")),
)

# What each emotion wants under it, as `bgm_search` words. The fallback is
# a shelf category name (FreePD's own: upbeat, epic, horror, scoring,
# electronic, comedy, romantic, world), which the search matches exactly -
# so the second call always has something to find when the first's
# adjective narrows past what the shelf carries. This is the code the
# plan's music choice leans on; prompts/music_and_duck.md adds the taste.
BGM_WORDS = {
    "anger": ("epic intense driving", "epic"),
    "disgust": ("horror grim uneasy", "horror"),
    "fear": ("horror suspense tension", "horror"),
    "joy": ("upbeat uplifting happy", "upbeat"),
    "neutral": ("scoring minimal calm", "scoring"),
    "sadness": ("scoring melancholy piano", "scoring"),
    "surprise": ("epic dramatic cinematic", "epic"),
}

# How the act bends the bed: the hook wants energy from the first second,
# the reveal wants the lift, the ask wants the warmth behind it. The
# word is prepended only when it does not repeat what is already there.
_ACT_BGM = {
    "hook": "energy",
    "tension": "tension",
    "reveal": "triumphant",
    "cta": "uplifting",
}


def _bgm_words(emotion, act):
    """The two `bgm_search` queries a line's bed wants: the primary with
    the act's bend, and the bare category the shelf always holds."""
    primary, fallback = BGM_WORDS[emotion]
    bend = _ACT_BGM.get(act)
    if bend and bend not in primary:
        primary = f"{primary} {bend}"
    return [primary, fallback]


# The hormone lens: a creative shorthand for the viewer's state, not
# physiology. Priority order matters - laughter outranks everything, and a
# positive reveal is dopamine even when the line reads surprised.
def _hormone_for(emotion, intensity, arousal, act, text):
    tokens = set(_tokens(text))
    if tokens & {"laugh", "laughs", "laughing", "hilarious", "joke", "lol"}:
        return "endorphin"
    if act in ("reveal", "turn") and (emotion in ("joy", "surprise")):
        return "dopamine"
    if emotion in ("fear", "surprise") and arousal >= 0.65:
        return "adrenaline"
    if emotion == "anger" or (act == "tension" and arousal >= 0.6):
        return "cortisol"
    if emotion == "sadness" and intensity >= 0.4:
        return "oxytocin"
    if emotion == "joy" and arousal < 0.5:
        return "serotonin"
    if emotion == "surprise":
        return "dopamine"
    if emotion == "sadness":
        return "oxytocin"
    if arousal >= 0.6:
        return "adrenaline"
    return "serotonin"


# ---------------------------------------------------------------------------
# Tokenising and the lexicon engine.
# ---------------------------------------------------------------------------

def _normalise(text):
    """Lowercase, apostrophes to spaces, keep letters and digits only."""
    return re.sub(r"[^a-z0-9]+", " ", (text or "").lower()).strip()


def _tokens(text):
    return _normalise(text).split()


def _stream(text):
    """The normalised token stream with t-contractions merged back into
    single tokens ("won t" -> "wont"), so a negation is one token and the
    verb "won" cannot masquerade as one. Phrases and markers match here."""
    tokens = _normalise(text).split()
    merged = []
    skip_next = False
    for index, token in enumerate(tokens):
        if skip_next:
            skip_next = False
            continue
        if (token in _CONTRACTION_TAILS and index + 1 < len(tokens)
                and tokens[index + 1] == "t"):
            merged.append(token + "t")
            skip_next = True
        else:
            merged.append(token)
    return " ".join(merged)


def _calm_factor(text):
    """How much the calm words in a line cool its arousal: 1.0 untouched,
    0.7 for one, 0.4 at three or more. Intensity is a different axis and
    stays as measured - a whisper can be certain."""
    hits = sum(1 for token in _tokens(text) if token in _CALMERS)
    return max(0.4, 1.0 - 0.3 * min(3, hits))


def _lexicon_scores(text):
    """Raw emotion evidence in one line: stem hits, phrase hits, negation
    flips, amplifier and hedge weighting. Returns unnormalised weights."""
    stream = _stream(text)
    tokens = stream.split()
    scores = {emotion: 0.0 for emotion in EMOTIONS}
    for i, token in enumerate(tokens):
        weight = 1.0
        # An amplifier up to two places before a hit counts once per hit.
        window = tokens[max(0, i - 2):i]
        weight += 0.5 * sum(1 for w in window if w in _AMPLIFIERS)
        weight -= 0.5 * sum(1 for w in window if w in _HEDGES)
        if weight <= 0:
            continue
        # Negation within three places before flips a hit into its opposite
        # valence: "not happy" is evidence of a negative line, not a joyful
        # one. The flipped score lands on the negative side (0.4), never a
        # specific emotion - the lexicon is not sarcastic.
        negated = any(w in _NEGATIONS for w in tokens[max(0, i - 3):i])
        for emotion in EMOTIONS:
            if emotion == "neutral":
                continue
            stems = _LEXICON[emotion].split()
            hit = any(len(stem) >= 4 and token.startswith(stem) or token == stem
                      for stem in stems)
            if hit:
                if negated and emotion in ("joy", "surprise"):
                    scores["sadness"] += 0.4 * weight
                    scores[emotion] = max(0.0, scores[emotion] - 0.1)
                elif negated:
                    scores[emotion] += 0.4 * weight
                else:
                    scores[emotion] += weight
    for emotion, phrases in _PHRASES.items():
        for phrase in phrases:
            if phrase in stream:
                scores[emotion] += 1.6
    return scores


def _intensity_signals(text):
    """Felt intensity from the page: caps, bangs, ellipses. Returns a delta
    in roughly -0.25..+0.45 to add to the score-based base."""
    raw = text or ""
    letters = [c for c in raw if c.isalpha()]
    caps_ratio = (sum(1 for c in letters if c.isupper()) / len(letters)) if letters else 0.0
    delta = 0.0
    if caps_ratio > 0.6 and len(letters) >= 4:
        delta += 0.20
    elif caps_ratio > 0.3 and len(letters) >= 6:
        delta += 0.10
    bangs = raw.count("!")
    delta += min(0.16, 0.08 * bangs)
    if "?" in raw:
        delta += 0.05
    if "..." in raw or "…" in raw:
        delta -= 0.06
    tokens = _tokens(raw)
    delta += 0.06 * min(3, sum(1 for t in tokens if t in _AMPLIFIERS))
    delta -= 0.06 * min(3, sum(1 for t in tokens if t in _HEDGES))
    return delta


# ---------------------------------------------------------------------------
# The hosted engine: tabularisai/multilingual-emotion-classification on the
# HuggingFace Inference API, free tier, batched POSTs for the lines.
# ---------------------------------------------------------------------------

def _emotion_api_key(spec):
    for source in (spec.get("apiKey"), os.environ.get("FUNCUT_EMOTION_API_KEY"),
                   os.environ.get("HF_TOKEN"), os.environ.get("HUGGINGFACE_API_KEY")):
        if source and str(source).strip():
            return str(source).strip()
    return ""


def _mask(key):
    # vlm.py's own shape: a real key is long, and a short one that still
    # clears the bar must not give away half its characters - 9 characters
    # used to show 5.
    return key[:3] + "..." + key[-2:] if len(key) > 12 else "***"


def _fold_model_scores(ranking):
    """One model answer (its 11 labels with scores, sigmoid-independent)
    folded onto the edit's 7. Scores need not sum to 1 - the model is
    multi-label, so each label carries its own probability; the fold adds
    them into their target and the normaliser downstream turns the pile
    into a share. Unknown labels are ignored rather than fatal: a model
    swap on the hosted side must degrade to neutral, never to an error."""
    folded = {emotion: 0.0 for emotion in EMOTIONS}
    if isinstance(ranking, dict):
        ranking = [ranking]
    if not isinstance(ranking, list):
        raise RuntimeError("the emotion model returned an unexpected shape")
    for entry in ranking:
        if not isinstance(entry, dict):
            raise RuntimeError("the emotion model returned an unexpected shape")
        label = str(entry.get("label", "")).lower()
        target = MODEL_LABEL_MAP.get(label)
        if target is not None:
            # A score that is not a finite number - inf, nan, a string -
            # is no evidence at all rather than an error... and never a
            # NaN that escapes into json.dumps as invalid JSON the Rust
            # side then refuses to parse.
            try:
                score = float(entry.get("score", 0.0))
            except (TypeError, ValueError):
                score = 0.0
            if not (score == score and score not in (float("inf"), float("-inf"))):
                score = 0.0
            folded[target] += max(0.0, score)
    return folded


def _hf_scores(lines, key, model, timeout=30.0):
    """Per-line label->score dicts (the edit's 7) from the hosted model, or
    raises with the honest reason. Text-classification accepts a list of
    inputs and answers a list of per-input label rankings; long transcripts
    go in chunks so one POST stays light on the free tier."""
    model = model or DEFAULT_MODEL
    scores = []
    for start in range(0, len(lines), MODEL_BATCH):
        chunk = lines[start:start + MODEL_BATCH]
        body = json.dumps({"inputs": chunk}).encode("utf-8")
        payload = None
        last_error = "no endpoint tried"
        for template in HF_ENDPOINTS:
            url = template.format(model=model)
            request = urllib.request.Request(
                url, data=body, method="POST",
                headers={"Authorization": f"Bearer {key}",
                         "Content-Type": "application/json"},
            )
            try:
                with urllib.request.urlopen(request, timeout=timeout) as reply:
                    payload = json.loads(reply.read().decode("utf-8"))
                break
            except urllib.error.HTTPError as exc:
                detail = exc.read().decode("utf-8", "replace")[:200]
                last_error = f"HTTP {exc.code} from {url.split('/models/')[0]}: {detail}"
                if exc.code in (401, 403):
                    raise RuntimeError(f"the emotion API key was refused ({last_error})")
            except Exception as exc:  # network down, timeout, DNS: fall back
                last_error = f"{type(exc).__name__}: {exc}"
        if payload is None:
            raise RuntimeError(last_error)
        # A single-line call may answer one flat ranking instead of the
        # list-of-rankings a batch always gets.
        if len(chunk) == 1 and isinstance(payload, list) and payload \
                and isinstance(payload[0], dict):
            payload = [payload]
        if not isinstance(payload, list) or len(payload) != len(chunk):
            raise RuntimeError("the emotion model returned an unexpected shape")
        scores.extend(_fold_model_scores(ranking) for ranking in payload)
    return scores


# The same door the run's judgment layer walks (src/llm.rs): the primary
# shape is the three FUNCUT_LLM_* exports, the plain OPENAI_* names answer
# for them, and the Forge page's one Gemini key arms the provider's own
# OpenAI-compatible root. Read here so the emotional read comes from the
# connected model, not from a classifier the user never configured.
GEMINI_OPENAI_ROOT = "https://generativelanguage.googleapis.com/v1beta/openai"
CHAT_ENV = ("FUNCUT_LLM_BASE_URL", "FUNCUT_LLM_API_KEY", "FUNCUT_LLM_MODEL",
            "OPENAI_BASE_URL", "OPENAI_API_KEY", "OPENAI_MODEL",
            "GEMINI_API_KEY", "GEMINI_MODEL", "FUNCUT_EMOTION_ALLOW_LEXICON",
            "FUNCUT_EMOTION_API_KEY", "HF_TOKEN", "HUGGINGFACE_API_KEY")
DEFAULT_GEMINI_MODEL = "gemini-2.5-flash"


def _env(name):
    value = os.environ.get(name)
    return value.strip() if value and value.strip() else ""


def _chat_config(spec):
    """The chat model this run already talks to, as (base, key, model), or
    None when nothing is configured. Explicit spec fields win; otherwise the
    environment the run's own LLM client resolves is mirrored exactly - all
    three of a shape, never a mix of two providers."""
    base = str(spec.get("apiBase") or "").strip().rstrip("/")
    model = str(spec.get("chatModel") or "").strip()
    if base and model:
        return (base, str(spec.get("llmKey") or "").strip(), model)
    for prefix, fallback_prefix in (("FUNCUT_LLM_", "OPENAI_"),):
        base = _env(prefix + "BASE_URL") or _env(fallback_prefix + "BASE_URL")
        key = _env(prefix + "API_KEY") or _env(fallback_prefix + "API_KEY")
        model = _env(prefix + "MODEL") or _env(fallback_prefix + "MODEL")
        if base and key and model:
            return (base.rstrip("/"), key, model)
        break
    key = _env("GEMINI_API_KEY")
    if key:
        return (GEMINI_OPENAI_ROOT, key, _env("GEMINI_MODEL") or DEFAULT_GEMINI_MODEL)
    return None


CHAT_BATCH = 40

_CHAT_SYSTEM = (
    "You are the emotional read of a voiceover. For each numbered line, name "
    "the emotion it carries as performed, and how intensely, for a video edit. "
    "Answer ONLY JSON: {\"lines\":[{\"i\":1,\"emotion\":\"joy\",\"intensity\":0.7,"
    "\"second\":\"surprise\",\"secondIntensity\":0.3}]} with no prose, no code "
    "fence. `emotion` and `second` must be one of: " + ", ".join(EMOTIONS) + ". "
    "`intensity` is 0..1 and is the strength of the read, not loudness. Use "
    "`neutral` only when a line genuinely carries no feeling. `second` is the "
    "runner-up label and is required; `secondIntensity` is its share 0..1. "
    "Judge irony and sarcasm from meaning, not from punctuation alone."
)


def _llm_scores(lines, base, key, model, timeout=60.0):
    """Per-line 7-label score dicts from a chat model, or raises with the
    honest reason. One call per chunk of CHAT_BATCH lines: the arc is a fact
    about the whole transcript, so the model reads lines in context rather
    than one at a time. Strict validation - a label outside the seven, a
    missing line, an out-of-range number - is an error, never a silent
    neutral, because a mislabelled read steers every layer downstream."""
    url = base + "/chat/completions"
    scores = []
    for start in range(0, len(lines), CHAT_BATCH):
        chunk = lines[start:start + CHAT_BATCH]
        numbered = "\n".join(
            f"{start + offset + 1}. {text}" for offset, text in enumerate(chunk)
        )
        body = json.dumps({
            "model": model,
            "temperature": 0.0,
            "response_format": {"type": "json_object"},
            "messages": [
                {"role": "system", "content": _CHAT_SYSTEM},
                {"role": "user", "content": numbered},
            ],
        }).encode("utf-8")
        headers = {"Content-Type": "application/json"}
        if key:
            headers["Authorization"] = f"Bearer {key}"
        request = urllib.request.Request(url, data=body, method="POST", headers=headers)
        try:
            with urllib.request.urlopen(request, timeout=timeout) as reply:
                payload = json.loads(reply.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            detail = exc.read().decode("utf-8", "replace")[:200]
            raise RuntimeError(f"HTTP {exc.code} from {base}: {detail}")
        except Exception as exc:
            raise RuntimeError(f"{type(exc).__name__}: {exc}")
        try:
            content = payload["choices"][0]["message"]["content"]
        except (KeyError, IndexError, TypeError):
            raise RuntimeError("the chat model returned no message")
        # Some gateways wrap the object in a code fence anyway.
        content = str(content).strip()
        if content.startswith("```"):
            content = re.sub(r"^```[a-zA-Z]*\s*|\s*```$", "", content).strip()
        try:
            rows = json.loads(content).get("lines")
        except (ValueError, AttributeError):
            raise RuntimeError("the chat model did not answer the JSON shape it was given")
        if not isinstance(rows, list) or len(rows) != len(chunk):
            raise RuntimeError(
                f"the chat model read {len(rows) if isinstance(rows, list) else 0} "
                f"of {len(chunk)} lines"
            )
        by_index = {}
        for row in rows:
            if not isinstance(row, dict):
                raise RuntimeError("the chat model returned a row that is not an object")
            try:
                index = int(row.get("i"))
            except (TypeError, ValueError):
                raise RuntimeError("the chat model returned a row with no line number")
            by_index[index] = row
        for offset, text in enumerate(chunk):
            row = by_index.get(start + offset + 1)
            if row is None:
                raise RuntimeError(f"the chat model skipped line {start + offset + 1}")
            scores.append(_chat_row_scores(row))
    return scores


def _chat_row_scores(row):
    """One chat answer folded onto the seven. The primary label carries its
    intensity; the runner-up takes the share the primary left, scaled by its
    own intensity - so a line that is 0.6 joy and 0.4 fear scores both."""
    folded = {emotion: 0.0 for emotion in EMOTIONS}
    primary = str(row.get("emotion", "")).strip().lower()
    if primary not in EMOTIONS:
        raise RuntimeError(
            f"the chat model answered the label {primary!r}, which is not one of the seven"
        )
    try:
        intensity = float(row.get("intensity", 0.0))
    except (TypeError, ValueError):
        raise RuntimeError("the chat model answered a non-numeric intensity")
    if not (intensity == intensity and -0.0 <= intensity <= 1.0):
        raise RuntimeError("the chat model answered an intensity outside 0..1")
    folded[primary] = max(0.0, intensity)
    secondary = str(row.get("second", "")).strip().lower()
    if secondary and secondary in EMOTIONS and secondary != primary:
        try:
            share = float(row.get("secondIntensity", 0.0))
        except (TypeError, ValueError):
            share = 0.0
        if not (share == share):
            share = 0.0
        folded[secondary] = max(0.0, min(1.0, share)) * max(0.0, 1.0 - intensity)
    return folded


def _merge_scores(model, lexicon, model_weight=0.75):
    """The model's read, carrying `model_weight` of the answer. The default
    keeps the existing 75/25 because the lexicon still sees punctuation and
    caps; a run that asked for the model alone passes 1.0 (`lexicon: false`
    or `require: model`) and gets the model's read undiluted - sharing with
    a stem list is exactly what the director rejected."""
    merged = {}
    for emotion in EMOTIONS:
        merged[emotion] = model_weight * (model or {}).get(emotion, 0.0) \
            + (1.0 - model_weight) * (lexicon or {}).get(emotion, 0.0)
    return merged


def _normalise_distribution(scores):
    """Scores to a distribution summing to 1 so `top` is a share of evidence.
    No evidence at all is the definition of neutral: a uniform 1/7 would
    hand the line to whatever label sorts first, which is alphabet, not
    psychology."""
    # Non-finite scores are dropped rather than divided through: inf/inf
    # is NaN, and NaN printed by json.dumps is invalid JSON the Rust side
    # reads as "the tool returned no JSON" - the whole call lost to one
    # stray model score.
    finite = {
        emotion: value
        for emotion, value in scores.items()
        if value == value and value not in (float("inf"), float("-inf"))
    }
    total = sum(v for v in finite.values() if v > 0)
    if total <= 0 or not (total == total):
        return {emotion: (1.0 if emotion == "neutral" else 0.0) for emotion in EMOTIONS}
    return {emotion: max(0.0, finite.get(emotion, 0.0)) / total for emotion in EMOTIONS}


# ---------------------------------------------------------------------------
# The act classifier: dramaturgy from position, markers and emotion shifts.
# ---------------------------------------------------------------------------

def _classify_act(index, total, emotion, previous, text, intensity,
                  sections=None, line_start=None):
    """One act per line, deterministic. Priority: an explicit section role
    the line's own start time falls inside (NOT sections[index] - that is
    the section at the line's position in the list, which has nothing to do
    with when the line is spoken), then an explicit CTA marker (unmistakable
    wherever it lands), then the hook position (the first line IS the hook
    unless it says otherwise - a stray 'first' must not steal it), then the
    remaining story markers, then an emotion U-turn mid-piece (a turn), then
    the three-act default."""
    stream = _stream(text)
    if sections and line_start is not None:
        for section in sections:
            # An explicit null bound is an absent bound: `.get(key,
            # default)` does not cover a key that CARRIES None (an
            # agent's optional field serialised as null), and `None <=
            # float` used to raise a TypeError that killed the whole
            # emotion read.
            start = section.get("start")
            end = section.get("end")
            if start is None or not isinstance(start, (int, float)):
                start = 0.0
            if end is None or not isinstance(end, (int, float)):
                end = 1e9
            if start <= line_start < end:
                role = str(section.get("role", ""))
                if role in ("hook", "cta", "outro"):
                    return "cta" if role == "outro" else role
                break
    cta_markers = _ACT_MARKERS[0][1]
    if any(marker in stream for marker in cta_markers):
        return "cta"
    if total > 2 and index == 0:
        return "hook"
    for act, markers in _ACT_MARKERS[1:]:
        for marker in markers:
            if marker in stream:
                return act
    if total > 3 and index >= total - 1:
        return "cta"
    # An emotional U-turn between consecutive lines is the story turning.
    if previous and previous != emotion and previous != "neutral" and emotion != "neutral":
        previous_valence = PROFILE[previous]["valence"]
        valence = PROFILE[emotion]["valence"]
        if previous_valence * valence < 0 or abs(valence - previous_valence) >= 0.6:
            return "turn"
    third = index / max(1, total - 1) if total > 1 else 0.0
    if third < 0.3:
        return "setup"
    if third < 0.75:
        return "tension"
    return "proof"


# ---------------------------------------------------------------------------
# The arc: what the whole narration does to the viewer over time.
# ---------------------------------------------------------------------------

# The brief's arc vocabulary mapped onto the seven labels: the plan
# schema's own examples (unease -> curiosity -> relief -> resolve) and the
# skill's (curiosity, tension, clarity) are promises a line can only match
# through its measured label.
_ARC_ALIASES = {
    "curiosity": "surprise", "curious": "surprise", "wonder": "surprise",
    "wondering": "surprise", "intrigue": "surprise", "mystery": "surprise",
    "relief": "joy", "relieved": "joy", "resolve": "joy", "resolved": "joy",
    "gratitude": "joy", "pride": "joy", "triumph": "joy", "hope": "joy",
    "tension": "fear", "unease": "fear", "uneasy": "fear", "dread": "fear",
    "anxiety": "fear", "suspense": "fear", "worry": "fear",
    "outrage": "anger", "frustration": "anger", "fury": "anger",
    "clarity": "neutral", "calm": "neutral", "trust": "joy",
}

def _arc_analysis(lines, brief_arc=None):
    valences = [line["valence"] for line in lines]
    arousals = [line["arousal"] for line in lines]
    emotions = [line["emotion"] for line in lines]
    distinct = len(set(emotions))
    longest_run = 1
    run = 1
    for pair in zip(emotions, emotions[1:]):
        run = run + 1 if pair[0] == pair[1] else 1
        longest_run = max(longest_run, run)

    # Shape from the valence means of each half plus the sign changes.
    midpoint = len(valences) // 2
    first_half = sum(valences[:midpoint]) / max(1, midpoint)
    second_half = sum(valences[midpoint:]) / max(1, len(valences) - midpoint)
    spread = max(valences) - min(valences) if valences else 0.0
    crossings = sum(1 for pair in zip(valences, valences[1:])
                    if pair[0] * pair[1] < 0)
    if spread < 0.25:
        shape = "flat"
    elif crossings >= 2 or (spread >= 0.5 and crossings >= 1):
        shape = "rollercoaster"
    elif second_half - first_half >= 0.3:
        shape = "rise"
    elif first_half - second_half >= 0.3:
        shape = "fall"
    elif min(valences[:midpoint] or [0]) < -0.3 and second_half > first_half:
        shape = "dip-rise"
    else:
        shape = "drift"

    warnings = []
    score = 10.0
    if shape == "flat":
        score -= 3.0
        warnings.append(
            "the arc is flat: every line lands in the same emotional register; "
            "rewrite or re-deliver at least one section to move the viewer")
    if distinct < (2 if len(lines) <= 6 else 3):
        score -= 1.5
        warnings.append(
            f"only {distinct} distinct emotions across {len(lines)} lines; "
            "the voiceover visits too few states")
    if longest_run > max(2, len(lines) // 3):
        score -= 1.0
        warnings.append(
            f"{longest_run} consecutive lines sit in the same emotion; "
            "insert a contrast beat (a turn, a question, a reveal)")
    if lines and lines[0]["arousal"] < 0.45:
        score -= 1.0
        warnings.append(
            "the opening line is low-arousal; the hook should be surprise, "
            "joy or tension inside the first three seconds")
    has_reveal = any(line["act"] in ("reveal", "turn") for line in lines)
    if lines and not has_reveal and len(lines) >= 4:
        score -= 1.0
        warnings.append(
            "no reveal or turn anywhere: the piece states, it never turns; "
            "the payoff needs a 'turns out' moment")

    # When the brief declares its emotional arc, check the traversal: the
    # plan's lines should actually visit the beats the brief promised.
    # The beats are creative words (curiosity, relief, tension), not the
    # seven labels - map the ones the plan schema and the skill's own
    # examples recommend before reading them as label evidence, or every
    # on-brief script warns "visited none".
    matched_beats = []
    if brief_arc:
        beat_emotions = []
        for beat in brief_arc:
            alias = _ARC_ALIASES.get(str(beat).strip().lower())
            if alias:
                beat_emotions.append(alias)
                continue
            beat_scores = _lexicon_scores(str(beat))
            beat_emotions.append(max(beat_scores, key=lambda e: beat_scores[e])
                                 if max(beat_scores.values()) > 0 else "neutral")
        for beat, beat_emotion in zip(brief_arc, beat_emotions):
            if any(emotion == beat_emotion for emotion in emotions):
                matched_beats.append(beat)
        if len(matched_beats) < max(1, len(brief_arc) - 1):
            score -= 1.0
            warnings.append(
                f"the brief's emotionalArc promised {brief_arc} but the lines "
                f"only clearly visit {matched_beats or ['none']}; re-read or rewrite")
    score = max(0.0, min(10.0, score))
    return {
        "arcShape": shape,
        "valenceCurve": [round(v, 3) for v in valences],
        "arousalCurve": [round(a, 3) for a in arousals],
        "distinctEmotions": distinct,
        "longestRun": longest_run,
        "firstHalfValence": round(first_half, 3),
        "secondHalfValence": round(second_half, 3),
        "briefBeatsMatched": matched_beats,
        "arcScore": round(score, 2),
        "warnings": warnings,
    }


# ---------------------------------------------------------------------------
# The extract command.
# ---------------------------------------------------------------------------

def _latin_share(texts):
    """The share of letters that are plain a-z. Under ~0.7 the English stem
    lexicon is reading a translation, not the text: accented Latin mostly
    still matches, non-Latin scripts (Bengali, Arabic, Chinese, ...) match
    nothing at all. The hosted model reads all of them natively - the note
    says so instead of quietly answering neutral."""
    letters = 0
    ascii_letters = 0
    for text in texts:
        for char in text or "":
            if char.isalpha():
                letters += 1
                if char.isascii():
                    ascii_letters += 1
    return (ascii_letters / letters) if letters else 1.0


def _collect_lines(spec):
    """Lines from a transcript job, a bare list, or raw script text."""
    if isinstance(spec.get("lines"), list) and spec["lines"]:
        lines = []
        for entry in spec["lines"]:
            if isinstance(entry, str):
                lines.append({"text": entry})
            elif isinstance(entry, dict) and str(entry.get("text") or "").strip():
                # `or ""`, not a default: a `{"text": null}` line used to
                # read as the literal string "None" and be analysed as a
                # spoken line.
                lines.append(entry)
        return lines
    transcript = spec.get("transcript")
    if isinstance(transcript, dict) and isinstance(transcript.get("segments"), list):
        segments = [s for s in transcript["segments"]
                    if isinstance(s, dict) and str(s.get("text") or "").strip()]
        if segments:
            return segments
    for key in ("script", "text"):
        if isinstance(spec.get(key), str) and spec[key].strip():
            # Script text: split on sentence enders and newlines; a line is a
            # sentence, because emotion and delivery are per-sentence facts.
            pieces = re.split(r"(?<=[.!?])\s+|\n+", spec[key].strip())
            return [{"text": piece.strip()} for piece in pieces if piece.strip()]
    return []


def extract(spec):
    lines = _collect_lines(spec)
    if not lines:
        return {"ok": False,
                "error": "no lines: pass transcript (a transcribe job's output), "
                         "lines [{text, start, end}], or script (raw text)"}
    texts = [str(line.get("text", "")) for line in lines]
    brief = spec.get("brief") or {}
    brief_arc = brief.get("emotionalArc") if isinstance(brief, dict) else None

    key = _emotion_api_key(spec)
    # Which engine the run asked for, and whether the lexicon is allowed to
    # answer at all. `require: "model"` is the standing instruction made
    # checkable: the read comes from a model or the call fails honestly -
    # a stem lexicon standing in for the emotional model is not an
    # acceptable answer, it is a silent downgrade of the edit's driver.
    want = str(spec.get("engine") or "").strip().lower()
    # A model is configured when either door is armed: the run's own chat
    # model, or the hosted classifier's key. With one armed, the read comes
    # from a MODEL or the call says why not - swapping in the stem lexicon
    # would change the engine behind the same reply, which is the fallback
    # the director rejected. `FUNCUT_EMOTION_ALLOW_LEXICON=1` restores the
    # old degrade for a machine that would rather have a weak read than none.
    allow_lexicon = _env("FUNCUT_EMOTION_ALLOW_LEXICON") not in ("", "0", "false", "no")
    require_model = str(spec.get("require") or "").strip().lower() in ("model", "true", "yes")
    if not require_model and not allow_lexicon and "require" not in spec:
        require_model = bool(_chat_config(spec) or _emotion_api_key(spec))
    model_rows = None
    engine_note = ""
    engine_model = ""
    if want in ("", "auto", "llm", "model"):
        chat = _chat_config(spec)
        if chat:
            try:
                model_rows = _llm_scores(texts, chat[0], chat[1], chat[2])
                engine_model = f"chat model {chat[2]}"
            except Exception as exc:
                engine_note = f" (chat model {chat[2]} could not answer: {exc})"
    if model_rows is None and key and want in ("", "auto", "hf"):
        model = spec.get("model") or os.environ.get("FUNCUT_EMOTION_MODEL") or DEFAULT_MODEL
        try:
            model_rows = _hf_scores(texts, key, model)
            engine_model = f"hosted classifier {model}"
        except Exception as exc:
            engine_note += f" (hosted classifier unavailable: {exc})"
    if model_rows is None and (require_model or want in ("llm", "model", "hf")):
        # No model, no read. Say what would make it possible rather than
        # paying for the answer with a lexicon the director refused.
        return {"ok": False,
                "error": "the emotion model did not answer and the lexicon was "
                         "refused" + (engine_note or " (no model configured)") +
                         "; give the connected chat model apiBase + chatModel "
                         "(+ llmKey), or set FUNCUT_EMOTION_API_KEY for the hosted "
                         f"classifier {DEFAULT_MODEL}"}
    if model_rows is not None:
        # The model is the read. The lexicon keeps its 25% only when the run
        # has not asked for the model alone; `lexicon: false` and
        # `require: model` both mean undiluted.
        blended = not (require_model or spec.get("lexicon") is False)
        model_weight = 0.75 if blended else 1.0
        engine = "model+lexicon" if blended else "model"
        confidence = 0.85
    else:
        engine = "lexicon"
        confidence = 0.55
        # The lexicon is English-only; a narration in another script would
        # read as neutral line after line, silently. Say it: the hosted
        # model is multilingual, the key is free, and the read is the edit's
        # driver - the director deserves to know what it is driving on.
        # (When the hosted call itself failed, both facts travel: why it
        # fell back, and what the fallback cannot read.)
        if _latin_share(texts) < 0.7:
            non_english = (" (the stem lexicon reads English only and this text "
                           "is mostly not; set FUNCUT_EMOTION_API_KEY for the "
                           f"multilingual model {DEFAULT_MODEL})")
            engine_note = (engine_note + non_english) if engine_note else non_english

    decorated = []
    previous_emotion = None
    sections = spec.get("sections") if isinstance(spec.get("sections"), list) else None
    for index, (line, text) in enumerate(zip(lines, texts)):
        raw_start = line.get("start")
        line_start = raw_start if isinstance(raw_start, (int, float)) else None
        lexicon = _lexicon_scores(text)
        if model_rows is not None:
            scores = _normalise_distribution(
                _merge_scores(model_rows[index], lexicon, model_weight)
            )
            # The model's own top probability is its support: a 0.95 read is
            # full evidence, a coin-flip is half.
            support = min(1.0, max((model_rows[index] or {}).values(), default=0.0))
        else:
            scores = _normalise_distribution(lexicon)
            # Lexicon support: two distinct stem or phrase hits carry a
            # line; one lone hit is a whisper, never a shout.
            support = min(1.0, max(lexicon.values(), default=0.0) / 2.0)
        ranked = sorted(scores.items(), key=lambda kv: -kv[1])
        emotion, top = ranked[0]
        runner_up, second = ranked[1]
        margin = top - second
        # Neutral is a claim like any other: a thin win over neutral means
        # the line is informational, and the plan should treat it as such.
        if emotion != "neutral" and margin < 0.08 and scores["neutral"] > 0.45:
            emotion, top = "neutral", scores["neutral"]
        # Intensity needs BOTH dominance (the margin) and evidence (the
        # support): a single lexicon hit normalises to the whole
        # distribution, so a bare margin would saturate every one-word
        # line to 1.0 and let a stray "wait" outrank the honest peaks for
        # the whole video's bed and grade. One hit earns ~0.5, two carry
        # the line, and the page's own signals (caps, bangs, amplifiers)
        # can still lift or temper it.
        intensity = max(0.1, min(1.0, 0.1 + 0.8 * margin * support
                                 + _intensity_signals(text))) \
            if emotion != "neutral" else max(0.1, min(0.6, 0.3 + _intensity_signals(text)))
        profile = PROFILE[emotion]
        valence = profile["valence"]
        arousal = round(min(1.0, profile["arousal"] * (0.6 + 0.4 * intensity)
                            * _calm_factor(text)), 3)
        act = _classify_act(index, len(lines), emotion, previous_emotion, text,
                            intensity, sections, line_start)
        hormone = _hormone_for(emotion, intensity, arousal, act, text)
        easing_name = profile["easing"]
        # Intensity bends the curve, not just the volume: a mild surprise is
        # a settle (emphasis), a burst is a spring-pop. The authoring JSON is
        # the exact shape concat-motion's `curve` field takes.
        if emotion == "surprise" and intensity < 0.5:
            easing_name = "emphasis"
        if emotion == "joy" and intensity > 0.75 and act in ("hook", "reveal"):
            easing_name = "spring-pop"
        duck = ACT_PROFILE[act]["duckDb"]
        row = {
            "index": index,
            "text": text,
            "emotion": emotion,
            "intensity": round(intensity, 3),
            "scores": {e: round(scores[e], 4) for e in EMOTIONS},
            "runnerUp": runner_up,
            "margin": round(margin, 4),
            "valence": valence,
            "arousal": arousal,
            "act": act,
            "hormone": hormone,
            "delivery": profile["delivery"],
            "speed": round(1.0 + (0.08 if intensity > 0.7 and arousal >= 0.7
                                  else (-0.05 if arousal < 0.35 else 0.0)), 3),
            "easing": {"name": easing_name, "curve": _EASINGS[easing_name]},
            "colourTemp": dict(profile["colour"]),
            "sfxType": profile["sfxType"],
            "duckDb": duck,
            "pacing": profile["pacing"],
            "vocabulary": list(profile["vocabulary"]),
            "queries": _queries(profile, text, act),
            "bgmWords": _bgm_words(emotion, act),
            "start": line.get("start"),
            "end": line.get("end"),
        }
        decorated.append(row)
        previous_emotion = emotion

    result = {
        "ok": True,
        "engine": engine,
        "confidence": confidence,
        "lines": decorated,
        "arc": _arc_analysis(decorated, brief_arc),
        "engineModel": engine_model,
        "note": "emotions are measured from the words ("
                + (f"{engine_model}"
                   + (", blended with the stem lexicon 75/25"
                      if engine == "model+lexicon" else ", the model alone")
                   if engine in ("model", "model+lexicon")
                   else "stem lexicon; set apiBase + chatModel for the connected "
                        "chat model, or FUNCUT_EMOTION_API_KEY for the hosted "
                        f"classifier {DEFAULT_MODEL}")
                + "); the hormone field is a creative shorthand for the viewer's "
                  "state, not physiology" + engine_note,
    }
    # The take this extract was asked about, when the caller names one, so
    # the reader that pairs these replies with takes keys the pairing on
    # the answer itself: a call that failed leaves no reply behind, and a
    # pairing by call order would then read every later take under its
    # neighbour's emotional arc, acts and bed.
    if spec.get("audio"):
        result["audio"] = spec["audio"]
    if key:
        result["apiKey"] = _mask(key)
    if engine_model:
        # Which model answered, in the field the callers already read.
        result["model"] = engine_model
    if isinstance(spec.get("brand"), dict):
        result["brand"] = brand_apply(spec["brand"], decorated)
    return result


# Words a stock query is better without: verbs, fillers and glue that
# name no thing a camera could point at, which the noun picker in
# `_queries` would otherwise hand to openvid_search as if they were the
# subject - "believe rain" is not a shot anyone can find.
_QUERY_FILLER = frozenset("""
    believe believed thinks think thought know knew knows guess suppose
    supposed feel feels felt find finds found there here where when
    would could should might must really actually maybe perhaps thing
    things stuff something someone somebody everyone anybody nobody
    nothing anything again still just even also always never ever going
    gone went comes come came take takes took taken make makes made
    says said saying tells tell told looks look looked seem seems
    appear appears appeared because about into onto with without from
    this that these those they them their your yours ours mine its
    watch lookin looking gonna wanna kinda sorta
    subscribe unsubscribe channel video comment comments people person
    results result first second third minute minutes today tomorrow
    yesterday world everything something nothing
""".split())


def _queries(profile, text, act):
    """Two-or-three-word stock queries per the broll_matching law: the
    emotion's visual register crossed with the act's shot preference.
    The shot term is the WHOLE phrase ("extreme close-up", not the
    fragment "extreme"), and the noun is the head noun - the LAST long
    content word, because English stacks modifiers left ("we found the
    wreck of the titanic" shops the titanic, not "found")."""
    register = profile["vocabulary"][0].split()[:3]
    shot = list(ACT_PROFILE[act]["shot"][:1])
    noun = next((t for t in reversed(_tokens(text)) if len(t) > 4
                 and t not in _AMPLIFIERS and t not in _HEDGES
                 and t not in _QUERY_FILLER), "")
    queries = []
    if noun:
        queries.append(" ".join([noun] + register[:1]))
    queries.append(" ".join(register[:2]))
    queries.append(" ".join(shot + register[:1]))
    return queries[:3]


# ---------------------------------------------------------------------------
# The brand guide: one channel's non-negotiables, validated and applied.
# ---------------------------------------------------------------------------

BRAND_REQUIRED = ("id", "name", "vibe", "palette", "type", "grade", "taboos")

# The ready-to-edit example a director starts from. It is returned by the
# `template` action (and referenced by every validation error) so the guide
# travels with the binary - no file to find, nothing to download.
BRAND_TEMPLATE = {
    "id": "science-shorts",
    "name": "Science Shorts",
    "vibe": "bright conspiratorial science: curious, fast, never cynical",
    "palette": {"background": "#0B1220", "ink": "#F5F7FA", "accent": "#4CC9F0"},
    "type": {"family": "Archivo", "weight": 700,
             "note": "a grotesk that stays loud at caption sizes"},
    "motion": {"easing": "auto",
               "note": "auto = the emotion decides (tense ease-in, warm "
                       "ease-out, a burst pops); a fixed name overrides "
                       "NEUTRAL beats only"},
    "grade": {"base": "concat.teal-orange", "amount": 25,
              "note": "per-act colour temp from the emotion read pushes "
                      "on top of this base"},
    "sfx": {"palette": ["impact-*", "whoosh-*", "riser-*"],
            "note": "register from the emotion read: impacts for anger, "
                    "drones for fear, chimes for joy"},
    "bgm": {"genres": ["ambient electronic"], "duckDb": -12,
             "note": "duckDb here is the default; the act's duck wins"},
    "taboos": ["lens flare", "beaker stock footage", "flame particle"],
    "voice": {"reference": "curious, assured, warm; never shouty",
              "deliveries": ["conversational", "awed", "urgent"]},
}


def brand_template():
    """The example brand guide, with every field a guide may carry."""
    return {
        "ok": True,
        "template": BRAND_TEMPLATE,
        "required": list(BRAND_REQUIRED),
        "note": "copy the template, make it yours, pass it as `brand` (or "
                "store it as brandKit in creative_brief and give `project`); "
                "the emotion read applies it and the gate enforces it",
    }


def brand_validate(brand):
    """Structural validation with actionable messages; returns errors."""
    if not isinstance(brand, dict):
        return ["the brand guide must be a JSON object"]
    errors = []
    for key in BRAND_REQUIRED:
        if key not in brand or brand[key] in (None, "", [], {}):
            errors.append(f"brand.{key} is required (action 'template' returns a ready-to-edit example)")
    palette = brand.get("palette")
    if isinstance(palette, dict):
        for key in ("background", "ink", "accent"):
            value = str(palette.get(key, ""))
            if value and not re.fullmatch(r"#[0-9a-fA-F]{6}", value):
                errors.append(f"brand.palette.{key} should be a #RRGGBB hex colour, got {value!r}")
    elif palette is not None:
        errors.append("brand.palette must be an object with background, ink, accent (hex)")
    taboos = brand.get("taboos")
    if taboos is not None and not isinstance(taboos, list):
        errors.append("brand.taboos must be a list of strings the edit must never contain")
    return errors


def brand_apply(brand, lines):
    """Validate a brand guide, then apply it: per-act constraints the edit
    must satisfy and any taboo violations in the lines' queries/texts."""
    errors = brand_validate(brand)
    if errors:
        return {"ok": False, "errors": errors}
    per_act = {
        act: {
            "duckDb": profile["duckDb"],
            "shot": list(profile["shot"]),
            "note": profile["note"],
        }
        for act, profile in ACT_PROFILE.items()
    }
    motion = brand.get("motion") or {}
    if motion.get("easing") not in (None, "auto"):
        # A brand that fixes its easing overrides the emotion's default for
        # NEUTRAL beats only - the user's rule (tense = ease-in, warm =
        # ease-out) is the craft law; the brand constraint applies to
        # everything else.
        per_act["brandEasing"] = motion.get("easing")
    taboos = [str(t).lower() for t in (brand.get("taboos") or [])]
    violations = []
    for line in lines:
        haystack = " ".join(
            [str(line.get("text", ""))] + [str(q) for q in line.get("queries", [])]
        ).lower()
        for taboo in taboos:
            if taboo and taboo in haystack:
                violations.append({"taboo": taboo,
                                   "line": line.get("index"),
                                   "text": line.get("text", "")[:120]})
    return {
        "ok": True,
        "id": brand.get("id"),
        "perAct": per_act,
        "grade": brand.get("grade"),
        "sfx": brand.get("sfx"),
        "bgm": brand.get("bgm"),
        "taboos": brand.get("taboos"),
        "violations": violations,
        "violationsNote": ("a taboo in a planned query or caption is a blocker: "
                           "replace the query, never the taboo")
        if violations else "no taboo violations in the supplied lines",
    }


# ---------------------------------------------------------------------------
# The placement gate: does a stock candidate belong in this beat?
# ---------------------------------------------------------------------------

def _candidate_text(candidate):
    parts = [candidate.get(k) for k in ("caption", "keywords", "text", "label", "query")]
    return " ".join(str(p) for p in parts if p)


def _semantic_verdict(candidate):
    """The CLIP pair's own answer for this candidate's frames, when the
    run already scored them against the slot's words: a finite number,
    or None when the rerank never measured this one. A bool is not a
    verdict, and an unmeasured candidate keeps the lexical veto."""
    value = candidate.get("semantic")
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    value = float(value)
    if value != value or value in (float("inf"), -float("inf")):
        return None
    return value


def gate(spec):
    """Per candidate: three checks (emotion, act, brand). 0-1 fails passes,
    2+ fails rejects the candidate; when every candidate is rejected the
    recommendation is to DROP THE BEAT - never pad it with a bad match.
    The lexical pair is the preference, never the whole veto: a candidate
    whose frames the CLIP rerank already scored against the slot's words
    (a `semantic` number - the spine sends the rank_frames cosine per
    candidate) is not rejected for the caption's register - the pixels
    answered the query, which is the first rung of the rescue ladder -
    while an unmeasured candidate keeps both checks."""
    segment = spec.get("segment") or {}
    emotion = str(segment.get("emotion", "neutral")).lower()
    act = str(segment.get("act", "setup")).lower()
    if emotion not in EMOTIONS:
        return {"ok": False, "error": f"segment.emotion must be one of {list(EMOTIONS)}"}
    if act not in ACT_PROFILE:
        return {"ok": False, "error": f"segment.act must be one of {list(ACTS)}"}
    candidates = spec.get("candidates")
    if not isinstance(candidates, list) or not candidates:
        return {"ok": False, "error": "candidates must be a non-empty list (openvid_search / stock_contact_sheet results)"}
    brand = spec.get("brand") if isinstance(spec.get("brand"), dict) else None
    taboos = [str(t).lower() for t in ((brand or {}).get("taboos") or [])]
    brand_errors = brand_validate(brand) if brand else []
    if brand_errors:
        return {"ok": False, "errors": brand_errors}

    # The registers a matching candidate's caption/keywords should come from:
    # the emotion's visual vocabulary plus the emotion's own word stems.
    # Neutral has no lexicon stems (it is the absence of a claim, not one),
    # so the register is the vocabulary alone - `.get` keeps the gate
    # answering instead of crashing on the one label every defaulted slot
    # carries.
    emotion_register = set()
    for entry in PROFILE[emotion]["vocabulary"]:
        emotion_register.update(entry.split())
    emotion_register.update(t for t in _LEXICON.get(emotion, "").split() if len(t) >= 4)
    act_register = {word for entry in ACT_PROFILE[act]["shot"] for word in entry.split()}

    verdicts = []
    for position, candidate in enumerate(candidates):
        if not isinstance(candidate, dict):
            return {"ok": False, "error": f"candidates[{position}] must be an object"}
        blob = _candidate_text(candidate).lower()
        tokens = set(blob.split())
        semantic = _semantic_verdict(candidate)
        failed = []
        matched = []
        emotion_hits = tokens & emotion_register
        if emotion_hits:
            matched.append({"check": "emotion", "via": sorted(emotion_hits)[:5]})
        act_hits = tokens & act_register
        if act_hits:
            matched.append({"check": "act", "via": sorted(act_hits)[:5]})
        if semantic is not None and not (emotion_hits or act_hits):
            # The first rescue rung: both lexical checks missed on a
            # candidate whose frames the CLIP pair already measured
            # against this slot's words (the spine's rank_frames cosine
            # travelled with the candidate). The caption may be written
            # in a register none of the vocabulary knows while the pixels
            # answer the query exactly; the semantic verdict stands in
            # for the pair as one match, so the lexical double-hit still
            # outranks it and the preference the register sets survives.
            matched.append({"check": "semantic", "via": [f"rerank {semantic:.2f}"]})
        if not emotion_hits and semantic is None:
            failed.append("emotion: the caption/keywords carry none of this beat's "
                          f"{emotion} visual register")
        if not act_hits and semantic is None:
            failed.append(f"act: no {act} shot semantics "
                          f"({', '.join(ACT_PROFILE[act]['shot'])})")
        taboo_hits = [t for t in taboos if t and t in blob]
        if taboo_hits:
            failed.append(f"brand: taboo {taboo_hits} in the candidate")
        else:
            matched.append({"check": "brand"})
        verdict = {
            "index": candidate.get("index", position),
            "id": candidate.get("id"),
            "failed": len(failed),
            "failedChecks": failed,
            "matched": matched,
            "verdict": "pass" if len(failed) <= 1 else "reject",
        }
        if semantic is not None:
            # The receipt's own evidence: the number the relaxation stood
            # on, named beside the checks it stood in for.
            verdict["semantic"] = semantic
        verdicts.append(verdict)
    passing = [v for v in verdicts if v["verdict"] == "pass"]
    passing.sort(key=lambda v: -len(v["matched"]))
    return {
        "ok": True,
        "segment": {"emotion": emotion, "act": act},
        "candidates": verdicts,
        "order": [v["index"] for v in passing],
        "recommendation": (
            f"use candidate {passing[0]['index']} (ranked by matches)"
            if passing else
            "every candidate failed 2+ checks unmeasured: DROP THE BEAT - the spine's "
            "rescue ladder (visual best, planner re-query, register re-query, card) "
            "covers the span; never pad with a bad match"
        ),
        "note": "the gate is lexical (caption/keywords); a candidate carrying a "
                "finite `semantic` (the CLIP rerank's cosine for its frames "
                "against the slot's words) passes on the semantic verdict when "
                "both lexical checks miss, with the lexical match kept as the "
                "preference; confirm the passing candidate's pixels with "
                "stock_contact_sheet before placing it",
    }


# ---------------------------------------------------------------------------
# The export verify: does the render's transcript match the edit?
# ---------------------------------------------------------------------------

def _word_stream(payload):
    """Words from a transcribe job's output: {segments: [{words: [...]}]} or
    a bare word list."""
    if isinstance(payload, dict):
        words = []
        for segment in payload.get("segments") or []:
            if isinstance(segment, dict):
                words.extend(segment.get("words") or [])
        return words
    if isinstance(payload, list):
        return payload
    return []


# The words gate compares two Whisper reads, and Whisper's own word-timing
# noise is wider than the 60 ms the spine once held them to: the .18
# acceptance re-read its render 417 ms adrift at the worst word (loops
# un-suppressed in the read, a seam the .19 list owns), and the audit's fix
# line names 200 ms as the honest floor. The noise also grows with place in
# the take - every 30 s window re-anchors its timestamps - so the band is
# the 200 ms floor plus 100 ms every minute into the take, capped at 500 ms:
# codec and VAD re-anchoring is forgiven, a seam that moves a word half a
# second still reads revise.
_VERIFY_TOLERANCE_MS = 200.0
_VERIFY_TOLERANCE_PER_MINUTE_MS = 100.0
_VERIFY_TOLERANCE_CAP_MS = 500.0


def _tolerance_band_ms(at_seconds, base_ms):
    """The drift a word `at_seconds` into the take is allowed: the band's
    floor plus its per-minute growth, capped. A word a minute deep has been
    re-anchored by more 30 s windows than the head word, so it is allowed
    more; past the cap a drift is a defect, not noise."""
    grown = base_ms + _VERIFY_TOLERANCE_PER_MINUTE_MS * max(0.0, at_seconds) / 60.0
    return min(grown, _VERIFY_TOLERANCE_CAP_MS)


def _word_start(word):
    """A word's start in seconds, or None when it never carried one."""
    try:
        return float(word.get("start"))
    except (TypeError, ValueError):
        return None


# Whisper's greedy read can loop on music and silence - the same word or
# short phrase repeated until the window ends - and the .18 acceptance
# counted 31 duplicated words on the read-back, failing the words gate for
# words the render never placed. A loop is the transcriber's, not the
# render's: an edit never places the same phrase three times in a row,
# while a clip-boundary seam can duplicate a word once. The verify
# collapses a run of the same word or phrase (up to four words) repeated
# three or more times in a row to the one turn the read needed, on BOTH
# sides of the comparison, and counts the repeats apart - so the gate
# judges the render on what the render can owe.
_LOOP_MIN_REPEATS = 3
_LOOP_MAX_GRAM = 4


def _collapse_loops(words, key):
    """Collapse transcription loops to one turn of the phrase: a word or
    short phrase repeated `_LOOP_MIN_REPEATS` or more times in a row is one
    turn, and the repeats come back apart as the transcriber's own, so the
    caller can name them without calling them the render's extras."""
    kept = []
    looped = 0
    i = 0
    while i < len(words):
        fired = False
        for n in range(1, _LOOP_MAX_GRAM + 1):
            if i + _LOOP_MIN_REPEATS * n > len(words):
                break
            block = [key(w) for w in words[i:i + n]]
            if not all(block):
                # A word with no text is no loop's anchor.
                continue
            repeats = 1
            while (i + (repeats + 1) * n <= len(words)
                   and [key(w) for w in
                        words[i + repeats * n:i + (repeats + 1) * n]] == block):
                repeats += 1
            if repeats >= _LOOP_MIN_REPEATS:
                # One turn kept - the word the edit may have placed once -
                # the rest is the loop the transcriber made.
                kept.extend(words[i:i + n])
                looped += (repeats - 1) * n
                i += repeats * n
                fired = True
                break
        if not fired:
            kept.append(words[i])
            i += 1
    return kept, looped


def verify(spec):
    """Align the expected words (the plan's, from the pre-edit transcript)
    against the exported file's re-transcribed words: what a render loses,
    duplicates or shifts is a defect the eye cannot see. The transcriber's
    own loops are collapsed out of both reads first - a phrase repeated
    three-plus times in a row is one turn of it - so only the render's
    duplicates count as the render's."""
    expected = _word_stream(spec.get("expected"))
    actual = _word_stream(spec.get("actual"))
    if not expected or not actual:
        return {"ok": False,
                "error": "expected and actual must each carry words "
                         "([{text,start,end}] or a transcribe job's output)"}
    tolerance = float(spec.get("toleranceMs", _VERIFY_TOLERANCE_MS)) / 1000.0
    # The band a word's place in the take allows: the base tolerance grown
    # by the minute, capped - the honest ceiling for THIS word, not the one
    # flat band the head word gets.
    band_ms = lambda word: _tolerance_band_ms(_word_start(word) or 0.0,
                                               tolerance * 1000.0)

    def key(word):
        # None-safe: the lookahead below hands it the word past the end.
        return _normalise(str(word.get("text", ""))) if isinstance(word, dict) else ""

    # The transcriber's own loops, collapsed out of both reads before the
    # comparison: the repeats are counted apart, so the gate's extras are
    # the render's duplicates (the seam's), never the whisper's loops.
    expected, looped_expected = _collapse_loops(expected, key)
    actual, looped_actual = _collapse_loops(actual, key)
    looped_words = looped_expected + looped_actual

    # A greedy in-order alignment with a bounded lookahead: transcripts are
    # near-sorted, and an editing defect is a run of missing/duplicated
    # words, not a shuffle. On a mismatch the lookahead decides which side
    # owns the gap: the edit's word appearing ahead in the render means the
    # words between are duplicated render audio; the render's word appearing
    # ahead in the edit means the edit's words in between never made the
    # render. Without the resync, one deletion unmoors the rest and every
    # later word reads as both missing and extra.
    # The .18 lesson, paid for in a receipt that read 50 words missing
    # and 54 extra when one boundary seam had moved a handful: the
    # lookahead walks INDICES, so a stream whose words carry a few
    # hundred ms of re-transcription jitter loses the thread four words
    # in and every later word reads as both missing and extra. The
    # resync below keeps the index lookahead for tight gaps and adds a
    # TIME window: a word resyncs to its twin within two seconds
    # wherever it sits in the order, and only a gap no twin fills
    # inside the window is named missing or extra.
    def starts(word):
        try:
            return float(word.get("start", -1))
        except (TypeError, ValueError):
            return -1

    matched = []
    missing = []
    extra = []
    i = j = 0
    lookahead = 4
    window = 2.0
    while i < len(expected) and j < len(actual):
        if key(expected[i]) == key(actual[j]):
            matched.append((expected[i], actual[j]))
            i += 1
            j += 1
            continue
        if not key(expected[i]):
            i += 1
            continue
        if not key(actual[j]):
            j += 1
            continue
        ahead = next((d for d in range(1, lookahead + 1)
                      if j + d < len(actual) and key(expected[i]) == key(actual[j + d])),
                     None)
        behind = next((d for d in range(1, lookahead + 1)
                       if i + d < len(expected) and key(actual[j]) == key(expected[i + d])),
                       None)
        if ahead is not None and (behind is None or ahead <= behind):
            extra.extend(actual[j:j + ahead])
            j += ahead
        elif behind is not None:
            missing.extend(expected[i:i + behind])
            i += behind
        else:
            # The time-window rescue: the next same word on the actual
            # side inside two seconds owns the resync, and the span it
            # skips is extra audio; the same walk on the expected side
            # names the span missing. Falls through honestly when no
            # twin sits inside the window - a real defect, reported as
            # one word, not a cascade.
            ta, te = starts(actual[j]), starts(expected[i])
            if ta >= 0 and te >= 0:
                rescue_a = next((k for k in range(1, 24)
                                 if j + k < len(actual)
                                 and key(actual[j + k]) == key(expected[i])
                                 and abs(starts(actual[j + k]) - te) <= window),
                                None)
                rescue_e = next((k for k in range(1, 24)
                                 if i + k < len(expected)
                                 and key(expected[i + k]) == key(actual[j])
                                 and abs(starts(expected[i + k]) - ta) <= window),
                                None)
                if rescue_a is not None and (rescue_e is None
                                             or rescue_a <= rescue_e):
                    extra.extend(actual[j:j + rescue_a])
                    j += rescue_a
                    continue
                if rescue_e is not None:
                    missing.extend(expected[i:i + rescue_e])
                    i += rescue_e
                    continue
            missing.append(expected[i])
            extra.append(actual[j])
            i += 1
            j += 1
    missing.extend(w for w in expected[i:] if key(w))
    extra.extend(w for w in actual[j:] if key(w))

    # The drift each matched word sits from where the edit placed it, judged
    # against the band its own place in the take allows: a word a minute
    # deep is forgiven what the head word is not. The COUNT of words past
    # their band is what fails the verdict, never the single worst word -
    # the rate judgment the comment below has promised since the .18 seam
    # and the code never made (the .19 acceptance paid for it: one word in
    # 164 at 540 ms, a whisper the receipt named a whole failed edit for).
    drifts = []
    beyond_ms = 0.0
    beyond_count = 0
    raw_drifts = []
    for want, got in matched:
        at, here = _word_start(want), _word_start(got)
        if at is None or here is None:
            continue
        drift = abs(here - at)
        drifts.append(drift)
        past = drift * 1000.0 - band_ms(want)
        beyond_ms = max(beyond_ms, past)
        if past > 0.0:
            beyond_count += 1
        try:
            raw_drifts.append(float(got.get("start")) - float(want.get("start")))
        except (TypeError, ValueError):
            pass
    match_rate = len(matched) / max(1, len(expected))
    raw_max = max(drifts) if drifts else 0.0
    # The drift a boundary seam makes is RELATIVE: a re-transcribed
    # export carries its own constant - codec delay, player priming,
    # whisper's own clock - that shifts every word by the same lead or
    # lag. Judging each word against the raw difference names that
    # constant a defect, and the receipt that read 417 ms of drift on a
    # take whose words had merely moved together was the .18 seam. The
    # median offset is the stream's own constant, subtracted before the
    # worst word is named; the constant itself rides the reply beside
    # it, judged by three times the tolerance, so a whole-stream shift
    # is still a finding - just an honest one.
    raw_sorted = sorted(raw_drifts)
    offset = (raw_sorted[len(raw_sorted) // 2]
              if raw_sorted else 0.0)
    relative = [abs(d - offset) for d in raw_drifts]
    max_drift = max(relative) if relative else 0.0
    mean_drift = (sum(relative) / len(relative)) if relative else 0.0
    # The drift gate reads the RATE of words inside the tolerance, not
    # the single worst outlier: a re-transcription of the same audio by
    # the same ear mis-times one breathy word by half a second and times
    # every other word to the millisecond - a gate that judged the max
    # named the one word and failed a clean edit. Ten percent of the
    # matched words outside the tolerance is a seam; one word in fifty
    # is a whisper. The worst word still rides the reply for the receipt
    # to name.
    within_rate = (sum(1 for drift in relative if drift <= tolerance)
                   / max(1, len(relative)))
    # The gate judges the landed band's three real defects: too many
    # words past the band their own places allow (a seam that moved a
    # run of them half a second - the same ten-percent bar the extras
    # walk at five, with the same one-word floor so a short take's
    # single whisper is forgiven what a long take's tenth word is
    # not), the presence (matchRate: the render clipped or lost
    # words), and the duplicates (extra: un-trimmed or doubled audio).
    # The stream's own constant and the within-rate ride the reply as
    # findings beside them - a whole-stream shift is judged by three
    # times the tolerance, never silently forgiven, and the word-level
    # tail is the re-transcription's own jitter - the same ear, the
    # same audio, timings smeared by the model. The worst word rides
    # the reply too, named for the receipt whether it failed the edit
    # or not.
    beyond_bar = max(1, int(0.10 * len(drifts)))
    beyond_rate = beyond_count / max(1, len(drifts))
    verdict = "pass" if (match_rate >= 0.9 and beyond_count <= beyond_bar
                         and len(extra) <= max(1, int(0.05 * len(expected)))) else "revise"
    problems = []
    if match_rate < 0.9:
        problems.append(f"{len(missing)} of {len(expected)} words are missing from the "
                        "render: the export clipped speech (check clip ends and trims)")
    if beyond_count > beyond_bar:
        band_floor = _tolerance_band_ms(0.0, tolerance * 1000.0)
        problems.append(f"{beyond_count} of {len(drifts)} matched words sit past "
                        f"their bands - the worst starts {raw_max * 1000:.0f} ms from "
                        f"where the edit placed it, {beyond_ms:.0f} ms past the "
                        f"{band_floor:.0f}-{_VERIFY_TOLERANCE_CAP_MS:.0f} ms band its "
                        f"place in the take allows ({beyond_rate:.0%} of words, over "
                        "the ten-percent seam bar): a clip boundary or speed change "
                        "moved the audio")
    elif beyond_count > 0:
        problems.append(f"the worst word starts {raw_max * 1000:.0f} ms from where the "
                        f"edit placed it, {beyond_ms:.0f} ms past the band its place "
                        f"in the take allows - {beyond_count} of {len(drifts)} words, "
                        "under the ten-percent seam bar: named for the receipt, "
                        "not failed for a whisper")
    if abs(offset) > tolerance * 3:
        problems.append(f"every word carries {offset * 1000:.0f} ms of constant "
                        "lead or lag: the whole stream shifted - a clip moved or the "
                        "export primed late")
    if len(extra) > max(1, int(0.05 * len(expected))):
        problems.append(f"{len(extra)} words appear in the render that the edit never "
                        "placed: duplicated or un-trimmed audio")
    return {
        "ok": True,
        "verdict": verdict,
        "matchRate": round(match_rate, 4),
        "matched": len(matched),
        "missing": len(missing),
        "extra": len(extra),
        "loopedWords": looped_words,
        "maxDriftMs": round(max_drift * 1000, 1),
        "meanDriftMs": round(mean_drift * 1000, 1),
        "driftWithinRate": round(within_rate, 4),
        "driftBeyondCount": beyond_count,
        "driftBeyondRate": round(beyond_rate, 4),
        "offsetMs": round(offset * 1000, 1),
        "toleranceMs": round(tolerance * 1000, 1),
        "toleranceCapMs": round(_tolerance_band_ms(float("inf"), tolerance * 1000.0), 1),
        "driftBeyondBandMs": round(beyond_ms, 1),
        "problems": problems,
        "missingWords": [str(w.get("text", "")) for w in missing[:20]],
    }


# ---------------------------------------------------------------------------
# Selftest: deterministic, no fixtures, no network.
# ---------------------------------------------------------------------------

def selftest():
    out = {}

    def extract_lines(script, **kwargs):
        spec = dict(script=script, **kwargs)
        return extract(spec)

    # The engine core: a surprised line, an angry line, a sad line, a joyful
    # line, all recognised from the words alone.
    report = extract_lines(
        "You won't believe what they found down there. "
        "This is outrageous, and they knew all along. "
        "I miss you every single day since you left. "
        "The whole town came out to celebrate, and everyone was smiling. "
        "First, the rain dissolves the rock.")
    lines = report["lines"]
    assert lines[0]["emotion"] == "surprise", lines[0]
    assert lines[1]["emotion"] == "anger", lines[1]
    assert lines[2]["emotion"] == "sadness", lines[2]
    assert lines[3]["emotion"] == "joy", lines[3]
    assert report["engine"] == "lexicon" and report["confidence"] == 0.55, report["engine"]
    out["emotions"] = "ok"

    # The take the words were measured from, echoed back: the AUTO EDIT
    # pairs each reply with its take by this key rather than by the order
    # the calls were issued in, and a reply that stops carrying it must
    # fail here rather than silently fall back to pairing positionally.
    keyed = extract_lines("A calm, grateful morning with warm tea.", audio="/t/a.wav")
    assert keyed.get("audio") == "/t/a.wav", keyed.get("audio")
    assert "audio" not in extract_lines("The whole town came out to celebrate, and everyone was smiling.")
    out["echo"] = "ok"

    # Intensity: caps and bangs beat a hedged, trailed-off read.
    loud = extract_lines("WOW, they actually did it!!")
    quiet = extract_lines("hmm, maybe they sort of did it...")
    assert loud["lines"][0]["intensity"] > quiet["lines"][0]["intensity"], \
        (loud["lines"][0]["intensity"], quiet["lines"][0]["intensity"])
    out["intensity"] = "ok"

    # Negation: "never loved" must not read as joy.
    negated = _lexicon_scores("he never loved any of it")
    assert negated["joy"] == 0.0 and negated["sadness"] > 0, negated
    out["negation"] = "ok"

    # Acts: hook by position, reveal by marker, cta by marker.
    acts = extract_lines(
        "Every drop of the ocean was a mountain first. "
        "To understand that, imagine rain falling on stone. "
        "But rivers carry the dissolved rock to the sea. "
        "Turns out the salt was there all along. "
        "Studies measured every ion in the basin. "
        "Subscribe for one fact like this every week.")
    assert [line["act"] for line in acts["lines"]] == \
        ["hook", "setup", "turn", "reveal", "proof", "cta"], \
        [line["act"] for line in acts["lines"]]
    out["acts"] = "ok"

    # The music bed: every line carries the two bgm_search queries its
    # emotion and act want, and the fallback is always a shelf category
    # the search matches exactly - a director never meets an empty bed.
    for line in acts["lines"]:
        words = line["bgmWords"]
        assert isinstance(words, list) and len(words) == 2 and all(words), line
    assert acts["lines"][0]["bgmWords"][1] in \
        ("upbeat", "epic", "horror", "scoring", "electronic",
         "comedy", "romantic", "world"), acts["lines"][0]["bgmWords"]
    fear_bed = extract_lines("The whole building is about to collapse, run NOW!!")
    assert fear_bed["lines"][0]["bgmWords"][0].startswith("horror suspense tension"), \
        fear_bed["lines"][0]["bgmWords"]
    assert fear_bed["lines"][0]["bgmWords"][1] == "horror", fear_bed["lines"][0]["bgmWords"]
    out["bgm"] = "ok"

    # Hormones: a burst of fear is adrenaline, a joyful reveal is dopamine,
    # tender sadness is oxytocin, calm joy is serotonin.
    fear = extract_lines("The whole building is about to collapse, run NOW!!")
    assert fear["lines"][0]["hormone"] == "adrenaline", fear["lines"][0]
    reveal = extract_lines("Turns out the treasure was joy all along, and we found it.")
    assert reveal["lines"][0]["hormone"] == "dopamine", reveal["lines"][0]
    tender = extract_lines("I miss you, and I always will, quietly.")
    assert tender["lines"][0]["hormone"] == "oxytocin", tender["lines"][0]
    calm = extract_lines("A calm, grateful morning with warm tea.")
    assert calm["lines"][0]["hormone"] == "serotonin", calm["lines"][0]
    out["hormones"] = "ok"

    # Easing: the user's law - tense emotions ease in, warm ones ease out,
    # a surprise pops. And the JSON is the authoring layer's own shape.
    assert PROFILE["anger"]["easing"] == "snap-in"
    assert PROFILE["fear"]["easing"] == "ease-in"
    assert PROFILE["joy"]["easing"] == "ease-out"
    assert _EASINGS["ease-in"] == {"kind": "bezier", "x1": 0.42, "y1": 0.0,
                                   "x2": 1.0, "y2": 1.0}
    burst = extract_lines("NO WAY, they actually found it!!")
    assert burst["lines"][0]["easing"]["name"] == "spring-pop", burst["lines"][0]["easing"]
    out["easing"] = "ok"

    # The arc: a flat script warns; a moving script scores higher.
    flat = extract_lines("The report lists the numbers. The table shows the "
                         "values. The appendix has the notes. The data is "
                         "in the file. The summary follows.")
    assert flat["arc"]["arcShape"] == "flat" and flat["arc"]["warnings"], flat["arc"]
    moving = extract_lines(
        "You won't believe what was hiding in the data. "
        "At first, the numbers looked boring. "
        "But then the pattern turned dark, and the team got scared. "
        "Turns out the answer was beautiful, and everyone celebrated. "
        "Subscribe if that made you smile.")
    assert moving["arc"]["arcScore"] > flat["arc"]["arcScore"], \
        (moving["arc"]["arcScore"], flat["arc"]["arcScore"])
    out["arc"] = "ok"

    # The brand template travels with the binary: a validation error can
    # point at it, and a director can start from it in the same session.
    template = brand_template()
    assert template["ok"] and template["template"]["palette"]["accent"] == "#4CC9F0", template
    assert not brand_validate(template["template"]), brand_validate(template["template"])
    out["template"] = "ok"

    # Brand: a broken guide errors; a taboo in a planned query is a violation.
    broken = brand_apply({"id": "x"}, [])
    assert not broken["ok"] and broken["errors"], broken
    brand = {
        "id": "science-shorts", "name": "Science Shorts",
        "vibe": "bright conspiratorial science",
        "palette": {"background": "#0B1220", "ink": "#F5F7FA", "accent": "#4CC9F0"},
        "type": {"family": "Archivo", "weight": 700},
        "grade": {"base": "concat.teal-orange", "amount": 25},
        "sfx": {"palette": ["impact-*", "whoosh-*"]},
        "bgm": {"genres": ["ambient electronic"], "duckDb": -12},
        "taboos": ["lens flare", "beaker stock footage"],
    }
    applied = brand_apply(brand, [
        {"index": 0, "text": "the lab explodes with light",
         "queries": ["lens flare abstract", "clean macro"]},
    ])
    assert applied["ok"] and applied["violations"], applied
    assert any(v["taboo"] == "lens flare" for v in applied["violations"]), applied
    out["brand"] = "ok"

    # The gate: matching candidate passes, a mismatched one is rejected, and
    # when everything fails the beat is dropped, never padded.
    verdict = gate({
        "segment": {"emotion": "joy", "act": "reveal"},
        "brand": brand,
        "candidates": [
            {"index": 0, "id": "a1", "caption": "sunlit meadow celebration sunrise warm"},
            {"index": 1, "id": "a2", "caption": "dark abandoned foggy corridor alone"},
            {"index": 2, "id": "a3", "caption": "lens flare over a stock beaker"},
        ],
    })
    assert verdict["ok"], verdict
    by_index = {v["index"]: v for v in verdict["candidates"]}
    assert by_index[0]["verdict"] == "pass", by_index[0]
    assert by_index[1]["verdict"] == "reject" and by_index[1]["failed"] >= 2, by_index[1]
    assert by_index[2]["verdict"] == "reject" and by_index[2]["failed"] >= 2, by_index[2]
    assert verdict["order"] and verdict["order"][0] == 0, verdict["order"]
    hopeless = gate({
        "segment": {"emotion": "joy", "act": "reveal"},
        "candidates": [
            {"index": 0, "caption": "dark foggy corridor"},
            {"index": 1, "caption": "grimy sludge texture"},
        ],
    })
    assert "DROP THE BEAT" in hopeless["recommendation"], hopeless["recommendation"]

    # The gate's first rescue rung: a candidate whose frames the CLIP
    # pair already scored against the slot's words (a `semantic`
    # number) is not rejected for a lexical miss - the caption may be
    # written in a register the vocabulary does not know while the
    # pixels answer the query exactly. An unmeasured candidate keeps
    # both checks, and the relaxation never touches a taboo.
    rescued = gate({
        "segment": {"emotion": "joy", "act": "reveal"},
        "candidates": [
            {"index": 0, "caption": "dark foggy corridor", "semantic": 0.31},
            {"index": 1, "caption": "dark foggy corridor"},
            {"index": 2, "caption": "grimy sludge texture", "semantic": "not a number"},
        ],
    })
    assert rescued["ok"], rescued
    by_index = {v["index"]: v for v in rescued["candidates"]}
    assert by_index[0]["verdict"] == "pass", by_index[0]
    assert by_index[0]["semantic"] == 0.31, by_index[0]
    assert by_index[1]["verdict"] == "reject", by_index[1]
    assert by_index[2]["verdict"] == "reject", by_index[2]
    assert rescued["order"] == [0], rescued
    # The lexical pair stays the preference: a candidate that matches the
    # words AND carries the verdict outranks one the rerank alone
    # rescued, whatever their semantic scores say.
    preferring = gate({
        "segment": {"emotion": "joy", "act": "reveal"},
        "candidates": [
            {"index": 0, "caption": "dark foggy corridor", "semantic": 0.31},
            {"index": 1, "caption": "sunlit celebration hero sunrise",
             "semantic": 0.05},
        ],
    })
    assert preferring["order"] and preferring["order"][0] == 1, preferring["order"]
    # A taboo is the author's word, not the register's: the semantic
    # verdict never rescues past it.
    tabooed = gate({
        "segment": {"emotion": "joy", "act": "reveal"},
        "brand": brand,
        "candidates": [
            {"index": 0, "caption": "lens flare over the answer", "semantic": 0.4},
        ],
    })
    assert tabooed["candidates"][0]["failedChecks"], tabooed["candidates"][0]
    out["gate"] = "ok"

    # The gate must answer for neutral - the label every defaulted slot
    # carries - instead of crashing on a lexicon it does not have.
    calm = gate({
        "segment": {"emotion": "neutral", "act": "setup"},
        "candidates": [
            {"index": 0, "id": "n1", "caption": "clean minimal desk diagram wide"},
        ],
    })
    assert calm["ok"], calm
    assert calm["order"] == [0], calm
    out["gate-neutral"] = "ok"

    # One word is a whisper: a single lexicon hit never saturates the
    # intensity (it used to read 1.0 and outrank every honest line for
    # the whole video's bed and grade), and a common word alone reads
    # neutral now, not surprise at full tilt.
    single = extract({"script": "This is magnificent."})
    lone = single["lines"][0]
    assert lone["emotion"] == "joy" and lone["intensity"] <= 0.62, lone
    rich = extract({"script": "We were terrified, absolutely terrified of the dark."})
    heated = rich["lines"][0]
    assert heated["emotion"] == "fear", heated
    assert heated["intensity"] > lone["intensity"], (heated, lone)
    mundane = extract({"script": "Please wait for the results."})
    assert mundane["lines"][0]["emotion"] == "neutral", mundane["lines"][0]
    out["intensity"] = "ok"

    # Queries are filmable: whole shot phrases and the head noun - never
    # register fragments like "extreme burst" or "subscribe clean".
    found = extract({"script": "We found the wreck of the titanic."})
    row = found["lines"][0]
    assert row["queries"], row
    for query in row["queries"]:
        words = query.split()
        assert len(words) >= 2, row["queries"]
        assert words[0] not in ("extreme", "subscribe", "direct", "pivot", "first"), row["queries"]
    assert any("titanic" in query for query in row["queries"]), row["queries"]
    out["queries"] = "ok"

    # The arc aliases: a brief that promises the schema's own example
    # beats can actually match measured lines instead of warning
    # "visited none" on a perfectly on-brief script.
    arc = extract({
        "script": "Something terrifying waited below. "
                  "Then the discovery shocked the world. "
                  "The relief was overwhelming.",
        "brief": {"emotionalArc": ["unease", "curiosity", "relief"]},
    })
    matched = arc["arc"]["briefBeatsMatched"]
    assert len(matched) >= 2, (arc["arc"]["briefBeatsMatched"], arc["arc"]["warnings"])
    out["arc-aliases"] = "ok"

    # Verify: aligned words pass with drift, lost words fail.
    words = lambda texts, base: [
        {"text": t, "start": base + 0.1 * i, "end": base + 0.1 * i + 0.08}
        for i, t in enumerate(texts)]
    expected = words("the ocean keeps the salt when the water leaves".split(), 0.0)
    shifted = words("the ocean keeps the salt when the water leaves".split(), 0.04)
    good = verify({"expected": expected, "actual": shifted})
    assert good["verdict"] == "pass" and good["matchRate"] == 1.0, good
    # A uniform shift is the stream's own constant, spent before the
    # worst word is named: the offset carries the 40 ms, the relative
    # drift carries nothing.
    assert 35.0 <= good["offsetMs"] <= 45.0, good["offsetMs"]
    assert good["maxDriftMs"] <= 5.0, good["maxDriftMs"]
    # One word moved PAST the constant: the relative drift is the
    # finding the receipt reads, and the constant stays the constant.
    bumped = words("the ocean keeps the salt when the water leaves".split(), 0.04)
    bumped[4]["start"] += 0.3
    relative = verify({"expected": expected, "actual": bumped})
    assert 280.0 <= relative["maxDriftMs"] <= 320.0, relative["maxDriftMs"]
    assert relative["offsetMs"] <= 45.0, relative["offsetMs"]
    hole = [w for w in expected]
    del hole[3:6]  # the render lost three words
    bad = verify({"expected": expected, "actual": hole})
    assert bad["verdict"] == "revise" and bad["missing"] == 3 and bad["problems"], bad
    out["verify"] = "ok"

    # The band the tolerance grows into, measured on its own math: the
    # 200 ms floor, 100 ms more every minute, flat past 500 ms - the
    # honest ceiling for a word's place in the take, not one flat band.
    assert _tolerance_band_ms(0.0, 200.0) == 200.0, _tolerance_band_ms(0.0, 200.0)
    assert _tolerance_band_ms(60.0, 200.0) == 300.0, _tolerance_band_ms(60.0, 200.0)
    assert _tolerance_band_ms(180.0, 200.0) == 500.0, _tolerance_band_ms(180.0, 200.0)
    assert _tolerance_band_ms(900.0, 200.0) == 500.0, _tolerance_band_ms(900.0, 200.0)
    out["band"] = "ok"

    # A drift the head word is owed and a drift a minute-deep word is
    # owed are different debts: 250 ms past the head fails the verdict
    # where the same 250 ms ninety seconds in is noise the codec and
    # the re-anchoring made - the .18 run read 417 ms at the worst word
    # and the gate called a good edit revise for it.
    late = words("the ocean keeps the salt when the water leaves".split(), 90.0)
    late_drift = [{"text": w["text"], "start": w["start"] + 0.25, "end": w["end"]}
                  for w in late]
    deep = verify({"expected": late, "actual": late_drift})
    assert deep["verdict"] == "pass" and deep["driftBeyondBandMs"] <= 0.0, deep
    head_drift = [{"text": w["text"], "start": w["start"] + 0.25, "end": w["end"]}
                  for w in expected]
    shallow = verify({"expected": expected, "actual": head_drift})
    assert shallow["verdict"] == "revise", shallow
    assert shallow["driftBeyondBandMs"] >= 50.0, shallow["driftBeyondBandMs"]
    assert any("band its place in the take allows" in p for p in shallow["problems"]), \
        shallow["problems"]
    # A word moved past the cap is a seam, wherever it sits: half a
    # second is nobody's noise.
    seam_drift = [{"text": w["text"], "start": w["start"] + 0.55, "end": w["end"]}
                  for w in late]
    seam = verify({"expected": late, "actual": seam_drift})
    assert seam["verdict"] == "revise" and seam["driftBeyondBandMs"] >= 50.0, seam
    # The rate judgment the .18 comment promised and the code never
    # made - the .19 acceptance paid for the gap: one word in 164 at
    # 540 ms read a whole clean edit as revise. A single whisper past
    # its band is NAMED, never failed; a tenth of the words past their
    # bands is the seam the bar exists for.
    twenty = words("one two three four five six seven eight nine ten eleven "
                   "twelve thirteen fourteen fifteen sixteen seventeen "
                   "eighteen nineteen twenty".split(), 0.0)
    whisper = [dict(w) for w in twenty]
    whisper[7]["start"] += 0.8
    single = verify({"expected": twenty, "actual": whisper})
    assert single["verdict"] == "pass", single
    assert single["driftBeyondCount"] == 1 and single["driftBeyondRate"] <= 0.10, single
    assert any("not failed for a whisper" in p for p in single["problems"]), \
        single["problems"]
    spread = [dict(w) for w in twenty]
    for k in (2, 6, 11, 15):
        spread[k]["start"] += 0.8
    many = verify({"expected": twenty, "actual": spread})
    assert many["verdict"] == "revise", many
    assert many["driftBeyondCount"] == 4 and many["driftBeyondRate"] > 0.10, many
    assert any("ten-percent seam bar" in p for p in many["problems"]), \
        many["problems"]
    out["verify-band"] = "ok"

    # The transcriber's own loops are not the render's extras: a phrase
    # repeated three-plus times in a row collapses to the one turn the
    # read needed, on both sides, and the repeats are counted apart - the
    # .18 acceptance's 31 "duplicated words" were loops the gate called
    # the render's.
    stutter = (words("the ocean keeps".split(), 0.0)
               + words("the salt the salt the salt".split(), 0.3)
               + words("when the water leaves".split(), 0.7))
    loop_case = verify({"expected": expected, "actual": stutter})
    assert loop_case["verdict"] == "pass", loop_case
    assert loop_case["extra"] == 0 and loop_case["loopedWords"] == 4, loop_case
    # A loop the edit never placed at all still collapses to one word,
    # which the extras bar (5%, one word on this stream) forgives.
    invented = expected + words("thank thank thank thank".split(), 5.0)
    invented_case = verify({"expected": expected, "actual": invented})
    assert invented_case["verdict"] == "pass", invented_case
    assert invented_case["loopedWords"] == 3 and invented_case["extra"] == 1, invented_case
    # A seam that duplicates a phrase ONCE is a real render defect: no
    # collapse, the extras count, the verdict says revise.
    duplicated = (words("the ocean keeps".split(), 0.0)
                  + words("the salt the salt".split(), 0.3)
                  + words("when the water leaves".split(), 0.6))
    seam_case = verify({"expected": expected, "actual": duplicated})
    assert seam_case["verdict"] == "revise", seam_case
    assert seam_case["loopedWords"] == 0, seam_case
    assert any("duplicated" in p for p in seam_case["problems"]), seam_case["problems"]
    out["verify-loops"] = "ok"

    # The model+lexicon merge is pure arithmetic and must stay honest about
    # weights: the model is the read, the lexicon the marginal signal.
    merged = _merge_scores({"joy": 1.0}, {"sadness": 1.0})
    assert abs(merged["joy"] - 0.75) < 1e-9 and abs(merged["sadness"] - 0.25) < 1e-9, merged
    out["merge"] = "ok"

    # The hosted model emits eleven labels; the edit speaks seven. The fold
    # is a mapping, not a guess: contempt rides disgust, frustration rides
    # anger, gratitude and love ride joy - and love plus joy (the multi-label
    # case, where scores need not sum to 1) ADDS, so a tender line reads
    # more joyful than a merely happy one, which it is.
    assert DEFAULT_MODEL == "tabularisai/multilingual-emotion-classification"
    assert set(MODEL_LABELS) == set(MODEL_LABEL_MAP)
    assert set(MODEL_LABEL_MAP.values()) <= set(EMOTIONS)
    folded = _fold_model_scores([
        {"label": "joy", "score": 0.6},
        {"label": "love", "score": 0.4},
        {"label": "contempt", "score": 0.2},
        {"label": "anger", "score": 0.1},
    ])
    assert abs(folded["joy"] - 1.0) < 1e-9, folded
    assert abs(folded["disgust"] - 0.2) < 1e-9 and abs(folded["anger"] - 0.1) < 1e-9, folded
    assert folded["neutral"] == 0.0 and folded["surprise"] == 0.0, folded
    # A flat single-dict answer (one line, some deployments) folds too.
    flat = _fold_model_scores({"label": "sadness", "score": 0.9})
    assert abs(flat["sadness"] - 0.9) < 1e-9, flat
    # Labels the map does not know are ignored, never fatal.
    unknown = _fold_model_scores([{"label": "LABEL_7", "score": 1.0}])
    assert all(value == 0.0 for value in unknown.values()), unknown
    out["fold"] = "ok"

    # The multilingual honesty: an English script is fine for the lexicon,
    # Bengali is not - the note must say so rather than answering neutral.
    assert _latin_share(["The rain dissolves the rock."]) > 0.9
    assert _latin_share(["তুমি কোথায় যাচ্ছ আজ রাতে?"]) < 0.1
    assert _latin_share(["¡Qué alegría verles, señoras y señores!"]) < 0.9
    report = extract({"script": "তোমার জন্য ভালোবাসা। আজ খুব খুশি লাগছে।"})
    assert report["engine"] == "lexicon" and "multilingual" in report["note"], report["note"]
    assert report["lines"][0]["emotion"] == "neutral", report["lines"][0]
    out["multilingual"] = "ok"

    # The engine switch: the model is the read, and a run that armed one is
    # never quietly answered by the stem lexicon instead. Deterministic and
    # offline - the refusal path is what runs, because the endpoint below is
    # a closed port on loopback and the rest is arithmetic on the fold.
    assert abs(_chat_row_scores({"emotion": "fear", "intensity": 0.8,
                                 "second": "sadness", "secondIntensity": 0.5})["sadness"]
               - 0.1) < 1e-9
    assert _merge_scores({"joy": 1.0}, {"sadness": 1.0}, 1.0)["sadness"] == 0.0
    try:
        _chat_row_scores({"emotion": "warm", "intensity": 0.5})
        raise AssertionError("a label outside the seven was accepted")
    except RuntimeError as exc:
        assert "not one of the seven" in str(exc), str(exc)
    saved = {name: os.environ.get(name) for name in CHAT_ENV}
    for name in CHAT_ENV:
        os.environ.pop(name, None)
    try:
        refused = extract({"script": "The room was silent.", "require": "model"})
        assert refused.get("ok") is False, refused
        assert "lexicon was refused" in refused["error"], refused["error"]
        os.environ.update({"FUNCUT_LLM_BASE_URL": "http://127.0.0.1:9/v1",
                           "FUNCUT_LLM_API_KEY": "k", "FUNCUT_LLM_MODEL": "m"})
        assert _chat_config({}) == ("http://127.0.0.1:9/v1", "k", "m"), _chat_config({})
        # Armed but unreachable: refuse, never swap the engine silently.
        armed = extract({"script": "The room was silent."})
        assert armed.get("ok") is False, armed
        # Two of the three exports are not a layer, exactly as llm.rs reads it.
        os.environ.pop("FUNCUT_LLM_MODEL")
        assert _chat_config({}) is None, _chat_config({})
    finally:
        for name, value in saved.items():
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value
    out["engine_switch"] = "ok"

    out["selftest"] = True
    return out


# ---------------------------------------------------------------------------
# CLI: the same --spec contract as sense.py.
# ---------------------------------------------------------------------------

def main():
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("cmd", choices=["extract", "brand", "gate", "verify", "selftest", "template"])
    parser.add_argument("--spec", default="{}")
    args = parser.parse_args()
    try:
        raw = sys.stdin.read() if args.spec == "-" else args.spec
        spec = json.loads(raw)
        if not isinstance(spec, dict):
            raise ValueError("spec must be a JSON object")
        if args.cmd == "extract":
            out = extract(spec)
        elif args.cmd == "brand":
            if spec.get("action") == "template" or spec.get("template"):
                out = brand_template()
            else:
                out = brand_apply(spec.get("brand") or spec, spec.get("lines") or [])
        elif args.cmd == "gate":
            out = gate(spec)
        elif args.cmd == "verify":
            out = verify(spec)
        elif args.cmd == "template":
            out = brand_template()
        else:
            out = selftest()
    except Exception as exc:
        out = {"ok": False, "error": f"{type(exc).__name__}: {exc}"}
    print(json.dumps(out, ensure_ascii=False, separators=(",", ":")), flush=True)


if __name__ == "__main__":
    main()
