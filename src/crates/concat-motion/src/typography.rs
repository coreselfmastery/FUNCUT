// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Kinetic typography: the headline that ramps, the caption that follows
//! the speech, built as one markup node a comp can place.
//!
//! The engine plays `@keyframes` exactly as written and times an
//! `animation-delay` to the millisecond. What it cannot do is animate
//! **weight**: `font-variation-settings` is not drawn at all (W450 as a
//! base style, E442 inside keyframes) and `font-weight` inside keyframes
//! is E442 too - both measured against the pinned 1.6.0, not read from
//! its manual. So the weight ramp this builder writes is a **static
//! `font-weight` on each staggered unit** - the first light, the last
//! heavy, the units between interpolated - which the engine snaps to the
//! family's own instances and draws (measured: 100 against 900 on a
//! static face is 2.05x the ink). A crescendo across the words, not a
//! refused animation.
//!
//! What a comp author did not have was the *builder* that turns those
//! facts into a node: a headline whose words arrive one after another, a
//! weight ramp from 100 to 900, a caption whose every word lights when
//! it is spoken. Hand-authoring the spans and their delays is exactly
//! the kind of arithmetic a model gets wrong and a human will not do
//! twice.
//!
//! Three more engine facts, measured the same way and built on here: a
//! **`letter-spacing` inside keyframes animates** (a 90 px line's right
//! edge travels 319 px from `0.6 × size` tracking to rest), which the
//! `TrackIn` entrance is; **`background-clip: text` clips into the
//! staggered inline spans** (gold into ink across three spans, drawn),
//! which [`gradient_headline`] paints; and a **`clip-path` in keyframes
//! does not interpolate** - `inset()` is refused outright (E442) and a
//! `polygon()` from-to pair jumps at the delay's end instead of wiping -
//! so there is no wipe entrance here, and a hand author who writes one
//! is told why by the engine itself.
//!
//! Everything here emits CSS the engine can play and the
//! static-transform guard can read: every `translate`/`scale` lives
//! inside a `@keyframes` rule, never as a base style.
//!
//! ```no_run
//! # fn main() {
//! use concat_motion::comp::{Node, TextNode, Word};
//! use concat_motion::typography::{Entrance, Kinetic, Stagger};
//!
//! // A headline: three words, eighty milliseconds apart, the weights
//! // ramping 100 to 900 across them.
//! let kinetic = Kinetic::words()
//!     .delay(0.08)
//!     .entrance(Entrance::BlurIn)
//!     .flexing_weight(100, 900);
//! let style = TextNode { font: "Archivo, Inter".into(), size: 132.0, ..TextNode::default() };
//! let node = concat_motion::typography::headline("Make it move", "headline", &style, &kinetic);
//! assert!(matches!(node.kind, concat_motion::comp::NodeKind::Html { extra: _, .. }));
//!
//! // A caption: the words a recogniser timed, each lit when it is spoken.
//! let words = vec![
//!     Word { text: "Make".into(), start: 0.0, end: Some(0.45), confidence: Some(0.98) },
//!     Word { text: "it".into(), start: 0.45, end: Some(0.85), confidence: Some(0.91) },
//!     Word { text: "move.".into(), start: 0.85, end: None, confidence: None },
//! ];
//! let caption = concat_motion::typography::karaoke(&words, 2.4, "caption", &style, &kinetic);
//! # let _ = caption;
//! # }
//! ```

use serde::{Deserialize, Serialize};

use crate::comp::{HtmlExtra, Length, Node, NodeKind, Stroke, TextNode, Word};
use crate::curve::Curve;
use crate::noise::splitmix;

/// What the stagger walks: whole words, or single characters.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stagger {
    /// One span per word: the headline rhythm everyone reads first.
    Word,
    /// One span per character: typewriters, counters, mechanical reveals.
    Char,
}

/// The order a stagger walks its units in (the audit's M3: the range
/// selector's randomized order, the shuffle-in read).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Order {
    /// Left to right, the reading order.
    #[default]
    Sequential,
    /// A seeded shuffle: the units arrive in an order the line does not
    /// spell - the shuffle-in. The seed is the whole of the randomness:
    /// one seed is one shuffle on every machine, the same house rule the
    /// noise field and the music shelf's decks keep. A word boundary
    /// takes a beat in the reading order and none in the shuffle - there
    /// is no arriving in a gap.
    Random {
        /// The shuffle's whole randomness.
        seed: u64,
    },
}

/// The named entrances, as presets rather than hand-written keyframes:
/// the three every motion designer reaches for first, the two directional
/// sweeps a third or a badge arrives on, the tracking entrance the
/// cinematic titles use, and the three per-glyph entrances a kinetic
/// caption reads as - a turn, a rattle and a gust, each spent on a
/// character stagger so every glyph arrives in its own moment. Every one
/// is drawn by the pinned engine as written - the `letter-spacing` of
/// `TrackIn` included, measured - and the rise and travel are in
/// **pixels** computed from the style's own font size, because the
/// engine's keyframes take `px` and `%` only.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Entrance {
    /// Rises out of a blur: the soft, filmic arrival.
    BlurIn,
    /// Rises from below: the workhorse of titles and captions.
    SlideUp,
    /// Sinks in from above: the mirror of the rise, for lower thirds
    /// and subtitles that belong to the top of the frame.
    SlideDown,
    /// Sweeps in from the left: the third's own direction, for name
    /// cards and chips that arrive with the reading.
    SlideFromLeft,
    /// Sweeps in from the right: the mirror read, for badges and
    /// timestamps pinned to the frame's far edge.
    SlideFromRight,
    /// Lands from a smaller scale: the confident, placed arrival.
    ScaleIn,
    /// Arrives on its tracking: `letter-spacing` animates from wide to
    /// rest while the line fades up - the cinematic title entrance. The
    /// one entrance that animates a property besides transform and
    /// opacity, because the pinned engine animates `letter-spacing` in
    /// keyframes (measured: a 90 px line's right edge travels 319 px
    /// from `0.6 × size` tracking to its rest).
    TrackIn,
    /// Turns in from the side: `rotate` from -90deg with a small scale
    /// under it - the per-glyph entrance a kinetic caption reads as, each
    /// glyph quarter-turning into its place in its own moment. The
    /// `rotate` is the individual transform property of the family
    /// `translate` and `scale` already ride here, animated only inside
    /// `@keyframes` as every transform this module writes is.
    RotateIn,
    /// Jitters in: a shake that settles - interior keyframe stops
    /// wobbling sideways, each wobble smaller than the last, the
    /// amplitude in pixels from the style's own font size. The one
    /// entrance with interior stops, because a shake is not a from and a
    /// to; the per-glyph read of it is a caption that rattles in.
    JitterIn,
    /// Blown in by a gust: oversized and out of focus, the scale from
    /// 2.4 resolving to rest as the blur clears - the per-glyph entrance
    /// that reads as wind through the line.
    BlowIn,
}

/// A weight ramp across the stagger: the first unit at `from`, the last
/// at `to`, the units between interpolated. Written as a static
/// `font-weight` on each unit, because Geneva 1.6.0 cannot animate
/// weight at all - `font-variation-settings` is not drawn (W450) and
/// `font-weight` in a keyframe is refused (E442) - while a static
/// `font-weight` is snapped to the family's own instances and drawn: a
/// real crescendo across the words, not an animation the engine rejects
/// after the comp looked valid.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct WeightFlex {
    /// The weight it ramps from, 100 to 900.
    pub from: u32,
    /// The weight it ramps to, 100 to 900.
    pub to: u32,
}

/// How a piece of kinetic type is built.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Kinetic {
    /// What the stagger walks.
    pub stagger: Stagger,
    /// The delay between one unit and the next, in seconds.
    pub delay: f64,
    /// The order the stagger walks its units in: reading order, or a
    /// seeded shuffle.
    pub order: Order,
    /// The named entrance every unit plays.
    pub entrance: Entrance,
    /// How long the entrance takes, in seconds.
    pub seconds: f64,
    /// How the entrance travels.
    pub curve: Curve,
    /// The weight ramp across the stagger's units, when there is one:
    /// the first unit at `from`, the last at `to`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<WeightFlex>,
}

impl Default for Kinetic {
    fn default() -> Self {
        Kinetic {
            stagger: Stagger::Word,
            delay: 0.08,
            order: Order::Sequential,
            entrance: Entrance::SlideUp,
            seconds: 0.5,
            curve: Curve::EMPHASIS,
            weight: None,
        }
    }
}

impl Kinetic {
    /// The library's word-staggered default: 80 ms apart, sliding up on
    /// the settle curve.
    pub fn words() -> Kinetic {
        Kinetic::default()
    }

    /// Character-staggered, for typewriters and mechanical reveals.
    pub fn chars() -> Kinetic {
        Kinetic {
            stagger: Stagger::Char,
            delay: 0.045,
            ..Kinetic::default()
        }
    }

    /// A typewriter: character by character, each held and jumped by
    /// `steps(8)` - the reveal arriving in clacks rather than a slide.
    /// This is the easing library's `Curve::TYPEWRITER` spent where it
    /// was born to be.
    pub fn typewriter() -> Kinetic {
        Kinetic {
            stagger: Stagger::Char,
            delay: 0.045,
            seconds: 0.4,
            curve: Curve::TYPEWRITER,
            ..Kinetic::default()
        }
    }

    /// The library's per-glyph animator: character by character, 35 ms
    /// apart, each glyph quarter-turning in from the side on the settle
    /// curve - the AE text-animator read, the MrBeast-style caption the
    /// audit's M3 named the backbone of kinetic typography. Chain
    /// [`Kinetic::shuffled`] onto it for the shuffle-in.
    pub fn glyphs() -> Kinetic {
        Kinetic {
            stagger: Stagger::Char,
            delay: 0.035,
            entrance: Entrance::RotateIn,
            seconds: 0.5,
            ..Kinetic::default()
        }
    }

    /// A paragraph's line rhythm: 180 ms between one line and the next,
    /// each rising on the settle curve - the editorial reveal a title
    /// sequence is. The stagger's own `Stagger` is not walked by
    /// [`paragraph`], which reveals whole lines; the delay and the
    /// entrance are what it reads.
    pub fn lines() -> Kinetic {
        Kinetic {
            delay: 0.18,
            seconds: 0.6,
            ..Kinetic::default()
        }
    }

    /// Set the delay between units.
    pub fn delay(mut self, seconds: f64) -> Kinetic {
        self.delay = seconds.max(0.0);
        self
    }

    /// Set the named entrance.
    pub fn entrance(mut self, entrance: Entrance) -> Kinetic {
        self.entrance = entrance;
        self
    }

    /// Set how the entrance travels.
    pub fn curved(mut self, curve: Curve) -> Kinetic {
        self.curve = curve;
        self
    }

    /// Walk the units in a seeded shuffle instead of reading order: the
    /// shuffle-in read, where the words (or the glyphs) arrive in an
    /// order the line does not spell - the randomized range selector the
    /// audit's M3 found missing.
    pub fn shuffled(mut self, seed: u64) -> Kinetic {
        self.order = Order::Random { seed };
        self
    }

    /// Ramp the units' weights from `from` to `to` across the line: the
    /// first unit light, the last heavy - static `font-weight` values the
    /// engine draws, because Geneva 1.6.0 cannot animate weight at all.
    pub fn flexing_weight(mut self, from: u32, to: u32) -> Kinetic {
        self.weight = Some(WeightFlex {
            from: from.clamp(100, 900),
            to: to.clamp(100, 900),
        });
        self
    }
}

/// A headline as one markup node: the units staggered `kinetic.delay`
/// apart on `kinetic.entrance`, the line's weights ramping from `from`
/// to `to` across its units when [`Kinetic::flexing_weight`] set one.
///
/// The node's box is content-sized; place it with its
/// [`crate::comp::Transform`] the way any text node is placed.
pub fn headline(id: &str, text: &str, style: &TextNode, kinetic: &Kinetic) -> Node {
    let units = units_of(text, kinetic.stagger);
    let spans = staggered_spans(&units, kinetic, "kt-in");
    let markup = format!("<div class=\"kt\">{}</div>", spans);
    let css = stylesheet(style) + &entrance_keyframes(kinetic, style);
    html_node(id, &markup, &css)
}

/// A word-synced caption as one markup node: every word a span whose one
/// animation appears it, holds it lit while it is spoken, and settles it
/// back - the karaoke pattern, timed from the recogniser's own word
/// times instead of an author's guess.
///
/// `span` is how long the caption node runs, which is what an open-ended
/// last word (`end: None`) is closed at.
pub fn karaoke(words: &[Word], span: f64, id: &str, style: &TextNode, kinetic: &Kinetic) -> Node {
    let mut spans = String::new();
    for (index, word) in words.iter().enumerate() {
        // An open-ended word holds until the caption's own end, the same
        // rule the timeline's text source applies.
        let end = word.end.unwrap_or(span.max(word.start + 0.1));
        let spoken = (end - word.start).max(0.05);
        // The word arrives at its spoken moment, lit, and holds the lit
        // colour for most of its own length - the karaoke highlight is a
        // colour trip inside the one animation, not an effect stacked on
        // top of the entrance. Its weight rides the ramp statically when
        // there is one: the engine cannot animate a weight (E442), and a
        // static one it draws.
        let weight = unit_weight(kinetic, index, words.len())
            .map(|weight| format!("; font-weight: {weight}"))
            .unwrap_or_default();
        // The recogniser's confidence rides the span as a data attribute:
        // it does not change the drawing, but it survives into the comp
        // document, so an uncertain word can still be found after the
        // captions are baked, placed and reopened.
        let confidence = word
            .confidence
            .filter(|value| value.is_finite())
            .map(|value| format!(" data-confidence=\"{:.3}\"", value.clamp(0.0, 1.0)))
            .unwrap_or_default();
        spans.push_str(&format!(
            "<span{} style=\"animation: kk-word {:.3}s {} {:.3}s both{}\">{}</span>",
            confidence,
            spoken,
            kinetic.curve.css(),
            word.start.max(0.0),
            weight,
            escape(&word.text)
        ));
    }
    let markup = format!("<div class=\"kt kk\">{}</div>", spans);
    let css = stylesheet(style) + &karaoke_keyframes(style) + &entrance_keyframes(kinetic, style);
    html_node(id, &markup, &css)
}

/// A multi-line paragraph as one markup node: one `<div>` per line, each
/// carrying its own inline `animation` staggered `kinetic.delay` apart -
/// the editorial title sequence, lines rising one after another. A word
/// stagger animates *units of a line*; this animates *lines*, which is
/// what a manifesto, an oath or a three-beat argument is.
///
/// The weight ramp rides the lines statically when one is set - the
/// first line at `from`, the last at `to`, the same crescendo the word
/// stagger gives a headline. An empty line draws nothing and takes no
/// beat in the rhythm: a paragraph's shape is its words.
pub fn paragraph(id: &str, lines: &[&str], style: &TextNode, kinetic: &Kinetic) -> Node {
    // An empty line draws nothing and takes no beat: neither the delay
    // rhythm nor the weight ramp counts it, or the reveal after a
    // stanza break would wait on a line that is not there.
    let kept: Vec<&str> = lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect();
    let total = kept.len();
    // A paragraph's lines can shuffle in too: the same order the word
    // stagger's units walk, spent on the lines a manifesto counts.
    let beats = shuffled_beats(kinetic, total);
    let mut divs = String::new();
    for (index, line) in kept.iter().enumerate() {
        let weight = unit_weight(kinetic, index, total)
            .map(|weight| format!("; font-weight: {weight}"))
            .unwrap_or_default();
        let beat = match kinetic.order {
            Order::Sequential => index,
            Order::Random { .. } => beats[index],
        };
        divs.push_str(&format!(
            "<div style=\"animation: kt-in {:.3}s {} {:.3}s both{}\">{}</div>",
            kinetic.seconds,
            kinetic.curve.css(),
            beat as f64 * kinetic.delay,
            weight,
            escape(line)
        ));
    }
    let markup = format!("<div class=\"kt kt-block\">{}</div>", divs);
    // The block override: lines stack, the flex row a word stagger walks
    // would lay them side by side.
    let css = format!(
        ".kt-block {{ flex-direction: column; align-items: flex-start; }}\n{}{}",
        stylesheet(style),
        entrance_keyframes(kinetic, style)
    );
    html_node(id, &markup, &css)
}

/// A headline whose ink is a gradient: the glyphs painted with a
/// `linear-gradient` and `background-clip: text`, the fill itself
/// transparent - the shimmering title treatment a designer writes by
/// hand and a model gets wrong in the cascade order. The stagger walks
/// the words exactly as [`headline`] walks them; the clip carries into
/// the inline spans (measured against the pinned 1.6.0: gold at both
/// ends and ink in the middle, drawn across three staggered spans).
///
/// `from` and `to` are CSS colours - `#d9a441` and `#f4f1ea` say the
/// library's own accent-into-ink.
pub fn gradient_headline(
    id: &str,
    text: &str,
    style: &TextNode,
    kinetic: &Kinetic,
    from: &str,
    to: &str,
) -> Node {
    let units = units_of(text, kinetic.stagger);
    let spans = staggered_spans(&units, kinetic, "kt-in");
    let markup = format!("<div class=\"kt\">{}</div>", spans);
    // After `stylesheet`, so the transparent fill wins the cascade: the
    // ink is the gradient behind the clipped glyphs, not the style's
    // own solid colour.
    let css = format!(
        "{}.kt {{ background: linear-gradient(96deg, {from}, {to}); background-clip: text; color: rgba(0,0,0,0); }}\n{}",
        stylesheet(style),
        entrance_keyframes(kinetic, style)
    );
    html_node(id, &markup, &css)
}

// ------------------------------------------------------- the span markup

/// One inline span of a text node's words: what the markup in
/// [`TextNode::text`] says about a run of characters, as the native
/// path reads it.
///
/// The markup is deliberately tiny - `<b>`, `<i>`, and
/// `<span color="#..." scale="1.2" bg="#...">` - because the field it
/// lives in is a plain string a transcript or an agent writes, not an
/// HTML sidecar. Anything the parser does not recognise is left as
/// literal text: a half-written tag renders as the characters it is,
/// never as a hole.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Span {
    /// The first character of the run, in the *plain* text.
    pub start: usize,
    /// One past the last character of the run.
    pub end: usize,
    /// Overrides the base colour when set.
    pub color: Option<crate::comp::Rgba>,
    /// Overrides the base weight when set.
    pub weight: Option<u32>,
    /// Sets italic for the run.
    pub italic: Option<bool>,
    /// Scales the run's glyphs.
    pub scale: Option<f64>,
    /// A plate behind the run's own glyphs.
    pub background: Option<crate::comp::Rgba>,
}

/// Reads the inline span markup out of a text node's words: the plain
/// text the renderer draws, and the spans that style its runs. Nesting
/// is not carried - a `<b>` inside a `<span>` keeps the span's own
/// answers only, because the field is a caption's, not a document's.
pub fn parse_spans(text: &str) -> (String, Vec<Span>) {
    let mut plain = String::with_capacity(text.len());
    let mut spans: Vec<Span> = Vec::new();
    let mut open: Vec<Span> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let (before, after) = rest.split_at(at);
        // The characters before the tag belong to every open span.
        plain.push_str(before);
        rest = after;
        // A closing tag pops the innermost open span of its kind.
        if let Some(name) = rest.strip_prefix("</") {
            let close = name.find('>').unwrap_or(name.len());
            let tag = &name[..close];
            if matches!(tag, "b" | "i" | "span") {
                if let Some(mut span) = open.pop() {
                    span.end = plain.chars().count();
                    // A tag that opened and closed around nothing is
                    // nothing: an empty run styles no characters.
                    if span.end > span.start {
                        spans.push(span);
                    }
                }
                // Past the whole "</tag>", brackets and '>' both - or to
                // the end when the '>' never came.
                let eaten = 2 + close + 1;
                rest = rest.get(eaten..).unwrap_or("");
                continue;
            }
        }
        // An opening tag reads its attributes; anything malformed is
        // literal text, which the fall-through below keeps. The tag may
        // not carry a second '<' or a line break - that is markup a
        // caption never means.
        let close = match rest.find('>') {
            Some(at) if !rest[..at].contains('\n') && !rest[1..at].contains('<') => at,
            _ => {
                plain.push('<');
                rest = &rest[1..];
                continue;
            }
        };
        let inner = &rest[1..close];
        rest = &rest[close + 1..];
        let (name, attrs) = match inner.split_once(' ') {
            Some((name, attrs)) => (name, attrs),
            None => (inner, ""),
        };
        let mut span = Span {
            start: plain.chars().count(),
            ..Span::default()
        };
        match name {
            "b" => span.weight = Some(800),
            "i" => span.italic = Some(true),
            "span" => {
                for pair in attrs.split_whitespace() {
                    let Some((key, value)) = pair.split_once('=') else {
                        continue;
                    };
                    let value = value.trim_matches('"').trim_matches('\'');
                    match key {
                        "color" => span.color = Some(crate::comp::Rgba::hex(value)),
                        "scale" => {
                            span.scale = value.parse::<f64>().ok().filter(|v| *v > 0.0);
                        }
                        "bg" => span.background = Some(crate::comp::Rgba::hex(value)),
                        "weight" => {
                            span.weight = value
                                .parse::<u32>()
                                .ok()
                                .map(|weight| weight.clamp(100, 900));
                        }
                        _ => {}
                    }
                }
            }
            // An unknown tag is literal: the characters render as they
            // read, which is the honest fallback for a hand-written
            // field - and the one HTML itself would give.
            _ => {
                plain.push('<');
                plain.push_str(inner);
                plain.push('>');
                continue;
            }
        }
        open.push(span);
    }
    // The tail after the last tag, then any spans still open close at
    // the text's end - an unclosed tag runs to the end of the line
    // rather than eating the rest silently.
    plain.push_str(rest);
    let end = plain.chars().count();
    for mut span in open {
        span.end = end;
        if span.end > span.start {
            spans.push(span);
        }
    }
    spans.sort_by_key(|span| span.start);
    (plain, spans)
}

// ------------------------------------------------------------- the builders

/// One unit of a stagger: a run of text, or the word boundary a
/// character stagger keeps visible.
#[derive(Clone, PartialEq, Debug)]
enum Unit {
    /// A word, or a single character.
    Text(String),
    /// A run of whitespace between words, folded to one boundary. A
    /// character stagger walks the characters but must not swallow the
    /// spaces between the words they spell: `M a k e   i t` reads as two
    /// words, `M a k e i t` reads as one word wearing wide tracking -
    /// and the typewriter preset, the character stagger's advertised
    /// home, is the one that loses them.
    Space,
}

/// The units a stagger walks: the words of the text, or its characters
/// with the word boundaries kept as spacers of their own.
fn units_of(text: &str, stagger: Stagger) -> Vec<Unit> {
    match stagger {
        Stagger::Word => text
            .split_whitespace()
            .map(|word| Unit::Text(word.to_owned()))
            .collect::<Vec<_>>(),
        Stagger::Char => {
            let mut units: Vec<Unit> = Vec::new();
            for character in text.chars() {
                if character.is_whitespace() {
                    if units.last().is_some_and(|unit| *unit != Unit::Space) {
                        units.push(Unit::Space);
                    }
                } else {
                    units.push(Unit::Text(character.to_string()));
                }
            }
            units
        }
    }
}

/// One span per unit, each carrying its own animation with its own
/// delay: `beat * delay`, written inline so nothing depends on `calc()`,
/// custom properties or cascade order the engine may not share. The beat
/// is the unit's place in the order the stagger walks - its index in the
/// reading order, or its place in the seeded shuffle - so a shuffle
/// spreads the arrivals as wide as the line without changing the set of
/// moments they arrive in. A word boundary is a beat in the reading
/// order - the index counts it, so the character after it arrives one
/// delay later, the way a typewriter's carriage passes over the space -
/// but it is never animated: there is nothing to reveal, and its width
/// is what makes the boundary read, a gap and a half beyond the letter
/// gap the flex row already gives. A unit the weight ramp covers
/// carries its weight statically: the engine snaps a static `font-weight`
/// to the family's own instances, which is the one weight it draws.
fn staggered_spans(units: &[Unit], kinetic: &Kinetic, rule: &str) -> String {
    let texts = units
        .iter()
        .filter(|unit| matches!(unit, Unit::Text(_)))
        .count();
    // The beat each drawn unit takes: its index, or its place in the
    // seeded shuffle of the drawn units. Spaces take no beat in the
    // shuffle - there is no arriving in a gap.
    let beats = shuffled_beats(kinetic, texts);
    let mut drawn = 0usize;
    let mut spans = String::new();
    for (index, unit) in units.iter().enumerate() {
        match unit {
            Unit::Space => {
                spans.push_str("<span style=\"width: 0.39em\"></span>");
            }
            Unit::Text(text) => {
                let weight = unit_weight(kinetic, drawn, texts)
                    .map(|weight| format!("; font-weight: {weight}"))
                    .unwrap_or_default();
                let beat = match kinetic.order {
                    Order::Sequential => index,
                    Order::Random { .. } => beats[drawn],
                };
                drawn += 1;
                spans.push_str(&format!(
                    "<span style=\"animation: {} {:.3}s {} {:.3}s both{}\">{}</span>",
                    rule,
                    kinetic.seconds,
                    kinetic.curve.css(),
                    beat as f64 * kinetic.delay,
                    weight,
                    escape(text)
                ));
            }
        }
    }
    spans
}

/// The seeded shuffle's beats, when the order is a shuffle: the place
/// each drawn unit takes in the arrival order, from a Fisher-Yates walk
/// driven by SplitMix64 over the seed - the same engine the noise
/// field's permutation table walks - so one seed is one shuffle on every
/// machine. Empty in the reading order, where the index is the beat.
fn shuffled_beats(kinetic: &Kinetic, texts: usize) -> Vec<usize> {
    match kinetic.order {
        Order::Sequential => Vec::new(),
        Order::Random { seed } => {
            let mut beats: Vec<usize> = (0..texts).collect();
            let mut state = seed;
            for index in (1..texts).rev() {
                let pick = (splitmix(&mut state) % (index as u64 + 1)) as usize;
                beats.swap(index, pick);
            }
            beats
        }
    }
}

/// The weight one unit of `total` carries in the ramp: the first at
/// `from`, the last at `to`, the units between interpolated - rounded to
/// the nearest weight, because `font-weight` is an integer. A line of
/// one unit cannot ramp anywhere and lands at `to`, the ramp's own
/// emphasis. `None` when no ramp was asked for.
fn unit_weight(kinetic: &Kinetic, index: usize, total: usize) -> Option<u32> {
    let WeightFlex { from, to } = kinetic.weight?;
    if total <= 1 {
        return Some(to);
    }
    let share = index as f64 / (total - 1) as f64;
    let weight = from as f64 + (to as f64 - from as f64) * share;
    Some(weight.round() as u32)
}

/// The shared base stylesheet: the line's own type, in the style a text
/// node would have drawn it with.
fn stylesheet(style: &TextNode) -> String {
    let mut css = format!(
        ".kt {{ display: flex; flex-wrap: wrap; align-items: baseline;\n\
         \x20 gap: 0.26em; font-family: {}; font-size: {:.1}px; font-weight: {};\n\
         \x20 letter-spacing: {:.2}px; line-height: {:.2}; color: {}; text-align: {}; }}\n",
        font_stack(style),
        style.size,
        style.weight,
        style.letter_spacing,
        style.line_height,
        style.color.to_hex(),
        match style.align {
            crate::comp::TextAlign::Left => "left",
            crate::comp::TextAlign::Center => "center",
            crate::comp::TextAlign::Right => "right",
        },
    );
    if let Some(shadow) = &style.shadow {
        css.push_str(&format!(
            ".kt {{ text-shadow: {}px {}px {}px {}; }}\n",
            shadow.x,
            shadow.y,
            shadow.blur,
            shadow.color.to_hex()
        ));
    }
    if let Some(Stroke { color, width }) = &style.outline {
        // A text stroke, the CSS way: the glyphs painted with their own
        // colour behind the plate colour.
        css.push_str(&format!(
            ".kt span {{ -webkit-text-stroke: {:.1}px {}; }}\n",
            width,
            color.to_hex()
        ));
    }
    css
}

/// The entrance a stagger plays, as its `@keyframes` rule. The transform
/// is the individual `translate`/`scale`, inside the rule where the
/// engine animates it - the one place it belongs. The rise is written in
/// **pixels**, computed from the style's own font size, because the
/// engine's keyframes take `px` and `%` and nothing else (E442: `0.3em`
/// is an invalid length there) - the em arithmetic a hand author would
/// get wrong is done here, where the size is known.
fn entrance_keyframes(kinetic: &Kinetic, style: &TextNode) -> String {
    let body = match kinetic.entrance {
        Entrance::BlurIn => {
            format!(
                "from {{ opacity: 0; filter: blur(14px); translate: 0 {:.1}px }}\n\
                 to {{ opacity: 1; filter: blur(0px); translate: 0 0 }}",
                0.3 * style.size
            )
        }
        Entrance::SlideUp => {
            format!(
                "from {{ opacity: 0; translate: 0 {:.1}px }}\n\
                 to {{ opacity: 1; translate: 0 0 }}",
                0.4 * style.size
            )
        }
        Entrance::SlideDown => {
            format!(
                "from {{ opacity: 0; translate: 0 {:.1}px }}\n\
                 to {{ opacity: 1; translate: 0 0 }}",
                -0.4 * style.size
            )
        }
        Entrance::SlideFromLeft => {
            format!(
                "from {{ opacity: 0; translate: {:.1}px 0 }}\n\
                 to {{ opacity: 1; translate: 0 0 }}",
                -0.55 * style.size
            )
        }
        Entrance::SlideFromRight => {
            format!(
                "from {{ opacity: 0; translate: {:.1}px 0 }}\n\
                 to {{ opacity: 1; translate: 0 0 }}",
                0.55 * style.size
            )
        }
        Entrance::ScaleIn => "from { opacity: 0; scale: 0.84 }\n\
                              to { opacity: 1; scale: 1 }"
            .to_owned(),
        Entrance::TrackIn => {
            // The tracking entrance: `letter-spacing` animates from
            // `0.6 x size` to the style's own rest while the line fades
            // and rises a touch. The engine animates a `letter-spacing`
            // inside keyframes (measured against the pinned 1.6.0), and
            // the spacing is in pixels for the same reason every rise
            // is: `em` in a keyframe is E442.
            format!(
                "from {{ opacity: 0; letter-spacing: {:.1}px; translate: 0 {:.1}px }}\n\
                 to {{ opacity: 1; letter-spacing: {:.1}px; translate: 0 0 }}",
                0.6 * style.size,
                0.15 * style.size,
                style.letter_spacing
            )
        }
        Entrance::RotateIn => {
            // The per-glyph turn: `rotate` from a quarter turn back,
            // scaled small under it so the glyph arrives from its own
            // corner. `rotate` is the individual transform property of
            // the family `translate` and `scale` already ride here -
            // animated only inside `@keyframes`, which is where this
            // body writes it.
            "from { opacity: 0; rotate: -90deg; scale: 0.7 }\n\
             to { opacity: 1; rotate: 0deg; scale: 1 }"
                .to_owned()
        }
        Entrance::JitterIn => {
            // The per-glyph rattle: interior stops wobbling sideways,
            // each wobble smaller than the last. The amplitudes are in
            // pixels from the style's own size, like every rise - and
            // the stops spell the decay a hand author would miscount.
            format!(
                "0% {{ opacity: 0; translate: -{:.1}px 0 }}\n\
                 35% {{ opacity: 1; translate: {:.1}px 0 }}\n\
                 70% {{ translate: -{:.1}px 0 }}\n\
                 100% {{ opacity: 1; translate: 0 0 }}",
                0.16 * style.size,
                0.11 * style.size,
                0.05 * style.size
            )
        }
        Entrance::BlowIn => {
            // The gust: oversized and out of focus, the blur clearing
            // as the scale resolves to rest - the wind-through-the-line
            // arrival, per glyph, each one its own gust.
            "from { opacity: 0; scale: 2.4; filter: blur(16px) }\n\
             to { opacity: 1; scale: 1; filter: blur(0px) }"
                .to_owned()
        }
    };
    format!("@keyframes kt-in {{ {body} }}\n")
}

/// The karaoke word's one animation: it appears lit at its spoken moment,
/// holds the lit colour for most of its own length, and settles back to
/// the base colour - the highlight is a data-driven colour trip, not an
/// effect stacked on top. Weight is deliberately absent: the engine
/// cannot animate it (E442), so the lit word's extra weight lives in the
/// span's own static style when a ramp asked for one. The rise is in
/// pixels for the same reason the entrance's is: the engine's keyframes
/// take `px` and `%` only.
fn karaoke_keyframes(style: &TextNode) -> String {
    let spoken = style
        .highlight
        .as_ref()
        .and_then(|highlight| highlight.color)
        .map(|color| color.to_hex())
        .unwrap_or_else(|| crate::presets::ACCENT.to_owned());
    format!(
        "@keyframes kk-word {{\n\
         \x20 0% {{ opacity: 0; translate: 0 {:.1}px; color: {spoken} }}\n\
         \x20 12% {{ opacity: 1; translate: 0 0; color: {spoken} }}\n\
         \x20 75% {{ color: {spoken} }}\n\
         \x20 100% {{ opacity: 1; color: {base} }}\n\
         }}\n",
        0.3 * style.size,
        base = style.color.to_hex(),
    )
}

/// A markup node whose box is its content.
fn html_node(id: &str, markup: &str, css: &str) -> Node {
    Node {
        id: id.into(),
        parent: None,
        start: 0.0,
        duration: 0.0,
        transform: crate::comp::Transform::default(),
        opacity: 1.0,
        blend: crate::comp::Blend::Normal,
        mask: None,
        matte: None,
        motion_blur: None,
        effects: Vec::new(),
        tracks: std::collections::BTreeMap::new(),
        kind: NodeKind::Html {
            extra: HtmlExtra::default(),
            markup: markup.into(),
            css: css.into(),
            width: Length::Auto,
            height: Length::Auto,
            extra: Default::default(),
        },
    }
}

/// The font stack a text node names, with the library's fallbacks behind
/// it so a machine without the face still draws something in its place.
fn font_stack(style: &TextNode) -> String {
    if style.font.is_empty() {
        crate::presets::SANS.to_owned()
    } else {
        style.font.clone()
    }
}

/// Text as HTML: a transcript's words can carry the three characters HTML
/// reads.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::{NodeKind, Rgba, TextAlign};

    fn style() -> TextNode {
        TextNode {
            text: String::new(),
            words: Vec::new(),
            highlight: Some(crate::comp::TextStyle {
                color: Some(Rgba::hex("#d9a441")),
                fill: None,
                weight: Some(800),
                scale: None,
            }),
            font: "Archivo, Inter".into(),
            size: 96.0,
            weight: 700,
            italic: false,
            letter_spacing: -1.0,
            line_height: 1.1,
            align: TextAlign::Center,
            max_width: None,
            fit: None,
            min_size: None,
            on_path: None,
            padding: 0.0,
            background: Rgba::new(0.0, 0.0, 0.0, 0.0),
            radius: 0.0,
            color: Rgba::hex("#f4f1ea"),
            fill: None,
            outline: None,
            shadow: None,
        }
    }

    fn css_of(node: &Node) -> String {
        match &node.kind {
            NodeKind::Html { extra: _, css, .. } => css.clone(),
            other => panic!("expected markup, got {other:?}"),
        }
    }

    fn markup_of(node: &Node) -> String {
        match &node.kind {
            NodeKind::Html {
                extra: _, markup, ..
            } => markup.clone(),
            other => panic!("expected markup, got {other:?}"),
        }
    }

    /// The done-when of the stagger: three words, eighty milliseconds
    /// apart, each delay written on its own span.
    #[test]
    fn a_headline_staggers_its_words_eighty_milliseconds_apart() {
        let kinetic = Kinetic::words().delay(0.08);
        let node = headline("headline", "Make it move", &style(), &kinetic);
        let markup = markup_of(&node);
        assert_eq!(markup.matches("<span").count(), 3, "{markup}");
        assert!(markup.contains("0.000s both"), "{markup}");
        assert!(markup.contains("0.080s both"), "{markup}");
        assert!(markup.contains("0.160s both"), "{markup}");
    }

    /// Character stagger walks the characters, not the words.
    #[test]
    fn a_char_stagger_walks_the_characters() {
        let node = headline("headline", "Go", &style(), &Kinetic::chars());
        assert_eq!(markup_of(&node).matches("<span").count(), 2);
    }

    /// A character stagger keeps the word boundaries: the space is a
    /// spacer of its own, counted in the rhythm but never animated, so
    /// "Make it" reads as two words - the typewriter preset, the
    /// character stagger's advertised home, is the one that needs them.
    #[test]
    fn a_char_stagger_keeps_the_word_boundaries() {
        let node = headline("headline", "Make it", &style(), &Kinetic::chars());
        let markup = markup_of(&node);
        // Six characters and one spacer; runs of whitespace fold.
        assert_eq!(markup.matches("<span").count(), 7, "{markup}");
        assert_eq!(markup.matches("width: 0.39em").count(), 1, "{markup}");
        // The spacer is a beat in the rhythm: the "i" of "it" is the
        // sixth unit, not the fifth.
        assert!(markup.contains("0.225s both"), "{markup}");
        // And the spacer carries no animation of its own: there is
        // nothing in it to reveal.
        let spacer = markup
            .split("<span")
            .find(|span| span.contains("width: 0.39em"))
            .expect("the spacer");
        assert!(!spacer.contains("animation"), "{spacer}");
    }

    /// The per-glyph animator: character by character, 35 ms apart, each
    /// glyph quarter-turning in from the side in its own moment - the AE
    /// text-animator read the audit's M3 named the backbone of kinetic
    /// typography, which FUNCUT had at word level only.
    #[test]
    fn the_per_glyph_animator_turns_each_character_in_its_own_moment() {
        let node = headline("headline", "Go!", &style(), &Kinetic::glyphs());
        let markup = markup_of(&node);
        // Three glyphs, three moments, 35 ms apart.
        assert!(markup.contains("0.000s both"), "{markup}");
        assert!(markup.contains("0.035s both"), "{markup}");
        assert!(markup.contains("0.070s both"), "{markup}");
        let css = css_of(&node);
        assert!(css.contains("rotate: -90deg"), "the turn: {css}");
        // And the turn is inside the rule, as every transform this
        // module writes is - the engine skips a static one silently.
        assert!(
            crate::css::static_transforms(&css).is_empty(),
            "a static transform in {css}"
        );

        // The other two per-glyph entrances rattle and blow in, each
        // writing its own rule.
        let rattle = headline(
            "headline",
            "Go!",
            &style(),
            &Kinetic::glyphs().entrance(Entrance::JitterIn),
        );
        let css = css_of(&rattle);
        assert!(css.contains("35%"), "the rattle's interior stops: {css}");
        assert!(css.contains("translate: -15.4px 0"), "{css}");
        assert!(
            css.contains("translate: -4.8px 0"),
            "each wobble smaller: {css}"
        );
        let gust = headline(
            "headline",
            "Go!",
            &style(),
            &Kinetic::glyphs().entrance(Entrance::BlowIn),
        );
        let css = css_of(&gust);
        assert!(css.contains("scale: 2.4"), "the gust: {css}");
        assert!(css.contains("filter: blur(16px)"), "{css}");
    }

    /// The shuffle-in: the seeded order spreads the arrivals across the
    /// same set of moments - every moment arrived at exactly once, none
    /// left waiting - in an order the line does not spell. One seed is
    /// one shuffle on every machine; another seed is another read.
    #[test]
    fn a_seeded_shuffle_orders_the_arrivals() {
        let words = "one two three four";
        let reading = headline("headline", words, &style(), &Kinetic::words());
        let shuffled = headline("headline", words, &style(), &Kinetic::words().shuffled(7));
        let reading_markup = markup_of(&reading);
        let shuffled_markup = markup_of(&shuffled);

        // The shuffle keeps the set of moments: every beat arrives once.
        let delays = |markup: &str| -> Vec<f64> {
            markup
                .split("animation: kt-in")
                .skip(1)
                .filter_map(|rest| {
                    // " 0.500s <curve> 0.080s both..." - the second time
                    // in the shorthand is the delay.
                    let tail = rest.split("s both").next().unwrap_or("");
                    tail.split_whitespace()
                        .rev()
                        .find_map(|word| word.parse::<f64>().ok())
                })
                .collect()
        };
        let mut shuffled_delays = delays(&shuffled_markup);
        shuffled_delays.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut reading_delays = delays(&reading_markup);
        reading_delays.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            shuffled_delays, reading_delays,
            "the shuffle keeps the set of moments: {shuffled_markup}"
        );

        // And it shuffles: the arrival order is not the reading order,
        // the same markup is rebuilt from the same seed, and a different
        // seed reads differently.
        assert_ne!(
            shuffled_markup, reading_markup,
            "the shuffle arrives in an order the line does not spell"
        );
        let again = headline("headline", words, &style(), &Kinetic::words().shuffled(7));
        assert_eq!(markup_of(&again), shuffled_markup, "one seed, one shuffle");
        let other = headline("headline", words, &style(), &Kinetic::words().shuffled(8));
        assert_ne!(
            markup_of(&other),
            shuffled_markup,
            "another seed, another read"
        );
    }

    /// The order reads the JSON a document writes: reading order by
    /// default, a seeded shuffle when the document says so - and the
    /// shuffle's seed survives the round trip, so a saved macro replays
    /// the same arrival order.
    #[test]
    fn the_order_reads_the_json_a_document_writes() {
        let plain: Kinetic =
            serde_json::from_str(r#"{"stagger": "word"}"#).expect("the default order");
        assert_eq!(plain.order, Order::Sequential);
        let shuffled: Kinetic =
            serde_json::from_str(r#"{"stagger": "char", "order": {"kind": "random", "seed": 7}}"#)
                .expect("a seeded shuffle parses");
        assert_eq!(shuffled.order, Order::Random { seed: 7 });
        assert_eq!(shuffled.stagger, Stagger::Char);
        let round: Kinetic =
            serde_json::from_str(&serde_json::to_string(&shuffled).expect("writes"))
                .expect("round-trips");
        assert_eq!(round, shuffled, "the seed survives the round trip");
    }

    /// A paragraph's lines can shuffle in too: the order the words walk,
    /// spent on the lines a manifesto counts - and the weight ramp still
    /// reads the line's own place in the document, not its place in the
    /// shuffle, so the crescendo stays the text's while the arrival order
    /// becomes the seed's.
    #[test]
    fn a_paragraph_shuffles_its_lines_in() {
        let plain = paragraph(
            "paragraph",
            &["One", "Two", "Three"],
            &style(),
            &Kinetic::lines(),
        );
        let shuffled = paragraph(
            "paragraph",
            &["One", "Two", "Three"],
            &style(),
            &Kinetic::lines().flexing_weight(100, 900).shuffled(4),
        );
        let (plain_markup, shuffled_markup) = (markup_of(&plain), markup_of(&shuffled));
        assert_eq!(
            plain_markup.matches("<div").count(),
            shuffled_markup.matches("<div").count(),
            "the shuffle keeps every line"
        );
        assert_ne!(
            plain_markup, shuffled_markup,
            "and walks them in an order the page does not spell"
        );
        // The ramp is the document's, not the shuffle's: the first line
        // light, the last heavy, wherever the seed walks them in.
        assert!(
            shuffled_markup.contains("font-weight: 100"),
            "{shuffled_markup}"
        );
        assert!(
            shuffled_markup.contains("font-weight: 500"),
            "{shuffled_markup}"
        );
        assert!(
            shuffled_markup.contains("font-weight: 900"),
            "{shuffled_markup}"
        );
    }

    /// A heavy caption stays inside the range a face carries: the base
    /// style carries the style's own weight, and the karaoke rule animates
    /// colour and opacity only - the engine cannot animate a weight (E442),
    /// so no weight, however heavy the style or its highlight asks, reaches
    /// a keyframe.
    #[test]
    fn a_heavy_caption_stays_inside_the_range_a_face_carries() {
        let mut heavy = style();
        heavy.weight = 900;
        heavy.highlight = None;
        let words = vec![Word {
            text: "Heavy".into(),
            start: 0.0,
            end: Some(0.4),
            confidence: None,
        }];
        let node = karaoke(&words, 1.0, "caption", &heavy, &Kinetic::words());
        let css = css_of(&node);
        // The base style carries the style's own weight, drawn statically.
        assert!(css.contains("font-weight: 900"), "{css}");
        // And the karaoke rule animates colour and opacity only: a weight
        // inside a @keyframes rule is E442, so however heavy the style or
        // its highlight asks to pop, no weight reaches the animation.
        assert!(
            crate::css::refused_weights(&css).is_empty(),
            "an unplayable weight in the karaoke rule: {:?}",
            crate::css::refused_weights(&css)
        );
        // A highlight weight past the range never reaches the stylesheet
        // at all: the pop it once named is the one thing the engine cannot
        // animate, so the highlight reads as colour alone.
        let mut loud = style();
        loud.highlight = Some(crate::comp::TextStyle {
            color: None,
            fill: None,
            weight: Some(1200),
            scale: None,
        });
        let node = karaoke(&words, 1.0, "caption", &loud, &Kinetic::words());
        let css = css_of(&node);
        assert!(!css.contains("font-weight: 1200"), "{css}");
        assert!(!css.contains("font-weight: 1000"), "{css}");
    }

    /// The weight ramp: a static `font-weight` per unit, the first at
    /// `from` and the last at `to` - and never a `font-variation-settings`
    /// or a `font-weight` inside a `@keyframes` rule, either of which the
    /// engine refuses (E442) after the comp looked valid. The wrapper
    /// carries no animation of its own: the ramp is the units' own
    /// static style, and the entrance is the only thing animated.
    #[test]
    fn a_headline_ramps_its_weight_across_the_words() {
        let kinetic = Kinetic::words().flexing_weight(100, 900);
        let node = headline("headline", "Make it move", &style(), &kinetic);
        let css = css_of(&node);
        assert!(!css.contains("font-variation-settings"), "{css}");
        assert!(!css.contains("@keyframes kt-flex"), "{css}");
        let markup = markup_of(&node);
        assert!(!markup.contains("animation: kt-flex"), "{markup}");
        // Three words: the first light, the middle halfway, the last heavy.
        assert!(markup.contains("font-weight: 100"), "{markup}");
        assert!(markup.contains("font-weight: 500"), "{markup}");
        assert!(markup.contains("font-weight: 900"), "{markup}");
        // And no keyframe in the stylesheet animates a weight.
        assert!(
            crate::css::refused_weights(&css).is_empty(),
            "an unplayable weight in the stylesheet: {:?}",
            crate::css::refused_weights(&css)
        );
    }

    /// A ramp over a character stagger interpolates across the characters
    /// and never puts a weight on the word-boundary spacers, which draw
    /// nothing and so carry nothing.
    #[test]
    fn a_character_stagger_ramps_across_the_letters_only() {
        let kinetic = Kinetic::chars().flexing_weight(300, 700);
        let node = headline("headline", "ab cd", &style(), &kinetic);
        let markup = markup_of(&node);
        // Four characters: 300, 433, 567, 700 - and the spacer span
        // between the words carries only its width.
        assert!(markup.contains("font-weight: 300"), "{markup}");
        assert!(markup.contains("font-weight: 700"), "{markup}");
        assert!(
            markup.contains("<span style=\"width: 0.39em\"></span>"),
            "{markup}"
        );
        let spacer: String = markup
            .lines()
            .flat_map(|line| line.split("</span>"))
            .find(|part| part.contains("width: 0.39em"))
            .unwrap_or_default()
            .chars()
            .rev()
            .take_while(|c| *c != '>')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        assert!(!spacer.contains("font-weight"), "{spacer}");
    }

    /// A line of one word cannot ramp anywhere and lands at `to`.
    #[test]
    fn a_one_word_ramp_lands_at_its_emphasis() {
        let kinetic = Kinetic::words().flexing_weight(100, 900);
        let node = headline("headline", "Make", &style(), &kinetic);
        let markup = markup_of(&node);
        assert!(markup.contains("font-weight: 900"), "{markup}");
    }

    /// Every entrance emits its own keyframes, and every transform they
    /// carry is inside the rule - the static-transform guard is run over
    /// the generated stylesheet in its own test below.
    #[test]
    fn every_entrance_emits_its_keyframes() {
        for entrance in [
            Entrance::BlurIn,
            Entrance::SlideUp,
            Entrance::SlideDown,
            Entrance::SlideFromLeft,
            Entrance::SlideFromRight,
            Entrance::ScaleIn,
            Entrance::TrackIn,
            Entrance::RotateIn,
            Entrance::JitterIn,
            Entrance::BlowIn,
        ] {
            let kinetic = Kinetic::words().entrance(entrance);
            let node = headline("headline", "Word", &style(), &kinetic);
            let css = css_of(&node);
            assert!(
                css.contains("@keyframes kt-in"),
                "{}: {css}",
                entrance_debug(entrance)
            );
            // The rises are in pixels - 0.3em and 0.4em of the style's own
            // 96 px - because the engine's keyframes take `px` and `%`
            // only: an `em` there is E442.
            let expected = match entrance {
                Entrance::BlurIn => "filter: blur(14px); translate: 0 28.8px",
                Entrance::SlideUp => "translate: 0 38.4px",
                Entrance::SlideDown => "translate: 0 -38.4px",
                Entrance::SlideFromLeft => "translate: -52.8px 0",
                Entrance::SlideFromRight => "translate: 52.8px 0",
                Entrance::ScaleIn => "scale: 0.84",
                Entrance::TrackIn => "letter-spacing: 57.6px",
                Entrance::RotateIn => "rotate: -90deg",
                Entrance::JitterIn => "translate: 10.6px 0",
                Entrance::BlowIn => "scale: 2.4",
            };
            assert!(css.contains(expected), "{:?}: {css}", entrance);
            assert!(!css.contains("em }"), "{:?}: {css}", entrance);
        }
    }

    /// The karaoke caption: every word a span whose animation is delayed
    /// to the word's own spoken moment and sized to its own length - the
    /// Whisper timestamps wired straight into the CSS.
    #[test]
    fn a_karaoke_caption_lights_each_word_when_it_is_spoken() {
        let words = vec![
            Word {
                text: "Make".into(),
                start: 0.0,
                end: Some(0.45),
                confidence: None,
            },
            Word {
                text: "it".into(),
                start: 0.45,
                end: Some(0.85),
                confidence: None,
            },
            Word {
                text: "move.".into(),
                start: 0.85,
                end: None,
                confidence: None,
            },
        ];
        let kinetic = Kinetic::words();
        let node = karaoke(&words, 1.6, "caption", &style(), &kinetic);
        let markup = markup_of(&node);
        // Each word appears exactly when it is spoken, held for exactly
        // its own length (the last word closes at the caption's span).
        assert!(markup.contains("animation: kk-word 0.450s"), "{markup}");
        assert!(markup.contains("0.000s both"), "{markup}");
        assert!(markup.contains("animation: kk-word 0.400s"), "{markup}");
        assert!(markup.contains("0.450s both"), "{markup}");
        assert!(markup.contains("animation: kk-word 0.750s"), "{markup}");
        assert!(markup.contains("0.850s both"), "{markup}");
        // And the highlight is the style's own: the accent colour, held
        // through the lit stretch of the word's own animation. A weight
        // is deliberately absent from the keyframes - the engine cannot
        // animate one (E442) - so the highlight reads as colour alone.
        let css = css_of(&node);
        assert!(css.contains("#d9a441"), "{css}");
        assert!(
            crate::css::refused_weights(&css).is_empty(),
            "an unplayable weight in the karaoke rule: {:?}",
            crate::css::refused_weights(&css)
        );
    }

    /// The karaoke caption carries the ramp too, word by word - the
    /// spoken order is the ramp's order.
    #[test]
    fn a_karaoke_caption_ramps_across_its_words() {
        let words = vec![
            Word {
                text: "Make".into(),
                start: 0.0,
                end: Some(0.45),
                confidence: None,
            },
            Word {
                text: "it".into(),
                start: 0.45,
                end: Some(0.85),
                confidence: None,
            },
            Word {
                text: "move.".into(),
                start: 0.85,
                end: None,
                confidence: None,
            },
        ];
        let kinetic = Kinetic::words().flexing_weight(100, 900);
        let node = karaoke(&words, 1.6, "caption", &style(), &kinetic);
        let markup = markup_of(&node);
        assert!(markup.contains("font-weight: 100"), "{markup}");
        assert!(markup.contains("font-weight: 500"), "{markup}");
        assert!(markup.contains("font-weight: 900"), "{markup}");
        assert!(!markup.contains("font-variation-settings"), "{markup}");
    }

    /// A transcript's words can carry the characters HTML reads.
    #[test]
    fn a_transcripts_ampersand_survives_into_the_markup() {
        let words = vec![Word {
            text: "R&D".into(),
            start: 0.0,
            end: Some(0.4),
            confidence: None,
        }];
        let node = karaoke(&words, 1.0, "caption", &style(), &Kinetic::words());
        assert!(markup_of(&node).contains("R&amp;D"));
    }

    /// A word's confidence rides its own span, and an unrated word says
    /// nothing rather than claiming certainty.
    #[test]
    fn a_words_confidence_rides_its_span() {
        let words = vec![
            Word {
                text: "sure".into(),
                start: 0.0,
                end: Some(0.4),
                confidence: Some(0.97),
            },
            Word {
                text: "doubt".into(),
                start: 0.4,
                end: Some(0.8),
                confidence: Some(0.31),
            },
            Word {
                text: "plain".into(),
                start: 0.8,
                end: None,
                confidence: None,
            },
        ];
        let markup = markup_of(&karaoke(
            &words,
            1.2,
            "caption",
            &style(),
            &Kinetic::words(),
        ));
        assert!(markup.contains("data-confidence=\"0.970\""), "{markup}");
        assert!(markup.contains("data-confidence=\"0.310\""), "{markup}");
        assert_eq!(markup.matches("data-confidence").count(), 2, "{markup}");
    }

    /// Everything this module writes passes its own guard: no static
    /// transform anywhere in the generated stylesheets.
    #[test]
    fn the_generated_stylesheets_carry_no_static_transform() {
        let kinetic = Kinetic::words().flexing_weight(100, 900);
        let headline_node = headline("headline", "Make it move", &style(), &kinetic);
        let words = vec![
            Word {
                text: "Make".into(),
                start: 0.0,
                end: Some(0.45),
                confidence: None,
            },
            Word {
                text: "it".into(),
                start: 0.45,
                end: Some(0.85),
                confidence: None,
            },
        ];
        let caption_node = karaoke(&words, 1.5, "caption", &style(), &kinetic);
        for (name, node) in [("headline", &headline_node), ("caption", &caption_node)] {
            let css = css_of(node);
            assert!(
                crate::css::static_transforms(&css).is_empty(),
                "{name}: a static transform in {css}"
            );
            let markup = markup_of(node);
            for block in markup_blocks(&markup) {
                assert!(
                    crate::css::static_transforms(&block).is_empty(),
                    "{name}: a static transform in the markup"
                );
            }
        }
    }

    /// The whole scene the step is done by: a variable-weight headline,
    /// three staggered words, a karaoke caption from a transcript - one
    /// comp that validates clean and maps onto a timeline.
    #[test]
    fn the_designed_moment_validates_and_maps() {
        let mut comp = crate::comp::Comp {
            format: crate::comp::FORMAT,
            id: "funcut.typography.moment".into(),
            name: "The designed moment".into(),
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration: 3.0,
            background: Rgba::new(0.0, 0.0, 0.0, 0.0),
            assets: std::collections::BTreeMap::new(),
            curves: std::collections::BTreeMap::new(),
            nodes: Vec::new(),
            comps: Default::default(),
            slots: Vec::new(),
        };
        let kinetic = Kinetic::words().delay(0.08).entrance(Entrance::BlurIn);
        let mut headline_node = headline("headline", "Make it move", &style(), &kinetic);
        headline_node.transform.position = Some(crate::comp::Point::new(960.0, 420.0));
        comp.nodes.push(headline_node);
        let words = vec![
            Word {
                text: "Make".into(),
                start: 0.4,
                end: Some(0.85),
                confidence: None,
            },
            Word {
                text: "it".into(),
                start: 0.85,
                end: Some(1.25),
                confidence: None,
            },
            Word {
                text: "yours.".into(),
                start: 1.25,
                end: None,
                confidence: None,
            },
        ];
        let mut caption_node = karaoke(&words, 2.4, "caption", &style(), &kinetic);
        caption_node.transform.position = Some(crate::comp::Point::new(960.0, 900.0));
        comp.nodes.push(caption_node);
        assert!(comp.validate().is_empty(), "{:?}", comp.validate());
        let (document, warnings) = crate::geneva::Geneva::at("geneva")
            .timeline(&comp, &crate::engine::BakeRequest::default());
        assert!(warnings.is_empty(), "{warnings:?}");
        let layers = document["layers"].as_array().expect("layers");
        assert_eq!(layers.len(), 2, "one layer per node");
    }

    fn markup_blocks(markup: &str) -> Vec<String> {
        vec![markup.to_owned()]
    }

    /// The directional entrances travel their own axis: down arrives
    /// from a negative y, from-the-left from a negative x, from-the-right
    /// from a positive one - three reads a hand author mixes up and the
    /// builder never does.
    #[test]
    fn the_directional_entrances_travel_their_own_axis() {
        for (entrance, needle) in [
            (Entrance::SlideDown, "translate: 0 -38.4px"),
            (Entrance::SlideFromLeft, "translate: -52.8px 0"),
            (Entrance::SlideFromRight, "translate: 52.8px 0"),
        ] {
            let kinetic = Kinetic::words().entrance(entrance);
            let css = css_of(&headline("headline", "Make it move", &style(), &kinetic));
            assert!(css.contains(needle), "{entrance:?}: {needle} not in {css}");
        }
    }

    /// The tracking entrance is the one that animates a property besides
    /// transform and opacity: its keyframes carry `letter-spacing` from
    /// `0.6 x size` to the style's own rest, both in pixels - the
    /// measured fact the entrance exists on.
    #[test]
    fn the_tracking_entrance_animates_the_letter_spacing() {
        let kinetic = Kinetic::words().entrance(Entrance::TrackIn);
        let css = css_of(&headline("headline", "Make it move", &style(), &kinetic));
        assert!(
            css.contains("letter-spacing: 57.6px"),
            "the wide tracking is 0.6 x the 96 px size: {css}"
        );
        assert!(
            css.contains("letter-spacing: -1.0px"),
            "the rest is the style's own tracking: {css}"
        );
    }

    /// A paragraph staggers its lines, and an empty line takes no beat:
    /// a stanza break is not a 180 ms wait on nothing.
    #[test]
    fn a_paragraph_staggers_its_lines_and_skips_the_empty() {
        let node = paragraph(
            "paragraph",
            &["THE FIRST LINE", "", "THE THIRD LINE"],
            &style(),
            &Kinetic::lines(),
        );
        let markup = markup_of(&node);
        assert_eq!(markup.matches("<div").count(), 3, "{markup}");
        assert!(markup.contains("0.000s both"), "{markup}");
        assert!(markup.contains("0.180s both"), "{markup}");
        assert!(!markup.contains("0.360s"), "{markup}");
        // Lines stack, they do not walk the flex row the words walk.
        assert!(css_of(&node).contains("flex-direction: column"));
    }

    /// A paragraph's weight ramp rides its lines: the first line light,
    /// the last heavy, the crescendo the word stagger gives a headline.
    #[test]
    fn a_paragraphs_weight_ramp_rides_its_lines() {
        let kinetic = Kinetic::lines().flexing_weight(100, 900);
        let node = paragraph("paragraph", &["One", "Two", "Three"], &style(), &kinetic);
        let markup = markup_of(&node);
        assert!(markup.contains("font-weight: 100"), "{markup}");
        assert!(markup.contains("font-weight: 500"), "{markup}");
        assert!(markup.contains("font-weight: 900"), "{markup}");
    }

    /// A gradient headline clips its ink into the glyphs and keeps the
    /// stagger: the transparent fill is written after the base
    /// stylesheet so it wins the cascade, and the words still arrive one
    /// delay apart.
    #[test]
    fn a_gradient_headline_clips_its_ink_and_keeps_the_stagger() {
        let kinetic = Kinetic::words().delay(0.08);
        let node = gradient_headline(
            "headline",
            "Make it move",
            &style(),
            &kinetic,
            "#d9a441",
            "#f4f1ea",
        );
        let css = css_of(&node);
        let clip = css.find("background-clip: text").expect("the clip");
        let base = css.find("color: #f4f1ea").expect("the base fill");
        assert!(
            clip > base,
            "the clip rule is written after the base style, so the transparent fill wins: {css}"
        );
        assert!(css.contains("color: rgba(0,0,0,0)"), "{css}");
        let markup = markup_of(&node);
        assert_eq!(markup.matches("<span").count(), 3, "{markup}");
        assert!(markup.contains("0.080s both"), "{markup}");
    }

    /// The new builders pass the same static-transform guard the old ones
    /// are held to.
    #[test]
    fn the_new_builders_carry_no_static_transform() {
        let kinetic = Kinetic::lines().entrance(Entrance::SlideFromRight);
        let para = paragraph("paragraph", &["One", "Two"], &style(), &kinetic);
        let gradient = gradient_headline(
            "headline",
            "Make it move",
            &style(),
            &Kinetic::words(),
            "#d9a441",
            "#f4f1ea",
        );
        for (name, node) in [("paragraph", &para), ("gradient", &gradient)] {
            let css = css_of(node);
            assert!(
                crate::css::static_transforms(&css).is_empty(),
                "{name}: a static transform in {css}"
            );
        }
    }

    fn entrance_debug(entrance: Entrance) -> String {
        format!("{entrance:?}")
    }

    /// The markup parser reads what a caption writes: the plain text the
    /// renderer draws, and the spans that style its runs. `<b>` sets the
    /// weight, `<i>` the italic, a `<span>` its own answers, an unknown
    /// tag stays the literal characters it is, and a tag that never
    /// closes runs to the end of the line.
    #[test]
    fn the_span_markup_reads_honestly() {
        let (plain, spans) = parse_spans("plain <b>bold</b> tail");
        assert_eq!(plain, "plain bold tail");
        assert_eq!(spans.len(), 1, "{spans:?}");
        assert_eq!((spans[0].start, spans[0].end), (6, 10));
        assert_eq!(spans[0].weight, Some(800));

        let (plain, spans) = parse_spans("<i>slanted");
        assert_eq!(plain, "slanted");
        assert_eq!(spans.len(), 1, "{spans:?}");
        assert_eq!(spans[0].italic, Some(true));
        assert_eq!(spans[0].end, plain.chars().count());

        let (plain, spans) =
            parse_spans(r##"<span color="#ff0000" scale="1.5" bg="#00ff0020">hot</span>"##);
        assert_eq!(plain, "hot");
        assert_eq!(spans.len(), 1, "{spans:?}");
        assert_eq!(spans[0].color, Some(Rgba::hex("#ff0000")));
        assert_eq!(spans[0].scale, Some(1.5));
        assert_eq!(spans[0].background, Some(Rgba::hex("#00ff0020")));

        // Unknown and malformed tags are literal text, never holes.
        let (plain, spans) = parse_spans("a <u>underline</u> is not ours");
        assert_eq!(plain, "a <u>underline</u> is not ours");
        assert!(spans.is_empty(), "{spans:?}");
        let (plain, spans) = parse_spans("broken <b bold");
        assert_eq!(plain, "broken <b bold");
        assert!(spans.is_empty(), "{spans:?}");

        // A tag around nothing styles nothing.
        let (plain, spans) = parse_spans("empty<b></b>run");
        assert_eq!(plain, "emptyrun");
        assert!(spans.is_empty(), "{spans:?}");
    }
}
