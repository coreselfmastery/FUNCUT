// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The media bin: the project's files as cards, filtered, sorted and
//! selected.
//!
//! The bin owns what is the window's about the media and not the
//! document's: the integer row Slint knows each item by, the selection,
//! the filter and the sort, and the card artwork. The peaks and
//! filmstrips are not here: the lanes draw them too, so they stay on the
//! controller's art store. An import probes on a worker and comes back
//! as [`MediaMsg::Imported`], one batch of `AddMedia` commands.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use concat_host::media::{self, MediaSummary};
use concat_project::Command;
use concat_project::model::ranges::MIN_CLIP_DURATION;
use concat_project::model::{self, MediaItem, MediaOrigin, Project};

use crate::format::wave_path;
use crate::host::spawn_in_project;
se crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::studio::Studio;
use crate::ui::{MediaFilter, MediaItemData, MediaKind};

/// Everything that can happen to the bin.
#[derive(Clone, Debug)]
pub enum MediaMsg {
    FilterChanged(MediaFilter),
    /// 0 added, 1 name, 2 kind.
    SortChanged(i32),
    /// A card clicked, by its row; additive keeps what was selected.
    Select {
        row: i32,
        additive: bool,
    },
    /// A marquee closed over the grid: the block of cells it caught.
    Band {
        columns: i32,
        from_col: i32,
        to_col: i32,
        from_row: i32,
        to_row: i32,
        additive: bool,
    },
    Remove(i32),
    RemoveSelected,
    /// Files picked, dropped or handed over by the platform.
    Import(Vec<PathBuf>),
    /// The import's worker is done probing: each file's answer beside
    /// the file's own name, so a refusal can say what it refused.
    Imported(Vec<Result<MediaSummary, ImportFailure>>),
   /// Everything selected goes on the timeline at the playhead.
    AddSelectedAtPlayhead,
}

/// One file that would not come in: its own name beside the reason the
/// probe gave, so the toast that reports an import's failures can say
/// every file it lost, not the first error alone (audit A7-3: a creator
/// with three bad files in ten must know which three to re-encode).
#[derive(Clone, Debug)]
pub struct ImportFailure {
    /// The file's own name, as a toast spells it.
    pub name: String,
    /// Why it could not be imported.
    pub reason: String,
}

/// A path's own name for a toast: the file's name, or - for a path that
/// is nothing but a root - all of it, the way the shell would say it.
fn file_name_of(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// What an import that lost files says: the LUT shelf's own localized
/// sentence once per file that would not come in, each naming its file,
/// joined into the one line a toast holds - so the files that failed are
/// named, not the first error alone, and each in the interface's own
/// language rather than a hardcoded line (audit A7-3).
fn import_failed(failures: &[ImportFailure]) -> String {
    failures
        .iter()
        .map(|failure| tf("studio.couldNotImport", &[&failure.name, &failure.reason]))
        .collect::<Vec<_>>()
        .join("; ")
}

// The PCM cache's name for one span of `path`, spelled the way the mix
/// spells it: everything that changes the samples, and nothing that does
/// not.
///
/// `concat-host`'s playback decodes every audible clip once, to a file it
/// memory-maps, keyed by the span's own numbers - the path, the in-point,
/// the length, the speed, the pitch choice, the filter chain, the stream,
/// each hashed as its raw bytes in that order and closed with the
/// `origin` tag. That derivation (`playback.rs`'s `decode_key`) is
/// private to the mix, and the import cannot reach it, so this is its
/// twin: the same fields, the same order, the same FNV-1a, held beside
/// the one it mirrors rather than moved into it, because the mix is
/// another branch's tree.
///
/// The pairing is pinned by `a_fresh_import_keys_the_span_playback_keys`
/// below, against a value derived from the mix's own field list. If the
/// mix's key ever changes, this one goes quietly unused - an orphan the
/// cache's disk budget sweeps - and the first play pays its decode as
/// before, which is the failure it had anyway. Nothing sounds wrong.
fn span_pcm_key(
    path: &str,
    source_start: f64,
    duration: f64,
    speed: f64,
    preserve_pitch: bool,
    chain: &str,
    stream: Option<u32>,
) -> String {
    let mut bytes = Vec::with_capacity(path.len() + chain.len() + 8 * 3 + 1 + 6);
    bytes.extend_from_slice(path.as_bytes());
    bytes.extend_from_slice(&source_start.to_bits().to_le_bytes());
    bytes.extend_from_slice(&duration.to_bits().to_le_bytes());
    bytes.extend_from_slice(&speed.to_bits().to_le_bytes());
    bytes.push(u8::from(preserve_pitch));
    bytes.extend_from_slice(chain.as_bytes());
    if let Some(stream) = stream {
        bytes.extend_from_slice(b"stream");
        bytes.extend_from_slice(&stream.to_le_bytes());
    }
    bytes.extend_from_slice(b"origin");
    format!("{:016x}", media::fnv1a(&bytes))
}

/// The span a fresh placement of an imported file plays, as the PCM cache
/// keys it: the whole file from its start, at its natural speed, pitch
/// held, nothing on it, its first audio stream - the clip a drag from the
/// bin or a click on a card lays down, before any hand has trimmed it.
fn first_play_key(path: &str, duration: f64) -> String {
    span_pcm_key(path, 0.0, duration, 1.0, true, "", None)
}

/// Tells one pre-warm's temp from every other's: a decode that dies
/// leaves its temp behind, and no two pre-warms share one.
static PREWARM_TICK: AtomicU64 = AtomicU64::new(0);

/// Pre-decodes the span a fresh placement of one imported file plays,
/// into the project's audio cache, so the first play of it starts at once
/// rather than waiting a whole-span FFmpeg decode (audit A2-20: the first
/// Play of an un-cached audible clip was the first thing that decoded
/// it).
///
/// The decode is the engine's own export-grade one (`decode_span_pcm`:
/// 16-bit stereo 48 kHz, the cache's format, the same definition the
/// cache documents for itself), and it lands under the span's key
/// (`first_play_key`), which is the name the mix looks for before
/// decoding anything - so this needs no change in the mix: the play
/// memory-maps what the import wrote.
///
/// Written to a temp of its own and renamed into place, so a decode that
/// dies part-way never leaves a torn file under a key the mix would read
/// as good. Two pre-warms of one file each hold their own temp and the
/// rename is atomic, so whichever lands, lands whole; the samples are
/// the same either way.
fn prewarm_pcm(project: &str, path: &str, duration: f64) {
    let key = first_play_key(path, duration);
    let directory = std::path::Path::new(project).join("cache").join("audio");
    let destination = directory.join(format!("{key}.wav"));
    // Already there: the play, an earlier import, or a pre-warm that won
    // the race. Nothing to pay.
    if destination.is_file() {
        return;
    }
    if std::fs::create_dir_all(&directory).is_err() {
        return;
    }
    sweep_stale_prewarms(&directory);
    let tick = PREWARM_TICK.fetch_add(1, Ordering::Relaxed);
    let temporary = directory.join(format!("{key}.{tick}.prewarming"));
    let decoded = concat_media::audio::decode_span_pcm(
        std::path::Path::new(path),
        None,
        0.0,
        duration,
        &temporary,
    );
    match decoded {
        Ok(()) => {
            if destination.is_file() {
                // Another writer landed the same span while this one
                // decoded: the same samples, so keep theirs, drop this.
                let _ = std::fs::remove_file(&temporary);
            } else if std::fs::rename(&temporary, &destination).is_err() {
                let _ = std::fs::remove_file(&temporary);
            }
        }
        Err(_) => {
            let _ = std::fs::remove_file(&temporary);
        }
    }
}

/// Removes pre-warm temps older than a day from `directory` - the parts
/// of decodes that died with a run. A live pre-warm is minutes at most,
/// so a day-old temp is nobody's work in progress: the same rule the
/// mix's own sweep holds for its `.decoding` files.
fn sweep_stale_prewarms(directory: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if !name.ends_with(".prewarming") {
            continue;
        }
        let stale = entry
            .metadata()
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age.as_secs() > 24 * 3600);
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
/// The bin's state.
pub struct MediaBin {
    /// Slint's rows are integers; the document's ids are strings. Assigned
    /// once per id and never reused, so a payload in flight names the row it
    /// was dragged from.
    rows: HashMap<String, i32>,
    next_row: i32,
    pub selected: HashSet<String>,
    pub filter: MediaFilter,
    /// 0 = Added, 1 = Name, 2 = Kind
    pub sort: usize,
    /// The cards' pictures by media id.
    pub thumbs: HashMap<String, slint::Image>,
    /// A card's waveform path by media id, with the peaks it was drawn
    /// from and the duration it spans: the rows are rebuilt on every
    /// publish, thirty times a second in playback, and the path is the
    /// one expensive line of a row.
    waves: std::cell::RefCell<HashMap<String, (usize, f32, slint::SharedString)>>,
}

impl Default for MediaBin {
    fn default() -> Self {
        Self {
            rows: HashMap::new(),
            next_row: 1,
            selected: HashSet::new(),
            filter: MediaFilter::All,
            sort: 0,
            thumbs: HashMap::new(),
            waves: Default::default(),
        }
    }
}

impl MediaBin {
    /// Applies one message. The studio is the rest of the window; while
    /// this runs the studio's copy of the pane is a blank it must not read.
    pub fn update(&mut self, msg: MediaMsg, studio: &mut Studio) {
        match msg {
            MediaMsg::FilterChanged(filter) => self.filter = filter,
            MediaMsg::SortChanged(index) => self.sort = (index.max(0) as usize).min(2),
            MediaMsg::Select { row, additive } => {
                let Some(id) = self
                    .by_row(studio.project(), row)
                    .map(|item| item.id.clone())
                else {
                    return;
                };
                self.select(id.clone(), additive);
                // A plain click shows a picture on the monitor, or plays a
                // sound, without putting it on the timeline.
                if !additive {
                    studio.preview_media(&id, row);
                }
            }
            MediaMsg::Band {
                columns,
                from_col,
                to_col,
                from_row,
                to_row,
                additive,
            } => {
                self.selected = self.band(
                    studio.project(),
                    columns,
                    (from_col, to_col),
                    (from_row, to_row),
                    additive,
                );
            }
            MediaMsg::Remove(row) => {
                if let Some(id) = self
                    .by_row(studio.project(), row)
                    .map(|item| item.id.clone())
                {
                    self.selected.remove(&id);
                    studio.apply(Command::RemoveMedia { media_id: id });
                }
            }
            MediaMsg::RemoveSelected => {
                let doomed: Vec<String> = self.selected.drain().collect();
                if doomed.is_empty() {
                    return;
                }
                studio.apply(Command::Batch {
                    commands: doomed
                        .into_iter()
                        .map(|media_id| Command::RemoveMedia { media_id })
                        .collect(),
                });
            }
            MediaMsg::Import(paths) => {
                if paths.is_empty() || studio.session.is_none() {
                    return;
                }
                spawn_in_project(
                    move || {
                        paths
                            .iter()
                            .map(|path| {
                                media::probe(&path.to_string_lossy()).map_err(|reason| {
                                    ImportFailure {
                                        name: file_name_of(path),
                                        reason,
                                    }
                                })
                           })
                            .collect::<Vec<_>>()
                    },
                    |studio, _, _, results| studio.handle(Msg::Media(MediaMsg::Imported(results))),
                );
            }
            MediaMsg::Imported(results) => {
                let mut commands = Vec::new();
                let mut failures = Vec::new();
<<<<<<< HEAD
                // What a fresh placement of each import plays, for the
                // pre-warm: a file with sound, and a length real enough
                // that a clip holds it (a clip's duration is held to a
                // floor, so a shorter one keys a span nothing plays).
                let mut audible: Vec<(String, f64)> = Vec::new();
                for result in results {
                    match result {
                        Ok(summary) => {
                            let plays = summary.duration.filter(|seconds| {
                                *seconds >= MIN_CLIP_DURATION && seconds.is_finite()
                            });
                            if summary.audio.is_some()
                                && let Some(duration) = plays
                            {
                                audible.push((summary.path.clone(), duration));
                            }
                            commands.push(Command::AddMedia {
                                item: summary.to_new_media(),
                            });
                        }
                        Err(error) => failures.push(error),
=======
                for (name, result) in results {
                    match result {
                        Ok(summary) => commands.push(Command::AddMedia {
                            item: summary.to_new_media(),
                        }),
                        Err(error) => failures.push((name, error)),
>>>>>>> origin/audit/completion-2026-12-03
                    }
                }
                let added = commands.len();
                if !commands.is_empty() {
                    studio.apply(Command::Batch { commands });
                }
                // The first play of a fresh import waited on a whole-span
                // decode (audit A2-20). The pre-warm pays it here, on the
                // scheduler's waveform lane - background work, behind the
                // cards' pictures - so the play finds the span mapped and
                // starts at once. No delivery, no publish: a warm-up has
                // nothing to say to the window.
                if let Some(session) = studio.session.as_ref() {
                    let project = session.path().to_owned();
                    // The longest span first: the longest decode is the
                    // one a queue behind it would wait on. f64 carries no
                    // Ord, so the ladder says total_cmp itself.
                    audible.sort_by(|(_, one), (_, two)| two.total_cmp(one));
                    audible.dedup();
                    for (path, duration) in audible {
                        // Each queued warm-up owns its own copy of the
                        // path: the first `move` closure must not eat the
                        // string the second one maps (audit A2-20's own
                        // second import would not warm without this).
                        let project = project.clone();
                        concat_host::scheduler()
                            .submit(concat_media::Priority::Waveform, move || {
                                prewarm_pcm(&project, &path, duration)
                            });
                    }
                }
                if !failures.is_empty() {
                    // Every file that would not come in is named, not the
                    // first alone: which files to re-encode is the question
                    // the toast exists to answer (audit A7-3).
                    studio.notify(&import_failed(&failures), true);
               } else if added > 0 {
                    studio.notify(
                        &if added == 1 {
                            t("mediaBin.importedOneFile")
                        } else {
                            tf("mediaBin.importedFiles", &[&added])
                        },
                        false,
                    );
                }
            }
            MediaMsg::AddSelectedAtPlayhead => {
                // Onto the timeline: the monitor goes back to it.
                studio.close_source();
                let ids: Vec<String> = studio
                    .project()
                    .media
                    .iter()
                    .filter(|item| self.selected.contains(&item.id))
                    .map(|item| item.id.clone())
                    .collect();
                // One after another on one lane, as one step - not each at
                // the playhead on a lane of its own, which stacked them.
                let start = f64::from(studio.playhead.max(0.0));
                studio.apply(Command::AddClipsInSequence {
                    media_ids: ids,
                    track_id: None,
                    start,
                    ripple: false,
                });
            }
        }
    }

    /// Gives every media item the integer row Slint knows it by. New items
    /// get the next number; nothing is ever renumbered.
    pub fn assign_rows(&mut self, project: &Project) {
        for item in &project.media {
            if !self.rows.contains_key(&item.id) {
                self.rows.insert(item.id.clone(), self.next_row);
                self.next_row += 1;
            }
        }
    }

    /// The item Slint's row names, if it is still in the project.
    pub fn by_row<'a>(&self, project: &'a Project, row: i32) -> Option<&'a MediaItem> {
        let id = self.rows.iter().find(|(_, held)| **held == row)?.0;
        project.media_by_id(id)
    }

    /// The row an id is shown at, for a message that names rows.
    pub fn row_of(&self, id: &str) -> Option<i32> {
        self.rows.get(id).copied()
    }

    /// Whether the filter lets an item through. The Media shelves, "All
    /// media" included, are the imports: a file the editor made is on its
    /// origin's shelf under Generated and nowhere else, so a read-aloud
    /// voice is not also the fifth thing under Audio.
    fn shows(filter: MediaFilter, item: &MediaItem) -> bool {
        let imported = item.origin.is_none();
        match filter {
            MediaFilter::All => imported,
            MediaFilter::Video => imported && item.kind == model::MediaKind::Video,
            MediaFilter::Audio => imported && item.kind == model::MediaKind::Audio,
            MediaFilter::Images => imported && item.kind == model::MediaKind::Image,
            MediaFilter::Speech => item.origin == Some(MediaOrigin::Speech),
            MediaFilter::Processed => item.origin == Some(MediaOrigin::Processed),
        }
    }

    /// A click: the one card, or toggled into what is held.
    fn select(&mut self, id: String, additive: bool) {
        if additive {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        } else {
            self.selected.clear();
            self.selected.insert(id);
        }
    }

    /// A marquee closed over the grid, as the block of cells it caught. The
    /// walk is over the filtered order, because that is what the grid was
    /// laid out from.
    fn band(
        &self,
        project: &Project,
        columns: i32,
        (from_col, to_col): (i32, i32),
        (from_row, to_row): (i32, i32),
        additive: bool,
    ) -> HashSet<String> {
        let mut cell = 0;
        let mut next = if additive {
            self.selected.clone()
        } else {
            HashSet::new()
        };
        for item in &project.media {
            if !Self::shows(self.filter, item) {
                continue;
            }
            let (row, col) = (cell / columns.max(1), cell % columns.max(1));
            if row >= from_row && row <= to_row && col >= from_col && col <= to_col {
                next.insert(item.id.clone());
            }
            cell += 1;
        }
        next
    }

    /// The items the bin shows, filtered and in the chosen order.
    fn visible<'a>(&self, project: &'a Project) -> Vec<&'a MediaItem> {
        let mut visible: Vec<&MediaItem> = project
            .media
            .iter()
            .filter(|item| Self::shows(self.filter, item))
            .collect();
        match self.sort {
            // Added: the import order, as the document keeps it.
            0 => {}
            1 => visible.sort_by_key(|item| item.name.to_lowercase()),
            // Video, then audio, then stills; each by name.
            2 => visible.sort_by(|a, b| {
                let rank = |kind: model::MediaKind| match kind {
                    model::MediaKind::Video => 0,
                    model::MediaKind::Audio => 1,
                    model::MediaKind::Image => 2,
                };
                rank(a.kind)
                    .cmp(&rank(b.kind))
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            }),
            _ => {}
        }
        visible
    }

    /// The cards, as Slint shows them.
    pub fn rows(&self, studio: &Studio) -> Vec<MediaItemData> {
        self.visible(studio.project())
            .into_iter()
            .map(|item| {
                // A card is a couple of hundred pixels: sixty-four bars,
                // each three quarters of its pitch, is what reads best at
                // that size - fuller than a lane's candles, on purpose.
                let wave = match studio.peaks.get(&item.id) {
                    Some(peaks) if item.kind == model::MediaKind::Audio => {
                        let duration = item.duration.unwrap_or(0.0) as f32;
                        let drawn_from = std::sync::Arc::as_ptr(peaks) as usize;
                        let mut waves = self.waves.borrow_mut();
                        match waves.get(&item.id) {
                            Some((from, span, path))
                                if *from == drawn_from && *span == duration =>
                            {
                                path.clone()
                            }
                            _ => {
                                let path: slint::SharedString =
                                    wave_path(peaks, 0.0, duration, 64, 0.75).as_str().into();
                                waves.insert(item.id.clone(), (drawn_from, duration, path.clone()));
                                path
                            }
                        }
                    }
                    _ => slint::SharedString::default(),
                };
                MediaItemData {
                    id: *self.rows.get(&item.id).unwrap_or(&0),
                    name: item.name.as_str().into(),
                    kind: media_kind_of(item.kind),
                    duration: item.duration.unwrap_or(0.0) as f32,
                    format: std::path::Path::new(&item.path)
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .map(|extension| extension.to_ascii_lowercase())
                        .unwrap_or_default()
                        .into(),
                    thumbnail: self.thumbs.get(&item.id).cloned().unwrap_or_default(),
                    wave,
                    selected: self.selected.contains(&item.id),
                }
            })
            .collect()
    }
}

/// The document's kind as the card's.
fn media_kind_of(kind: model::MediaKind) -> MediaKind {
    match kind {
        model::MediaKind::Video => MediaKind::Video,
        model::MediaKind::Audio => MediaKind::Audio,
        model::MediaKind::Image => MediaKind::Image,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_project::model::{MediaKind as Kind, Project};

    fn project() -> Project {
        let mut project = Project::default();
        for (id, name, kind) in [
            ("v1", "Zebra.mp4", Kind::Video),
            ("a1", "alpha.wav", Kind::Audio),
            ("i1", "Mid.png", Kind::Image),
            ("v2", "apple.mov", Kind::Video),
        ] {
            project.media.push(MediaItem {
                id: id.to_owned(),
                name: name.to_owned(),
                kind,
                ..MediaItem::default()
            });
        }
        project
    }

    #[test]
    fn rows_are_assigned_once_and_never_reused() {
        let mut bin = MediaBin::default();
        let mut project = project();
        bin.assign_rows(&project);
        let zebra = bin.by_row(&project, 1).expect("row 1").id.clone();
        assert_eq!(zebra, "v1");
        // The first item goes; its row goes with it and is never given out
        // again, so a payload in flight cannot name the wrong file.
        project.media.remove(0);
        bin.assign_rows(&project);
        assert!(bin.by_row(&project, 1).is_none());
        project.media.push(MediaItem {
            id: "v3".to_owned(),
            ..MediaItem::default()
        });
        bin.assign_rows(&project);
        assert_eq!(bin.by_row(&project, 5).expect("a new row").id, "v3");
        assert!(bin.by_row(&project, 0).is_none(), "zero names nothing");
        assert!(bin.by_row(&project, -7).is_none());
    }

    #[test]
    fn a_filter_and_a_sort_shape_the_visible_list() {
        let mut bin = MediaBin::default();
        let project = project();
        bin.filter = MediaFilter::Video;
        bin.sort = 1;
        let names: Vec<&str> = bin
            .visible(&project)
            .iter()
            .map(|item| item.name.as_str())
            .collect();
        assert_eq!(names, ["apple.mov", "Zebra.mp4"], "by name, case aside");
        bin.filter = MediaFilter::All;
        bin.sort = 2;
        let names: Vec<&str> = bin
            .visible(&project)
            .iter()
            .map(|item| item.name.as_str())
            .collect();
        assert_eq!(names, ["apple.mov", "Zebra.mp4", "alpha.wav", "Mid.png"]);
        bin.sort = 99;
        assert_eq!(
            bin.visible(&project).len(),
            4,
            "an unknown sort keeps the order"
        );
    }

    #[test]
    fn a_generated_voice_is_on_its_own_shelf_and_no_other() {
        let mut bin = MediaBin::default();
        let mut project = project();
        project.media.push(MediaItem {
            id: "s1".to_owned(),
            name: "Voice 1.wav".to_owned(),
            kind: Kind::Audio,
            origin: Some(MediaOrigin::Speech),
            ..MediaItem::default()
        });
        let names = |bin: &MediaBin| -> Vec<String> {
            bin.visible(&project)
                .iter()
                .map(|item| item.name.clone())
                .collect()
        };
        // Not under All media, not under Audio, though it is audio.
        bin.filter = MediaFilter::All;
        assert_eq!(names(&bin).len(), 4, "the imports, and only them");
        bin.filter = MediaFilter::Audio;
        assert_eq!(names(&bin), ["alpha.wav"]);
        bin.filter = MediaFilter::Speech;
        assert_eq!(names(&bin), ["Voice 1.wav"]);
        // A marquee on the Speech shelf walks the Speech shelf.
        let caught = bin.band(&project, 3, (0, 2), (0, 0), false);
        assert_eq!(caught.len(), 1);
        assert!(caught.contains("s1"));
        // Rows are minted for it like any other, so a drag can name it.
        bin.assign_rows(&project);
        assert_eq!(bin.by_row(&project, 5).expect("row 5").id, "s1");
    }

    #[test]
    fn an_imports_failures_name_every_file() {
        let failures = [
            ImportFailure {
                name: "a.mkv".to_owned(),
                reason: "no decodable stream".to_owned(),
            },
            ImportFailure {
                name: "c.mov".to_owned(),
                reason: "could not be read".to_owned(),
            },
        ];
        assert_eq!(
            import_failed(&failures),
            "Could not import a.mkv: no decodable stream; \
             Could not import c.mov: could not be read"
        );
        assert_eq!(
            file_name_of(std::path::Path::new("/shows/a/b roll.mov")),
            "b roll.mov"
        );
        assert_eq!(file_name_of(std::path::Path::new("/")), "/");
    }

    #[test]
    fn a_click_toggles_only_when_additive() {
        let mut bin = MediaBin::default();
        bin.select("a".into(), false);
        bin.select("b".into(), false);
        assert_eq!(bin.selected.len(), 1);
        assert!(bin.selected.contains("b"));
        bin.select("a".into(), true);
        assert_eq!(bin.selected.len(), 2);
        bin.select("a".into(), true);
        assert!(!bin.selected.contains("a"));
    }

    #[test]
    fn a_band_walks_the_filtered_grid_and_survives_zero_columns() {
        let mut bin = MediaBin::default();
        let project = project();
        // Two columns over all four: rows are (v1 a1) (i1 v2).
        let caught = bin.band(&project, 2, (1, 1), (0, 1), false);
        assert_eq!(caught.len(), 2);
        assert!(caught.contains("a1") && caught.contains("v2"));
        // Zero or negative columns is one column, not a division by zero.
        let caught = bin.band(&project, 0, (0, 0), (0, 3), false);
        assert_eq!(caught.len(), 4);
        let caught = bin.band(&project, -3, (0, 0), (5, 9), false);
        assert!(caught.is_empty(), "rows past the end catch nothing");
        // Additive keeps what was there; a filter changes the walk.
        bin.selected.insert("x".into());
        bin.filter = MediaFilter::Images;
        let caught = bin.band(&project, 1, (0, 0), (0, 0), true);
        assert_eq!(caught.len(), 2);
        assert!(caught.contains("i1") && caught.contains("x"));
    }
}
