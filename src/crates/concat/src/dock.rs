// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The workspace's arrangement: a tree of splits and views, walked flat
//! for Slint, which has no recursion.
//!
//! The tree as one small line, for the settings file to remember the
//! arrangement by between runs: [`Dock::encoded`] writes it and
//! [`Dock::decode`] reads it back, and a line that does not read is the
//! caller's default arrangement, never a half-remembered one.

use crate::ui::{DockDivider, DockSide, PaneKind, SeatBox};

pub const SEAT_MIN_W: f32 = 240.0;
pub const SEAT_MIN_H: f32 = 140.0;
/// The floor that holds where the one above cannot: enough of a seat left to
/// find its corner button with, which is the only way back from a layout that
/// has been squeezed too far.
pub const SEAT_MIN_GRAB: f32 = 64.0;
/// The gutter between the halves of a split, and the margin round the lot.
pub const SEAT_GAP: f32 = 8.0;

/// The deepest tree a line is read back as: far past anything a window
/// can show - a seat is at least 240 px one way and 140 the other, so a
/// 4K window nests no more than about thirty deep - which makes this
/// the hand-edit defence the settings file is owed, not a limit a
/// person could meet.
const DECODE_DEPTH: usize = 64;

/// The most splits a line is read back as, with it 256 views, which no
/// arrangement a person makes reaches: the other half of the hand-edit
/// defence, for a line that grows wide instead of deep.
const DECODE_SPLITS: usize = 255;

/// A pane's name in the encoded line, which is the settings file - read
/// by people, so the word is the pane's own.
fn kind_as_word(kind: PaneKind) -> &'static str {
    match kind {
        PaneKind::Media => "media",
        PaneKind::Preview => "preview",
        PaneKind::Inspector => "inspector",
        PaneKind::Timeline => "timeline",
        PaneKind::Keyframes => "keyframes",
    }
}

/// The pane a word names back, or `None` for one no window has - a pane
/// a newer build offers, a word a hand edit made up.
fn word_as_kind(word: &str) -> Option<PaneKind> {
    Some(match word {
        "media" => PaneKind::Media,
        "preview" => PaneKind::Preview,
        "inspector" => PaneKind::Inspector,
        "timeline" => PaneKind::Timeline,
        "keyframes" => PaneKind::Keyframes,
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dock {
    /// One view, filling its box.
    Leaf(PaneKind),
    /// Two nodes and the gutter between them. `columns` means side by side,
    /// which is a vertical gutter dragged left and right; `ratio` is the share
    /// of the usable extent — the box less the gutter — that the first takes.
    Split {
        columns: bool,
        ratio: f32,
        first: Box<Dock>,
        second: Box<Dock>,
    },
}

impl Dock {
    pub fn leaf(kind: PaneKind) -> Box<Dock> {
        Box::new(Dock::Leaf(kind))
    }

    /// The node a path names, following each step into the first branch or the
    /// second. A path that runs past a leaf stops there, which cannot happen
    /// for a path this module produced.
    pub fn at(&self, path: &[bool]) -> &Dock {
        let Some((step, rest)) = path.split_first() else {
            return self;
        };
        match self {
            Dock::Split { first, second, .. } => {
                if *step {
                    second.at(rest)
                } else {
                    first.at(rest)
                }
            }
            leaf => leaf,
        }
    }

    pub fn at_mut(&mut self, path: &[bool]) -> &mut Dock {
        let Some((step, rest)) = path.split_first() else {
            return self;
        };
        match self {
            Dock::Split { first, second, .. } => {
                if *step {
                    second.at_mut(rest)
                } else {
                    first.at_mut(rest)
                }
            }
            leaf => leaf,
        }
    }

    /// The path to the nth leaf, counted in the same walk `lay_out` uses — so
    /// the number a seat carries and the number a drop reports are the same
    /// number. Paths rather than indices for the editing below, because an
    /// index is invalidated by a change elsewhere in the tree and a path is
    /// only invalidated by a change on its own way down.
    pub fn leaf_path(&self, index: usize) -> Option<Vec<bool>> {
        fn walk(node: &Dock, want: usize, seen: &mut usize, path: &mut Vec<bool>) -> bool {
            match node {
                Dock::Leaf(_) => {
                    if *seen == want {
                        return true;
                    }
                    *seen += 1;
                    false
                }
                Dock::Split { first, second, .. } => {
                    path.push(false);
                    if walk(first, want, seen, path) {
                        return true;
                    }
                    path.pop();
                    path.push(true);
                    if walk(second, want, seen, path) {
                        return true;
                    }
                    path.pop();
                    false
                }
            }
        }
        let (mut seen, mut path) = (0, Vec::new());
        walk(self, index, &mut seen, &mut path).then_some(path)
    }

    /// The same for the nth split — parent before children, which is the order
    /// `lay_out` numbers the gutters in.
    pub fn split_path(&self, index: usize) -> Option<Vec<bool>> {
        fn walk(node: &Dock, want: usize, seen: &mut usize, path: &mut Vec<bool>) -> bool {
            let Dock::Split { first, second, .. } = node else {
                return false;
            };
            if *seen == want {
                return true;
            }
            *seen += 1;
            path.push(false);
            if walk(first, want, seen, path) {
                return true;
            }
            path.pop();
            path.push(true);
            if walk(second, want, seen, path) {
                return true;
            }
            path.pop();
            false
        }
        let (mut seen, mut path) = (0, Vec::new());
        walk(self, index, &mut seen, &mut path).then_some(path)
    }

    /// Whether a view of this kind is anywhere in the tree.
    pub fn contains(&self, kind: PaneKind) -> bool {
        match self {
            Dock::Leaf(held) => *held == kind,
            Dock::Split { first, second, .. } => first.contains(kind) || second.contains(kind),
        }
    }

    pub fn kind_at(&self, index: usize) -> Option<PaneKind> {
        match self.at(&self.leaf_path(index)?) {
            Dock::Leaf(kind) => Some(*kind),
            _ => None,
        }
    }

    /// Turn one leaf into a split, with a new view on the named side of it.
    /// Half and half: the seat being split is the only thing that knows how
    /// much room there is, and half of it is the answer that needs no rule.
    pub fn split_leaf(&mut self, path: &[bool], kind: PaneKind, side: DockSide) {
        let node = self.at_mut(path);
        let existing = Box::new(std::mem::replace(node, Dock::Leaf(kind)));
        let (columns, first, second) = match side {
            DockSide::Left => (true, Dock::leaf(kind), existing),
            DockSide::Right => (true, existing, Dock::leaf(kind)),
            DockSide::Top => (false, Dock::leaf(kind), existing),
            _ => (false, existing, Dock::leaf(kind)),
        };
        *node = Dock::Split {
            columns,
            ratio: 0.5,
            first,
            second,
        };
    }

    /// Take a leaf out, and let its sibling take the space — the split it was
    /// half of stops existing. A path with nothing above it is the whole tree,
    /// which cannot be removed: a window with no seats has nowhere to put
    /// anything back.
    pub fn remove_leaf(&mut self, path: &[bool]) {
        let Some((last, above)) = path.split_last() else {
            return;
        };
        let parent = self.at_mut(above);
        let survivor = match parent {
            Dock::Split { first, second, .. } => {
                let keep = if *last { first } else { second };
                std::mem::replace(keep.as_mut(), Dock::Leaf(PaneKind::Media))
            }
            _ => return,
        };
        *parent = survivor;
    }

    /// The tree as one small line, for the settings file to remember the
    /// arrangement by between runs: each split its direction - `c`, side
    /// by side, or `r`, one over the other - and its share of the room,
    /// each view its pane's own name. The window opens with
    /// `c0.780[r0.600[c0.320[media,preview],timeline],inspector]`, which
    /// is this line's own `default_dock`. Read back by [`Dock::decode`].
    pub fn encoded(&self) -> String {
        fn walk(node: &Dock, out: &mut String) {
            match node {
                Dock::Leaf(kind) => out.push_str(kind_as_word(*kind)),
                Dock::Split {
                    columns,
                    ratio,
                    first,
                    second,
                } => {
                    out.push_str(if *columns { "c" } else { "r" });
                    out.push_str(&format!("{ratio:.3}"));
                    out.push('[');
                    walk(first, out);
                    out.push(',');
                    walk(second, out);
                    out.push(']');
                }
            }
        }
        let mut out = String::new();
        walk(self, &mut out);
        out
    }

    /// The tree a line of [`Dock::encoded`] holds, or `None` for one
    /// that is not the tree it was: a pane the window no longer has, a
    /// ratio no drag can leave (a half of no width at all has no handle
    /// to give it one back), brackets without their pair, words after
    /// the end, a tree too deep or too wide to be anything but a hand
    /// edit. `None` is the caller's default dock, never a
    /// half-remembered arrangement.
    pub fn decode(text: &str) -> Option<Dock> {
        /// The tree from where `read` stands, `depth` nodes down.
        fn walk(
            read: &mut std::iter::Peekable<std::str::Chars>,
            depth: usize,
            splits: &mut usize,
        ) -> Option<Dock> {
            if depth > DECODE_DEPTH {
                return None;
            }
            let head = *read.peek()?;
            if head == 'c' || head == 'r' {
                read.next();
                let columns = head == 'c';
                *splits += 1;
                if *splits > DECODE_SPLITS {
                    return None;
                }
                let mut number = String::new();
                while let Some(&next) = read.peek() {
                    if next.is_ascii_digit() || next == '.' {
                        number.push(next);
                        read.next();
                    } else {
                        break;
                    }
                }
                let ratio: f32 = number.parse().ok()?;
                // Within the halves, never one of them: the drag floors
                // each side at a seat's minimum, so no line the window
                // wrote carries a share of nothing or of all.
                if !ratio.is_finite() || ratio <= 0.0 || ratio >= 1.0 {
                    return None;
                }
                if read.next()? != '[' {
                    return None;
                }
                let first = Box::new(walk(read, depth + 1, splits)?);
                if read.next()? != ',' {
                    return None;
                }
                let second = Box::new(walk(read, depth + 1, splits)?);
                if read.next()? != ']' {
                    return None;
                }
                Some(Dock::Split {
                    columns,
                    ratio,
                    first,
                    second,
                })
            } else {
                let mut word = String::new();
                while let Some(&next) = read.peek() {
                    if next.is_ascii_alphanumeric() {
                        word.push(next);
                        read.next();
                    } else {
                        break;
                    }
                }
                Some(Dock::Leaf(word_as_kind(&word)?))
            }
        }
        let (mut read, mut splits) = (text.chars().peekable(), 0);
        let dock = walk(&mut read, 0, &mut splits)?;
        // The line is the whole tree and nothing else: words after the
        // end say something the window cannot show.
        if read.next().is_some() {
            return None;
        }
        Some(dock)
    }
}

/// The tree walked flat: a box per view, a box per gutter.
#[derive(Default)]
pub struct DockLayout {
    pub seats: Vec<SeatBox>,
    pub dividers: Vec<DockDivider>,
    /// The usable extent of each split — its box less the gutter — in the same
    /// order as `dividers`. A divider drag is a delta in pixels and a ratio is
    /// a fraction, and this is what converts between them.
    pub extents: Vec<f32>,
}

pub fn lay_out(node: &Dock, (x, y, w, h): (f32, f32, f32, f32), out: &mut DockLayout) {
    match node {
        Dock::Leaf(kind) => out.seats.push(SeatBox {
            index: out.seats.len() as i32,
            kind: *kind,
            x,
            y,
            width: w.max(0.0),
            height: h.max(0.0),
        }),
        Dock::Split {
            columns,
            ratio,
            first,
            second,
        } => {
            // The slot is taken before the children are walked, so a gutter's
            // number is its split's position in a parent-first walk — which is
            // what `split_path` counts and what a drag reports back.
            let index = out.dividers.len();
            out.dividers.push(DockDivider::default());
            out.extents.push(0.0);

            let along = if *columns { w } else { h };
            let usable = (along - SEAT_GAP).max(0.0);
            let head = (usable * ratio).clamp(0.0, usable);
            out.extents[index] = usable;
            out.dividers[index] = if *columns {
                DockDivider {
                    index: index as i32,
                    columns: true,
                    x: x + head,
                    y,
                    width: SEAT_GAP,
                    height: h.max(0.0),
                }
            } else {
                DockDivider {
                    index: index as i32,
                    columns: false,
                    x,
                    y: y + head,
                    width: w.max(0.0),
                    height: SEAT_GAP,
                }
            };

            if *columns {
                lay_out(first, (x, y, head, h), out);
                lay_out(second, (x + head + SEAT_GAP, y, usable - head, h), out);
            } else {
                lay_out(first, (x, y, w, head), out);
                lay_out(second, (x, y + head + SEAT_GAP, w, usable - head), out);
            }
        }
    }
}

/// The arrangement the editor opens with: the inspector a column down the
/// whole right side, and in the rest the library and the monitor across the
/// top and the timeline under both of them. The inspector is the tallest
/// thing in the window - a stack of sections that would otherwise scroll -
/// and the timeline gives up its right end to it, which is the end with
/// nothing on it yet. About 0.22 of the width to the inspector and 0.25 to
/// the library, which is 0.32 of what is left once the inspector has had
/// its share; the timeline takes the lower 0.4 of the height.
pub fn default_dock() -> Dock {
    Dock::Split {
        columns: true,
        ratio: 0.78,
        first: Box::new(Dock::Split {
            columns: false,
            ratio: 0.6,
            first: Box::new(Dock::Split {
                columns: true,
                ratio: 0.32,
                first: Dock::leaf(PaneKind::Media),
                second: Dock::leaf(PaneKind::Preview),
            }),
            // The timeline, whose VU meters are a column at its own right
            // edge (see vu-meter.slint) rather than a seat of their own.
            second: Dock::leaf(PaneKind::Timeline),
        }),
        second: Dock::leaf(PaneKind::Inspector),
    }
}

/// The top edge of a row, measured down the stack from the first lane.
/// The dock a narrow window shows: the monitor over the timeline, and
/// nothing beside either. The library and the inspector are a switch away
/// on each seat - see `PaneSwitcher` - which on a phone is how they are
/// reached in every editor: one at a time, in the space the picture had.
pub fn compact_dock() -> Dock {
    Dock::Split {
        columns: false,
        ratio: 0.5,
        first: Dock::leaf(PaneKind::Preview),
        second: Dock::leaf(PaneKind::Timeline),
    }
}

pub fn row_top(heights: &[f32], row: i32) -> f32 {
    heights.iter().take(row.max(0) as usize).sum()
}

/// The row a point down the stack falls in, clamped to the stack.
pub fn row_at(heights: &[f32], y: f32) -> i32 {
    let mut top = 0.0;
    for (row, height) in heights.iter().enumerate() {
        top += height;
        if y < top {
            return row as i32;
        }
    }
    (heights.len() as i32 - 1).max(0)
}

/// The row whose top edge is nearest a point down the stack.
///
/// What a *move* wants, and not the same question as `row_at`: dragging a clip
/// halfway into the lane below should put it there, which is the rounding the
/// old `delta / lane-height` did for free back when every lane was one height.
pub fn nearest_row(heights: &[f32], y: f32) -> i32 {
    let (mut top, mut best, mut best_distance) = (0.0_f32, 0_i32, f32::MAX);
    for (row, height) in heights.iter().enumerate() {
        let distance = (top - y).abs();
        if distance < best_distance {
            best_distance = distance;
            best = row as i32;
        }
        top += height;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arrangements the window can hold round-trip whole: what the
    /// line holds, read back, is the same line again - the default dock,
    /// the compact one, and an edited tree of every kind and direction.
    #[test]
    fn the_arrangements_round_trip() {
        let docks = [
            default_dock(),
            compact_dock(),
            Dock::Split {
                columns: false,
                ratio: 0.25,
                first: Dock::leaf(PaneKind::Keyframes),
                second: Box::new(Dock::Split {
                    columns: true,
                    ratio: 0.9,
                    first: Dock::leaf(PaneKind::Media),
                    second: Dock::leaf(PaneKind::Timeline),
                }),
            },
            // The one view the corner buttons can leave: the whole tree.
            Dock::Leaf(PaneKind::Preview),
        ];
        for dock in &docks {
            let line = dock.encoded();
            assert_eq!(Dock::decode(&line).map(|read| read.encoded()), Some(line));
        }
        // The window's own first arrangement, named: what the module doc
        // says the line is.
        assert_eq!(
            default_dock().encoded(),
            "c0.780[r0.600[c0.320[media,preview],timeline],inspector]"
        );
    }

    /// A line that is not the tree it was is nobody's arrangement: the
    /// hand edit, the older build, and the copy that stopped halfway all
    /// fall back to the caller's default rather than a half-remembered
    /// workspace.
    #[test]
    fn a_line_that_is_not_a_tree_is_nobody_s() {
        for bad in [
            "",
            "   ",
            "media preview",
            "media,",
            "nostalgia",
            "c[media,preview]",
            "c0.5[media]",
            "c0.5[media,preview",
            "c0.5(media,preview)",
            "c1.0[media,preview]",
            "c0.0[media,preview]",
            "c0.5[media,preview]preview",
            "r0.5[media]",
        ] {
            assert_eq!(Dock::decode(bad), None, "{bad:?}");
        }
    }

    /// A tree too deep or too wide to be anything but a hand edit is
    /// refused: about thirty deep is the most a 4K window can nest, and
    /// sixty is well past it while still a tree a person could read.
    #[test]
    fn a_tree_too_deep_is_not_an_arrangement() {
        fn chain(depth: usize) -> String {
            match depth {
                0 => "media".to_owned(),
                other => format!("c0.5[{},preview]", chain(other - 1)),
            }
        }
        assert!(Dock::decode(&chain(60)).is_some());
        assert!(Dock::decode(&chain(DECODE_DEPTH + 1)).is_none());
    }
}
