// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The workspace's arrangement: the desktop's own tree (src/crates/
//! concat/src/dock.rs), walked flat for Slint, which has no recursion -
//! the tree, the default arrangement, and the walk, unchanged. The
//! browser build opens with the arrangement a desk opens with; the
//! drag-a-panel verbs that reshape it are the engine's, not the GUI's,
//! and stay unwired until the browser has a session of its own.

use crate::ui::{DockDivider, PaneKind, SeatBox};

/// The gutter between the halves of a split, and the margin round the lot.
pub const SEAT_GAP: f32 = 8.0;

/// A view or a split of two, as the desktop's dock.rs has it.
#[derive(Clone, Debug, PartialEq)]
pub enum Dock {
    /// One view, filling its box.
    Leaf(PaneKind),
    /// Two nodes and the gutter between them. `columns` means side by
    /// side, which is a vertical gutter dragged left and right; `ratio`
    /// is the share of the usable extent that the first takes.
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
}

/// The arrangement's boxes and gutters, as the workspace draws them.
#[derive(Default)]
pub struct DockLayout {
    pub seats: Vec<SeatBox>,
    pub dividers: Vec<DockDivider>,
}

/// Walks one node of the tree into `out`, laying it into the box
/// `(x, y, w, h)` - the desktop's own walk, unchanged.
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
            // The slot is taken before the children are walked, so a
            // gutter's number is its split's position in a parent-first
            // walk.
            let index = out.dividers.len();
            out.dividers.push(DockDivider::default());

            let along = if *columns { w } else { h };
            let usable = (along - SEAT_GAP).max(0.0);
            let head = (usable * ratio).clamp(0.0, usable);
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
/// whole right side, and in the rest the library and the monitor across
/// the top and the timeline under both of them - the desktop's own
/// default arrangement, unchanged.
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
            // edge rather than a seat of their own.
            second: Dock::leaf(PaneKind::Timeline),
        }),
        second: Dock::leaf(PaneKind::Inspector),
    }
}

/// The dock a narrow window shows: the monitor over the timeline, and
/// nothing beside either - the desktop's own compact arrangement.
pub fn compact_dock() -> Dock {
    Dock::Split {
        columns: false,
        ratio: 0.5,
        first: Dock::leaf(PaneKind::Preview),
        second: Dock::leaf(PaneKind::Timeline),
    }
}
