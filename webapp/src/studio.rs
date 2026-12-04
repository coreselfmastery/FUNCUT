// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The studio's browser twin: the same window the desktop drives
//! (src/crates/concat/src/studio.rs), over the same project document
//! model, with the browser standing where the engine stands. The
//! launch screen, the project grid, the menus, the settings and the
//! sheets are the same ones, wired to the parts a browser can honor;
//! the parts a browser cannot - the engine's media probes, its renders,
//! its model runs - answer in words rather than pretending, so what
//! the site shows is always the same GUI the desktop shows.

use std::rc::Rc;

use concat_project::model::{Project, VideoSettings};
use slint::{ModelRc, SharedString, VecModel};

use crate::dock::{self, Dock};
use crate::i18n::{t, tf};
use crate::ui::{
    App, DockDivider, Editor, Glyph, MenuItemData, MenuRow, RecentProjectData, SeatBox, StartData,
    TimelineTabData, ToastData, TrackData, TrackSize,
};
use crate::web;

// ── the frame ladders, as the desktop has them ───────────────────────────

pub const OUTPUTS: [(i32, i32); 8] = [
    (1920, 1080),
    (3840, 2160),
    (1080, 1920),
    (1080, 1080),
    (1080, 1350),
    (1080, 1440),
    (1440, 1080),
    (2560, 1080),
];

pub const ASPECTS: [(&str, u32, u32); 7] = [
    ("16:9", 16, 9),
    ("9:16", 9, 16),
    ("1:1", 1, 1),
    ("4:5", 4, 5),
    ("3:4", 3, 4),
    ("4:3", 4, 3),
    ("21:9", 64, 27),
];

pub const SIZES: [(&str, u32); 4] = [
    ("720p", 720),
    ("1080p", 1080),
    ("1440p", 1440),
    ("4K", 2160),
];

pub const RATES: [(&str, i64, i64); 11] = [
    ("10", 10, 1),
    ("20", 20, 1),
    ("23.976", 24000, 1001),
    ("24", 24, 1),
    ("25", 25, 1),
    ("29.97", 30000, 1001),
    ("30", 30, 1),
    ("48", 48, 1),
    ("50", 50, 1),
    ("59.94", 60000, 1001),
    ("60", 60, 1),
];

/// The window narrower than this shows the compact dock.
pub const COMPACT_WIDTH: f32 = 860.0;

/// How tall each lane size draws; the middle size is an empty lane.
const LANE_LARGE: f32 = 108.0;
const LANE_MEDIUM: f32 = 80.0;
const LANE_SMALL: f32 = 44.0;

/// What a custom frame's sides may be, in pixels.
const FRAME_SIDES: (u32, u32) = (16, 7680);
/// What a typed rate may be, in frames per second.
const FRAME_RATES: (f64, f64) = (1.0, 240.0);

/// The frame an aspect and a size name, in pixels - the desktop's own
/// arithmetic, unchanged.
pub fn frame_size(aspect: usize, size: usize) -> (u32, u32) {
    let (_, w, h) = ASPECTS[aspect.min(ASPECTS.len() - 1)];
    let (_, short) = SIZES[size.min(SIZES.len() - 1)];
    // Multiplied before divided, so 1080 x 16 / 9 is 1920 and not 1080.
    let long = even(short * w.max(h) / w.min(h));
    if w >= h {
        (long, even(short))
    } else {
        (even(short), long)
    }
}

/// Rounded down to an even number of pixels.
fn even(value: u32) -> u32 {
    value & !1
}

/// A typed frame, clamped to even pixels inside the ladder's ends.
pub fn custom_frame(width: f32, height: f32) -> (u32, u32) {
    let side = |value: f32| {
        let (low, high) = FRAME_SIDES;
        let value = if value.is_finite() { value } else { low as f32 };
        let nearest = ((value / 2.0).round() * 2.0) as i64;
        nearest.clamp(i64::from(low), i64::from(high)) as u32
    };
    (side(width), side(height))
}

/// A typed rate as the exact fraction a project stores - the NTSC
/// fractions included, as the desktop has them.
pub fn custom_rate(fps: f64) -> (i64, i64) {
    let (low, high) = FRAME_RATES;
    let fps = if fps.is_finite() {
        fps.clamp(low, high)
    } else {
        30.0
    };
    for whole in [24_i64, 30, 48, 60, 120, 240] {
        let ntsc = whole as f64 * 1000.0 / 1001.0;
        if (fps - ntsc).abs() < 0.006 {
            return (whole * 1000, 1001);
        }
    }
    let num = (fps * 1001.0).round() as i64;
    let den = 1001_i64;
    let common = gcd(num, den);
    (num / common, den / common)
}

/// The greatest common divisor, as the desktop's own `gcd`.
fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// A fraction as its frames per second.
pub fn fps_of(num: i64, den: i64) -> f64 {
    num as f64 / den.max(1) as f64
}

/// A frame rate as a person says it: "30 fps", "29.97 fps".
pub fn rate_label(num: i64, den: i64) -> String {
    let fps = num as f64 / den.max(1) as f64;
    let text = format!("{fps:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text} fps")
}

/// A duration as a person reads it: "1:05".
pub fn running_time(seconds: f64) -> String {
    let whole = if seconds.is_finite() {
        seconds.max(0.0) as u64
    } else {
        0
    };
    let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// When a moment was, as a person says it: "just now", "2 hours ago".
pub fn when_phrase(opened_at_millis: u64) -> String {
    let now = web::now_millis();
    let seconds = now.saturating_sub(opened_at_millis) / 1000;
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    if minutes < 2 {
        t("format.justNow")
    } else if hours < 1 {
        tf("format.minutesAgo", &[&minutes])
    } else if hours < 2 {
        t("format.anHourAgo")
    } else if days < 1 {
        tf("format.hoursAgo", &[&hours])
    } else if days == 1 {
        t("format.yesterday")
    } else if days < 30 {
        tf("format.daysAgo", &[&days])
    } else {
        tf("format.monthsAgo", &[&(days / 30)])
    }
}

/// The window's keyboard shortcut, as the platform writes it: "Ctrl+O".
fn keys(parts: &[&str]) -> String {
    slint::Keys::from_parts(parts.iter().copied())
        .map(|keys| keys.to_string())
        .unwrap_or_default()
}

// ── a project, as a browser keeps it ─────────────────────────────────────

/// Where the projects grid lives, under a key per project.
const RECENTS_KEY: &str = "funcut.recents";
/// Where one project's document lives, by the key a recent names.
const project_key: fn(&str) -> String = |key| format!("funcut.project.{key}");

/// One card in the projects grid, as the browser remembers it.
#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub struct Recent {
    /// The project's key in the browser's storage, and the card's
    /// identity - what reopening and forgetting name.
    pub key: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rate_num: i64,
    pub rate_den: i64,
    /// When it was last worked on, in milliseconds since the epoch.
    pub edited_at: u64,
}

/// The projects in the order they were last opened, newest first.
pub const SORT_RECENT: i32 = 0;
/// The projects by name, A to Z.
pub const SORT_NAME: i32 = 1;

/// The recents the grid shows: those whose name holds every word of
/// the query, ignoring case, newest first or by name - the desktop's
/// own rule over the browser's own list.
fn shown(recents: &[Recent], query: &str, sort: i32) -> Vec<Recent> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut shown: Vec<Recent> = recents
        .iter()
        .filter(|recent| {
            let name = recent.name.to_lowercase();
            words.iter().all(|word| name.contains(word.as_str()))
        })
        .cloned()
        .collect();
    if sort == SORT_NAME {
        shown.sort_by_cached_key(|recent| recent.name.to_lowercase());
    }
    shown
}

/// The project itself, as the window holds one.
pub struct WebProject {
    pub key: String,
    pub name: String,
    pub document: Project,
}

// ── the launch screen's sheet ────────────────────────────────────────────

/// The sheet on the launch screen - the desktop's StartPane, with the
/// browser's storage standing where the desktop's folders stand.
#[derive(Clone, Debug)]
pub struct StartPane {
    pub composing: bool,
    pub name: String,
    pub location: String,
    pub aspect: usize,
    pub size: usize,
    pub rate: usize,
    pub custom_size: (u32, u32),
    pub custom_rate: (i64, i64),
    pub busy: bool,
    pub error: String,
    pub query: String,
    pub sort: i32,
}

impl Default for StartPane {
    fn default() -> Self {
        Self {
            composing: false,
            name: t("common.untitledProject"),
            location: "FUNCUT web".to_owned(),
            aspect: 0,
            // 1080p, not the first of the three: the size everything
            // else in the app assumes, and the one a phone and a desk
            // agree on.
            size: 1,
            rate: 3,
            custom_size: (1920, 1080),
            custom_rate: (30, 1),
            busy: false,
            error: String::new(),
            query: String::new(),
            sort: SORT_RECENT,
        }
    }
}

impl StartPane {
    /// The frame the sheet describes: a preset's, or the custom one.
    fn frame(&self) -> (u32, u32) {
        if self.size < SIZES.len() {
            frame_size(self.aspect, self.size)
        } else {
            self.custom_size
        }
    }

    /// The rate the sheet describes: a preset's, or the custom one.
    fn rate(&self) -> (i64, i64) {
        if self.rate < RATES.len() {
            let (_, num, den) = RATES[self.rate];
            (num, den)
        } else {
            self.custom_rate
        }
    }

    /// Whether the sheet is on the custom frame.
    fn custom_frame_on(&self) -> bool {
        self.size == SIZES.len()
    }

    /// Whether the sheet is on the custom rate.
    fn custom_rate_on(&self) -> bool {
        self.rate == RATES.len()
    }

    /// The sheet, as the launch screen draws it - the desktop's own
    /// `data()`, unchanged.
    pub fn data(&self) -> StartData {
        let (width, height) = self.frame();
        let (num, den) = self.rate();
        StartData {
            composing: self.composing,
            name: self.name.as_str().into(),
            location: self.location.as_str().into(),
            aspect: self.aspect as i32,
            size: self.size as i32,
            rate: self.rate as i32,
            size_readout: format!("{width} x {height}").into(),
            custom_width: width as f32,
            custom_height: height as f32,
            custom_fps: fps_of(num, den) as f32,
            frame_aspect: width as f32 / height.max(1) as f32,
            rate_readout: format!("{num}/{den} fps").into(),
            rate_options: ModelRc::from(Rc::new(VecModel::from(
                RATES
                    .iter()
                    .map(|(label, _, _)| SharedString::from(format!("{label} fps")))
                    .chain(std::iter::once(t("common.custom").into()))
                    .collect::<Vec<_>>(),
            ))),
            busy: self.busy,
            error: self.error.as_str().into(),
            dropped: 0,
            query: self.query.as_str().into(),
            sort: self.sort,
        }
    }
}

// ── the models the window fills ──────────────────────────────────────────

/// The models that live as long as the window does - handed over once
/// and republished, so a fresh model is never a reset.
#[derive(Clone)]
pub struct Models {
    pub recents: Rc<VecModel<RecentProjectData>>,
    pub timeline_tabs: Rc<VecModel<TimelineTabData>>,
    pub tracks: Rc<VecModel<TrackData>>,
    pub seats: Rc<VecModel<SeatBox>>,
    pub dividers: Rc<VecModel<DockDivider>>,
    pub bar: Rc<VecModel<MenuItemData>>,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            recents: Rc::new(VecModel::default()),
            timeline_tabs: Rc::new(VecModel::default()),
            tracks: Rc::new(VecModel::default()),
            seats: Rc::new(VecModel::default()),
            dividers: Rc::new(VecModel::default()),
            bar: Rc::new(VecModel::default()),
        }
    }
}

/// Puts `rows` into `model`.
fn sync<T: Clone>(model: &Rc<VecModel<T>>, rows: Vec<T>) {
    model.set_vec(rows);
}

// ── the studio ───────────────────────────────────────────────────────────

/// One toast notice, as the layer draws it.
#[derive(Default)]
pub struct Toast {
    pub token: i32,
    pub message: String,
    pub failed: bool,
    pub warning: bool,
}

/// The window's own state: the launch screen, the project, the menus
/// and the toast - the desktop studio's browser twin.
pub struct Studio {
    pub on_start: bool,
    pub start: StartPane,
    pub project: Option<WebProject>,
    pub recents: Vec<Recent>,
    pub open_menu: i32,
    pub menu_bar_token: i32,
    pub toast: Toast,
    /// The window's dock tree, wide or compact as the window is wide.
    pub dock: Dock,
    pub dock_compact: bool,
    /// The workspace's own box, as the workspace last reported it.
    pub workspace: (f32, f32),
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            on_start: true,
            start: StartPane::default(),
            project: None,
            recents: Vec::new(),
            open_menu: -1,
            menu_bar_token: 0,
            toast: Toast::default(),
            dock: dock::default_dock(),
            dock_compact: false,
            workspace: (0.0, 0.0),
        }
    }
}

impl Studio {
    /// The project that is open, if one is.
    pub fn project(&self) -> Option<&WebProject> {
        self.project.as_ref()
    }

    /// The project's document, if one is open.
    pub fn document(&self) -> Option<&Project> {
        self.project.as_ref().map(|project| &project.document)
    }

    /// Reads the projects grid from the browser's storage.
    pub fn load_recents(&mut self) {
        self.recents = web::storage_get(RECENTS_KEY)
            .and_then(|text| serde_json::from_str::<Vec<Recent>>(&text).ok())
            .unwrap_or_default();
    }

    /// Writes the projects grid back.
    fn save_recents(&self) {
        if let Ok(text) = serde_json::to_string(&self.recents) {
            web::storage_set(RECENTS_KEY, &text);
        }
    }

    /// Writes the open project's document back to the storage, and
    /// stamps the card in the grid with the moment it was worked on.
    pub fn save_project(&mut self) -> bool {
        let Some(WebProject { key, document, .. }) = self.project.as_ref() else {
            return false;
        };
        let key = key.clone();
        let Ok(text) = serde_json::to_string(document) else {
            return false;
        };
        web::storage_set(&project_key(&key), &text);
        let when = web::now_millis();
        if let Some(recent) = self.recents.iter_mut().find(|recent| recent.key == key) {
            recent.edited_at = when;
        }
        self.save_recents();
        true
    }

    /// One of the grid's cards, pressed: the project it names opens.
    pub fn open_recent(&mut self, key: &str) {
        let Some(recent) = self
            .recents
            .iter()
            .find(|recent| recent.key == key)
            .cloned()
        else {
            return;
        };
        let Some(text) = web::storage_get(&project_key(key)) else {
            // A project that has left the storage says so in words.
            self.notify("The project is no longer in this browser's storage.", true);
            self.recents.retain(|recent| recent.key != key);
            self.save_recents();
            return;
        };
        let Ok(document) = serde_json::from_str::<Project>(&text) else {
            self.notify("The project's document could not be read.", true);
            return;
        };
        self.open(WebProject {
            key: recent.key,
            name: recent.name,
            document,
        });
    }

    /// The sheet's Create: a project is made from what the sheet says,
    /// kept in the browser's storage, and opened. An empty name is the
    /// next free untitled one, exactly as the desktop's own `create`
    /// has it.
    pub fn create(&mut self) {
        if self.start.busy {
            return;
        }
        let typed = self.start.name.trim().to_owned();
        let name = if typed.is_empty() {
            self.free_untitled()
        } else {
            typed
        };
        let (width, height) = self.start.frame();
        let (rate_num, rate_den) = self.start.rate();
        let key = self.free_key(&name);
        let document = Project::with_video(VideoSettings {
            width,
            height,
            rate_num,
            rate_den,
            ..VideoSettings::default()
        });
        let project = WebProject {
            key: key.clone(),
            name: name.clone(),
            document,
        };
        self.project = Some(project);
        self.recents.insert(
            0,
            Recent {
                key,
                name,
                width,
                height,
                rate_num,
                rate_den,
                edited_at: web::now_millis(),
            },
        );
        self.save_project();
        self.start.composing = false;
        self.start.error.clear();
        self.on_start = false;
    }

    /// A key no kept project answers to, made from the name the way the
    /// desktop's folders are: the name in lower case, and a number when
    /// the name is taken.
    fn free_key(&self, name: &str) -> String {
        let base: String = name
            .to_lowercase()
            .chars()
            .map(|ch| if ch.is_alphanumeric() { ch } else { '-' })
            .collect();
        let taken = |key: &str| {
            web::storage_get(&project_key(key)).is_some()
                || self.recents.iter().any(|recent| recent.key == key)
        };
        if !taken(&base) {
            return base;
        }
        (2..)
            .map(|n| format!("{base}-{n}"))
            .find(|key| !taken(key))
            .unwrap_or_else(|| {
                // The numbers do not run out; this is only the compiler's
                // proof of it.
                format!("{base}-{}", web::now_millis())
            })
    }

    /// The first of "Untitled project", "Untitled project 2", ... that
    /// no kept project is called - the desktop's own rule, over the
    /// browser's own list.
    fn free_untitled(&self) -> String {
        let untitled = t("common.untitledProject");
        let taken = |name: &str| self.recents.iter().any(|recent| recent.name == name);
        std::iter::once(untitled.clone())
            .chain((2..).map(|n| format!("{untitled} {n}")))
            .find(|name| !taken(name))
            .unwrap_or(untitled)
    }

    /// Puts `project` on the screen: the editor is built for it.
    pub fn open(&mut self, project: WebProject) {
        self.project = Some(project);
        self.on_start = false;
    }

    /// The project is shut: the launch screen comes back, the project
    /// staying as it was in the storage.
    pub fn close(&mut self) {
        self.save_project();
        self.project = None;
        self.on_start = true;
        self.open_menu = -1;
    }

    /// One of the grid's cards, forgotten: the project leaves the
    /// storage and the grid.
    pub fn forget_recent(&mut self, key: &str) {
        web::storage_remove(&project_key(key));
        self.recents.retain(|recent| recent.key != key);
        self.save_recents();
    }

    /// Says something, as the desktop's toast says it.
    pub fn notify(&mut self, message: &str, failed: bool) {
        self.toast.token += 1;
        self.toast.message = message.to_owned();
        self.toast.failed = failed;
        self.toast.warning = false;
    }

    /// The frame the open timeline renders to, if one is open.
    pub fn output_size(&self) -> (u32, u32) {
        self.document()
            .map(|document| {
                let video = &document.active().video;
                (video.width, video.height)
            })
            .unwrap_or((1920, 1080))
    }

    /// The rate the open timeline runs at.
    pub fn frame_rate(&self) -> (i64, i64) {
        self.document()
            .map(|document| {
                let video = &document.active().video;
                (video.rate_num, video.rate_den)
            })
            .unwrap_or((30, 1))
    }

    /// The dock the window shows, as the window is wide or narrow.
    pub fn set_compact(&mut self, window_width: f32) {
        let compact = window_width < COMPACT_WIDTH;
        if compact != self.dock_compact {
            self.dock = if compact {
                dock::compact_dock()
            } else {
                dock::default_dock()
            };
            self.dock_compact = compact;
        }
    }

    /// The workspace reported its own box: the seats are laid into it.
    pub fn workspace_resized(&mut self, width: f32, height: f32, models: &Models) {
        self.workspace = (width, height);
        let mut out = dock::DockLayout::default();
        if width > dock::SEAT_GAP * 2.0 && height > dock::SEAT_GAP * 2.0 {
            dock::lay_out(
                &self.dock,
                (
                    dock::SEAT_GAP,
                    dock::SEAT_GAP,
                    width - 2.0 * dock::SEAT_GAP,
                    height - 2.0 * dock::SEAT_GAP,
                ),
                &mut out,
            );
        }
        sync(&models.seats, out.seats);
        sync(&models.dividers, out.dividers);
    }

    /// Everything the window shows, published - the desktop's own
    /// `publish`, over the parts a browser holds.
    pub fn publish(&self, app: &App, models: &Models) {
        app.set_on_start(self.on_start);
        app.set_start(self.start.data());
        app.set_recents_total(self.recents.len() as i32);
        sync(
            &models.recents,
            shown(&self.recents, &self.start.query, self.start.sort)
                .into_iter()
                .map(|recent| RecentProjectData {
                    path: recent.key.as_str().into(),
                    name: recent.name.as_str().into(),
                    detail: format!(
                        "{} × {} · {}",
                        recent.width,
                        recent.height,
                        rate_label(recent.rate_num, recent.rate_den)
                    )
                    .into(),
                    when: when_phrase(recent.edited_at).into(),
                    length: String::new().into(),
                    ratio: recent.width as f32 / recent.height.max(1) as f32,
                    missing: web::storage_get(&project_key(&recent.key)).is_none(),
                    poster: slint::Image::default(),
                })
                .collect(),
        );

        let editor = app.global::<Editor>();
        if let Some(project) = self.project() {
            app.set_project_name(project.name.as_str().into());
            let (width, height) = self.output_size();
            let (num, den) = self.frame_rate();
            editor.set_output_width(width as i32);
            editor.set_output_height(height as i32);
            editor.set_ratio_index(
                OUTPUTS
                    .iter()
                    .position(|size| *size == (width as i32, height as i32))
                    .map_or(-1, |index| index as i32),
            );
            editor.set_project_name(project.name.as_str().into());
            editor.set_project_folder(String::new().into());
            let timeline = project.document.active();
            editor.set_timeline_name(timeline.name.as_str().into());
            editor.set_project_output(format!("{width} × {height}").into());
            editor.set_project_rate(format!("{:.2} fps", fps_of(num, den)).into());

            // The timeline's own tabs and lanes: the real document's.
            sync(
                &models.timeline_tabs,
                project
                    .document
                    .timelines
                    .iter()
                    .map(|timeline| TimelineTabData {
                        id: timeline.id.as_str().into(),
                        name: timeline.name.as_str().into(),
                    })
                    .collect(),
            );
            // Top-most first, each as tall as the tallest thing on it;
            // an empty lane takes the middle size.
            let mut top = 0.0_f32;
            sync(
                &models.tracks,
                timeline
                    .tracks
                    .iter()
                    .rev()
                    .map(|lane| {
                        let height = LANE_MEDIUM;
                        let row = TrackData {
                            id: lane.id.as_str().into(),
                            visible: lane.visible,
                            muted: lane.muted,
                            locked: false,
                            size: TrackSize::Auto,
                            height,
                            top,
                        };
                        top += height;
                        row
                    })
                    .collect(),
            );
        } else {
            app.set_project_name(t("common.untitledProject").into());
        }
        app.set_project_status(
            if self.on_start {
                t("common.saved")
            } else {
                t("common.unsavedChanges")
            }
            .into(),
        );
        app.set_toast(ToastData {
            token: self.toast.token,
            message: self.toast.message.as_str().into(),
            failed: self.toast.failed,
            warning: self.toast.warning,
        });

        // The title bar's dropdown for whichever menu is open - the
        // desktop's own bar, wired to the parts a browser honors.
        let bar = self.menu_bar();
        app.set_app_menu_height(menu_height(&bar));
        sync(&models.bar, bar);
        app.set_app_menu_token(self.menu_bar_token);
        app.set_open_menu(self.open_menu);
    }

    // ── the menus ────────────────────────────────────────────────────────

    /// The dropdown under whichever title-bar menu is open: the
    /// desktop's own rows, with the engine's verbs answered in words
    /// rather than acted on where a browser cannot act.
    fn menu_bar(&self) -> Vec<MenuItemData> {
        let row =
            |id: &str, label: String, glyph: Glyph, shortcut: &str, enabled: bool| MenuItemData {
                id: id.into(),
                label: label.into(),
                kind: MenuRow::Action,
                glyph,
                shortcut: shortcut.into(),
                enabled,
                danger: false,
                checkable: false,
                checked: false,
            };
        let rule = || MenuItemData {
            kind: MenuRow::Separator,
            ..MenuItemData::default()
        };

        match self.open_menu {
            0 => vec![
                row(
                    "open",
                    t("studio.openProject"),
                    Glyph::Import,
                    &keys(&["Control", "O"]),
                    true,
                ),
                row(
                    "import",
                    t("studio.importMedia"),
                    Glyph::Import,
                    &keys(&["Control", "I"]),
                    false,
                ),
                row(
                    "save",
                    t("studio.save"),
                    Glyph::Import,
                    &keys(&["Control", "S"]),
                    !self.on_start,
                ),
                row(
                    "export",
                    t("studio.export"),
                    Glyph::Export,
                    &keys(&["Control", "E"]),
                    false,
                ),
                rule(),
                row(
                    "settings",
                    t("studio.settings"),
                    Glyph::Settings,
                    &keys(&["Control", ","]),
                    true,
                ),
                rule(),
                row(
                    "close-project",
                    t("studio.closeProject"),
                    Glyph::Import,
                    &keys(&["Control", "W"]),
                    !self.on_start,
                ),
            ],
            1 => vec![
                row(
                    "undo",
                    t("studio.undo"),
                    Glyph::Undo,
                    &keys(&["Control", "Z"]),
                    false,
                ),
                row(
                    "redo",
                    t("studio.redo"),
                    Glyph::Redo,
                    &keys(&["Control", "Shift", "Z"]),
                    false,
                ),
                rule(),
                row(
                    "split",
                    t("studio.splitAtPlayhead"),
                    Glyph::Razor,
                    &keys(&["S"]),
                    false,
                ),
                MenuItemData {
                    id: "delete".into(),
                    label: t("studio.deleteClip").into(),
                    kind: MenuRow::Action,
                    glyph: Glyph::Trash,
                    shortcut: keys(&["Backspace"]).into(),
                    enabled: false,
                    danger: true,
                    checkable: false,
                    checked: false,
                },
            ],
            2 => vec![
                row(
                    "zoom-in",
                    t("common.zoomIn"),
                    Glyph::Plus,
                    &keys(&["Control", "="]),
                    true,
                ),
                row(
                    "zoom-out",
                    t("common.zoomOut"),
                    Glyph::Minus,
                    &keys(&["Control", "-"]),
                    true,
                ),
                row(
                    "zoom-fit",
                    t("shortcuts.zoomFit"),
                    Glyph::Fit,
                    &keys(&["Shift", "Z"]),
                    true,
                ),
                rule(),
                row(
                    "start",
                    t("common.goToStart"),
                    Glyph::SkipBack,
                    &keys(&["Home"]),
                    true,
                ),
                row(
                    "end",
                    t("common.goToEnd"),
                    Glyph::SkipForward,
                    &keys(&["End"]),
                    true,
                ),
            ],
            _ => Vec::new(),
        }
    }
}

/// A dropdown's height, as the desktop's own metrics have it: each row
/// by its kind, and the padding round the lot.
pub fn menu_height(rows: &[MenuItemData]) -> f32 {
    let metrics = |kind: MenuRow| match kind {
        MenuRow::Action => 26.0,
        MenuRow::Label => 24.0,
        MenuRow::Separator => 9.0,
    };
    rows.iter().map(|row| metrics(row.kind)).sum::<f32>() + 12.0
}
