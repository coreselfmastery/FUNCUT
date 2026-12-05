// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Re-anchoring a comp onto a frame it was not authored on.
//!
//! A markup comp is authored once, on one frame - the library's presets are
//! all 1920x1080 - and asked to play on many: a 1080x1920 reel, a 1080x1080
//! companion, a preview at half width. The document carries absolute pixels
//! everywhere (`left: 120px; top: 776px`, a position track at `(960, 554)`,
//! a markup box of `1920x1080`), so without a pass the same card that sits
//! in the lower third of a landscape frame lands near the right edge of a
//! portrait one and clips: the "wrong text placement" every vertical video
//! carried. Only the captions pipeline re-anchored itself, by hand, for
//! exactly this reason.
//!
//! The pass here is proportional, not opinionated: it does not redesign a
//! card for a new aspect, it keeps the card's *relative* place on whatever
//! frame it is handed. A horizontal length (`left`, `width`, a position's
//! x) scales by the width ratio, a vertical length (`top`, `height`, a
//! position's y) by the height ratio, and a length with no direction of
//! its own - a font size, a border radius, a gap, a blur radius - by the
//! smaller of the two, so type stays legible whatever the frame does to
//! its neighbourhood. A lower third authored at `top: 776` of 1080 sits at
//! `top: 1381` of 1920: the same third of the frame, on any frame.
//!
//! The direction a CSS length belongs to is read from a table of the
//! properties that carry pixels, the same table the library's own
//! stylesheets exercise; a property the table does not name is scaled
//! uniformly, which is the honest default for an unknown length. Everything
//! that is not a pixel - `em`, `%`, seconds, degrees, colours, the numbers
//! inside `cubic-bezier()` - passes through untouched, so a restyled
//! stylesheet is the same bytes except where a frame ratio moved a number.
//!
//! ```no_run
//! # fn main() {
//! use concat_motion::presets;
//!
//! // The same glass lower third, authored for a 1080x1920 shorts frame.
//! let vertical = presets::build_at("funcut.lower-third.glass", 1080, 1920)
//!     .expect("a preset");
//! assert_eq!((vertical.width, vertical.height), (1080, 1920));
//! # }
//! ```

use crate::comp::{Comp, Length, Node, NodeKind};
use crate::track::Value;

/// A comp re-anchored onto a `width` x `height` frame: the same comp, its
/// authored frame's pixels re-scaled to the new one. A comp already
/// authored on that frame comes back as itself, so the bake path pays
/// nothing in the common case of a comp meeting its own frame.
///
/// Sub-compositions are placed content, not frame content - a parent
/// places them through a transform of its own, which the pass scales with
/// the parent - so they are left to their own authored frames.
pub fn for_frame(comp: &Comp, width: u32, height: u32) -> Comp {
    let mut restyled = comp.clone();
    restyle_in_place(&mut restyled, width, height);
    restyled
}

/// Re-anchor `comp` in place; [`for_frame`] is the borrowed spelling.
pub fn restyle_in_place(comp: &mut Comp, width: u32, height: u32) {
    if width == 0 || height == 0 || comp.width == 0 || comp.height == 0 {
        return;
    }
    if width == comp.width && height == comp.height {
        return;
    }
    let scale = Scale {
        x: f64::from(width) / f64::from(comp.width),
        y: f64::from(height) / f64::from(comp.height),
    };
    for node in &mut comp.nodes {
        restyle_node(node, scale);
    }
    // The comp now speaks the new frame's pixels; the next pass over it
    // must not scale them again.
    comp.width = width;
    comp.height = height;
}

/// The two frame ratios, with the uniform one derived: type, hairlines and
/// radii scale by the smaller axis, so a card shrunk to fit a narrow
/// frame keeps its proportions rather than its point size.
#[derive(Clone, Copy, Debug)]
struct Scale {
    x: f64,
    y: f64,
}

impl Scale {
    fn uniform(self) -> f64 {
        self.x.min(self.y)
    }
}

/// One node's authored pixels, re-anchored.
fn restyle_node(node: &mut Node, scale: Scale) {
    if let Some(position) = node.transform.position.as_mut() {
        position.x *= scale.x;
        position.y *= scale.y;
    }
    for (name, track) in node.tracks.iter_mut() {
        for key in track.keys.iter_mut() {
            match (&mut key.value, name.as_str()) {
                // A point is frame pixels by definition - a position, an
                // anchor, a rig's target - so both of its parts scale.
                (Value::Point { x, y }, _) => {
                    *x *= scale.x;
                    *y *= scale.y;
                }
                (Value::Size { width, height }, _) => {
                    *width *= scale.x;
                    *height *= scale.y;
                }
                // A blur is a radius: no direction, so the smaller axis
                // sizes it. Any other number is a share, a weight or an
                // angle, and the pass leaves it alone.
                (Value::Number { value }, "blur") => *value *= scale.uniform(),
                _ => {}
            }
        }
    }
    match &mut node.kind {
        NodeKind::Html {
            css,
            markup,
            width,
            height,
            ..
        } => {
            *css = scale_css(css, scale);
            *markup = scale_inline_styles(markup, scale);
            scale_length(width, scale.x);
            scale_length(height, scale.y);
        }
        NodeKind::Rect {
            width,
            height,
            radius,
            ..
        } => {
            scale_length(width, scale.x);
            scale_length(height, scale.y);
            *radius *= scale.uniform();
        }
        NodeKind::Ellipse { width, height, .. } => {
            scale_length(width, scale.x);
            scale_length(height, scale.y);
        }
        NodeKind::Text(text) => {
            text.size *= scale.uniform();
            if let Some(max_width) = text.max_width.as_mut() {
                *max_width *= scale.x;
            }
            text.letter_spacing *= scale.uniform();
            text.padding *= scale.uniform();
        }
        _ => {}
    }
}

/// A box length in pixels, scaled by one frame ratio. A percentage or
/// `auto` resolves against the new frame wherever it resolves, so it is
/// already re-anchored in the only sense it can be.
fn scale_length(length: &mut Length, scale: f64) {
    if let Length::Px(pixels) = length {
        *pixels *= scale;
    }
}

// ------------------------------------------------------------------- CSS
//
// The stylesheet is walked as declarations: everything between the
// separators (`;`, `{`, `}`) that carries a colon is read as
// `property: value`, and only the `<number>px` tokens inside the value are
// touched. A selector with a pseudo-class (`.card:hover`) splits the same
// way and holds no pixels, so it passes through as itself - and so does a
// media query's breakpoint, which is a length the same pass re-anchors on
// purpose: `@media (min-width: 700px)` written for a 1920 frame means 700
// of those pixels, whatever frame plays it.

/// A stylesheet whose pixel lengths are re-anchored onto a new frame.
fn scale_css(css: &str, scale: Scale) -> String {
    let mut out = String::with_capacity(css.len() + 64);
    let mut rest = css;
    while let Some(at) = rest.find([';', '{', '}']) {
        let (segment, tail) = rest.split_at(at);
        out.push_str(&scale_declaration(segment, scale));
        out.push_str(&tail[..1]);
        rest = &tail[1..];
    }
    out.push_str(&scale_declaration(rest, scale));
    out
}

/// One declaration - or a selector, or an at-rule, which hold no pixels
/// and come back unchanged. Everything up to the value's first character
/// is kept byte for byte; only the value's pixel tokens move.
fn scale_declaration(segment: &str, scale: Scale) -> String {
    let Some(colon) = segment.find(':') else {
        return segment.into();
    };
    let after = &segment[colon + 1..];
    let value_at = colon + 1 + (after.len() - after.trim_start().len());
    let value = &segment[value_at..];
    let scaled = scale_value(value, segment[..colon].trim(), scale);
    format!("{}{}", &segment[..value_at], scaled)
}

/// A declaration's value with its pixel lengths re-anchored, by the
/// direction the property carries them in.
fn scale_value(value: &str, property: &str, scale: Scale) -> String {
    match PropRule::of(property) {
        // A transform: each `translate` family function carries its own
        // directions, argument by argument.
        PropRule::Transform => scale_transform(value, scale),
        // The `translate` property: across, then down.
        PropRule::Translate => scale_translate_args(value, scale, "translate"),
        // A box shorthand: the sides letter in CSS order, top first, so
        // the position of each length in the value - not the count of the
        // ones carrying pixels - says which side it belongs to.
        PropRule::BoxShorthand => {
            let components: Vec<&str> = value.split(' ').collect();
            let positional = components.iter().filter(|c| !c.is_empty()).count() > 1;
            components
                .into_iter()
                .enumerate()
                .map(|(position, component)| {
                    scale_px_tokens(component, &mut |_index| {
                        // The side is the component's own place in the
                        // value: a token inside one component never says
                        // which side a letter names.
                        if positional {
                            box_side(position, scale)
                        } else {
                            scale.uniform()
                        }
                    })
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        rule => scale_px_tokens(value, &mut move |index| rule.factor(index, scale)),
    }
}

/// The direction a property's lengths belong to. The table names the
/// properties the library's own stylesheets carry pixels in; anything
/// else scales uniformly, the honest default for an unknown length.
#[derive(Clone, Copy)]
enum PropRule {
    /// Across the frame.
    X,
    /// Down the frame.
    Y,
    /// No direction of its own: type, hairlines, gaps, radii.
    Uniform,
    /// Offsets first, then blurs and spreads: `box-shadow`.
    Shadow,
    /// A box shorthand: `padding`, `margin`, `inset` - the sides letter
    /// in CSS order, top first.
    BoxShorthand,
    /// The `translate` property: across, then down.
    Translate,
    /// A `transform` value: each function carries its own directions.
    Transform,
}

impl PropRule {
    fn of(property: &str) -> PropRule {
        match property {
            "left"
            | "right"
            | "width"
            | "max-width"
            | "min-width"
            | "margin-left"
            | "margin-right"
            | "padding-left"
            | "padding-right"
            | "grid-template-columns"
            | "column-width"
            | "background-position-x" => PropRule::X,
            "top"
            | "bottom"
            | "height"
            | "max-height"
            | "min-height"
            | "margin-top"
            | "margin-bottom"
            | "padding-top"
            | "padding-bottom"
            | "background-position-y" => PropRule::Y,
            "padding" | "margin" | "inset" => PropRule::BoxShorthand,
            "box-shadow" | "text-shadow" => PropRule::Shadow,
            "transform" => PropRule::Transform,
            "translate" => PropRule::Translate,
            _ => PropRule::Uniform,
        }
    }

    /// The factor for the `index`th pixel length in the value.
    fn factor(self, index: usize, scale: Scale) -> f64 {
        match self {
            PropRule::X => scale.x,
            PropRule::Y => scale.y,
            PropRule::Uniform => scale.uniform(),
            // `0 10px 28px rgba(...)`: the first length runs across, the
            // second down, the rest are blurs and spreads.
            PropRule::Shadow => match index {
                0 => scale.x,
                1 => scale.y,
                _ => scale.uniform(),
            },
            PropRule::BoxShorthand | PropRule::Translate | PropRule::Transform => scale.uniform(),
        }
    }
}

/// The side of the box the `index`th length of a shorthand letters: top,
/// right, bottom, left - so even indices run down the frame and odd ones
/// across it, whatever the count of values said.
fn box_side(index: usize, scale: Scale) -> f64 {
    if index.is_multiple_of(2) {
        scale.y
    } else {
        scale.x
    }
}

/// Rewrite every `<number>px` token in a value, asking `factor` where each
/// one belongs. Numbers without the unit - the counts inside
/// `cubic-bezier()`, a `line-height`, an angle - are left exactly as
/// written.
fn scale_px_tokens(value: &str, factor: &mut dyn FnMut(usize) -> f64) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len() + 16);
    let mut index = 0_usize;
    let mut read = 0_usize;
    while read < bytes.len() {
        let byte = bytes[read];
        let starts_number = byte.is_ascii_digit()
            || ((byte == b'-' || byte == b'+' || byte == b'.')
                && bytes
                    .get(read + 1)
                    .is_some_and(|next| next.is_ascii_digit()));
        if !starts_number {
            // A char, not a byte: non-ASCII text - a stylesheet's own
            // words, an author's note - passes through whole.
            let whole = value[read..].chars().next().expect("a char starts here");
            out.push(whole);
            read += whole.len_utf8();
            continue;
        }
        let start = read;
        read += 1;
        while read < bytes.len() && (bytes[read].is_ascii_digit() || bytes[read] == b'.') {
            read += 1;
        }
        // A length is a number immediately followed by its unit, the way
        // CSS writes one: `10px`, not `10 px` and not `10p`.
        let tail = &value[read..];
        if tail.starts_with("px")
            && !tail[2..]
                .chars()
                .next()
                .is_some_and(|after| after.is_ascii_alphanumeric() || after == '-')
            && let Ok(number) = value[start..read].parse::<f64>()
        {
            out.push_str(&reanchored(number, factor(index)));
            index += 1;
            read += 2;
            continue;
        }
        out.push_str(&value[start..read]);
    }
    out
}

/// A transform value: the `translate` family carries directions, argument
/// by argument, and every other function is left as written.
fn scale_transform(value: &str, scale: Scale) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    let mut rest = value;
    while let Some(at) = rest.find("translate") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (name, arguments) = if let Some(arguments) = rest.strip_prefix("translateX") {
            ("translateX", arguments)
        } else if let Some(arguments) = rest.strip_prefix("translateY") {
            ("translateY", arguments)
        } else if rest.starts_with("translate(") {
            // The family's shortest word: the parenthesis stays with the
            // arguments, the way the X and Y spellings keep theirs.
            ("translate", &rest["translate".len()..])
        } else {
            // Not a translate this pass knows; keep the word and go on
            // looking from after it.
            out.push_str("translate");
            rest = &rest["translate".len()..];
            continue;
        };
        out.push_str(name);
        if let Some(open) = arguments.find('(')
            && let Some(close) = arguments[open..].find(')')
        {
            let close = open + close;
            out.push('(');
            out.push_str(&scale_translate_args(
                &arguments[open + 1..close],
                scale,
                name,
            ));
            out.push(')');
            rest = &arguments[close + 1..];
        } else {
            rest = arguments;
        }
    }
    out.push_str(rest);
    out
}

/// The arguments of one `translate` call: numbers, comma or space
/// separated, scaled argument by argument. The separators are kept as
/// written - an SVG spells its with a comma, CSS with a space, and a
/// restyled stylesheet is the same hand it came from.
fn scale_translate_args(args: &str, scale: Scale, name: &str) -> String {
    let mut out = String::with_capacity(args.len() + 8);
    let mut index = 0_usize;
    let mut rest = args;
    while !rest.is_empty() {
        // The separators the tokens left behind, kept as written.
        let trimmed = rest.trim_start_matches([',', ' ']);
        out.push_str(&rest[..rest.len() - trimmed.len()]);
        rest = trimmed;
        let end = rest.find([',', ' ']).unwrap_or(rest.len());
        let token = &rest[..end];
        rest = &rest[end..];
        if token.is_empty() {
            break;
        }
        out.push_str(&scaled_translate_arg(token, name, index, scale));
        index += 1;
    }
    out
}

/// One translate argument: a bare number (the SVG spelling) or one with
/// its unit (the CSS one). The first runs across the frame, the second
/// down it - unless the function itself says otherwise, `translateY`
/// carrying its one argument down; a third argument would be depth,
/// which nothing here writes.
fn scaled_translate_arg(token: &str, name: &str, index: usize, scale: Scale) -> String {
    let factor = match (name, index) {
        ("translate", 0) | ("translateX", 0) => scale.x,
        ("translate", 1) | ("translateY", 0) => scale.y,
        _ => return token.into(),
    };
    let Some(unit) = token.strip_suffix("px") else {
        return match token.parse::<f64>() {
            Ok(number) => plain(number * factor),
            Err(_) => token.into(),
        };
    };
    match unit.parse::<f64>() {
        Ok(number) => format!("{}px", plain(number * factor)),
        Err(_) => token.into(),
    }
}

/// The inline styles inside a markup tree: the grid lines a backdrop
/// letters `<div style="left: 480px; top: -120px">`, the dots a timeline
/// places - frame pixels, hidden inside the markup the way they were
/// hidden inside the stylesheet. Every `style="…"` attribute's
/// declarations are walked the same way the stylesheet's are.
///
/// An inline `<svg>`'s own geometry is left alone on purpose: a drawing's
/// coordinates are its own (a `viewBox`, not the frame), and the box the
/// markup places it in carries it - the same reason the pass does not walk
/// into a sub-comp.
fn scale_inline_styles(markup: &str, scale: Scale) -> String {
    let mut out = String::with_capacity(markup.len() + 64);
    let mut rest = markup;
    while let Some(at) = rest.find("style=") {
        let tail = &rest[at + "style=".len()..];
        let quote = tail.chars().next();
        if quote != Some('"') && quote != Some('\'') {
            // `style=` without an attribute value the pass can read: keep
            // the word and look on from after it.
            out.push_str(&rest[..at + "style=".len()]);
            rest = tail;
            continue;
        }
        let quote = quote.expect("checked above");
        let Some(close) = tail[1..].find(quote) else {
            break;
        };
        let close = 1 + close;
        out.push_str(&rest[..at + "style=".len()]);
        out.push(quote);
        out.push_str(&scale_inline_declarations(&tail[1..close], scale));
        out.push(quote);
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    out
}

/// One inline style attribute's declarations: `;`-separated, each scaled
/// as the stylesheet's are.
fn scale_inline_declarations(styles: &str, scale: Scale) -> String {
    let mut out = String::with_capacity(styles.len() + 16);
    let mut rest = styles;
    while let Some(at) = rest.find(';') {
        out.push_str(&scale_declaration(&rest[..at], scale));
        out.push(';');
        rest = &rest[at + 1..];
    }
    out.push_str(&scale_declaration(rest, scale));
    out
}

/// A scaled pixel count, written the way a stylesheet can cache it: at
/// most two decimals, the trailing zeros and the point trimmed, so the
/// same input always writes the same bytes.
fn reanchored(number: f64, factor: f64) -> String {
    format!("{}px", plain(number * factor))
}

/// A scaled count with no unit, in the same cacheable spelling.
fn plain(number: f64) -> String {
    if number == 0.0 {
        return "0".into();
    }
    let mut text = format!("{number:.2}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::{Point, TextNode, Transform};
    use crate::curve::Curve;
    use crate::track::{Key, Track};

    /// 1920x1080 onto a shorts frame: half the width, twice the height.
    fn shorts() -> Scale {
        Scale {
            x: 1080.0 / 1920.0,
            y: 1920.0 / 1080.0,
        }
    }

    #[test]
    fn a_comp_onto_its_own_frame_is_untouched() {
        let mut comp = crate::presets::build("funcut.lower-third.glass").expect("a preset");
        let before = format!("{comp:?}");
        restyle_in_place(&mut comp, 1920, 1080);
        assert_eq!(format!("{comp:?}"), before);
        assert_eq!((comp.width, comp.height), (1920, 1080));
    }

    #[test]
    fn a_lower_third_stays_the_lower_third_of_any_frame() {
        let mut comp = crate::presets::build("funcut.lower-third.glass").expect("a preset");
        restyle_in_place(&mut comp, 1080, 1920);
        assert_eq!((comp.width, comp.height), (1080, 1920));
        let card = comp
            .nodes
            .iter()
            .find(|node| node.id == "card")
            .expect("the card");
        // The card's own CSS anchored it at left 120 of 1920 and top 776
        // of 1080; the same share of the new frame is 67.5 across and
        // 776/1080 of 1920 - 1379.56 - down.
        let NodeKind::Html {
            css, width, height, ..
        } = &card.kind
        else {
            panic!("the lower third is markup");
        };
        assert!(css.contains("left: 67.5px"), "{css}");
        assert!(css.contains("top: 1379.56px"), "{css}");
        // A font has no direction of its own: the smaller axis sizes it,
        // so 52px of type reads at 29.25 on the narrow frame.
        assert!(css.contains("font-size: 29.25px"), "{css}");
        // The node's box is the frame, and its position track speaks the
        // new frame's pixels.
        assert_eq!((*width, *height), (Length::Px(1080.0), Length::Px(1920.0)));
        let position = card.tracks.get("position").expect("the settle");
        match &position.keys[0].value {
            Value::Point { x, y } => {
                assert!((x - 960.0 * (1080.0 / 1920.0)).abs() < 1e-9, "x: {x}");
                assert!((y - 554.0 * (1920.0 / 1080.0)).abs() < 1e-9, "y: {y}");
            }
            other => panic!("the settle keys points, not {other:?}"),
        }
    }

    #[test]
    fn the_box_shorthands_letter_their_sides_in_css_order() {
        let scaled = scale_css(
            "a { padding: 26px 44px 28px 30px; margin: 10px auto; }",
            shorts(),
        );
        // 26 of 1080 down becomes 46.22 of 1920 down; 44 of 1920 across
        // becomes 24.75 across; the `auto` is not a length and stays.
        assert!(
            scaled.contains("padding: 46.22px 24.75px 49.78px 16.88px"),
            "{scaled}"
        );
        assert!(scaled.contains("margin: 17.78px auto"), "{scaled}");
        // One value letters every side: the uniform ratio, not a side's.
        let one = scale_css("a { padding: 30px; }", shorts());
        assert!(one.contains("padding: 16.88px"), "{one}");
    }

    #[test]
    fn shadows_scale_their_offsets_and_blurs_separately() {
        let scaled = scale_css(
            "a { box-shadow: 0 10px 28px rgba(0,0,0,0.35); text-shadow: 0 2px 8px #000; }",
            shorts(),
        );
        // The bare `0` offset carries no unit and is left exactly as
        // written; the px lengths move - the first offset across the
        // frame, the second down it, the way CSS letters a shadow.
        assert!(
            scaled.contains("box-shadow: 0 5.62px 49.78px rgba(0,0,0,0.35)"),
            "{scaled}"
        );
        assert!(
            scaled.contains("text-shadow: 0 1.12px 14.22px #000"),
            "{scaled}"
        );
    }

    #[test]
    fn keyframe_translates_scale_argument_by_argument() {
        let scaled = scale_css(
            "@keyframes drift { from { transform: translate(70px, 40px) } \
             to { transform: translate(-80px, -30px) } }",
            shorts(),
        );
        assert!(scaled.contains("translate(39.38px, 71.11px)"), "{scaled}");
        assert!(scaled.contains("translate(-45px, -53.33px)"), "{scaled}");
        // A translateY runs down the frame only, a translateX across.
        let rise = scale_css("a { transform: translateY(10px) }", shorts());
        assert!(rise.contains("translateY(17.78px)"), "{rise}");
        let slide = scale_css("a { transform: translateX(-40px) }", shorts());
        assert!(slide.contains("translateX(-22.5px)"), "{slide}");
        // The `translate` property, where the typography builder writes
        // its entrances: across, then down.
        let settle = scale_css("a { translate: 0 28.8px }", shorts());
        assert!(settle.contains("translate: 0 51.2px"), "{settle}");
        // A scale carries no pixels and comes back as itself.
        let pop = scale_css("a { transform: scale(0.4) }", shorts());
        assert!(pop.contains("scale(0.4)"), "{pop}");
    }

    #[test]
    fn units_the_table_does_not_know_pass_through() {
        let css = "a { animation: wipe 0.55s cubic-bezier(0.16,1,0.3,1) 0.05s both; \
                   line-height: 1; letter-spacing: 0.28em; opacity: 0.92; }";
        assert_eq!(scale_css(css, shorts()), css);
        // A selector's own colon is not a declaration and never was.
        let hover = ".card:hover { left: 120px }";
        let scaled = scale_css(hover, shorts());
        assert!(scaled.starts_with(".card:hover {"), "{scaled}");
        assert!(scaled.contains("left: 67.5px"), "{scaled}");
    }

    #[test]
    fn inline_styles_ride_the_new_frame_and_drawings_stay_whole() {
        // The grid lines a backdrop letters and the dots a timeline places
        // carry their frame pixels inside the markup itself.
        let markup = r##"<div class="line" style="left: 480px; top: -120px; width: 1px; height: 1320px"></div>"##;
        let scaled = scale_inline_styles(markup, shorts());
        assert!(
            scaled.contains("left: 270px; top: -213.33px; width: 0.56px; height: 2346.67px"),
            "{scaled}"
        );
        // An inline SVG's own coordinates are its drawing, not the frame:
        // the box the markup places it in carries it, whole.
        let map = r#"<g class="pin" transform="translate(140,620)"></g>"#;
        assert_eq!(scale_inline_styles(map, shorts()), map);
        // Timings inside an inline style are seconds, and stay.
        let timing = r#"<div class="tag" style="left: 6%; top: 86%; animation-delay: 0.5s"></div>"#;
        assert_eq!(scale_inline_styles(timing, shorts()), timing);
    }

    #[test]
    fn the_backdrops_grid_lines_re_anchor_with_their_preset() {
        let mut comp = crate::presets::build("funcut.backdrop.mesh").expect("a preset");
        restyle_in_place(&mut comp, 1080, 1920);
        let backdrop = comp
            .nodes
            .iter()
            .find(|node| node.id == "mesh")
            .expect("the backdrop");
        let NodeKind::Html { markup, .. } = &backdrop.kind else {
            panic!("the backdrop is markup");
        };
        // The grid's columns stand every 120px of 1920; on the narrow
        // frame they stand every 67.5 of 1080 - the same field of lines,
        // not the leftmost 56% of a wider one.
        assert!(markup.contains("left: 67.5px"), "{markup}");
        assert!(!markup.contains("left: 1320px"), "{markup}");
    }

    #[test]
    fn text_and_shapes_re_anchor_their_own_pixels() {
        let scale = Scale { x: 0.5, y: 2.0 };
        let mut node = crate::comp::Node {
            id: "t".into(),
            parent: None,
            start: 0.0,
            duration: 0.0,
            transform: Transform {
                position: Some(Point::new(960.0, 540.0)),
                ..Transform::default()
            },
            opacity: 1.0,
            blend: crate::comp::Blend::Normal,
            mask: None,
            matte: None,
            effects: Vec::new(),
            motion_blur: None,
            tracks: {
                let mut tracks = std::collections::BTreeMap::new();
                tracks.insert(
                    "size".into(),
                    Track::new(vec![Key::new(
                        0.0,
                        Value::Size {
                            width: 800.0,
                            height: 60.0,
                        },
                    )]),
                );
                tracks
            },
            kind: NodeKind::Text(Box::new(TextNode {
                size: 52.0,
                max_width: Some(1600.0),
                letter_spacing: 2.0,
                padding: 20.0,
                ..TextNode::default()
            })),
        };
        let mut rect = crate::comp::Node {
            id: "r".into(),
            parent: None,
            start: 0.0,
            duration: 0.0,
            transform: Transform::default(),
            opacity: 1.0,
            blend: crate::comp::Blend::Normal,
            mask: None,
            matte: None,
            effects: Vec::new(),
            motion_blur: None,
            tracks: Default::default(),
            kind: NodeKind::Rect {
                width: Length::Px(400.0),
                height: Length::Px(100.0),
                fill: None,
                radius: 8.0,
            },
        };
        restyle_node(&mut node, scale);
        restyle_node(&mut rect, scale);
        let NodeKind::Text(text) = &node.kind else {
            panic!("the node is text");
        };
        // Type scales by the smaller axis: half the width is the smaller
        // ratio here.
        assert!((text.size - 26.0).abs() < 1e-9);
        assert!((text.max_width.unwrap() - 800.0).abs() < 1e-9);
        match node.transform.position {
            Some(point) => assert_eq!((point.x, point.y), (480.0, 1080.0)),
            None => panic!("the position was authored"),
        }
        match &node.tracks.get("size").expect("the size track").keys[0].value {
            Value::Size { width, height } => assert_eq!((*width, *height), (400.0, 120.0)),
            other => panic!("{other:?}"),
        }
        let NodeKind::Rect {
            width,
            height,
            radius,
            ..
        } = &rect.kind
        else {
            panic!("the node is a rect");
        };
        assert_eq!((*width, *height), (Length::Px(200.0), Length::Px(200.0)));
        assert!((radius - 8.0 * 0.5).abs() < 1e-9);
    }

    #[test]
    fn every_preset_re_anchors_onto_a_shorts_frame() {
        for preset in crate::presets::ALL {
            let Some(comp) = crate::presets::build(preset.id) else {
                continue;
            };
            let mut restyled = comp.clone();
            restyle_in_place(&mut restyled, 1080, 1920);
            assert_eq!((restyled.width, restyled.height), (1080, 1920));
            // A restyled comp is still a valid document: the pass moves
            // pixels, it does not break spans.
            assert!(
                restyled.validate().is_empty(),
                "{}: {:?}",
                preset.id,
                restyled.validate()
            );
            // And onto a square companion frame too.
            let mut square = comp.clone();
            restyle_in_place(&mut square, 1080, 1080);
            assert!(square.validate().is_empty(), "{}", preset.id);
        }
    }

    /// The settle a lower third arrives by is still a settle after the
    /// re-anchor: the curve travels with the keys it was written on.
    #[test]
    fn an_entrance_keeps_its_curve_through_the_re_anchor() {
        let mut comp = crate::presets::build("funcut.lower-third.glass").expect("a preset");
        restyle_in_place(&mut comp, 1080, 1920);
        let card = comp
            .nodes
            .iter()
            .find(|node| node.id == "card")
            .expect("the card");
        let position = card.tracks.get("position").expect("the settle");
        assert_eq!(position.keys[0].curve, Some(Curve::EASE_OUT));
        assert_eq!(position.keys[0].at, 0.0);
    }
}
