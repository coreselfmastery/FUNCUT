// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The timeline's view: where it is looking, how close, with which tool,
//! and what the lanes know about a track that the document does not.
//!
//! The pane owns the scroll, the zoom, the tool, the snap and pan
//! switches, and each lane's lock and height. It also knows how wide the
//! lanes are on screen, which Slint reports as they change, and from
//! that it says which clips are worth publishing: the ones that intersect
//! the visible window plus one screen either side, so a long cut costs
//! the window what is on screen and not what is in the document.
//!
//! The gestures - a clip dragged, trimmed or razored, a picture moved on
//! the stage - stay with the controller: one gesture spans the lanes and
//! the stage, and an echo of the document, and moves next.

use std::collections::HashMap;

use concat_project::Command;

use crate::studio::Studio;
use crate::ui::{TimelineTool, TrackSize};

/// The closest the timeline zooms: half a millisecond a pixel.
pub const ZOOM_IN_LIMIT: f32 = 0.000_5;
/// The farthest: a second and a half a pixel.
pub const ZOOM_OUT_LIMIT: f32 = 1.5;
/// One step of the menu's zoom, as a factor.
const ZOOM_STEP: f32 = 1.4;

/// What the window knows about a lane that the document does not: whether
/// it is locked, and how tall to draw it.
#[derive(Clone, Copy)]
pub struct LaneView {
    pub locked: bool,
    pub size: TrackSize,
}

impl Default for LaneView {
    fn default() -> Self {
        Self {
            locked: false,
            size: TrackSize::Auto,
        }
    }
}

/// Everything that can happen to the view.
#[derive(Clone, Debug)]
pub enum TimelineMsg {
    ToolChanged(TimelineTool),
    PanChanged(bool),
    SnapChanged(bool),
    /// The menu's Snap row: the other way round.
    SnapToggled,
    /// The magnetic timeline, from the tray's button or the Settings
    /// switch. A preference, not view state: it is remembered.
    /// https://github.com/jub0t/Concat/issues/106
    MagneticChanged(bool),
    /// The menu's Magnetic row: the other way round.
    MagneticToggled,
    /// Linkage on or off for the active timeline: an edit, undone as one.
    LinkageChanged(bool),
    /// The tray's preview axis button: the monitor follows the pointer.
    /// A preference, remembered.
    TrimFollowChanged(bool),
    /// The tray's meter button: the VU meters shown or put away.
    MetersShownChanged(bool),
    PreviewAxisChanged(bool),
    /// The button's menu: whether the sound under the pointer plays too.
    PreviewAxisAudioChanged(bool),
    /// The pointer is over the lanes at this many seconds.
    Hovered(f32),
    /// The pointer left the lanes.
    HoverEnded,
    /// The lanes scrolled sideways, to this many seconds from the start.
    Scrolled(f32),
    /// The wheel or a pinch: by a factor, about an instant; an anchor
    /// below zero keeps the left edge where it is.
    Zoomed {
        factor: f32,
        anchor: f32,
    },
    /// The whole cut across this many pixels.
    ZoomToFit(f32),
    ZoomIn,
    ZoomOut,
    /// The lanes are this wide on screen now, in logical pixels.
    Resized(f32),
    /// The I key: the in point lands at the playhead's place, naming the
    /// first frame of the range the transport loops and the export
    /// takes. The playhead's time comes with the message, because the
    /// pane does not follow it - the studio does.
    InPointMarked(f32),
    /// The O key: the out point lands at the playhead's place, on the
    /// same terms as the in point.
    OutPointMarked(f32),
    /// The in and out points come off: the range is the whole cut again.
    InOutCleared,
    /// A project opened: the view starts at the beginning, nothing locked.
    Reset,
}

/// The timeline's view.
pub struct TimelinePane {
    /// Seconds from the start of the cut at the lanes' left edge.
    pub scroll_left: f32,
    pub seconds_per_pixel: f32,
    pub tool: TimelineTool,
    pub snap: bool,
    /// Hand tool: wheel and drag pan time instead of scrolling the stack.
    pub pan_mode: bool,
    pub lane_view: HashMap<String, LaneView>,
    /// The lanes' width on screen, in logical pixels; zero until Slint has
    /// said, and then every clip is published.
    pub width: f32,
    /// Vertical offset of the lane stack, in logical pixels.
    pub track_scroll: f32,
    /// The playhead is held at the middle of the lanes and the cut moves
    /// under it: the phone's timeline, where a finger drags the lanes to
    /// scrub. `scroll_left` is then a fact about the playhead - half a
    /// screen before it, negative at the start of the cut, which is what
    /// puts the first clip's head at the middle - and the view follows every
    /// seek, every zoom and every resize. Off, the view is its own: it pages
    /// after the playhead and scrolls where it is put, as on a desk.
    pub centred: bool,
    /// The cut's in point, as the I key sets it: the first frame of the
    /// range the transport loops and the export takes, named with the
    /// out point. View marks, not document marks - they live with the
    /// pane, so each timeline keeps its own (the pane is swapped whole
    /// with the tab, see [`TimelineViews::switch`]) and they are never
    /// written to the document. None until marked.
    pub in_point: Option<f32>,
    /// The range's last frame, on the same terms as `in_point`.
    pub out_point: Option<f32>,
}

impl Default for TimelinePane {
    fn default() -> Self {
        Self {
            scroll_left: 0.0,
            seconds_per_pixel: 0.05,
            tool: TimelineTool::Select,
            snap: true,
            pan_mode: false,
            lane_view: HashMap::new(),
            width: 0.0,
            track_scroll: 0.0,
            centred: false,
            in_point: None,
            out_point: None,
        }
    }
}

/// Cached view state for timelines that are not currently active.
///
/// The editor keeps one live pane because Slint publishes one set of lane
/// properties. This cache swaps that pane when the active document timeline
/// changes, so zoom, scroll, tool, snap, and lane sizing do not leak between
/// tabs.
#[derive(Default)]
pub struct TimelineViews {
    saved: HashMap<String, TimelinePane>,
    playheads: HashMap<String, f32>,
    selections: HashMap<String, Vec<String>>,
}

impl TimelineViews {
    /// Save the outgoing pane and restore (or initialise) the incoming one.
    /// The active playhead is used to re-centre phone layouts after restore.
    pub fn switch(
        &mut self,
        from_id: &str,
        to_id: &str,
        current: &mut TimelinePane,
        playhead: &mut f32,
        selection: &mut Vec<String>,
    ) {
        if from_id == to_id {
            return;
        }

        let width = current.width;
        let outgoing = std::mem::take(current);
        self.saved.insert(from_id.to_owned(), outgoing);
        self.playheads.insert(from_id.to_owned(), *playhead);
        self.selections
            .insert(from_id.to_owned(), std::mem::take(selection));

        *current = self.saved.remove(to_id).unwrap_or_default();
        *playhead = self.playheads.remove(to_id).unwrap_or(0.0);
        *selection = self.selections.remove(to_id).unwrap_or_default();

        // The pane geometry belongs to the window, not the timeline. Slint
        // need not emit another resize event just because a tab changed.
        current.width = width;
        current.recentre(*playhead);
    }

    /// Forget a timeline that has been removed from the project.
    pub fn remove(&mut self, timeline_id: &str) {
        self.saved.remove(timeline_id);
        self.playheads.remove(timeline_id);
        self.selections.remove(timeline_id);
    }

    /// A newly opened project must not inherit view state from the old one.
    pub fn clear(&mut self) {
        self.saved.clear();
        self.playheads.clear();
        self.selections.clear();
    }
}

impl TimelinePane {
    /// Applies one message. The studio is the rest of the window; while
    /// this runs the studio's copy of the pane is a blank it must not read.
    pub fn update(&mut self, msg: TimelineMsg, studio: &mut Studio) {
        match msg {
            TimelineMsg::ToolChanged(tool) => self.tool = tool,
            TimelineMsg::PanChanged(on) => self.pan_mode = on,
            TimelineMsg::SnapChanged(on) => self.snap = on,
            TimelineMsg::SnapToggled => self.snap = !self.snap,
            TimelineMsg::MagneticChanged(on) => {
                studio.prefs.set_magnetic(on);
                studio.prefs.save(&studio.host.dirs);
            }
            TimelineMsg::LinkageChanged(on) => {
                let timeline_id = studio.timeline().id.clone();
                studio.apply(Command::SetTimelineLinkage { timeline_id, on });
            }
            TimelineMsg::MagneticToggled => {
                let on = !studio.prefs.magnetic();
                studio.prefs.set_magnetic(on);
                studio.prefs.save(&studio.host.dirs);
            }
            TimelineMsg::TrimFollowChanged(on) => {
                studio.prefs.trim_follow = on;
                studio.prefs.save(&studio.host.dirs);
            }
            TimelineMsg::MetersShownChanged(on) => {
                studio.prefs.vu_meters = Some(on);
                studio.prefs.save(&studio.host.dirs);
                studio.wake_meters();
            }
            TimelineMsg::PreviewAxisChanged(on) => {
                studio.prefs.preview_axis = on;
                studio.prefs.save(&studio.host.dirs);
                if !on {
                    studio.end_hover();
                }
            }
            TimelineMsg::PreviewAxisAudioChanged(on) => {
                studio.prefs.preview_axis_audio = on;
                studio.prefs.save(&studio.host.dirs);
            }
            TimelineMsg::Hovered(seconds) => studio.hover(seconds),
            TimelineMsg::HoverEnded => studio.end_hover(),
            // A centred view may be scrolled off its playhead - a clip
            // dragged to the lanes' edge scrolls them - and comes back to it
            // at the next seek; the floor at zero is the desk's, where the
            // start of the cut is the left edge and nothing is before it.
            TimelineMsg::Scrolled(seconds) => self.scrolled(seconds),
            TimelineMsg::Zoomed { factor, anchor } => {
                let anchor = if anchor < 0.0 {
                    self.default_anchor(studio)
                } else {
                    anchor
                };
                self.zoom(factor, anchor);
                self.recentre(studio.playhead);
            }
            TimelineMsg::ZoomToFit(width) => {
                let span = studio.duration().max(1.0) * 1.05;
                if width > 1.0 {
                    self.seconds_per_pixel = (span / width).clamp(ZOOM_IN_LIMIT, ZOOM_OUT_LIMIT);
                    self.scroll_left = 0.0;
                    self.recentre(studio.playhead);
                }
            }
            TimelineMsg::ZoomIn => {
                let anchor = self.default_anchor(studio);
                self.zoom(1.0 / ZOOM_STEP, anchor);
                self.recentre(studio.playhead);
            }
            TimelineMsg::ZoomOut => {
                let anchor = self.default_anchor(studio);
                self.zoom(ZOOM_STEP, anchor);
                self.recentre(studio.playhead);
            }
            TimelineMsg::Resized(width) => {
                self.width = width.max(0.0);
                self.recentre(studio.playhead);
            }
            TimelineMsg::InPointMarked(at) => self.mark_in(at),
            TimelineMsg::OutPointMarked(at) => self.mark_out(at),
            TimelineMsg::InOutCleared => self.clear_in_out(),
            TimelineMsg::Reset => {
                self.scroll_left = 0.0;
                self.lane_view.clear();
                self.recentre(studio.playhead);
            }
        }
    }

    /// The lanes scrolled to `seconds` at their left edge. See `Scrolled`.
    fn scrolled(&mut self, seconds: f32) {
        self.scroll_left = if self.centred {
            seconds
        } else {
            seconds.max(0.0)
        };
    }

    /// Puts the playhead at the middle of the lanes, when the view is the
    /// centred kind; nothing otherwise, and nothing until the lanes have
    /// said how wide they are. Called after every move of the playhead and
    /// every change of the view's scale or size, so the two never come
    /// apart.
    pub fn recentre(&mut self, playhead: f32) {
        if self.centred && self.width > 0.0 {
            self.scroll_left = playhead - self.width * self.seconds_per_pixel / 2.0;
        }
    }

    /// The anchor point for a zoom that has no pointer position (e.g. keyboard
    /// shortcut or tray buttons): the playhead if on screen, else the center of
    /// the visible timeline.
    fn default_anchor(&self, studio: &Studio) -> f32 {
        let playhead = f64::from(studio.playhead) as f32;
        let screen = self.width * self.seconds_per_pixel;
        if screen > 0.0 && (self.scroll_left..=self.scroll_left + screen).contains(&playhead) {
            playhead
        } else if screen > 0.0 {
            self.scroll_left + screen / 2.0
        } else {
            playhead.max(0.0)
        }
    }

    /// Zooms by a factor about an instant, so the instant under the pointer
    /// stays under it; an anchor below zero holds the left edge instead.
    fn zoom(&mut self, factor: f32, anchor: f32) {
        let before = self.seconds_per_pixel;
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let after = (before * factor).clamp(ZOOM_IN_LIMIT, ZOOM_OUT_LIMIT);
        self.seconds_per_pixel = after;
        if anchor >= 0.0 {
            let left = anchor - (anchor - self.scroll_left) * (after / before);
            self.scroll_left = if self.centred { left } else { left.max(0.0) };
        }
    }

    /// The span of the cut worth publishing: what the lanes show, plus one
    /// screen either side so a scroll never waits on a publish. None until
    /// the lanes have said how wide they are, which means everything.
    pub fn published_span(&self) -> Option<(f32, f32)> {
        if self.width <= 0.0 {
            return None;
        }
        let screen = self.width * self.seconds_per_pixel;
        Some((self.scroll_left - screen, self.scroll_left + 2.0 * screen))
    }

    /// The in point lands at `at` - the playhead, as the I key sends it.
    /// Re-marking moves it; the out point is not touched.
    pub fn mark_in(&mut self, at: f32) {
        self.in_point = Some(at.max(0.0));
    }

    /// The out point lands at `at` - the playhead, as the O key sends it -
    /// on the same terms as [`TimelinePane::mark_in`].
    pub fn mark_out(&mut self, at: f32) {
        self.out_point = Some(at.max(0.0));
    }

    /// The range the in and out points name, when both are set and name a
    /// span: `(from, to)`, the loop the transport plays and the span the
    /// export takes. None while either point is unset, or when the points
    /// as set name nothing - an out at or before the in: the marks are
    /// kept as made, and the range reads from them when they make one
    /// again.
    pub fn in_out_range(&self) -> Option<(f32, f32)> {
        let (from, to) = (self.in_point?, self.out_point?);
        (to > from).then_some((from, to))
    }

    /// Both points come off: the range is the whole cut again.
    pub fn clear_in_out(&mut self) {
        self.in_point = None;
        self.out_point = None;
    }

    /// Whether a clip at `start` for `duration` seconds falls in a span;
    /// every clip does when there is no span.
    pub fn shows(span: Option<(f32, f32)>, start: f32, duration: f32) -> bool {
        match span {
            None => true,
            Some((from, to)) => start + duration.max(0.0) >= from && start <= to,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(width: f32, scroll_left: f32, seconds_per_pixel: f32) -> TimelinePane {
        TimelinePane {
            width,
            scroll_left,
            seconds_per_pixel,
            ..TimelinePane::default()
        }
    }

    #[test]
    fn switching_timelines_restores_independent_view_state() {
        let mut views = TimelineViews::default();
        let mut current = pane(900.0, 12.0, 0.08);
        let mut playhead = 12.5;
        let mut selection = vec!["clip-a".to_owned()];
        current.tool = TimelineTool::Split;
        current.snap = false;
        current.track_scroll = 124.0;
        current.lane_view.insert(
            "track-a".to_owned(),
            LaneView {
                locked: true,
                size: TrackSize::Small,
            },
        );

        views.switch(
            "timeline-a",
            "timeline-b",
            &mut current,
            &mut playhead,
            &mut selection,
        );
        assert_eq!(current.scroll_left, 0.0);
        assert_eq!(current.seconds_per_pixel, 0.05);
        assert_eq!(current.width, 900.0);
        assert!(matches!(current.tool, TimelineTool::Select));
        assert!(current.snap);
        assert_eq!(current.track_scroll, 0.0);
        assert!(current.lane_view.is_empty());
        assert_eq!(playhead, 0.0);
        assert!(selection.is_empty());

        current.scroll_left = 75.0;
        playhead = 42.0;
        selection.push("clip-b".to_owned());
        current.seconds_per_pixel = 0.2;
        views.switch(
            "timeline-b",
            "timeline-a",
            &mut current,
            &mut playhead,
            &mut selection,
        );
        assert_eq!(current.scroll_left, 12.0);
        assert_eq!(current.seconds_per_pixel, 0.08);
        assert!(matches!(current.tool, TimelineTool::Split));
        assert!(!current.snap);
        assert_eq!(current.track_scroll, 124.0);
        assert_eq!(playhead, 12.5);
        assert_eq!(selection, vec!["clip-a".to_owned()]);
        let lane = current.lane_view.get("track-a").expect("saved lane view");
        assert!(lane.locked);
        assert!(matches!(lane.size, TrackSize::Small));
    }

    #[test]
    fn removing_a_timeline_discards_its_cached_view() {
        let mut views = TimelineViews::default();
        let mut current = pane(800.0, 30.0, 0.1);
        let mut playhead = 30.0;
        let mut selection = vec!["old-clip".to_owned()];
        views.switch(
            "timeline-a",
            "timeline-b",
            &mut current,
            &mut playhead,
            &mut selection,
        );
        views.remove("timeline-a");
        views.switch(
            "timeline-b",
            "timeline-a",
            &mut current,
            &mut playhead,
            &mut selection,
        );
        assert_eq!(current.scroll_left, 0.0);
        assert_eq!(current.seconds_per_pixel, 0.05);
        assert_eq!(playhead, 0.0);
        assert!(selection.is_empty());
    }

    #[test]
    fn the_span_is_a_screen_either_side_of_the_view() {
        // 1000 px at 0.05 s/px is a 50 s screen, looking at 100..150.
        let (from, to) = pane(1000.0, 100.0, 0.05).published_span().expect("a span");
        assert!(
            (from - 50.0).abs() < 1e-3 && (to - 200.0).abs() < 1e-3,
            "{from}..{to}"
        );
        // Before the lanes have a width, everything is published.
        assert!(pane(0.0, 100.0, 0.05).published_span().is_none());
        assert!(pane(-5.0, 100.0, 0.05).published_span().is_none());
    }

    #[test]
    fn a_clip_is_shown_when_any_of_it_is_in_the_span() {
        let span = Some((50.0, 250.0));
        assert!(TimelinePane::shows(span, 40.0, 10.0), "ends on the edge");
        assert!(TimelinePane::shows(span, 250.0, 5.0), "starts on the edge");
        assert!(TimelinePane::shows(span, 0.0, 1000.0), "covers the span");
        assert!(!TimelinePane::shows(span, 0.0, 9.0));
        assert!(!TimelinePane::shows(span, 251.0, 100.0));
        // A negative duration is no duration, not a clip that reaches back.
        assert!(!TimelinePane::shows(span, 40.0, -100.0));
        assert!(TimelinePane::shows(None, 1e9, 0.0), "no span, everything");
    }

    #[test]
    fn in_and_out_points_travel_with_their_timeline() {
        let mut views = TimelineViews::default();
        let mut current = pane(900.0, 12.0, 0.08);
        let mut playhead = 12.5;
        let mut selection = vec!["clip-a".to_owned()];
        // The I and O keys mark a range on the timeline being edited.
        current.mark_in(3.0);
        current.mark_out(9.0);
        assert_eq!(current.in_out_range(), Some((3.0, 9.0)));
        views.switch(
            "timeline-a",
            "timeline-b",
            &mut current,
            &mut playhead,
            &mut selection,
        );
        // A timeline never marked has no range.
        assert_eq!(current.in_point, None);
        assert_eq!(current.out_point, None);
        assert_eq!(current.in_out_range(), None);
        // The marks come back with the tab they were made on, whatever
        // the one in between did with its own.
        current.mark_in(0.0);
        current.mark_out(2.0);
        views.switch(
            "timeline-b",
            "timeline-a",
            &mut current,
            &mut playhead,
            &mut selection,
        );
        assert_eq!(current.in_out_range(), Some((3.0, 9.0)));
        // Re-marking moves a point, and the range follows.
        current.mark_out(5.0);
        assert_eq!(current.in_out_range(), Some((3.0, 5.0)));
        // An out at or before the in names nothing: the marks stay, and
        // the range reads as none until they make one again.
        current.mark_in(7.0);
        assert_eq!(current.in_point, Some(7.0));
        assert_eq!(current.out_point, Some(5.0));
        assert_eq!(current.in_out_range(), None);
        // Both points off is the whole cut again.
        current.clear_in_out();
        assert_eq!((current.in_point, current.out_point), (None, None));
        assert_eq!(current.in_out_range(), None);
        // A mark never lands before the start of the cut.
        current.mark_in(-4.0);
        assert_eq!(current.in_point, Some(0.0));
    }

    #[test]
    fn a_centred_view_keeps_the_playhead_in_the_middle() {
        let mut view = pane(400.0, 0.0, 0.05);
        view.centred = true;
        // A 400 px screen at 0.05 s/px is 20 s; the playhead at 3 s puts
        // the left edge 7 s before the start of the cut.
        view.recentre(3.0);
        assert!(
            (view.scroll_left + 7.0).abs() < 1e-6,
            "{}",
            view.scroll_left
        );
        assert!(((3.0 - view.scroll_left) / view.seconds_per_pixel - 200.0).abs() < 1e-3);
        // A zoom about the playhead keeps it where it is: the middle.
        view.zoom(0.5, 3.0);
        assert!(((3.0 - view.scroll_left) / view.seconds_per_pixel - 200.0).abs() < 1e-3);
        // A scroll may take the view off its playhead, before zero included.
        view.scrolled(-4.0);
        assert_eq!(view.scroll_left, -4.0);
        // Not centred, the desk's floor holds.
        view.centred = false;
        view.recentre(3.0);
        assert_eq!(view.scroll_left, -4.0);
        view.scrolled(-4.0);
        assert_eq!(view.scroll_left, 0.0);
    }

    /// What the lanes' pinch sends: Slint's scale since the fingers landed,
    /// turned into the step since the last update.
    fn pinch(view: &mut TimelinePane, scales: &[f32], anchor: f32) {
        let mut last = 1.0;
        for &scale in scales {
            view.zoom(last / scale, anchor);
            view.recentre(3.0);
            last = scale;
        }
    }

    #[test]
    fn a_pinch_zooms_by_its_whole_scale_about_the_fingers() {
        // On a desk: the instant between the fingers stays between them.
        let mut view = pane(1000.0, 10.0, 0.1);
        let before = (20.0 - view.scroll_left) / view.seconds_per_pixel;
        pinch(&mut view, &[1.1, 1.3, 1.25, 2.0], 20.0);
        assert!(
            (view.seconds_per_pixel - 0.05).abs() < 1e-6,
            "{}",
            view.seconds_per_pixel
        );
        let after = (20.0 - view.scroll_left) / view.seconds_per_pixel;
        assert!((before - after).abs() < 1e-2, "{before} {after}");
        // Spread past the closest zoom and back: held at the limit, and
        // turning back zooms out at once rather than after a dead stretch.
        pinch(&mut view, &[1e4, 5e3], 20.0);
        assert!(view.seconds_per_pixel > ZOOM_IN_LIMIT);
        assert!((view.seconds_per_pixel - 2.0 * ZOOM_IN_LIMIT).abs() < 1e-6);

        // On a phone: whatever the fingers' middle, the playhead stays at
        // the lanes' middle, as the zoom buttons keep it.
        let mut phone = pane(400.0, 0.0, 0.05);
        phone.centred = true;
        phone.recentre(3.0);
        pinch(&mut phone, &[0.8, 0.5], 9.0);
        assert!((phone.seconds_per_pixel - 0.1).abs() < 1e-6);
        assert!(((3.0 - phone.scroll_left) / phone.seconds_per_pixel - 200.0).abs() < 1e-3);
    }

    #[test]
    fn zoom_keeps_the_anchor_under_the_pointer_and_stays_in_range() {
        let mut view = pane(1000.0, 10.0, 0.1);
        // The instant 20 s is at pixel 100; zooming in about it keeps it there.
        view.zoom(0.5, 20.0);
        assert!((view.seconds_per_pixel - 0.05).abs() < 1e-6);
        assert!((view.scroll_left - 15.0).abs() < 1e-6);
        assert!(((20.0 - view.scroll_left) / view.seconds_per_pixel - 100.0).abs() < 1e-3);
        // The limits hold, and a scroll never goes negative.
        view.zoom(1e9, -1.0);
        assert_eq!(view.seconds_per_pixel, ZOOM_OUT_LIMIT);
        view.zoom(1e-9, 0.0);
        assert_eq!(view.seconds_per_pixel, ZOOM_IN_LIMIT);
        assert!(view.scroll_left >= 0.0);
        // Nonsense factors change nothing.
        let before = view.seconds_per_pixel;
        view.zoom(f32::NAN, 0.0);
        view.zoom(0.0, 0.0);
        view.zoom(-2.0, 0.0);
        assert_eq!(view.seconds_per_pixel, before);
    }
}
