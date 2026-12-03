// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The export sheet: the form, the running render, and the result.
//!
//! The first pane cut out of the window's controller, and the shape every
//! later one follows. The pane owns its state; every way it can change -
//! a field edited, a button pressed, a worker reporting - is one
//! [`ExportMsg`]; [`ExportPane::update`] is the only code that changes the
//! state; and [`ExportPane::data`] is the one place its Slint rows are
//! built. The controller it needs for context - the session, the output
//! size, the job slots - is handed to `update` as the studio, which the
//! pane reads and asks things of but never reaches into for its own
//! fields.

use concat_host::export::{self, ExportQueue, ExportSpec, QueueState};
use concat_media::ColorRange;
use concat_project::model::Timeline;

use crate::format::{bytes, eta};
use crate::host::{on_ui, spawn};
use crate::i18n::{self, t, tf};
use crate::panes::Msg;
use crate::platform;
use crate::studio::{AUDIO_BPS, EXPORT_SHORT_SIDES, RATES, Studio, home_folder};
use crate::ui::{ExportData, ExportPhase};
use slint::{ModelRc, SharedString, VecModel};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The quality the sheet's own default export starts at: CRF 18, the
/// professional rung - CRF 20 is the consumer file the API falls back on
/// when nobody says, and a master a person exports by hand deserves the
/// better one (audit 5, A5-5/A5-6).
const EXPORT_CRF: u8 = 18;
/// The x264 preset the sheet's own default export renders at: slow,
/// which buys 5-10% a bit over medium and every psy tuning x264 carries;
/// veryfast spent 10-15% of the file on nothing, and stays where it
/// belongs - the proxy writer's preset (audit 5, A5-5).
const EXPORT_PRESET: &str = "slow";

/// The quality the sheet's own default export starts at: CRF 18, the
/// professional rung - CRF 20 is the consumer file the API falls back on
/// when nobody says, and a master a person exports by hand deserves the
/// better one (audit 5, A5-5/A5-6).
const EXPORT_CRF: u8 = 18;
/// The x264 preset the sheet's own default export renders at: slow,
/// which buys 5-10% a bit over medium and every psy tuning x264 carries;
/// veryfast spent 10-15% of the file on nothing, and stays where it
/// belongs - the proxy writer's preset (audit 5, A5-5).
const EXPORT_PRESET: &str = "slow";

/// Everything that can happen to the export sheet.
#[derive(Clone, Debug)]
pub enum ExportMsg {
    /// The sheet is asked for: the menu, the tray button or ⌘E.
    Open,
    /// The sheet is dismissed.
    Close,
    NameEdited(String),
    /// The timeline picker's choice: which timeline the next job exports.
    TimelineChanged(i32),
    RateChanged(i32),
    CodecChanged(i32),
    /// Which encoder makes the file: automatic, the machine's own video
    /// hardware, or the CPU.
    EncoderChanged(i32),
    TenBitChanged(bool),
    /// For an HDR timeline: written HDR (true), or tone-mapped to SDR.
    HdrChanged(bool),
    /// The target bitrate field, in Mbps: the bitrate becomes a custom one.
    BitrateChanged(f32),
    /// Back to the form after a finished or failed render.
    Again,
    /// Pick the destination folder.
    Browse,
    /// The folder the picker answered with.
    FolderChosen(String),
    /// Show the finished file in the file manager.
    Reveal,
    /// Copy the finished file into the Downloads folder.
    Download,
    /// The copy's worker reporting where it is, for the footer's own
    /// bar and clock: a multi-gigabyte export is minutes of copying on
    /// a slow disk, and a wait with no word looks broken.
    DownloadProgress(f32),
    /// The copy was stopped from the footer: the partial file is taken
    /// away, and the finished export is where it was.
    DownloadStopped,
    /// The copy's worker, done: where the copy landed, or why it did
    /// not.
    Downloaded(Result<String, String>),
    Start,
    /// Start over a file already there: the confirmation sheet's answer.
    Overwrite,
    Cancel,
    /// The render's worker reporting where it is, for the job it is
    /// rendering.
    Progress {
        /// Which queued job is running.
        job: u64,
        /// Of the whole, `0..=1`.
        fraction: f32,
        /// What it is doing, in the person's language.
        stage: String,
    },
    /// The render's worker is done, for the job it was rendering: the
    /// file written, or why not.
    Finished {
        job: u64,
        result: Result<String, String>,
    },
    /// A queued row's cancel: a waiting job is dropped, the running one
    /// is asked to stop.
    CancelJob(u64),
    /// A finished row's file, shown in the folder.
    RevealJob(u64),
    /// The ended rows, cleared.
    ClearEnded,
    /// The phone has moved the file to where it shows it - the path under
    /// the phone's storage - or could not, and the file is where it was.
    Published(Result<String, String>),
}

/// The export sheet's state.
pub struct ExportPane {
    pub open: bool,
    pub name: String,
    pub folder: String,
    pub resolution: usize,
    pub rate: usize,
    /// The timeline the next job exports: an index into the project's
    /// timelines, in tab order. Always valid; the picker's own clamp
    /// keeps it so.
    pub timeline: usize,
    /// The bitrate is the typed one, not the recommended one for the
    /// frame and the rate.
    pub custom: bool,
    /// Index into `VideoCodec::ALL`.
    pub codec: usize,
    /// Who makes the file: 0 the lists' own order (the hardware leads
    /// where it wins), 1 the machine's own video hardware by name
    /// (VAAPI, NVENC, Quick Sync or AMF), 2 the CPU. The picker greys the
    /// GPU row on a machine without it.
    pub encoder: usize,
    pub ten_bit: bool,
    /// An HDR timeline written tone-mapped to SDR rather than as it is.
    pub sdr: bool,
    /// The typed bitrate in kbps, the one written when `custom`.
    pub bitrate: u32,
    pub phase: ExportPhase,
    pub progress: f32,
    pub stage: String,
    pub message: String,
    /// Where the finished file is, for Reveal.
    pub written: String,
    /// Every job asked for: waiting, running, done, failed, cancelled.
    /// One render slot, in `studio.host.exporter`, driven by `pump`.
    pub queue: ExportQueue,
    /// When the running job started, for a real ETA.
    started_at: Option<std::time::Instant>,
    /// The bytes each job asked the disk for, by the job's own id, kept
    /// while the job is queued or running: a queue of renders is one
    /// claim on the disk, and the next one's room check counts them all.
    estimates: Vec<(u64, f32)>,
    /// The copy into the Downloads folder while one runs, with the stop
    /// flag its worker watches. The footer follows it as it follows a
    /// render - stage, bar, and the same rough clock.
    downloading: Option<Downloading>,
}

/// A copy under way, as the footer reports it.
struct Downloading {
    /// Of the file, `0..=1`.
    fraction: f32,
    /// When the copy began, for its ETA.
    started_at: std::time::Instant,
    /// Set by the footer's cancel, watched by the worker.
    stop: Arc<AtomicBool>,
}

impl Default for ExportPane {
    fn default() -> Self {
        Self {
            open: false,
            name: "Untitled".into(),
            folder: home_folder("Movies"),
            resolution: 2,
            rate: 0,
            timeline: 0,
            custom: false,
            codec: 0,
            encoder: 0,
            ten_bit: false,
            sdr: false,
            bitrate: 8000,
            phase: ExportPhase::Idle,
            progress: 0.0,
            stage: String::new(),
            message: String::new(),
            written: String::new(),
            queue: ExportQueue::new(),
            started_at: None,
            downloading: None,
            estimates: Vec::new(),
        }
    }
}

impl ExportPane {
    /// Applies one message. The studio is the rest of the window, for
    /// what the sheet needs to know and to start; the pane's own state is
    /// `self`, and while this runs the studio's copy of it is a blank the
    /// pane must not read.
    pub fn update(&mut self, msg: ExportMsg, studio: &mut Studio) {
        match msg {
            ExportMsg::Open => {
                self.open = true;
                self.phase = ExportPhase::Idle;
                self.message.clear();
                // The picker opens on the timeline being edited: the one
                // rung that can be picked is its own size, and its own
                // rate is first on the rate list.
                let timelines = &studio.project().timelines;
                let active = studio.project().active_timeline_id.clone();
                self.timeline = timelines
                    .iter()
                    .position(|timeline| timeline.id == active)
                    .unwrap_or(0);
                self.resolution = Self::own_rung(self.selected(studio));
                self.rate = 0;
                // The codec the sheet opens on is one this device can
                // encode: the picker greys a row that is not, and a choice
                // that is greyed cannot be picked - so a choice already on
                // one, from a build whose encoders have changed since the
                // sheet was last used, would sit greyed with no way off it
                // except a cancel. The first this device encodes takes the
                // choice instead - H.264 wherever it is linked, which is
                // everywhere the app ships.
                let index = self.codec.min(concat_media::VideoCodec::ALL.len() - 1);
                if !concat_media::VideoCodec::ALL[index].encodable() {
                    self.codec = concat_media::VideoCodec::ALL
                        .iter()
                        .position(|codec| codec.encodable())
                        .unwrap_or(index);
                }
                // A GPU choice a machine without the video hardware cannot
                // keep is the automatic one, not a greyed row the sheet
                // opens on with no way off it.
                if self.encoder == 1 && !concat_media::hardware_encode_available() {
                    self.encoder = 0;
                }
            }
            ExportMsg::Close => self.open = false,
            ExportMsg::NameEdited(name) => self.name = name,
            // A timeline that is not there any more - removed while the
            // sheet was open - is not taken; the picker's rows are the
            // project's timelines, whatever they are now.
            ExportMsg::TimelineChanged(index) => {
                let timelines = &studio.project().timelines;
                if !timelines.is_empty() {
                    self.timeline = (index.max(0) as usize).min(timelines.len() - 1);
                    self.resolution = Self::own_rung(self.selected(studio));
                    self.rate = 0;
                }
            }
            ExportMsg::RateChanged(index) => {
                self.rate =
                    (index.max(0) as usize).min(Self::rates(self.selected(studio)).len() - 1);
            }
            // A codec this device cannot encode is not taken: the picker
            // says so under it, and the choice before stands.
            ExportMsg::CodecChanged(index) => {
                let index = (index.max(0) as usize).min(concat_media::VideoCodec::ALL.len() - 1);
                if concat_media::VideoCodec::ALL[index].encodable() {
                    self.codec = index;
                }
            }
            // The GPU row is greyed rather than gone on a machine without
            // the video hardware, so the list never moves under a finger;
            // a greyed press is refused the same way a codec's is.
            ExportMsg::EncoderChanged(index) => {
                let index = (index.max(0) as usize).min(2);
                if index != 1 || concat_media::hardware_encode_available() {
                    self.encoder = index;
                }
            }
            ExportMsg::TenBitChanged(on) => self.ten_bit = on,
            ExportMsg::HdrChanged(on) => self.sdr = !on,
            ExportMsg::BitrateChanged(mbps) => {
                if mbps.is_finite() {
                    self.bitrate = ((mbps * 1000.0).round() as u32).clamp(500, 400_000);
                    self.custom = true;
                }
            }
            ExportMsg::Again => {
                self.phase = ExportPhase::Idle;
                self.progress = 0.0;
            }
            // The picker runs with the studio unborrowed and answers as a
            // message of its own; see `host::after_dialog`.
            ExportMsg::Browse => {
                let title = i18n::t("export.exportTo");
                let current = self.folder.clone();
                crate::host::after_dialog(
                    move || platform::pick_folder(&title, &current),
                    |studio, _, _, folder| {
                        studio.handle(Msg::Export(ExportMsg::FolderChosen(
                            folder.to_string_lossy().into_owned(),
                        )));
                    },
                );
            }
            ExportMsg::FolderChosen(folder) => self.folder = folder,
            ExportMsg::Reveal => {
                if !self.written.is_empty()
                    && let Err(error) = platform::reveal(&self.written)
                {
                    studio.notify(&i18n::tf("export.couldNotShowFile", &[&error]), true);
                }
            }
            // A download is a copy into the person's Downloads folder - the
            // one place a browser's muscle memory goes looking - never a
            // move: the export stays where it was written, Reveal still
            // finds it, and Again still starts over beside it.
            ExportMsg::Download => self.download(),
            ExportMsg::Start => self.begin(studio, false),
            ExportMsg::Overwrite => self.begin(studio, true),
            // The footer's cancel stops the running job; the queued ones
            // stay, each with its own cancel on its row. A copy rather
            // than a render under way - the footer's one cancel stops
            // whichever of the two is going - is stopped the same way:
            // the export stays where it was written, the half-copied
            // file in Downloads goes away.
            ExportMsg::Cancel => {
                if let Some(id) = self.queue.running().map(|job| job.id)
                    && self.queue.cancel(id) == concat_host::export::Cancelled::Stopping
                {
                    studio.host.exporter.cancel();
                } else if let Some(copy) = self.downloading.take() {
                    copy.stop.store(true, Ordering::Relaxed);
                }
            }
            // A row's own cancel: a waiting job is gone outright, the
            // running one is stopped at the next frame.
            ExportMsg::CancelJob(id) => {
                if self.queue.cancel(id) == concat_host::export::Cancelled::Stopping {
                    studio.host.exporter.cancel();
                }
            }
            ExportMsg::RevealJob(id) => {
                if let Some(job) = self.queue.jobs().iter().find(|job| job.id == id)
                    && let QueueState::Done { path } = &job.state
                    && let Err(error) = platform::reveal(path)
                {
                    studio.notify(&i18n::tf("export.couldNotShowFile", &[&error]), true);
                }
            }
            ExportMsg::ClearEnded => self.queue.clear_ended(),
            ExportMsg::Progress {
                job,
                fraction,
                stage,
            } => self.queue.progress(job, fraction, stage),
            ExportMsg::Finished { job, result } => {
                self.queue.finish(job, result);
                // What the footer says follows the job that just ended:
                // the file, or the reason.
                if let Some(ended) = self.queue.jobs().iter().find(|queued| queued.id == job) {
                    match &ended.state {
                        QueueState::Done { path } => {
                            self.phase = ExportPhase::Done;
                            self.progress = 1.0;
                            self.written = path.clone();
                            let handed = platform::publish_export(path.clone().into(), |result| {
                                on_ui(move |studio, _, _| {
                                    studio.handle(Msg::Export(ExportMsg::Published(result)));
                                });
                            });
                            if !handed {
                                studio.notify(&t("export.exportFinished"), false);
                            }
                        }
                        QueueState::Failed { error } => {
                            self.phase = ExportPhase::Failed;
                            self.message = error.clone();
                            studio.notify(&tf("export.exportFailed", &[error]), true);
                        }
                        // The stop the person asked for: the sheet goes
                        // back to its form, nothing failed and nothing
                        // finished.
                        QueueState::Cancelled => {
                            self.phase = ExportPhase::Idle;
                            self.progress = 0.0;
                            self.message.clear();
                        }
                        _ => {}
                    }
                }
                self.pump(studio);
            }
            ExportMsg::Published(Ok(path)) => {
                self.written = path;
                studio.notify(&t("export.exportFinished"), false);
            }
            ExportMsg::Published(Err(error)) => {
                let folder = platform::published_folder().unwrap_or_default();
                studio.notify(&tf("export.couldNotPublish", &[&folder, &error]), true);
            }
            ExportMsg::DownloadProgress(fraction) => {
                if let Some(copy) = self.downloading.as_mut() {
                    // A late report cannot move the bar back.
                    copy.fraction = copy.fraction.max(fraction);
                    self.progress = copy.fraction;
                }
            }
            ExportMsg::DownloadStopped => {
                self.downloading = None;
                self.phase = ExportPhase::Done;
                self.progress = 1.0;
                self.stage.clear();
            }
            ExportMsg::Downloaded(Ok(path)) => {
                self.downloading = None;
                // Back where the button was found: the copy is not the
                // export, and the sheet's result rows stand.
                self.phase = ExportPhase::Done;
                self.progress = 1.0;
                self.stage.clear();
                studio.notify(&tf("export.downloadedTo", &[&path]), false);
            }
            ExportMsg::Downloaded(Err(error)) => {
                self.downloading = None;
                self.phase = ExportPhase::Done;
                self.progress = 1.0;
                self.stage.clear();
                studio.notify(&tf("export.couldNotDownload", &[&error]), true);
            }
        }
    }

    /// The timeline the sheet is pointed at: the one the picker names,
    /// which is the one being edited when the sheet opens. Every
    /// timeline-shaped question the sheet asks - frame, rate, duration,
    /// HDR - is answered by it, so a job exports the timeline it was
    /// queued from whatever tab the editor is showing.
    fn selected<'a>(&self, studio: &'a Studio) -> &'a Timeline {
        let timelines = &studio.project().timelines;
        timelines
            .get(self.timeline)
            .map_or_else(|| studio.timeline(), |timeline| timeline.as_ref())
    }

    /// The resolution ladder for this timeline: the standard short sides,
    /// with the timeline's own among them where it is not already - a
    /// custom frame has its own rung - from largest to smallest.
    fn ladder(timeline: &Timeline) -> Vec<u32> {
        let mut rungs: Vec<u32> = EXPORT_SHORT_SIDES.to_vec();
        let own = Self::own_short(timeline);
        if !rungs.contains(&own) {
            rungs.push(own);
        }
        rungs.sort_unstable_by(|a, b| b.cmp(a));
        rungs
    }

    /// The rates the sheet offers: the timeline's own first - what it is
    /// exported at unless the person picks another - then every other
    /// rate a project can be made at. A 25 fps cut used to export at 30
    /// unless someone noticed (audit 2026-10-04, #8).
    fn rates(timeline: &Timeline) -> Vec<(i64, i64)> {
        let video = timeline.video;
        Self::rates_around((video.rate_num, video.rate_den.max(1)))
    }

    /// [`ExportPane::rates`] for a timeline at `own`.
    fn rates_around(own: (i64, i64)) -> Vec<(i64, i64)> {
        let same = |(num, den): (i64, i64)| num * own.1 == own.0 * den;
        std::iter::once(own)
            .chain(
                RATES
                    .iter()
                    .map(|&(_, num, den)| (num, den))
                    .filter(|&rate| !same(rate)),
            )
            .collect()
    }

    /// The rate the export renders at.
    fn rate(&self, timeline: &Timeline) -> (i64, i64) {
        let rates = Self::rates(timeline);
        rates[self.rate.min(rates.len() - 1)]
    }

    /// A rate as the sheet names it: "23.976 fps", "25 fps".
    fn rate_name((num, den): (i64, i64)) -> String {
        let name = match RATES.iter().find(|&&(_, n, d)| n * den == num * d) {
            Some((name, _, _)) => (*name).to_owned(),
            None => {
                let fps = format!("{:.3}", crate::studio::fps_of(num, den));
                fps.trim_end_matches('0').trim_end_matches('.').to_owned()
            }
        };
        format!("{name} fps")
    }

    /// The keyframe interval the platforms ask for: two seconds of the
    /// rate, in frames - 60 at 30 fps - so a seek lands and a platform's
    /// chunker has a keyframe often enough, rather than x264's own 250
    /// (4+ s at 60 fps) (audit 5, A5-13).
    fn keyint_of((num, den): (i64, i64)) -> u32 {
        let fps = num as f64 / den.max(1) as f64;
        (fps * 2.0).round().max(1.0) as u32
    }

    /// The timeline's short side, in pixels.
    fn own_short(timeline: &Timeline) -> u32 {
        let video = timeline.video;
        video.width.min(video.height).max(2)
    }

    /// The rung of the ladder that is the timeline's own size: the one
    /// the sheet lets be picked, since an edit exports at the size it was
    /// cut at. https://github.com/jub0t/Concat/issues/109
    fn own_rung(timeline: &Timeline) -> usize {
        let own = Self::own_short(timeline);
        Self::ladder(timeline)
            .iter()
            .position(|rung| *rung == own)
            .unwrap_or(0)
    }

    /// `short` scaled along the timeline's aspect and rounded to even
    /// dimensions, which is what the encoder's chroma subsampling needs.
    fn frame_for(timeline: &Timeline, short: u32) -> (u32, u32) {
        let video = timeline.video;
        let (project_w, project_h) = (video.width.max(1) as f64, video.height.max(1) as f64);
        let even = |side: f64| ((side / 2.0).round() as u32 * 2).max(2);
        if project_w >= project_h {
            (even(short as f64 * project_w / project_h), short)
        } else {
            (short, even(short as f64 * project_h / project_w))
        }
    }

    /// The frame the export renders at: the sheet's rung of the ladder,
    /// along the timeline's aspect.
    pub fn size(&self, timeline: &Timeline) -> (u32, u32) {
        let ladder = Self::ladder(timeline);
        let short = ladder[self.resolution.min(ladder.len() - 1)];
        Self::frame_for(timeline, short)
    }

    /// The bitrate the file is written at when one is asked for, in kbps:
    /// the typed one, or the one YouTube asks uploads at for the frame -
    /// 5 Mbps at 720p, 8 at 1080p, 16 at 1440p and 40 at 4K, half again
    /// above 30 fps - which every other platform takes too, less for HEVC
    /// and AV1, which spend fewer bits on the same picture, and a quarter
    /// more at ten bits. Rounded to half a megabit, as a person would say
    /// it. The recommended one follows the frame, the rate and the codec
    /// until a bitrate is typed; the sheet's own default export asks for
    /// none, its CRF carrying the quality instead.
    pub fn target_kbps(&self, timeline: &Timeline) -> u32 {
        if self.custom {
            return self.bitrate;
        }
        let (width, height) = self.size(timeline);
        let (num, den) = self.rate(timeline);
        let fps = num as f32 / den.max(1) as f32;
        let base = match width.min(height) {
            0..=480 => 2_500.0,
            481..=720 => 5_000.0,
            721..=1080 => 8_000.0,
            1081..=1440 => 16_000.0,
            _ => 40_000.0,
        };
        let motion = if fps > 30.5 { 1.5 } else { 1.0 };
        let deep = if self.deep(timeline) { 1.25 } else { 1.0 };
        let kbps = base * motion * self.codec(timeline).size_factor() * deep;
        ((kbps / 500.0).round() * 500.0).max(500.0) as u32
    }

    /// The file's size, in bytes, at the bitrate the field shows: what the
    /// file will weigh were the person to type that average - the
    /// size-first choice, one keystroke away. The sheet's own default
    /// export, quality first at its CRF, weighs what the render weighs;
    /// this is the estimate, not a promise.
    pub fn size_bytes(&self, timeline: &Timeline) -> f32 {
        let video = self.target_kbps(timeline) as f32 * 1000.0;
        (video + AUDIO_BPS) * timeline.duration().max(1.0) as f32 / 8.0
    }

    /// The codec the sheet has chosen - HEVC for an HDR file where H.264
    /// was, since H.264 does not carry HDR.
    pub fn codec(&self, timeline: &Timeline) -> concat_media::VideoCodec {
        let codec =
            concat_media::VideoCodec::ALL[self.codec.min(concat_media::VideoCodec::ALL.len() - 1)];
        if self.hdr(timeline) && codec == concat_media::VideoCodec::H264 {
            concat_media::VideoCodec::Hevc
        } else {
            codec
        }
    }

    /// Whether the file is written HDR: the timeline is, the sheet was
    /// not told to tone-map it to SDR, and the codec an HDR file would be
    /// written in can be written at ten bits here - on a phone it cannot,
    /// and the file is tone-mapped rather than failing.
    pub fn hdr(&self, timeline: &Timeline) -> bool {
        let chosen =
            concat_media::VideoCodec::ALL[self.codec.min(concat_media::VideoCodec::ALL.len() - 1)];
        let deep = match chosen {
            concat_media::VideoCodec::H264 => concat_media::VideoCodec::Hevc,
            codec => codec,
        };
        timeline.video.color_space.is_hdr()
            && !self.sdr
            && deep.ten_bit_available()
            && deep.encodable()
    }

    /// Whether the file is written at ten bits: HDR always, SDR when the
    /// switch asks and the codec can be written that deep here.
    pub fn deep(&self, timeline: &Timeline) -> bool {
        self.hdr(timeline) || (self.ten_bit && self.codec(timeline).ten_bit_available())
    }

    /// The rate mode this export starts at: quality first, the CRF
    /// carrying the file - unless a bitrate was typed, when the typed
    /// bitrate is the average the encoder keeps to. An average was the
    /// sheet's own default before, a consumer choice in a professional
    /// tool; a typed bitrate keeps it one keystroke away (audit 5, A5-5).
    fn rate_mode(&self) -> concat_media::RateMode {
        if self.custom {
            concat_media::RateMode::Average
        } else {
            concat_media::RateMode::Vbr
        }
    }

    /// The copy into the Downloads folder, on a worker - an export can
    /// weigh gigabytes, and the sheet that reports the copy must not
    /// freeze waiting on it. Its result comes back as a message, the same
    /// road every other export outcome takes, and its progress rides the
    /// same road while it goes, so the footer's bar and clock follow the
    /// copy as they follow a render.
    fn download(&mut self) {
        if self.written.is_empty() {
            return;
        }
        let from = self.written.clone();
        let stop = Arc::new(AtomicBool::new(false));
        self.downloading = Some(Downloading {
            fraction: 0.0,
            started_at: std::time::Instant::now(),
            stop: Arc::clone(&stop),
        });
        // The footer's running rows - stage, percentage, bar, clock -
        // carry the copy while it goes, and carry it back to the
        // finished file when the worker answers.
        self.phase = ExportPhase::Running;
        self.progress = 0.0;
        self.stage = t("export.copying");
        spawn(
            move || {
                download_copy(&from, &stop, &mut |fraction| {
                    on_ui(move |studio, _, _| {
                        studio.handle(Msg::Export(ExportMsg::DownloadProgress(fraction)));
                    });
                })
            },
            |studio, _, _, outcome| {
                studio.handle(Msg::Export(match outcome {
                    Copied::Landed(path) => ExportMsg::Downloaded(Ok(path)),
                    Copied::Stopped => ExportMsg::DownloadStopped,
                    Copied::Failed(error) => ExportMsg::Downloaded(Err(error)),
                }));
            },
        );
    }

    /// Queues the render, once the name is a file's and no file is already
    /// there: the job takes the slot if it is free and starts at once, and
    /// waits its turn when one is running. Its reports come back as
    /// messages, carrying the job's own id.
    fn begin(&mut self, studio: &mut Studio, overwrite: bool) {
        if studio.session.is_none() {
            return;
        }
        let timeline = self.selected(studio);
        if timeline.clips.is_empty() {
            self.phase = ExportPhase::Failed;
            self.message = t("export.nothingTimelineExport");
            return;
        }
        // The media the selected timeline actually plays is on disk, or
        // the render never starts: a file that moved used to fail
        // mid-render - a video hours deep, or worse, after the whole
        // picture had encoded, when the mix reached a missing audio file
        // and the longest wait was already spent. The relink dialog
        // exists for exactly this; the sheet says so. The bin's other
        // rows - a binned-but-unplaced file, or a clip another timeline
        // plays - are not this render's to refuse.
        let missing = studio
            .project()
            .missing_media()
            .into_iter()
            .filter(|missing| {
                timeline
                    .clips
                    .iter()
                    .any(|clip| clip.media_id == missing.id)
            })
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            self.phase = ExportPhase::Failed;
            self.message = tf("export.mediaMissing", &[&missing.len().to_string()]);
            return;
        }
        // The name is a file's, or the sheet says what is wrong with it: an
        // empty one wrote a hidden `.mp4`, and a slash made folders (audit
        // 2026-10-09, finding 7).
        let Some(name) = file_name(&self.name) else {
            self.phase = ExportPhase::Failed;
            self.message = t("export.nameNeedsToBeAFileName");
            return;
        };
        // The disk has room for the file before the render is paid for.
        // The estimate is the bitrate the encoder keeps to over the
        // length - what `size_bytes` has always said beside the button -
        // and the claim is twice it, because the engine renders its
        // streams beside the file and muxes over at the end: the disk
        // briefly holds both. The jobs already queued or running have
        // claimed theirs too, so three renders of a gigabyte each on a
        // disk with room for two of them are refused at the first, not
        // when the third dies at its mux with no space left (audit Deep
        // Dive 7, finding A7-7).
        let estimate = self.size_bytes(timeline);
        let claimed = 2.0 * (estimate + self.promised());
        if let Some(free) = free_bytes(&self.folder)
            && free < claimed as u64
        {
            self.phase = ExportPhase::Failed;
            self.message = tf(
                "export.noRoomOnDisk",
                &[&bytes(claimed), &bytes(free as f32)],
            );
            return;
        }
        let output = format!("{}/{name}.mp4", self.folder.trim_end_matches('/'));
        // A file already there is replaced once the person has said so:
        // the confirmation sheet asks, and its answer comes back as
        // `Overwrite`. Nothing is written until then; the engine renders
        // beside the file and renames over it at the end.
        if !overwrite && std::path::Path::new(&output).exists() {
            studio.confirm = Some(crate::studio::Confirm::ReplaceExport { path: output });
            return;
        }
        let Some(session) = studio.session.as_ref() else {
            return;
        };
        // The request is built from the timeline the picker names, as it is
        // right now: what the person queued is what renders, and later
        // edits do not leak into a job already waiting. An id that no
        // longer names a timeline - removed while the sheet was open - is
        // refused rather than quietly exporting another cut.
        let timeline_id = timeline.id.clone();
        let timeline_name = timeline.name.clone();
        let spec = ExportSpec {
            output: output.clone(),
            // The professional dial: quality first, at the CRF and the
            // preset a master deserves rather than the consumer average
            // and veryfast the sheet used to ship (audit 5, A5-5/A5-6).
            // The CRF carries the file unless a bitrate was typed; see
            // [`ExportPane::rate_mode`].
            crf: EXPORT_CRF,
            preset: EXPORT_PRESET.into(),
            // The platform GOP that dial ships under: two seconds of
            // the rate the sheet renders at, so the seek lands and the
            // chunker is fed (audit 5, A5-13).
            keyint: Some(Self::keyint_of(self.rate(timeline))),
            codec: self.codec(timeline),
            ten_bit: self.deep(timeline),
            rate_mode: self.rate_mode(),
            bitrate_kbps: self.target_kbps(timeline),
            // Video range, what every player and every platform expects.
            color_range: ColorRange::Limited,
            hardware: self.encoder != 2,
            vaapi: self.encoder == 1,
            hdr: self.hdr(timeline),
        };
        let (frame_w, frame_h) = (timeline.video.width, timeline.video.height);
        let titles = studio
            .host
            .titles
            .clips_for_timeline(session.project(), &timeline_id, frame_w, frame_h)
            .into_iter()
            .map(|title| title.clip)
            .collect();
        let mut request = match export::request_for_timeline(session, &spec, titles, &timeline_id) {
            Ok(request) => request,
            Err(error) => {
                self.phase = ExportPhase::Failed;
                self.message = error;
                return;
            }
        };
        let (width, height) = self.size(timeline);
        let (num, den) = self.rate(timeline);
        request.width = width;
        request.height = height;
        request.rate_num = num;
        request.rate_den = den;

        let file = format!("{name}.mp4");
        let id = self.queue.push(timeline_name, file, request);
        // The job's claim on the disk, for the next one's room check.
        self.estimates.push((id, estimate));
        studio.notify(&t("export.addedToQueue"), false);
        self.pump(studio);
    }

    /// The bytes the queued and running jobs have already claimed on
    /// the disk, so a queue is refused as one claim on it rather than each
    /// job alone. The claims of jobs that have ended are dropped on the
    /// way past; a job whose disk went away while it waited is checked
    /// against what is left when its turn comes, not what was.
    fn promised(&mut self) -> f32 {
        let jobs = &self.queue;
        self.estimates.retain(|(id, _)| {
            jobs.jobs().iter().any(|job| {
                job.id == *id
                    && matches!(job.state, QueueState::Queued | QueueState::Running { .. })
            })
        });
        self.estimates.iter().map(|(_, bytes)| bytes).sum()
    }

    /// Starts the next job when the render slot is free: the queue says
    /// which job the slot takes, and the worker it spawns reports for that
    /// job's id alone. Called whenever a job is queued or ends, so the
    /// slot never sits idle while work waits.
    fn pump(&mut self, studio: &mut Studio) {
        if !studio.host.exporter.is_busy() && self.queue.running().is_none() {
            let Some((job, request)) = self.queue.start_next() else {
                return;
            };
            let slot = match studio.host.exporter.begin() {
                Ok(slot) => slot,
                Err(error) => {
                    // The slot being busy is not this job's failure: the
                    // API thread can take it between this pane's own
                    // `is_busy` check and `begin`. The job goes back to
                    // the front of the queue with its request restored,
                    // and the next pump - a new Begin, a Finished report,
                    // the sheet's own start - drains it in order, so
                    // nothing is marked failed for a race it did not
                    // lose on its own merits, and no job is left Running
                    // with no render behind it.
                    log::debug!("the export queue waits for the shared slot: {error}");
                    self.queue.requeue_front(job, request);
                    return;
                }
            };
            studio.pause();
            self.phase = ExportPhase::Running;
            self.progress = 0.0;
            self.stage = t("export.renderingVideo");
            self.message.clear();
            self.written.clear();
            self.started_at = Some(std::time::Instant::now());

            // The export draws on the window's device - a sibling of the
            // monitor's compositor - not on a second device opened through
            // the drivers for the export alone, which on Windows laptops
            // with NVIDIA chips took the whole app down at the first frame
            // with nothing in the log (issue #202). Not on Vulkan, whose
            // queue the window submits to from its own thread (#324); see
            // `Monitor::off_thread`. None there or without a GPU, and the
            // render then opens what it can.
            let compositor = studio.host.monitor.off_thread();
            spawn(
                move || {
                    let slot = slot;
                    export::run_on(&request, compositor, slot.cancel_flag(), |progress| {
                        let fraction = if progress.total > 0 {
                            progress.frame as f32 / progress.total as f32
                        } else {
                            0.0
                        };
                        let stage = match progress.stage {
                            "rendering" => t("export.renderingVideo"),
                            "mixing audio" => t("export.mixingAudio"),
                            "muxing" => t("export.finalisingFile"),
                            other => other.to_owned(),
                        };
                        on_ui(move |studio, _, _| {
                            studio.handle(Msg::Export(ExportMsg::Progress {
                                job,
                                fraction,
                                stage,
                            }));
                        });
                    })
                },
                move |studio, _, _, result| {
                    studio.handle(Msg::Export(ExportMsg::Finished { job, result }));
                },
            );
        }
    }

    /// The sheet as Slint shows it.
    pub fn data(&self, studio: &Studio) -> ExportData {
        let timeline = self.selected(studio);
        let (width, height) = self.size(timeline);
        let (num, den) = self.rate(timeline);
        let rate = num as f32 / den as f32;
        let clips = timeline.clips.len();
        let titles = timeline
            .clips
            .iter()
            .filter(|clip| clip.kind == concat_project::model::ClipKind::Text)
            .count();
        // While a job runs, the footer's progress is its own; between
        // jobs it is whatever the last job left there.
        let (phase, progress, stage) = match self.queue.running().map(|job| &job.state) {
            Some(QueueState::Running { progress, stage }) => {
                (ExportPhase::Running, *progress, stage.clone())
            }
            _ => (self.phase, self.progress, self.stage.clone()),
        };
        let waiting = self
            .queue
            .jobs()
            .iter()
            .filter(|job| job.state == QueueState::Queued)
            .count();
        ExportData {
            open: self.open,
            name: self.name.as_str().into(),
            // Where the file ends up: on a phone, the folder its gallery
            // shows, not the app's own that the export writes into.
            // The name as it will be written: trimmed, as `begin` trims it.
            path: match platform::published_folder() {
                Some(folder) => format!("{folder}/{}.mp4", self.name.trim()),
                None => format!(
                    "{}/{}.mp4",
                    self.folder.trim_end_matches('/'),
                    self.name.trim()
                ),
            }
            .into(),
            format: format!("{width} × {height} · {rate:.2} fps").into(),
            duration: {
                let whole = timeline.duration().max(0.0) as i32;
                format!("{}:{:02}", whole / 60, whole % 60).into()
            },
            contents: if titles > 0 {
                tf("export.contentsClipsTitles", &[&clips, &titles])
            } else {
                tf("export.contentsClips", &[&clips])
            }
            .into(),
            timelines: {
                let names: Vec<SharedString> = studio
                    .project()
                    .timelines
                    .iter()
                    .map(|timeline| timeline.name.as_str().into())
                    .collect();
                ModelRc::new(VecModel::from(names))
            },
            timeline_details: {
                let details: Vec<SharedString> = studio
                    .project()
                    .timelines
                    .iter()
                    .map(|timeline| {
                        format!(
                            "{} × {} · {}",
                            timeline.video.width,
                            timeline.video.height,
                            timeline.clips.len()
                        )
                        .into()
                    })
                    .collect();
                ModelRc::new(VecModel::from(details))
            },
            timeline: self.timeline as i32,
            resolution: self.resolution as i32,
            resolutions: {
                let sizes: Vec<SharedString> = Self::ladder(timeline)
                    .iter()
                    .map(|rung| {
                        let (width, height) = Self::frame_for(timeline, *rung);
                        format!("{width} × {height}").into()
                    })
                    .collect();
                ModelRc::new(VecModel::from(sizes))
            },
            rate: self.rate as i32,
            rates: {
                let names: Vec<SharedString> = Self::rates(timeline)
                    .into_iter()
                    .map(|rate| Self::rate_name(rate).into())
                    .collect();
                ModelRc::new(VecModel::from(names))
            },
            rate_details: {
                let mut details: Vec<SharedString> =
                    vec![SharedString::new(); Self::rates(timeline).len()];
                details[0] = t("export.timelineSize").into();
                ModelRc::new(VecModel::from(details))
            },
            codec: concat_media::VideoCodec::ALL
                .iter()
                .position(|codec| *codec == self.codec(timeline))
                .unwrap_or(0) as i32,
            h264_encodable: concat_media::VideoCodec::H264.encodable(),
            hevc_encodable: concat_media::VideoCodec::Hevc.encodable(),
            av1_encodable: concat_media::VideoCodec::Av1.encodable(),
            encoder: self.encoder as i32,
            encoders: {
                let names: Vec<SharedString> = vec![
                    t("export.encoderAutomatic").into(),
                    t("export.encoderGpu").into(),
                    t("export.encoderCpu").into(),
                ];
                ModelRc::new(VecModel::from(names))
            },
            encoder_details: {
                let gpu = if concat_media::hardware_encode_available() {
                    t("export.encoderGpuDetail")
                } else {
                    t("export.notOnThisDevice")
                };
                let names: Vec<SharedString> = vec![
                    t("export.encoderAutoDetail").into(),
                    gpu.into(),
                    t("export.encoderCpuDetail").into(),
                ];
                ModelRc::new(VecModel::from(names))
            },
            encoder_available: concat_media::hardware_encode_available(),
            ten_bit: self.ten_bit,
            hdr_timeline: timeline.video.color_space.is_hdr(),
            hdr: self.hdr(timeline),
            deep_available: concat_media::VideoCodec::ALL
                .iter()
                .any(|codec| codec.ten_bit_available()),
            hdr_label: match timeline.video.color_space {
                concat_project::model::ColorSpace::Pq => "HDR (PQ)",
                _ => "HDR (HLG)",
            }
            .into(),
            target: self.target_kbps(timeline) as f32 / 1000.0,
            encoding: {
                // "HEVC 10-bit · hardware": the standard, the depth when it
                // is the deeper one, and whether the platform's own encoder
                // will be doing it.
                let codec = self.codec(timeline);
                let mut words = vec![codec.label().to_owned()];
                if self.deep(timeline) {
                    words.push("10-bit".to_owned());
                }
                if self.hdr(timeline) {
                    words.push(
                        match timeline.video.color_space {
                            concat_project::model::ColorSpace::Pq => "PQ",
                            _ => "HLG",
                        }
                        .to_owned(),
                    );
                }
                if self.encoder == 1 {
                    words.push(format!("· {}", t("export.vaapi")));
                } else if self.encoder == 2 {
                    // The CPU by name: no suffix at all, which is what the
                    // words already say.
                } else if codec.hardware_encoded(true, self.deep(timeline)) {
                    words.push(format!("· {}", t("export.hardware")));
                }
                words.join(" ")
            }
            .into(),
            size_chosen: bytes(self.size_bytes(timeline)).into(),
            jobs: {
                let rows: Vec<crate::ui::ExportJobData> = self
                    .queue
                    .jobs()
                    .iter()
                    .map(|job| crate::ui::ExportJobData {
                        id: job.id as i32,
                        name: job.timeline_name.as_str().into(),
                        file: job.output.as_str().into(),
                        state: match &job.state {
                            QueueState::Queued => 0,
                            QueueState::Running { .. } => 1,
                            QueueState::Done { .. } => 2,
                            QueueState::Failed { .. } => 3,
                            QueueState::Cancelled => 4,
                        },
                        progress: match &job.state {
                            QueueState::Running { progress, .. } => *progress,
                            QueueState::Done { .. } => 1.0,
                            _ => 0.0,
                        },
                        detail: match &job.state {
                            QueueState::Queued => t("export.queued"),
                            QueueState::Running { stage, .. } => stage.clone(),
                            QueueState::Done { .. } => t("export.exportFinished"),
                            QueueState::Failed { error } => error.clone(),
                            QueueState::Cancelled => t("export.cancelled"),
                        }
                        .into(),
                    })
                    .collect();
                ModelRc::new(VecModel::from(rows))
            },
            queue_summary: {
                let running_count = usize::from(phase == ExportPhase::Running);
                if running_count > 0 && waiting > 0 {
                    tf("export.queueRunning", &[&running_count, &waiting])
                } else if waiting > 0 {
                    tf("export.queueQueued", &[&waiting])
                } else {
                    String::new()
                }
            }
            .into(),
            phase,
            progress,
            stage: stage.as_str().into(),
            eta: if phase == ExportPhase::Running && progress > 0.02 {
                // The clock the ETA times from: the job's while one runs
                // - the queue's bar is the one showing - else the copy's.
                let started = if self.queue.running().is_some() {
                    self.started_at
                } else {
                    self.downloading
                        .as_ref()
                        .map(|copy| copy.started_at)
                        .or(self.started_at)
                };
                started
                    .map(|started| {
                        let elapsed = started.elapsed().as_secs_f32();
                        eta(elapsed / progress * (1.0 - progress)).into()
                    })
                    .unwrap_or_default()
            } else {
                slint::SharedString::new()
            },
            message: self.message.as_str().into(),
            done_size: bytes(self.size_bytes(timeline)).into(),
            empty: clips == 0,
        }
    }
}

/// The finished export copied into the person's Downloads folder - made
/// if it is not there yet - and the path it landed at: the copy watches
/// `stop` and reports its fraction while it goes, so the footer carries
/// it as it carries a render.
fn download_copy(from: &str, stop: &AtomicBool, report: &mut dyn FnMut(f32)) -> Copied {
    let folder = home_folder("Downloads");
    if folder.is_empty() {
        return Copied::Failed("the Downloads folder could not be found".into());
    }
    download_into(&folder, from, stop, report)
}

/// How much the copy reads and writes at a time: big enough that a
/// report is not sent for every cluster of the disk, small enough that a
/// stop is noticed at once.
const COPY_CHUNK: usize = 4 * 1024 * 1024;

/// How a copy ended.
#[derive(Debug)]
enum Copied {
    /// The path the copy landed at.
    Landed(String),
    /// Stopped from the footer: the partial copy was taken away.
    Stopped,
    /// Why the copy did not happen.
    Failed(String),
}

/// [`download_copy`] with the folder given: a copy, never a move - the
/// export stays where it was written, Reveal still finds it, and Again
/// still starts over beside it. A file of the same name already there is
/// never replaced: the copy lands as `name (2).mp4`, `name (3).mp4`, ...,
/// the way a browser numbers its own downloads. A report a whole percent
/// at a time reaches the sheet without flooding it; a copy that stops or
/// fails partway leaves nothing behind, because a half file in Downloads
/// looks finished to a person and to a player both.
fn download_into(
    folder: &str,
    from: &str,
    stop: &AtomicBool,
    report: &mut dyn FnMut(f32),
) -> Copied {
    use std::io::{Read, Write};
    if let Err(error) = std::fs::create_dir_all(folder) {
        return Copied::Failed(error.to_string());
    }
    let source = std::path::Path::new(from);
    let file = match source
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
    {
        Some(file) => file,
        None => return Copied::Failed("the finished file has no name".into()),
    };
    let stem = source
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(&file)
        .to_owned();
    let suffix = source
        .extension()
        .and_then(|name| name.to_str())
        .map(|extension| format!(".{extension}"))
        .unwrap_or_default();
    let mut target = std::path::PathBuf::from(folder).join(&file);
    for counter in 2.. {
        if !target.exists() {
            break;
        }
        target = std::path::PathBuf::from(folder).join(format!("{stem} ({counter}){suffix}"));
    }
    // The copy itself, a chunk at a time: the folder's own `copy` cannot
    // be watched or stopped, and both are the point of the walk.
    let mut reading = match std::fs::File::open(source) {
        Ok(reading) => reading,
        Err(error) => return Copied::Failed(error.to_string()),
    };
    let total = reading.metadata().map(|facts| facts.len()).unwrap_or(0);
    let mut writing = match std::fs::File::create(&target) {
        Ok(writing) => writing,
        Err(error) => return Copied::Failed(error.to_string()),
    };
    let mut buffer = vec![0_u8; COPY_CHUNK];
    let (mut done, mut told) = (0_u64, 0.0_f32);
    loop {
        if stop.load(Ordering::Relaxed) {
            drop(writing);
            let _ = std::fs::remove_file(&target);
            return Copied::Stopped;
        }
        let read = match reading.read(&mut buffer) {
            Ok(read) => read,
            Err(error) => {
                drop(writing);
                let _ = std::fs::remove_file(&target);
                return Copied::Failed(error.to_string());
            }
        };
        if read == 0 {
            break;
        }
        if let Err(error) = writing.write_all(&buffer[..read]) {
            drop(writing);
            let _ = std::fs::remove_file(&target);
            return Copied::Failed(error.to_string());
        }
        done += read as u64;
        let fraction = if total > 0 {
            (done as f32 / total as f32).min(1.0)
        } else {
            0.0
        };
        // A report a whole percent at a time, so the sheet hears the copy
        // without being flooded by it.
        if fraction * 100.0 >= told + 1.0 {
            told = fraction * 100.0;
            report(fraction);
        }
    }
    // The last word the copy says is that it is done, so the bar
    // reaches its end before the sheet says the file has landed.
    report(1.0);
    Copied::Landed(target.to_string_lossy().into_owned())
}

/// The typed name as the file's, or `None` for one that cannot be: empty
/// once trimmed, a dot or two, or holding a character no file system
/// here takes. The set is Windows' - a slash and a backslash, the colon,
/// the quote and the wildcards, the angle brackets and the bar - on every
/// platform, so a project's export is named the same wherever it is
/// opened; a control character is refused with them.
fn file_name(typed: &str) -> Option<String> {
    let name = typed.trim();
    if name.is_empty() || name.chars().all(|c| c == '.') {
        return None;
    }
    let refused = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    (!name.chars().any(refused)).then(|| name.to_owned())
}

/// The bytes the disk still has under `path`, for the room a render
/// needs, asked of the disk itself rather than of a guess about it: the
/// space the account writing the file can use, not the whole free
/// including the slice root keeps. `None` where the stat cannot be made -
/// a folder that is not there yet, a platform with no call for it - and
/// the room check is skipped rather than a number invented.
fn free_bytes(path: &str) -> Option<u64> {
    #[cfg(unix)]
    {
        let path = std::ffi::CString::new(path).ok()?;
        let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: `stats` is an aligned, writable statvfs for the call to
        // fill, and `path` is a valid C string for its length.
        if unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) } != 0 {
            return None;
        }
        // SAFETY: the call succeeded, so the struct holds what it filled.
        let stats = unsafe { stats.assume_init() };
        Some(stats.f_bavail * stats.f_frsize)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A download copies into the folder, makes the folder when it is not
    /// there, and never replaces what an earlier download left: the second
    /// copy of the same name lands beside it, numbered the browser way.
    #[test]
    fn a_download_copies_and_numbers_rather_than_replaces() {
        let root = std::env::temp_dir().join(format!(
            "funcut-download-{}-{}",
            std::process::id(),
            line!()
        ));
        let source = root.join("source");
        std::fs::create_dir_all(&source).unwrap();
        let from = source.join("My cut.mp4");
        std::fs::write(&from, b"bytes").unwrap();

        let folder = root.join("Downloads");
        let stop = AtomicBool::new(false);
        let copy = |folder: &std::path::Path| {
            download_into(
                &folder.to_string_lossy(),
                &from.to_string_lossy(),
                &stop,
                &mut |_| {},
            )
        };
        let first = match copy(&folder) {
            Copied::Landed(path) => path,
            other => panic!("the first copy lands: {other:?}"),
        };
        let second = match copy(&folder) {
            Copied::Landed(path) => path,
            other => panic!("the second copy lands: {other:?}"),
        };
        let third = match copy(&folder) {
            Copied::Landed(path) => path,
            other => panic!("the third copy lands: {other:?}"),
        };

        assert_eq!(std::fs::read(&first).unwrap(), b"bytes".to_vec());
        assert!(first.ends_with("My cut.mp4"), "{first}");
        assert!(second.ends_with("My cut (2).mp4"), "{second}");
        assert!(third.ends_with("My cut (3).mp4"), "{third}");
        // A copy, never a move: the export stays where it was written.
        assert!(from.exists());
        std::fs::remove_dir_all(&root).ok();
    }

    /// A stopped copy leaves nothing behind: a half file in Downloads
    /// looks finished to a person and to a player both, which is worse
    /// than no file at all. The copy reports its way there a whole
    /// percent at a time, and the last word it says is the whole file.
    #[test]
    fn a_stopped_copy_leaves_nothing_behind_and_a_full_one_reports_it() {
        let root = std::env::temp_dir().join(format!(
            "funcut-download-stop-{}-{}",
            std::process::id(),
            line!()
        ));
        let source = root.join("source");
        std::fs::create_dir_all(&source).unwrap();
        let from = source.join("My cut.mp4");
        std::fs::write(&from, vec![b'x'; COPY_CHUNK + 1024]).unwrap();

        let folder = root.join("Downloads");
        let mut reported = Vec::new();
        let stopped = download_into(
            &folder.to_string_lossy(),
            &from.to_string_lossy(),
            &AtomicBool::new(true),
            &mut |fraction| reported.push(fraction),
        );
        assert!(matches!(&stopped, Copied::Stopped), "{stopped:?}");
        assert!(
            !folder.join("My cut.mp4").exists(),
            "the stopped copy is not in Downloads"
        );
        assert!(from.exists(), "the export stays where it was written");

        std::fs::remove_dir_all(&folder).unwrap();
        reported.clear();
        let landed = download_into(
            &folder.to_string_lossy(),
            &from.to_string_lossy(),
            &AtomicBool::new(false),
            &mut |fraction| reported.push(fraction),
        );
        assert!(matches!(&landed, Copied::Landed(_)), "{landed:?}");
        assert_eq!(reported.last(), Some(&1.0), "the last report is the end");
        std::fs::remove_dir_all(&root).ok();
    }

    /// A claim on the disk lasts while its job does: the jobs queued or
    /// running count together - a queue is one claim - and the ones that
    /// ended have had their bytes and hold no more.
    #[test]
    fn a_disk_claim_lasts_while_its_job_does() {
        let mut pane = ExportPane::default();
        let job = pane
            .queue
            .push("Cut", "cut.mp4", concat_export::ExportRequest::default());
        pane.estimates.push((job, 1_000_000.0));
        pane.estimates.push((99, 5_000_000.0));
        assert_eq!(pane.promised(), 1_000_000.0);
        let _ = pane.queue.start_next();
        assert_eq!(
            pane.promised(),
            1_000_000.0,
            "a running job keeps its claim"
        );
        pane.queue.finish(job, Ok("somewhere".into()));
        assert_eq!(pane.promised(), 0.0, "an ended job claims nothing");
    }

    /// The disk answers for a folder it has, and not for one it does not:
    /// the second is the room check stepped aside rather than failed.
    #[test]
    fn the_disk_answers_for_a_folder_it_has() {
        let root =
            std::env::temp_dir().join(format!("funcut-disk-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(&root).unwrap();
        let free = free_bytes(&root.to_string_lossy()).expect("the temp folder's disk answers");
        assert!(free > 0);
        assert!(free_bytes("/a folder that is not on any disk").is_none());
        std::fs::remove_dir_all(&root).ok();
    }

    /// A name is a file's or the export does not start: trimmed, never
    /// empty, never a path, and none of the characters Windows refuses.
    #[test]
    fn the_file_name_is_a_file_name() {
        assert_eq!(file_name("  My cut "), Some("My cut".to_owned()));
        assert_eq!(file_name("cut.final"), Some("cut.final".to_owned()));
        assert_eq!(file_name("Ünïcödé 日本"), Some("Ünïcödé 日本".to_owned()));
        for bad in [
            "", "   ", ".", "..", "a/b", r"a\b", "c:d", "a?b", "<a>", "a|b", "a\"b", "a*", "a\tb",
        ] {
            assert_eq!(file_name(bad), None, "{bad:?}");
        }
    }

    /// The sheet's own default is the professional dial: quality first at
    /// CRF 18 preset slow, the CRF carrying the file - and a typed
    /// bitrate is the average the encoder keeps to, the person's way back
    /// to a size-first file (audit 5, A5-5/A5-6).
    #[test]
    fn the_default_export_is_quality_first_at_the_professional_dial() {
        assert_eq!(EXPORT_CRF, 18);
        assert_eq!(EXPORT_PRESET, "slow");
        let mut pane = ExportPane::default();
        assert_eq!(
            pane.rate_mode(),
            concat_media::RateMode::Vbr,
            "the untouched sheet renders at its CRF, not an average"
        );
        pane.custom = true;
        assert_eq!(
            pane.rate_mode(),
            concat_media::RateMode::Average,
            "a typed bitrate is the average the field promised"
        );
    }

    /// The platform GOP the one-click export ships: two seconds of the
    /// rate the sheet renders at, in frames, for whole and NTSC rates
    /// alike (audit 5, A5-13).
    #[test]
    fn the_keyframe_interval_is_two_seconds_of_the_rate() {
        assert_eq!(ExportPane::keyint_of((30, 1)), 60);
        assert_eq!(ExportPane::keyint_of((30000, 1001)), 60);
        assert_eq!(ExportPane::keyint_of((25, 1)), 50);
        assert_eq!(ExportPane::keyint_of((24, 1)), 48);
        assert_eq!(ExportPane::keyint_of((1, 1)), 2);
    }

    /// The timeline's rate leads the list and is not offered twice; the
    /// NTSC fractions keep their camera names.
    #[test]
    fn the_timeline_rate_comes_first() {
        let rates = ExportPane::rates_around((25, 1));
        assert_eq!(rates[0], (25, 1));
        assert_eq!(rates.iter().filter(|rate| **rate == (25, 1)).count(), 1);
        assert_eq!(rates.len(), RATES.len());
        let rates = ExportPane::rates_around((50, 2));
        assert_eq!(rates.len(), RATES.len(), "25 written as 50/2 is still 25");
        let odd = ExportPane::rates_around((15, 1));
        assert_eq!((odd[0], odd.len()), ((15, 1), RATES.len() + 1));
        assert_eq!(ExportPane::rate_name((24000, 1001)), "23.976 fps");
        assert_eq!(ExportPane::rate_name((25, 1)), "25 fps");
        assert_eq!(ExportPane::rate_name((15, 1)), "15 fps");
        assert_eq!(ExportPane::rate_name((12500, 1000)), "12.5 fps");
    }
}
