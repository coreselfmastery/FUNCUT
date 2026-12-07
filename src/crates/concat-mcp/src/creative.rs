//! The Creative Cut: per-sentence visual treatments an author - or any
//! AI agent acting for one - writes into the project's creative brief,
//! read by the fixed spine and spent by the stages that already bake
//! the same cards.
//!
//! The contract is a `director` object in `creative-brief.json`:
//!
//! ```json
//! {
//!   "director": {
//!     "treatments": [
//!       { "start": 12.0, "end": 15.5, "kind": "stat",
//!         "words": "$10 billion", "note": "the loss must count" },
//!       { "start": 31.0, "end": 34.0, "kind": "broll",
//!         "query": "cargo ship storm aerial" }
//!     ]
//!   }
//! }
//! ```
//!
//! Every field is optional except the span and the kind. `words`
//! overrides what the card says (the sentence's own words are the
//! fallback); `query` overrides what the stock shelf is shopped with
//! for the span; `note` rides the receipt so the run can account for
//! the choice. The kinds are the engine's own card vocabulary - the
//! same thirty-four presets the measured read already spends - so a
//! treatment never invents a graphic the oven cannot bake.
//!
//! A treatment with a span or a kind the schema does not accept is
//! dropped, never a failure: the run the brief came from still runs,
//! exactly as it always did, and the receipt names nothing it did not
//! place. That is the whole risk model - the director's word can add
//! a card or steer a shopping trip, and it can never break an edit.
//!
//! The kinds also name the retention editor's interrupt moves - a
//! `punch`, a `ramp`, a `sticker`, an `accent` - which the revise
//! stage spends as pattern interrupts rather than cards: they carry
//! no comp of their own, and a treatment of one of those kinds is
//! the author's own interrupt, placed on the span it names and
//! walking the same no-repeat rule the rotation walks.

use serde_json::Value;

/// One sentence-level treatment, as the brief wrote it.
#[derive(Debug, Clone, PartialEq)]
pub struct Treatment {
    /// Where the sentence opens, in the narration take's own seconds.
    pub start: f64,
    /// Where it ends, in the same clock.
    pub end: f64,
    /// The card the sentence earns, when it earns one.
    pub kind: TreatmentKind,
    /// The words the card carries, when the author wrote their own.
    pub words: Option<String>,
    /// The stock query the span shops with, when the author wrote one.
    pub query: Option<String>,
    /// The author's own reason, carried to the receipt unchanged.
    pub note: Option<String>,
}

/// The card vocabulary a treatment can name: the presets the engine
/// ships, in the words a script doctor would use, each mapped to the
/// comp the measured read already bakes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreatmentKind {
    /// A three-number proof panel: `funcut.stats.triptych`.
    Stat,
    /// A counting ticker for the money and the percents: `funcut.ticker.count`.
    Count,
    /// A bar chart for the quantities: `funcut.chart.bars`.
    Chart,
    /// A place drawn as geography: `funcut.map.pin-route`.
    Map,
    /// A date on a line: `funcut.timeline.horizontal`.
    Timeline,
    /// The native 3D showcase: `funcut.scene3d.showcase`.
    Scene3D,
    /// A pulled quote: `funcut.quote.pull`.
    Quote,
    /// A numbered chapter card: `funcut.chapter.numbered`.
    Chapter,
    /// A chapter chip, the quiet label: `funcut.chapter.chip`.
    Chip,
    /// The wordmark sting: `funcut.sting.wordmark`.
    Sting,
    /// The subscribe call: `funcut.cta.subscribe`.
    Cta,
    /// The kinetic question card: `funcut.caption.kinetic`.
    Question,
    /// The glass lower third: `funcut.lower-third.glass`.
    LowerThird,
    /// The minimal lower third: `funcut.lower-third.minimal`.
    Minimal,
    /// The headline flash: `funcut.news.headline-flash`.
    Headline,
    /// The split comparison: `funcut.compare.split`.
    Compare,
    /// The leaderboard race: `funcut.leaderboard.bar-race`.
    Leaderboard,
    /// A device mockup: `funcut.device.phone`.
    Device,
    /// The terminal: `funcut.code.terminal`.
    Terminal,
    /// No card: the span only steers the stock query.
    Broll,
    /// A push-in on the picture covering the span: the `.18`
    /// visual-change law's own move, as one interrupt the retention
    /// editor's rotation can spend on a measured gap.
    Punch,
    /// A speed key that bends time inside the clip's own span: the
    /// engine's own speed-curve op, as one interrupt.
    Ramp,
    /// One emoji sticker over the picture: a glyph drawn as a clip
    /// with no media behind it, as one interrupt.
    Sticker,
    /// An accent sound at the span, replayed from the accents the
    /// run's own shelf already placed, as one interrupt.
    Accent,
}

impl TreatmentKind {
    /// The Chromium preset the kind bakes, `None` for the kinds that
    /// carry no card of their own.
    pub fn preset(self) -> Option<&'static str> {
        Some(match self {
            Self::Stat => "funcut.stats.triptych",
            Self::Count => "funcut.ticker.count",
            Self::Chart => "funcut.chart.bars",
            Self::Map => "funcut.map.pin-route",
            Self::Timeline => "funcut.timeline.horizontal",
            Self::Scene3D => "funcut.scene3d.showcase",
            Self::Quote => "funcut.quote.pull",
            Self::Chapter => "funcut.chapter.numbered",
            Self::Chip => "funcut.chapter.chip",
            Self::Sting => "funcut.sting.wordmark",
            Self::Cta => "funcut.cta.subscribe",
            Self::Question => "funcut.caption.kinetic",
            Self::LowerThird => "funcut.lower-third.glass",
            Self::Minimal => "funcut.lower-third.minimal",
            Self::Headline => "funcut.news.headline-flash",
            Self::Compare => "funcut.compare.split",
            Self::Leaderboard => "funcut.leaderboard.bar-race",
            Self::Device => "funcut.device.phone",
            Self::Terminal => "funcut.code.terminal",
            // The interrupt kinds carry no card of their own: they are
            // the revise stage's moves, spent on a measured gap, not
            // comps the motion stage bakes.
            Self::Broll | Self::Punch | Self::Ramp | Self::Sticker | Self::Accent => return None,
        })
    }

    /// Whether the kind is one of the retention editor's interrupt
    /// kinds: a move the revise stage's rotation spends on a measured
    /// gap, rather than a card the motion stage bakes. A treatment of
    /// one of these kinds never reaches the motion stage - the revise
    /// stage spends it where the brief named it, as the author's own
    /// interrupt.
    pub fn is_interrupt(self) -> bool {
        matches!(
            self,
            Self::Punch | Self::Ramp | Self::Sticker | Self::Accent
        )
    }

    /// The kind a brief's own word names. Unknown words are `None`, and
    /// a `None` kind is the row the parser drops - a treatment that
    /// names a graphic the engine does not ship is a spelling mistake,
    /// not a run-stopping event.
    fn of(word: &str) -> Option<Self> {
        Some(match word.trim().to_ascii_lowercase().as_str() {
            "stat" | "stats" | "triptych" => Self::Stat,
            // The intelligence layer writes "counter" for the ticker; a
            // word it was told to use must reach the preset it means.
            "count" | "ticker" | "counter" => Self::Count,
            "chart" | "bars" | "graph" => Self::Chart,
            "map" | "pin-route" => Self::Map,
            "timeline" | "date" => Self::Timeline,
            "scene3d" | "3d" | "showcase" => Self::Scene3D,
            "quote" | "pull-quote" => Self::Quote,
            // "steps" and "agenda" are the layer's words for the same
            // numbered card: the argument as an ordered list.
            "chapter" | "numbered" | "steps" | "agenda" | "explainer" | "list" => Self::Chapter,
            "chip" | "label" => Self::Chip,
            "sting" | "wordmark" => Self::Sting,
            "cta" | "subscribe" => Self::Cta,
            "question" | "kinetic" => Self::Question,
            "lower-third" | "glass" => Self::LowerThird,
            "minimal" => Self::Minimal,
            "headline" | "flash" | "news" => Self::Headline,
            "compare" | "split" | "versus" | "vs" => Self::Compare,
            "leaderboard" | "bar-race" => Self::Leaderboard,
            "device" | "phone" | "mockup" => Self::Device,
            "terminal" | "code" => Self::Terminal,
            "broll" | "b-roll" | "footage" | "none" => Self::Broll,
            // The retention editor's interrupt kinds, in the words a
            // script doctor writes for a span that must not sit still.
            "punch" | "punch-in" | "push-in" => Self::Punch,
            "ramp" | "speed-ramp" | "speed" => Self::Ramp,
            "sticker" | "emoji" => Self::Sticker,
            "accent" | "sound-accent" | "sfx" => Self::Accent,
            _ => return None,
        })
    }
}

/// The treatments the brief carried, in the order the brief wrote them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DirectorNotes {
    /// The treatments in the brief's own order, validated and
    /// de-duplicated: first-play wins a span heard twice.
    pub treatments: Vec<Treatment>,
}

/// How many treatments one run will honour: a twenty-minute script
/// carries two hundred sentences, and the spacing floor already refuses
/// a pile - the cap is the defence in depth against a prompt that
/// treats every line as a showcase.
pub const MOST_TREATMENTS: usize = 64;

/// The longest span a treatment may cover: a treatment holding a whole
/// act is a chapter wearing a sentence's clothes.
const LONGEST_SPAN: f64 = 30.0;

/// The bound on every free-text field, so a card can never be asked to
/// carry an essay and a query never a paragraph.
const WORDS_BUDGET: usize = 90;
const QUERY_BUDGET: usize = 120;
const NOTE_BUDGET: usize = 240;

impl DirectorNotes {
    /// The notes a brief carries, or the empty set. The `director`
    /// object is read exactly where the spine reads every other brief
    /// field, so a brief that never heard of treatments runs the edit
    /// it always ran.
    pub fn from_brief(brief: &Value) -> Self {
        let rows = brief
            .pointer("/director/treatments")
            .and_then(Value::as_array);
        let Some(rows) = rows else {
            return Self::default();
        };
        let mut treatments = Vec::new();
        for row in rows {
            let Some(treatment) = treatment_of(row) else {
                continue;
            };
            // A span a second from an earlier treatment's own start is
            // the same sentence heard twice: the first word wins, the
            // way the measured read's own cards keep first-play order.
            if treatments
                .iter()
                .any(|known: &Treatment| (known.start - treatment.start).abs() < 1.0)
            {
                continue;
            }
            treatments.push(treatment);
            if treatments.len() >= MOST_TREATMENTS {
                break;
            }
        }
        Self { treatments }
    }

    /// Whether the notes are silent: a run with no treatments must be
    /// the run it always was, byte for byte.
    pub fn is_empty(&self) -> bool {
        self.treatments.is_empty()
    }

    /// The stock query a span shops with, when a treatment wrote one:
    /// the director's shopping list, spent on the slots the planner
    /// already timed. The nearest treatment whose span overlaps the
    /// slot wins, so a slot straddling two sentences shops with the one
    /// it spends more of its span inside.
    pub fn query_for(&self, start: f64, end: f64) -> Option<&str> {
        let mut best: Option<(f64, &str)> = None;
        for treatment in &self.treatments {
            let Some(query) = treatment.query.as_deref() else {
                continue;
            };
            let overlap = treatment.end.min(end) - treatment.start.max(start);
            if overlap <= 0.0 {
                continue;
            }
            if best.is_none_or(|(known, _)| overlap > known) {
                best = Some((overlap, query));
            }
        }
        best.map(|(_, query)| query)
    }

    /// The treatments whose spans overlap a window, in the brief's own
    /// order: the cards the motion stage considers for the lines it
    /// read. A window that names no treatment keeps the cards the
    /// measured read earned on its own.
    pub fn between(&self, start: f64, end: f64) -> impl Iterator<Item = &Treatment> {
        self.treatments
            .iter()
            .filter(move |treatment| treatment.end > start && treatment.start < end)
    }
}

/// One row of the brief, read with the whole risk model in one place:
/// a span that does not open before it closes, a kind the engine does
/// not ship, a field longer than its budget - each drops its row and
/// nothing else.
fn treatment_of(row: &Value) -> Option<Treatment> {
    let start = row["start"].as_f64().or_else(|| row["at"].as_f64())?;
    // A span with no end is the sentence's own: hold a card-worthy
    // three seconds, the floor the measured cards hold.
    let end = row["end"].as_f64().unwrap_or(start + 3.0);
    if !(0.0..=86_400.0).contains(&start) || end <= start || end - start > LONGEST_SPAN {
        return None;
    }
    let kind_word = row["kind"].as_str()?;
    let kind = TreatmentKind::of(kind_word)?;
    let words = bounded(row["words"].as_str(), WORDS_BUDGET);
    let query = bounded(row["query"].as_str(), QUERY_BUDGET);
    let note = bounded(row["note"].as_str(), NOTE_BUDGET);
    if kind == TreatmentKind::Broll && query.is_none() {
        // A `broll` treatment that names no query is a row with
        // nothing to spend: the planner's own query already shops the
        // span better than a blank.
        return None;
    }
    Some(Treatment {
        start,
        end,
        kind,
        words,
        query,
        note,
    })
}

/// A free-text field, trimmed and bounded: a field longer than its
/// budget is a prompt that wandered, and the card keeps the front of
/// it rather than refusing the whole treatment.
fn bounded(text: Option<&str>, budget: usize) -> Option<String> {
    let text = text?.trim();
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(budget).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_brief_that_never_heard_of_treatments_is_silent() {
        let notes = DirectorNotes::from_brief(&json!({
            "audience": "curious commuters",
            "thesis": "the grid was one decision away from dark"
        }));
        assert!(notes.is_empty());
        assert!(notes.query_for(0.0, 60.0).is_none());
    }

    #[test]
    fn the_interrupt_kinds_answer_a_script_doctors_own_words() {
        for (word, kind) in [
            ("punch", TreatmentKind::Punch),
            ("punch-in", TreatmentKind::Punch),
            ("push-in", TreatmentKind::Punch),
            ("ramp", TreatmentKind::Ramp),
            ("speed-ramp", TreatmentKind::Ramp),
            ("speed", TreatmentKind::Ramp),
            ("sticker", TreatmentKind::Sticker),
            ("emoji", TreatmentKind::Sticker),
            ("accent", TreatmentKind::Accent),
            ("sound-accent", TreatmentKind::Accent),
            ("sfx", TreatmentKind::Accent),
        ] {
            assert_eq!(
                TreatmentKind::of(word),
                Some(kind),
                "the word {word} must name {kind:?}"
            );
        }
        for kind in [
            TreatmentKind::Punch,
            TreatmentKind::Ramp,
            TreatmentKind::Sticker,
            TreatmentKind::Accent,
        ] {
            assert!(
                kind.is_interrupt(),
                "{kind:?} is the retention editor's move"
            );
        }
        for kind in [
            TreatmentKind::Stat,
            TreatmentKind::Chip,
            TreatmentKind::Broll,
        ] {
            assert!(!kind.is_interrupt(), "{kind:?} is not an interrupt");
        }
    }

    #[test]
    fn an_interrupt_kind_names_no_card_and_bothers_no_bake() {
        for kind in [
            TreatmentKind::Punch,
            TreatmentKind::Ramp,
            TreatmentKind::Sticker,
            TreatmentKind::Accent,
        ] {
            assert_eq!(
                kind.preset(),
                None,
                "an interrupt is the revise stage's own move, not a card the motion stage bakes"
            );
        }
        // A sticker row round-trips with its own glyph and its own
        // reason, the same shape every other row keeps.
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 20.0, "end": 24.0, "kind": "sticker", "words": "🔥",
                  "note": "the number lands harder with a flame" },
                { "start": 40.0, "kind": "ramp", "note": "the list must race" }
            ] }
        }));
        assert_eq!(notes.treatments.len(), 2);
        assert_eq!(notes.treatments[0].kind, TreatmentKind::Sticker);
        assert_eq!(notes.treatments[0].words.as_deref(), Some("🔥"));
        assert_eq!(notes.treatments[1].kind, TreatmentKind::Ramp);
        assert_eq!(
            notes.treatments[1].end, 43.0,
            "a span with no end holds the card floor"
        );
    }

    #[test]
    fn a_treatment_round_trips_its_own_fields() {
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 12.0, "end": 15.5, "kind": "stat",
                  "words": "$10 billion", "note": "the loss must count" }
            ] }
        }));
        assert_eq!(notes.treatments.len(), 1);
        let treatment = &notes.treatments[0];
        assert_eq!(treatment.kind, TreatmentKind::Stat);
        assert_eq!(treatment.kind.preset(), Some("funcut.stats.triptych"));
        assert_eq!(treatment.words.as_deref(), Some("$10 billion"));
        assert_eq!(treatment.note.as_deref(), Some("the loss must count"));
    }

    #[test]
    fn the_kind_words_a_script_doctor_writes_all_answer() {
        for (word, kind) in [
            ("stat", TreatmentKind::Stat),
            ("ticker", TreatmentKind::Count),
            ("graph", TreatmentKind::Chart),
            ("pin-route", TreatmentKind::Map),
            ("date", TreatmentKind::Timeline),
            ("3d", TreatmentKind::Scene3D),
            ("pull-quote", TreatmentKind::Quote),
            ("numbered", TreatmentKind::Chapter),
            ("vs", TreatmentKind::Compare),
            ("b-roll", TreatmentKind::Broll),
        ] {
            assert_eq!(
                TreatmentKind::of(word),
                Some(kind),
                "the word {word} must name {kind:?}"
            );
        }
        assert_eq!(TreatmentKind::of("hologram"), None);
    }

    #[test]
    fn every_preset_the_kinds_name_is_one_the_engine_ships() {
        // The vocabulary the measured read spends, from the preset
        // table itself: a treatment can never name a comp the oven
        // cannot bake.
        let shipped = [
            "funcut.stats.triptych",
            "funcut.ticker.count",
            "funcut.chart.bars",
            "funcut.map.pin-route",
            "funcut.timeline.horizontal",
            "funcut.scene3d.showcase",
            "funcut.quote.pull",
            "funcut.chapter.numbered",
            "funcut.chapter.chip",
            "funcut.sting.wordmark",
            "funcut.cta.subscribe",
            "funcut.caption.kinetic",
            "funcut.lower-third.glass",
            "funcut.lower-third.minimal",
            "funcut.news.headline-flash",
            "funcut.compare.split",
            "funcut.leaderboard.bar-race",
            "funcut.device.phone",
            "funcut.code.terminal",
        ];
        for kind in [
            TreatmentKind::Stat,
            TreatmentKind::Count,
            TreatmentKind::Chart,
            TreatmentKind::Map,
            TreatmentKind::Timeline,
            TreatmentKind::Scene3D,
            TreatmentKind::Quote,
            TreatmentKind::Chapter,
            TreatmentKind::Chip,
            TreatmentKind::Sting,
            TreatmentKind::Cta,
            TreatmentKind::Question,
            TreatmentKind::LowerThird,
            TreatmentKind::Minimal,
            TreatmentKind::Headline,
            TreatmentKind::Compare,
            TreatmentKind::Leaderboard,
            TreatmentKind::Device,
            TreatmentKind::Terminal,
        ] {
            let preset = kind.preset().expect("a card kind names a preset");
            assert!(
                shipped.contains(&preset),
                "the preset {preset} is not one the engine ships"
            );
        }
        assert_eq!(TreatmentKind::Broll.preset(), None);
    }

    #[test]
    fn a_row_the_schema_refuses_drops_itself_and_only_itself() {
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 10.0, "kind": "chart" },
                { "start": -1.0, "kind": "chart" },
                { "start": 20.0, "end": 19.0, "kind": "chart" },
                { "start": 30.0, "end": 99.0, "kind": "chart" },
                { "start": 40.0, "kind": "hologram" },
                { "start": 50.0 },
                { "start": 60.0, "kind": "broll" },
                "not even an object"
            ] }
        }));
        assert_eq!(notes.treatments.len(), 1);
        assert_eq!(notes.treatments[0].start, 10.0);
    }

    #[test]
    fn a_broll_treatment_without_a_query_has_nothing_to_spend() {
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 5.0, "kind": "broll" },
                { "start": 8.0, "kind": "broll", "query": "cargo ship storm aerial" }
            ] }
        }));
        assert_eq!(notes.treatments.len(), 1);
        assert_eq!(
            notes.treatments[0].query.as_deref(),
            Some("cargo ship storm aerial")
        );
    }

    #[test]
    fn a_query_is_spent_on_the_span_it_overlaps_most() {
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 0.0, "end": 4.0, "kind": "broll", "query": "calm harbor dawn" },
                { "start": 10.0, "end": 14.0, "kind": "broll", "query": "cargo ship storm" }
            ] }
        }));
        assert_eq!(notes.query_for(1.0, 3.0), Some("calm harbor dawn"));
        assert_eq!(notes.query_for(11.0, 13.0), Some("cargo ship storm"));
        assert_eq!(
            notes.query_for(12.5, 16.0),
            Some("cargo ship storm"),
            "the slot spends more of itself inside the second span"
        );
        assert_eq!(notes.query_for(5.0, 9.0), None, "the gap between spans");
    }

    #[test]
    fn the_treatments_a_window_overlaps_are_the_briefs_own_order() {
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 0.0, "end": 2.0, "kind": "chip" },
                { "start": 10.0, "end": 12.0, "kind": "stat" },
                { "start": 20.0, "end": 22.0, "kind": "quote" }
            ] }
        }));
        let between: Vec<f64> = notes.between(9.0, 21.0).map(|row| row.start).collect();
        assert_eq!(between, vec![10.0, 20.0]);
    }

    #[test]
    fn a_runaway_prompt_is_capped_and_a_wandering_field_is_trimmed() {
        let rows: Vec<Value> = (0..200)
            .map(|index| {
                json!({ "start": index as f64 * 40.0, "end": index as f64 * 40.0 + 2.0,
                        "kind": "chip" })
            })
            .collect();
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": rows }
        }));
        assert_eq!(notes.treatments.len(), MOST_TREATMENTS);

        let long = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 1.0, "kind": "quote",
                  "words": "four ".repeat(60),
                  "note": "why ".repeat(120) }
            ] }
        }));
        let words = long.treatments[0].words.as_deref().unwrap();
        assert_eq!(words.chars().count(), WORDS_BUDGET);
        let note = long.treatments[0].note.as_deref().unwrap();
        assert_eq!(note.chars().count(), NOTE_BUDGET);
    }

    #[test]
    fn a_treatment_a_second_from_an_earlier_one_is_the_same_sentence() {
        let notes = DirectorNotes::from_brief(&json!({
            "director": { "treatments": [
                { "start": 10.0, "end": 13.0, "kind": "stat" },
                { "start": 10.5, "end": 13.5, "kind": "chart" },
                { "start": 14.5, "end": 17.0, "kind": "quote" }
            ] }
        }));
        assert_eq!(
            notes
                .treatments
                .iter()
                .map(|row| (row.start, row.kind))
                .collect::<Vec<_>>(),
            vec![(10.0, TreatmentKind::Stat), (14.5, TreatmentKind::Quote)]
        );
    }
}
