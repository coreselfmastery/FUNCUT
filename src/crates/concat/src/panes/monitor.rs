// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The monitor: the frame at the playhead, one request at a time.
//!
//! The pane owns the picture, the busy and wanted flags that serialise
//! requests, the generation that retires a request the moment a newer one
//! is wanted, the quality tier per timeline, and the worker that draws a
//! frame. What goes into the frame - the flattened clips with their
//! titles, a look being auditioned, a cutout being painted - is the
//! controller's to say, and the pane asks it for that list. A request
//! while one is out waits for it, and the newest wins - on the screen
//! too, not only in the queue: a frame that arrives for a position
//! already superseded is dropped rather than shown on its way past (audit
//! 2026-11-04, #1, #2), and a frame that could not be drawn says so once
//! per project and then stops repeating itself. A project closing
//! retires the request that is out, too: the project epoch drops its
//! delivery at the door, and a delivery dropped there is one that never
//! reaches the arm that clears the busy flag - the pane clears it
//! itself, or waits forever on a frame that will not be handed to it.
//!
//! A run on the software rasteriser - lavapipe, the adapter wgpu answers
//! with on a machine whose GPU it cannot drive - draws gentler here:
//! Quarter is the finest tier, the frame is capped at 960×540, and the
//! first frame says so, once, in words (audit A2-1).
//!
//! The stage's gestures - pressing, dragging and releasing a picture on
//! the monitor - are not here: one [`crate::studio::Gesture`] spans the
//! stage and the lanes, so they live with the timeline's.

use std::collections::HashMap;
use std::sync::Arc;

use concat_host::preview::FrameSpec;
use concat_project::model::Project;

use crate::host::{spawn_detached, spawn_frame};
use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::studio::Studio;

/// Everything that can happen to the monitor.
pub enum MonitorMsg {
    /// The frame at the playhead is wanted.
    Request,
    /// The worker is done: a frame, or why not, and the generation of the
    /// request it answers - the pane's when it is the newest one, and
    /// stale otherwise.
    Frame(Result<Picture, String>, FrameSpec, u64),
    /// The quality picker: 0 full, 1 half, 2 quarter.
    QualityChanged(i32),
    /// A project opened: the monitor starts clean and may complain again.
    Opened,
    /// The project closed: nothing to show.
    Closed,
}

impl std::fmt::Debug for MonitorMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Request => write!(f, "Request"),
            Self::Frame(result, spec, generation) => write!(
                f,
                "Frame({}, {spec:?}, generation {generation})",
                match result {
                    Ok(Picture::Sources(_)) => "sources".to_owned(),
                    Ok(Picture::Pixels(_, w, h)) => format!("{w}x{h} pixels"),
                    Err(error) => format!("error {error:?}"),
                }
            ),
            Self::QualityChanged(index) => write!(f, "QualityChanged({index})"),
            Self::Opened => write!(f, "Opened"),
            Self::Closed => write!(f, "Closed"),
        }
    }
}

/// A monitor frame on its way to the window.
pub enum Picture {
    /// Decoded and placed, waiting to be drawn on the window's own device -
    /// which happens back on this thread, never on the worker that decoded
    /// it. See `Monitor::texture_of`.
    Sources(concat_export::PreviewSources),
    /// Raw RGBA, to be uploaded.
    Pixels(Vec<u8>, u32, u32),
}

/// The monitor's state.
#[derive(Default)]
pub struct MonitorPane {
    /// The last frame drawn.
    pub image: slint::Image,
    busy: bool,
    wanted: bool,
    /// Whether the request out now - or the frame on screen, once it is
    /// back - asked for the proxies: what tells the end of a scrub to
    /// trade the working copy it was reading for the original's frame.
    pub frame_was_proxied: bool,
    /// Said once per project: a monitor that cannot decode says so, and
    /// then stops repeating itself.
    failed: bool,
    /// Said once per run: a pane drawing on the software rasteriser says
    /// so the first time it draws, and never again - a slow preview is a
    /// known thing, not a mystery to blame the editor for (audit A2-1).
    warned_software: bool,
    /// 0 Full, 1 Half, 2 Quarter of the output size, by timeline id. Kept
    /// per timeline because the cost it trades against is the timeline's
    /// frame - a 4K cut wants the quarter setting that a 1080p cut beside
    /// it does not - and the trade is the window's, not the document's,
    /// so it is remembered here and not saved.
    quality: HashMap<String, usize>,
    /// When the request out now was sent.
    asked: Option<std::time::Instant>,
    /// How the frames of the current playback arrived.
    cadence: Cadence,
    /// Which request the pane is waiting on, counted up whenever the
    /// picture it wants changes: a request made, a position wanted under a
    /// busy monitor. A frame delivered for anything but the newest
    /// generation is a position already scrubbed past - it is dropped, not
    /// drawn on its way to the newest one (audit 2026-11-04, #1).
    generation: u64,
    /// The clip the last original was fetched for while the pointer hovered,
    /// and when: the preview axis crossing the lanes is owed the original
    /// at most once a tenth of a second a clip, and the proxy between
    /// (audit A2-10).
    hover_original: Option<(String, std::time::Instant)>,
}

/// How often the pointer's hover is owed an original frame, per clip: a
/// sweep of the pointer costs one decode of a file a tenth of a second and
/// proxies between (audit A2-10).
const HOVER_ORIGINAL: std::time::Duration = std::time::Duration::from_millis(100);

/// How smoothly a playback's frames reached the monitor: one line in the
/// log when it stops, so a stutter is a number and not an impression.
#[derive(Default, Debug, PartialEq)]
struct Cadence {
    shown: u32,
    /// Frames showing the same timeline frame as the one before.
    repeated: u32,
    /// Timeline frames that passed without ever being shown.
    skipped: u32,
    /// The longest a request waited for its frame.
    worst: std::time::Duration,
    last: Option<i64>,
}

impl Cadence {
    /// Counts a frame of the timeline frame `index` that took `wait`.
    fn count(&mut self, index: i64, wait: std::time::Duration) {
        self.shown += 1;
        self.worst = self.worst.max(wait);
        match self.last {
            Some(last) if index == last => self.repeated += 1,
            Some(last) if index > last + 1 => {
                self.skipped += u32::try_from(index - last - 1).unwrap_or(u32::MAX);
            }
            _ => {}
        }
        self.last = Some(index);
    }

    /// Logs what was counted and starts over.
    fn report(&mut self, fps: f64) {
        if self.shown > 0 {
            log::info!(
                "playback: {} frames shown at {fps:.3} fps, {} repeated, {} skipped, \
                 worst wait {} ms",
                self.shown,
                self.repeated,
                self.skipped,
                self.worst.as_millis(),
            );
        }
        *self = Self::default();
    }
}

impl MonitorPane {
    /// Applies one message. The studio is the rest of the window; while
    /// this runs the studio's copy of the pane is a blank it must not read.
    pub fn update(&mut self, msg: MonitorMsg, studio: &mut Studio) {
        match msg {
            MonitorMsg::Request => self.request(studio),
            MonitorMsg::Frame(result, spec, generation) => {
                self.busy = false;
                // A frame for a position the pointer has already left: the
                // request that superseded it bumped the generation, and
                // this one's is older. Not drawn, not counted, not said -
                // and the newest position is asked for at once if it was
                // waiting on this worker.
                if !self.serves_current(generation) {
                    if self.wanted {
                        self.request(studio);
                    }
                    return;
                }
                let fps = studio.project().active().video.rate();
                let wait = self.asked.take().map(|at| at.elapsed()).unwrap_or_default();
                if spec.moving && result.is_ok() {
                    self.cadence
                        .count((spec.time * fps + 1e-6).floor() as i64, wait);
                } else if !spec.moving {
                    self.cadence.report(fps);
                }
                let picture = match result {
                    // Drawn here and not on the worker: this is the event
                    // loop, the one thread the window's renderer submits
                    // from, and a second thread submitting beside it hangs
                    // the GPU - see `Monitor::texture_of`. A software
                    // rasteriser never gets this far: its frames arrive as
                    // pixels, drawn on the worker (audit A2-2).
                    Ok(Picture::Sources(sources)) => studio
                        .host
                        .monitor
                        .texture_of(&sources, spec)
                        .and_then(|texture| {
                            slint::Image::try_from(texture)
                                .map_err(|error| format!("preview texture: {error}"))
                        }),
                    Ok(Picture::Pixels(bytes, width, height)) => {
                        let buffer =
                            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                                &bytes, width, height,
                            );
                        Ok(slint::Image::from_rgba8(buffer))
                    }
                    Err(error) => Err(error),
                };
                match picture {
                    Ok(image) => self.image = image,
                    Err(error) => {
                        log::warn!("preview: {error}");
                        if !self.failed {
                            self.failed = true;
                            studio.notify(&tf("monitor.previewFailed", &[&error]), true);
                        }
                    }
                }
                if self.wanted {
                    self.request(studio);
                }
            }
            MonitorMsg::QualityChanged(index) => {
                let id = studio.project().active_timeline_id.clone();
                self.quality.insert(id, (index.max(0) as usize).min(2));
                self.request(studio);
            }
            MonitorMsg::Opened => {
                self.failed = false;
                // A new project's timelines are not the old one's, even
                // where their ids agree (every project's founding timeline
                // is "TL1"): the quality the last project chose on its own
                // frame must not follow the new one in, the way the
                // per-timeline view-state is cleared on the same open.
                self.quality.clear();
            }
            MonitorMsg::Closed => self.close(),
        }
    }

    /// The quality tier for the project's active timeline: 0 full, 1
    /// half, 2 quarter. Half until chosen - and where the run's adapter
    /// is the software rasteriser, Quarter is as fine as it gets,
    /// whatever was picked; see [`Self::tier_for`].
    pub fn quality_of(&self, project: &Project) -> usize {
        let picked = self
            .quality
            .get(&project.active_timeline_id)
            .copied()
            .unwrap_or(1);
        Self::tier_for(crate::gpu::adapter_is_software(), picked)
    }

    /// The tier the pane draws at, from the tier that was picked:
    /// Quarter wherever the adapter is a software rasteriser, because on
    /// one every preview pixel is a CPU pixel and a finer tier is a
    /// promise the machine cannot keep (audit A2-1).
    pub fn tier_for(software: bool, picked: usize) -> usize {
        if software { picked.max(2) } else { picked }
    }

    /// The frame's size at a quality tier: the output scaled, rounded to
    /// even dimensions, never smaller than two pixels a side - and on the
    /// software rasteriser never larger than 960×540 either, whatever the
    /// timeline's quarter works out to; see [`Self::cap_for_software`].
    pub fn frame_size(quality: usize, (width, height): (u32, u32)) -> (u32, u32) {
        let scale = match quality {
            0 => 1.0,
            1 => 0.5,
            _ => 0.25,
        };
        let side = |px: u32| ((f64::from(px) * scale).round() as u32).max(2) & !1;
        let sized = (side(width), side(height));
        if crate::gpu::adapter_is_software() {
            Self::cap_for_software(sized)
        } else {
            sized
        }
    }

    /// The size a software rasteriser may be asked for: the tier's frame
    /// capped at 960×540 - the shape kept, the sides even, nothing
    /// smaller than two pixels. Four times the area is four times the CPU
    /// seconds on an adapter that is a CPU, and the quarter of a 4K
    /// timeline is exactly this cap; an 8K one is what it stops
    /// (audit A2-1).
    pub fn cap_for_software((width, height): (u32, u32)) -> (u32, u32) {
        const MAX: (u32, u32) = (960, 540);
        if width <= MAX.0 && height <= MAX.1 {
            return (width, height);
        }
        let scale = (f64::from(MAX.0) / f64::from(width.max(1)))
            .min(f64::from(MAX.1) / f64::from(height.max(1)));
        let side = |px: u32| ((f64::from(px) * scale).round() as u32).max(2) & !1;
        (side(width), side(height))
    }

    /// A request while one is out: the newest wins, and the one in flight
    /// is retired - its frame, when it lands, is not the one to show.
    fn note_wanted(&mut self) {
        self.wanted = true;
        self.generation += 1;
    }

    /// Whether a frame delivered from `generation` is the one to show:
    /// the newest request the pane has is the only one whose frame belongs
    /// on the monitor, whatever order the workers finish in.
    fn serves_current(&self, generation: u64) -> bool {
        generation == self.generation
    }

    /// Nothing to show, and nothing out that owes the pane a frame. The
    /// request that was decoding when the project closed is dropped at
    /// delivery by the project epoch, and a delivery dropped there never
    /// reaches the Frame arm - the only place `busy` is cleared - so a
    /// pane left busy would wait forever on a frame that will not be
    /// handed to it, and the monitor of every project after it would
    /// stay dark. Closing spends the generation the request held, so a
    /// frame that does land anyway - from some delivery path the epoch
    /// does not cover - is stale on arrival and not drawn (audit
    /// 2026-11-04, #1).
    fn close(&mut self) {
        self.generation += 1;
        self.busy = false;
        self.wanted = false;
        self.asked = None;
        self.cadence = Cadence::default();
        self.image = slint::Image::default();
    }

    /// The software rasteriser's one line, said on the first frame the
    /// pane draws on it and never again: a preview drawing on the CPU
    /// rather than a GPU is slower, and the tier and cap that came with
    /// the news are why - the person is told so, in words, instead of
    /// being left with a slow preview to blame the editor for
    /// (audit A2-1).
    fn warn_software(&mut self, studio: &mut Studio) {
        if self.warned_software || !crate::gpu::adapter_is_software() {
            return;
        }
        self.warned_software = true;
        studio.notify_warning(&t("monitor.softwarePreview"));
    }

    /// Asks the engine for the frame at the playhead - or under the pointer,
    /// while the preview axis has it - one at a time.
    fn request(&mut self, studio: &mut Studio) {
        if studio.on_start || studio.session.is_none() {
            return;
        }
        self.warn_software(studio);
        if self.busy {
            self.note_wanted();
            return;
        }
        let (width, height) =
            Self::frame_size(self.quality_of(studio.project()), studio.output_size());
        let Some((clips, settings)) = studio.preview_clips() else {
            return;
        };
        let quality = self.quality_of(studio.project());
        // The pointer crossing the lanes with the preview axis on is a
        // moving picture in every sense that matters: its frames are owed
        // the way a scrub's are - the proxy while the pointer is between,
        // and the original itself at most once a tenth of a second a clip,
        // so a sweep of the pointer costs one decode of the file a clip
        // and proxies between (audit A2-10).
        let hovering = studio.hover.is_some() && studio.source.is_none();
        let under = hovering
            .then(|| studio.showing_clip())
            .flatten()
            .map(|clip| clip.id.clone());
        let original_due = match (&under, self.hover_original.as_ref()) {
            (Some(under), Some((clip, at))) => *clip != *under || at.elapsed() >= HOVER_ORIGINAL,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if hovering
            && original_due
            && let Some(under) = under
        {
            self.hover_original = Some((under, std::time::Instant::now()));
        }
        let spec = FrameSpec {
            time: f64::from(studio.preview_time()),
            width,
            height,
            moving: studio.playing || studio.source.as_ref().is_some_and(|source| source.playing),
            // Playback reads proxies at Half and Quarter; Full playback
            // reads the originals so it is not blurred up. Scrubbing is a
            // separate fast-interaction path: when enabled, it may use the
            // proxy even at Full, temporarily trading sharpness for a frame
            // that can follow the pointer. Once the drag settles, the
            // studio's scrub beat requests the original frame again.
            // Turning proxies off disables both paths, including old copies.
            proxy: studio.prefs.proxies()
                && ((quality > 0
                    && (studio.playing
                        || studio.source.as_ref().is_some_and(|source| source.playing)))
                    || (studio.prefs.proxies_on_scrub() && studio.scrubbing())
                    || (hovering && !original_due)),
            color_space: studio.project().active().video.color_space,
        };
        self.frame_was_proxied = spec.proxy;
        if !studio.playing {
            self.cadence.report(studio.project().active().video.rate());
        }
        let monitor = studio.host.monitor.clone();
        self.busy = true;
        self.wanted = false;
        self.generation += 1;
        let generation = self.generation;
        self.asked = Some(std::time::Instant::now());
        spawn_frame(
            move || {
                // On the window's device the frame stays a texture; without
                // one it comes back as pixels and is uploaded here. The
                // software rasteriser takes the pixel path too: it is a
                // device to `has_gpu`, but drawing on it is a CPU frame,
                // and a CPU frame belongs on this worker rather than on
                // the one thread the window's renderer draws the window
                // on (audit A2-2).
                let frame = if monitor.has_gpu() && !crate::gpu::adapter_is_software() {
                    monitor
                        .frame_sources(Arc::clone(&clips), &settings, spec)
                        .map(Picture::Sources)
                } else {
                    monitor
                        .frame(Arc::clone(&clips), &settings, spec)
                        .map(|bytes| Picture::Pixels(bytes, width, height))
                };
                // Decode-ahead for whatever comes next, on a worker of its
                // own, so the frame goes to the window without waiting for
                // it and the next frame can start meanwhile. Playing, the
                // full window ahead: the scheduler adds only the frames it
                // has not queued yet, so asking for all of them each frame
                // costs nothing and keeps a slow decode from catching up
                // with the playhead.
                {
                    let monitor = monitor.clone();
                    let settings = settings.clone();
                    let ahead = if spec.moving {
                        concat_media::prefetch::AHEAD
                    } else {
                        2
                    };
                    spawn_detached(move || monitor.prefetch(clips, &settings, spec, ahead));
                }
                frame
            },
            move |studio, _, _, result| {
                studio.handle(Msg::Monitor(MonitorMsg::Frame(result, spec, generation)));
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_even_sided_and_never_vanishes() {
        assert_eq!(MonitorPane::frame_size(0, (1920, 1080)), (1920, 1080));
        assert_eq!(MonitorPane::frame_size(1, (1920, 1080)), (960, 540));
        assert_eq!(MonitorPane::frame_size(2, (1920, 1080)), (480, 270));
        // An odd output at half is rounded to even, as the encoder and the
        // chroma planes need.
        assert_eq!(MonitorPane::frame_size(1, (1001, 1001)), (500, 500));
        // Nothing gets smaller than two pixels a side, whatever the tier.
        assert_eq!(MonitorPane::frame_size(2, (1, 1)), (2, 2));
        assert_eq!(MonitorPane::frame_size(2, (0, 0)), (2, 2));
        // A tier past the picker's three is the smallest one.
        assert_eq!(MonitorPane::frame_size(9, (400, 400)), (100, 100));
    }

    /// A software rasteriser draws no finer than Quarter, whatever was
    /// picked - and a real adapter keeps exactly what was picked
    /// (audit A2-1).
    #[test]
    fn a_software_rasteriser_draws_no_finer_than_quarter() {
        assert_eq!(
            MonitorPane::tier_for(true, 0),
            2,
            "Full is clamped to Quarter"
        );
        assert_eq!(
            MonitorPane::tier_for(true, 1),
            2,
            "Half is clamped to Quarter"
        );
        assert_eq!(MonitorPane::tier_for(true, 2), 2);
        assert_eq!(
            MonitorPane::tier_for(false, 0),
            0,
            "a GPU keeps the picked tier"
        );
        assert_eq!(MonitorPane::tier_for(false, 1), 1);
    }

    /// A software rasteriser draws no larger than a quarter of HD: the
    /// tier's frame, capped at 960×540 with the shape kept and the sides
    /// even. A 4K timeline's quarter is exactly the cap; an 8K one's is a
    /// quarter of it again (audit A2-1).
    #[test]
    fn a_software_rasteriser_draws_no_larger_than_a_quarter_of_hd() {
        assert_eq!(
            MonitorPane::cap_for_software((960, 540)),
            (960, 540),
            "exactly the cap, untouched"
        );
        assert_eq!(
            MonitorPane::cap_for_software((480, 270)),
            (480, 270),
            "under the cap, as asked"
        );
        // 8K's quarter is 1920×1080: back to the 960×540 floor.
        assert_eq!(MonitorPane::cap_for_software((1920, 1080)), (960, 540));
        // A tall frame past the cap keeps its shape: the height is what
        // stops it, and the width follows - to the even pixel.
        assert_eq!(MonitorPane::cap_for_software((270, 1080)), (134, 540));
        // One side past the cap caps the other with it, shape kept.
        assert_eq!(MonitorPane::cap_for_software((1920, 540)), (960, 270));
        // Nothing gets smaller than two pixels a side, however it is capped.
        assert_eq!(MonitorPane::cap_for_software((2, 2)), (2, 2));
    }

    #[test]
    fn a_cadence_counts_repeats_and_gaps() {
        let ms = std::time::Duration::from_millis;
        let mut cadence = Cadence::default();
        for (index, wait) in [(0, 10), (1, 12), (1, 40), (4, 8)] {
            cadence.count(index, ms(wait));
        }
        assert_eq!(cadence.shown, 4);
        assert_eq!(cadence.repeated, 1);
        assert_eq!(cadence.skipped, 2, "frames 2 and 3 never came");
        assert_eq!(cadence.worst, ms(40));
        cadence.report(30.0);
        assert_eq!(cadence, Cadence::default(), "a report starts over");
    }

    #[test]
    fn quality_is_half_until_chosen_and_kept_per_timeline() {
        let mut pane = MonitorPane::default();
        let mut project = Project {
            active_timeline_id: "a".to_owned(),
            ..Project::default()
        };
        assert_eq!(pane.quality_of(&project), 1);
        pane.quality.insert("a".to_owned(), 2);
        assert_eq!(pane.quality_of(&project), 2);
        project.active_timeline_id = "b".to_owned();
        assert_eq!(pane.quality_of(&project), 1, "another timeline has its own");
    }

    /// A frame delivered for a position already superseded - the scrub that
    /// moved on while the old position's decode was still running - is not
    /// the one to show: every want retires the in-flight request's claim on
    /// the monitor, and only the newest generation is served (audit
    /// 2026-11-04, #1).
    #[test]
    fn a_frame_from_a_superseded_request_is_not_the_one_to_show() {
        // A request is out: the pane is busy on its generation, and a
        // frame for it is the one to show.
        let mut pane = MonitorPane {
            busy: true,
            generation: 1,
            ..MonitorPane::default()
        };
        assert!(pane.serves_current(1), "the request out is the newest one");
        // The playhead moves on while it decodes - once, then again, as a
        // drag does - and every want retires the in-flight request's claim.
        pane.note_wanted();
        pane.note_wanted();
        assert!(pane.wanted);
        assert_eq!(pane.generation, 3, "each want retires what came before it");
        assert!(
            !pane.serves_current(1),
            "the older frame must not be drawn on its way past"
        );
        assert!(
            pane.serves_current(3),
            "only the newest generation is served"
        );
    }

    /// A request still out when the project closes is retired outright:
    /// its delivery is dropped by the project epoch and so never reaches
    /// the arm that clears `busy`, which would leave the pane waiting
    /// forever on a frame that will not be handed to it - and every
    /// project after it with a dark monitor. The generation it held is
    /// spent too, so a frame that lands anyway is stale on arrival
    /// (audit 2026-11-04, #1).
    #[test]
    fn closing_retires_the_request_that_is_out() {
        let mut pane = MonitorPane {
            busy: true,
            wanted: true,
            generation: 1,
            ..MonitorPane::default()
        };
        pane.close();
        assert!(
            !pane.busy,
            "the pane is idle, not waiting on a dropped delivery"
        );
        assert!(!pane.wanted, "nothing is asked for again after a close");
        assert!(
            !pane.serves_current(1),
            "the request that was out is stale, whatever path delivers it"
        );
        assert!(
            pane.serves_current(2),
            "the next project's first request starts from a clean slate"
        );
    }
}
