// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The document: `concat.json` in and out.
//!
//! Reading is three steps, each with one job:
//!
//! 1. **Migrate.** The JSON is walked through [`MIGRATIONS`], oldest shape
//!    first, until it has the shape this build writes. A document from a
//!    later build than this one is refused whole rather than read in part
//!    and then saved over.
//! 2. **Parse.** The model's own `serde` derives read it. Every struct
//!    defaults a missing field, every list keeps the entries that parse and
//!    drops the rest, and every field this build does not know lands in the
//!    struct's `extra` map, so it is written back out untouched. See
//!    `model::wire` for the tolerant readers.
//! 3. **Settle.** What no derive can decide: a clip whose track or media is
//!    gone has nowhere to live and is dropped, a timeline with no lanes is
//!    no timeline, every number is pulled into the range a command holds it
//!    to ([`Clip::tidy`]), and the active timeline is one that exists.
//!
//! The standing rule through all three: a hand-edited or older file
//! degrades to something openable. Nothing short of a document that is not
//! an object, or that has no timeline in it, fails the load.
//!
//! Writing is the derives again, plus a mirror of the active timeline in
//! the flat `tracks` / `clips` / `video` fields that builds from before
//! multiple timelines read, so a file saved here still opens there.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::model::{Clip, ColorSpace, MediaItem, Project, Timeline, VideoSettings};

/// Bumped only when a change cannot be absorbed by defaulting. Read back
/// on load: a document from a later version is refused whole rather than
/// read in part and then saved over. Every bump adds a step to
/// [`MIGRATIONS`].
pub const DOCUMENT_VERSION: u64 = 1;

/// The version a document says it is. Documents from before the field
/// existed are version 1: that is the version their shape was given.
pub fn document_version(document: &Value) -> u64 {
    document.get("version").and_then(Value::as_u64).unwrap_or(1)
}

/// One step of the reader's migration table: a name for the log, and the
/// rewrite. Each step is idempotent - a document already in the shape it
/// produces passes through unchanged - so the table is simply applied in
/// order, and a document at any age comes out at the current shape.
struct Migration {
    #[allow(dead_code)]
    name: &'static str,
    apply: fn(&mut Map<String, Value>),
}

/// The migration table, oldest shape first. Add to the end; never reorder
/// or remove, because a document written at any point in the project's
/// history has to walk the whole way up.
const MIGRATIONS: &[Migration] = &[
    Migration {
        name: "timelines from the flat fields",
        apply: lift_flat_timeline,
    },
    Migration {
        name: "every timeline carries its frame",
        apply: give_timelines_their_frame,
    },
];

/// A document from before multiple timelines holds one, as the top-level
/// `tracks`, `clips` and `video`. Lifted into `timelines` as the one
/// timeline it always was, leaving the flat fields in place: they are
/// written back as the mirror every save writes.
fn lift_flat_timeline(document: &mut Map<String, Value>) {
    let has_timelines = document
        .get("timelines")
        .and_then(Value::as_array)
        .is_some_and(|entries| !entries.is_empty());
    if has_timelines {
        return;
    }
    let tracks = document.get("tracks").cloned().unwrap_or(Value::Null);
    if tracks.as_array().is_none_or(|tracks| tracks.is_empty()) {
        return;
    }
    let clips = document.get("clips").cloned().unwrap_or(json!([]));
    let mut timeline = json!({
        "id": "TL1",
        "name": "Timeline 1",
        "tracks": tracks,
        "clips": clips,
    });
    if let Some(video) = document.get("video").cloned()
        && let Some(timeline) = timeline.as_object_mut()
    {
        timeline.insert("video".to_owned(), video);
    }
    document.insert("timelines".to_owned(), json!([timeline]));
}

/// Timelines from before each carried its own frame take the document's
/// top-level `video` block, a field at a time: a timeline naming a zero
/// dimension or rate gets the shared value for that field rather than the
/// zero, and one naming nothing gets the block whole.
fn give_timelines_their_frame(document: &mut Map<String, Value>) {
    let shared = document
        .get("video")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let Some(timelines) = document.get_mut("timelines").and_then(Value::as_array_mut) else {
        return;
    };
    for timeline in timelines.iter_mut().filter_map(Value::as_object_mut) {
        let mut video = timeline
            .get("video")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for key in ["width", "height", "rateNum", "rateDen"] {
            let usable = video
                .get(key)
                .and_then(Value::as_i64)
                .is_some_and(|n| n > 0);
            if !usable && let Some(value) = shared.get(key) {
                video.insert(key.to_owned(), value.clone());
            }
        }
        if !video.is_empty() {
            timeline.insert("video".to_owned(), Value::Object(video));
        }
    }
}

/// The document at this build's shape, or `None` for one from a later
/// build.
fn migrate(document: &Value) -> Option<Map<String, Value>> {
    let mut document = document.as_object()?.clone();
    if document_version(&Value::Object(document.clone())) > DOCUMENT_VERSION {
        return None;
    }
    for migration in MIGRATIONS {
        (migration.apply)(&mut document);
    }
    Some(document)
}

/// The top-level keys the writer owns. Read, they would land in the
/// project's `extra` map and be written twice; they are the writer's to
/// produce afresh.
const WRITER_OWNED: &[&str] = &[
    "concat",
    "version",
    "name",
    "video",
    "tracks",
    "clips",
    "media",
    "fonts",
    "timelines",
    "activeTimelineId",
];

/// Rebuilds a project from a document. Returns None only when there is
/// nothing to open: a value that is not an object, a document from a later
/// build, or one with no timeline that has a lane.
pub fn from_document(document: &Value) -> Option<Project> {
    let document = migrate(document)?;
    let project: Project = serde_json::from_value(Value::Object(document)).ok()?;
    settle(project)
}

/// Everything the derives cannot decide about a freshly parsed project;
/// see the module doc. `None` when no timeline survives.
fn settle(mut project: Project) -> Option<Project> {
    for key in WRITER_OWNED {
        project.extra.remove(*key);
    }
    project.media = project
        .media
        .into_iter()
        // An empty path is a template's placeholder, not a broken entry.
        .filter(|item| !item.id.is_empty())
        .map(MediaItem::tidy)
        .collect();
    let media: Vec<MediaItem> = project.media.clone();
    project
        .fonts
        .retain(|font| !font.family.is_empty() && !font.path.is_empty());

    let mut seen: HashSet<String> = HashSet::new();
    project.timelines = project
        .timelines
        .into_iter()
        .filter_map(|timeline| {
            let timeline = Arc::try_unwrap(timeline).unwrap_or_else(|shared| (*shared).clone());
            settle_timeline(timeline, &media)
        })
        .filter(|timeline| seen.insert(timeline.id.clone()))
        .map(Arc::new)
        .collect();
    if project.timelines.is_empty() {
        return None;
    }
    if !project
        .timelines
        .iter()
        .any(|timeline| timeline.id == project.active_timeline_id)
    {
        project.active_timeline_id = project.timelines[0].id.clone();
    }
    Some(project)
}

/// One timeline settled: lanes and clips with ids, clips on lanes that
/// exist and media that is in the bin, every number in range. `None` for
/// a timeline with no id or no lane.
fn settle_timeline(mut timeline: Timeline, media: &[MediaItem]) -> Option<Timeline> {
    if timeline.id.is_empty() {
        return None;
    }
    if timeline.name.trim().is_empty() {
        timeline.name = "Timeline".to_owned();
    }
    timeline.video = timeline.video.or(VideoSettings::default());
    // The ruler's own notes settle the way the clips do: an empty id is
    // nowhere to jump to, and a place outside the timeline's line - the
    // same line every start is held to - is pulled back inside it.
    timeline.markers.retain_mut(|marker| {
        if marker.id.is_empty() {
            return false;
        }
        marker.at = if marker.at.is_finite() {
            marker.at.clamp(0.0, crate::model::ranges::MAX_TIME)
        } else {
            0.0
        };
        true
    });
    let mut seen: HashSet<String> = HashSet::new();
    timeline
        .tracks
        .retain(|track| !track.id.is_empty() && seen.insert(track.id.clone()));
    if timeline.tracks.is_empty() {
        return None;
    }
    let tracks = timeline.tracks.clone();
    timeline.clips = timeline
        .clips
        .into_iter()
        .filter_map(|clip| {
            let clip = Arc::try_unwrap(clip).unwrap_or_else(|shared| (*shared).clone());
            settle_clip(clip, &tracks, media)
        })
        .map(Arc::new)
        .collect();
    Some(timeline)
}

/// One clip settled, or `None` for one with nowhere to live: no id, a
/// track that vanished, or - for the kinds that come from the bin - media
/// that is gone. Titles and layers have no media and need none.
fn settle_clip(
    mut clip: Clip,
    tracks: &[crate::model::Track],
    media: &[MediaItem],
) -> Option<Clip> {
    use crate::model::ClipKind;
    if clip.id.is_empty() {
        return None;
    }
    if !tracks.iter().any(|track| track.id == clip.track_id) {
        return None;
    }
    match clip.kind {
        ClipKind::Text | ClipKind::Layer | ClipKind::Shape | ClipKind::Motion => {
            clip.media_id.clear();
        }
        ClipKind::Video | ClipKind::Audio | ClipKind::Image => {
            if !media.iter().any(|item| item.id == clip.media_id) {
                return None;
            }
        }
    }
    if clip.kind != ClipKind::Text {
        clip.text = None;
    }
    if clip.kind != ClipKind::Shape {
        clip.shape = None;
    }
    // A comp travels with its clip: a `motion` payload on any other kind is a
    // document someone edited by hand, and keeping it would make the clip
    // claim two contents.
    if clip.kind != ClipKind::Motion {
        clip.motion = None;
    }
    Some(clip.tidy())
}

/// Settings the host manages around the edit: the manifest's identity fields.
///
/// The frame and rate here are what a project *starts* as - the launch
/// screen's pickers, handed to the first timeline of a project that has no
/// document yet. Once there is a document, every timeline carries its own
/// (`Timeline::video`), and the ones here are not consulted again: the
/// document is the edit, and the manifest is the same file.
#[derive(Clone, Debug)]
pub struct DocumentSettings {
    /// The project's display name, written as the document's `name` field.
    pub name: String,
    /// Output frame width in pixels.
    pub width: u32,
    /// Output frame height in pixels.
    pub height: u32,
    /// Numerator of the output frame rate, e.g. 30000 for 29.97fps.
    pub rate_num: i64,
    /// Denominator of the output frame rate, e.g. 1001 for 29.97fps.
    pub rate_den: i64,
}

impl DocumentSettings {
    /// The frame and rate, as the first timeline of a fresh project gets
    /// them.
    pub fn video(&self) -> VideoSettings {
        VideoSettings {
            width: self.width,
            height: self.height,
            rate_num: self.rate_num,
            rate_den: self.rate_den,
            color_space: ColorSpace::Sdr,
        }
    }
}

/// Builds the full `concat.json` document. Fallible, because a clip
/// that holds a non-finite number cannot be serialised - serde_json
/// writes it as null, which would make the project unreadable on the
/// next open - and a save that cannot encode must say so, not panic:
/// every non-test caller of this used to `.expect()` here, so one bad
/// number anywhere took the editor down at its next autosave.
pub fn to_document(
    settings: &DocumentSettings,
    project: &Project,
) -> Result<Value, serde_json::Error> {
    // The walk comes first, and it is the whole of the Result: serde_json
    // never errors on a non-finite f64 - it writes null - so the `?`
    // operators further down guard nothing on their own. A project whose
    // number cannot be written is refused in words, naming the clip or
    // the bin item that holds it, before any of it reaches the page.
    if let Some(holder) = non_finite_in(project) {
        use serde::ser::Error as _;
        return Err(serde_json::Error::custom(format!(
            "{holder} holds a number that cannot be written - NaN or infinity, which would save as null and never open again"
        )));
    }
    let active = project.active();
    let mut document = Map::new();
    document.insert("concat".into(), json!("0.1.0"));
    document.insert("version".into(), json!(DOCUMENT_VERSION));
    document.insert("name".into(), json!(settings.name));
    // The active timeline's frame, at the top level where every build has
    // read it - the same mirror `tracks` and `clips` are, and for the same
    // reader.
    document.insert(
        "video".into(),
        json!({
            "width": active.video.width,
            "height": active.video.height,
            "rateNum": active.video.rate_num,
            "rateDen": active.video.rate_den,
        }),
    );
    document.insert("media".into(), serde_json::to_value(&project.media)?);
    // The flat mirror of the active timeline, for builds that predate
    // multiple timelines.
    document.insert("tracks".into(), serde_json::to_value(&active.tracks)?);
    document.insert("clips".into(), serde_json::to_value(&active.clips)?);
    document.insert("fonts".into(), serde_json::to_value(&project.fonts)?);
    document.insert(
        "timelines".into(),
        serde_json::to_value(&project.timelines)?,
    );
    document.insert("activeTimelineId".into(), json!(project.active_timeline_id));
    // Whatever a newer or a different build put at the top level, back
    // where it was; never over a field this writer owns.
    for (key, value) in &project.extra {
        document.entry(key.clone()).or_insert_with(|| value.clone());
    }
    Ok(Value::Object(document))
}

/// The first place in `project` a non-finite number lives, named so a
/// refused save says where to look: a clip of *any* timeline - the
/// document carries them all, not only the active one's - or a media
/// item in the bin, whose duration or frame rate is written too.
/// `None` is a project whose every number can be written.
///
/// The command layer holds what it is given to
/// [`Clip::has_non_finite`]'s line, so a number here means a path that
/// wrote the model directly: a hand-edited document that was read and
/// settled with the guard missing, a different build, or a test. All
/// three are better said in words at save time than saved as null.
fn non_finite_in(project: &Project) -> Option<String> {
    for timeline in &project.timelines {
        for clip in &timeline.clips {
            if clip.has_non_finite() {
                let name = if clip.name.is_empty() {
                    "an unnamed clip".to_owned()
                } else {
                    clip.name.clone()
                };
                return Some(format!("the clip '{name}' on '{}'", timeline.name));
            }
        }
    }
    for item in &project.media {
        let bad = |value: Option<f64>| value.is_some_and(|value| !value.is_finite());
        if bad(item.duration) || bad(item.frame_rate) {
            return Some(format!("the bin item '{}'", item.name));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn settings() -> DocumentSettings {
        DocumentSettings {
            name: "Test".to_owned(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
        }
    }

    /// One timeline holding one clip, with room to set the clip's numbers
    /// by hand: the command layer would refuse a non-finite one at the
    /// door, so the refusal this tests for has to be reached the way a
    /// hand-edited file or a different build reaches it - straight into
    /// the model.
    fn project_with(clip: Clip) -> Project {
        let mut project = Project::with_video(VideoSettings::default());
        project.timelines = vec![Arc::new(Timeline {
            id: "TL1".to_owned(),
            name: "Timeline 1".to_owned(),
            video: VideoSettings::default(),
            background: Default::default(),
            linkage: true,
            markers: Vec::new(),
            // A lane with a real id, or `from_document`'s settle step
            // drops it, then the timeline for having none, and the
            // read-back below has nothing to read.
            tracks: vec![crate::model::Track {
                id: "T1".to_owned(),
                ..crate::model::Track::default()
            }],
            clips: vec![Arc::new(clip)],
            extra: Map::new(),
        })];
        project
    }

    #[test]
    fn infinity_in_a_clip_refuses_the_save_in_words() {
        let clip = Clip {
            name: "the bad one".to_owned(),
            start: f64::INFINITY,
            ..Clip::default()
        };
        let project = project_with(clip);
        let error = to_document(&settings(), &project).expect_err("refused");
        let said = error.to_string();
        assert!(said.contains("the bad one"), "{said}");
        assert!(said.contains("cannot be written"), "{said}");
    }

    #[test]
    fn nan_in_the_bin_refuses_the_save_too() {
        let mut project = project_with(Clip::default());
        project.media.push(MediaItem {
            id: "m1".to_owned(),
            path: "/a/probe.mp4".to_owned(),
            name: "a probe that went wrong".to_owned(),
            duration: Some(f64::NAN),
            kind: crate::model::MediaKind::Video,
            width: None,
            height: None,
            frame_rate: None,
            frame_rate_fraction: None,
            video_codec: None,
            audio_codec: None,
            has_audio: false,
            audio_tracks: Vec::new(),
            placeholder: false,
            color_range: None,
            color_space: Default::default(),
            origin: None,
            stock: None,
            extra: Map::new(),
        });
        let error = to_document(&settings(), &project).expect_err("refused");
        let said = error.to_string();
        assert!(said.contains("a probe that went wrong"), "{said}");
    }

    #[test]
    fn a_clip_of_a_timeline_behind_the_active_one_is_walked() {
        // The document carries every timeline, so the walk owes the
        // inactive ones the same refusal - a number saved from a tab the
        // person is not looking at still takes the project down.
        let clip = Clip {
            name: "on the other tab".to_owned(),
            fade_in: f64::NEG_INFINITY,
            ..Clip::default()
        };
        let mut project = project_with(Clip::default());
        project.timelines.push(Arc::new(Timeline {
            id: "TL2".to_owned(),
            name: "Timeline 2".to_owned(),
            video: VideoSettings::default(),
            background: Default::default(),
            linkage: true,
            markers: Vec::new(),
            tracks: Vec::new(),
            clips: vec![Arc::new(clip)],
            extra: Map::new(),
        }));
        let error = to_document(&settings(), &project).expect_err("refused");
        assert!(error.to_string().contains("on the other tab"));
    }

    #[test]
    fn a_finite_project_writes_as_it_always_did() {
        let clip = Clip {
            name: "a good one".to_owned(),
            start: 12.5,
            duration: 4.0,
            ..Clip::default()
        };
        let document = to_document(&settings(), &project_with(clip)).expect("writes");
        // The written numbers are numbers, and the document reads back.
        assert_eq!(document["clips"][0]["start"], json!(12.5));
        assert!(crate::from_document(&document).is_some());
    }

    /// Every numeric surface a clip can carry, each planted with one NaN
    /// and each expected to refuse the save. `Clip::has_non_finite` is
    /// the line the whole save path stands on, because a surface missing
    /// from the walker is a surface that saves as null and never opens
    /// again; the coverage itself is held here, surface by surface,
    /// rather than trusted. `VideoSettings` needs no row of its own: its
    /// frame and rate are integers, which cannot be NaN, and the bin's
    /// own two floats are covered above.
    #[test]
    fn every_numeric_surface_of_a_clip_refuses_the_save() {
        use crate::model::{
            AppliedFilter, Background, BrushTool, ClipKey, ClipMask, Crop, Cutout, KeyEase,
            KeyProperty, ParamKey, ShapeStyle, Stabilize, Stroke, Transition,
        };
        use std::collections::BTreeMap;

        // The brush strokes a cutout carries, in the model's own words.
        let stroke = |size: f64, points: Vec<[f64; 2]>, at: Option<f64>| Stroke {
            tool: BrushTool::Brush,
            size,
            points,
            at,
        };
        // A transition with its duration and params to hand.
        let transition = |duration: f64, params: BTreeMap<String, f64>| Transition {
            id: "wipe".to_owned(),
            duration,
            params,
        };
        // One filter in a clip's chain, with params and keys to hand.
        let filter =
            |params: BTreeMap<String, f64>, keys: BTreeMap<String, Vec<ParamKey>>| AppliedFilter {
                id: "blur".to_owned(),
                params,
                enabled: true,
                keys,
            };
        // One key of a filter's parameter.
        let param_key = |value: f64, ease: KeyEase| ParamKey {
            at: 0.5,
            value,
            ease,
        };

        // One bad clip per surface: the surface's own field set to NaN,
        // everything else at its default, so a refusal can only be the
        // walker naming that surface.
        let cases: Vec<(&str, Clip)> = vec![
            (
                "the mask's feather",
                Clip {
                    mask: Some(ClipMask {
                        feather: f64::NAN,
                        ..ClipMask::default()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "the crop",
                Clip {
                    crop: Some(Crop {
                        left: f64::NAN,
                        ..Crop::default()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "a stroke's size",
                Clip {
                    cutout: Some(Cutout {
                        strokes: vec![stroke(f64::NAN, Vec::new(), None)],
                        ..Cutout::auto()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "a stroke's point",
                Clip {
                    cutout: Some(Cutout {
                        strokes: vec![stroke(8.0, vec![[0.0, f64::NAN]], None)],
                        ..Cutout::auto()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "a stroke's time",
                Clip {
                    cutout: Some(Cutout {
                        strokes: vec![stroke(8.0, Vec::new(), Some(f64::NAN))],
                        ..Cutout::auto()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "the cutout's feather",
                Clip {
                    cutout: Some(Cutout {
                        feather: f64::NAN,
                        ..Cutout::auto()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "the transition's duration",
                Clip {
                    transition_in: Some(transition(f64::NAN, BTreeMap::new())),
                    ..Clip::default()
                },
            ),
            (
                "the transition's params",
                Clip {
                    transition_in: Some(transition(
                        0.5,
                        BTreeMap::from([("amount".to_owned(), f64::NAN)]),
                    )),
                    ..Clip::default()
                },
            ),
            (
                "the shape's size",
                Clip {
                    shape: Some(ShapeStyle {
                        size: f64::NAN,
                        ..ShapeStyle::default()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "the shape's stroke",
                Clip {
                    shape: Some(ShapeStyle {
                        stroke_width: f64::NAN,
                        ..ShapeStyle::default()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "the stabilize",
                Clip {
                    stabilize: Some(Stabilize {
                        smoothness: f64::NAN,
                        ..Stabilize::default()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "a filter's params",
                Clip {
                    filters: vec![filter(
                        BTreeMap::from([("amount".to_owned(), f64::NAN)]),
                        BTreeMap::new(),
                    )],
                    ..Clip::default()
                },
            ),
            (
                "a filter key's value",
                Clip {
                    filters: vec![filter(
                        BTreeMap::new(),
                        BTreeMap::from([(
                            "amount".to_owned(),
                            vec![param_key(f64::NAN, KeyEase::default())],
                        )]),
                    )],
                    ..Clip::default()
                },
            ),
            (
                "a filter key's ease",
                Clip {
                    filters: vec![filter(
                        BTreeMap::new(),
                        BTreeMap::from([(
                            "amount".to_owned(),
                            vec![param_key(1.0, KeyEase([0.0, f64::NAN, 1.0, 1.0]))],
                        )]),
                    )],
                    ..Clip::default()
                },
            ),
            (
                "a clip key",
                Clip {
                    keys: vec![ClipKey {
                        property: KeyProperty::Scale,
                        at: 0.5,
                        value: f64::NAN,
                        ease: KeyEase::default(),
                    }],
                    ..Clip::default()
                },
            ),
            (
                "a clip key's ease",
                Clip {
                    keys: vec![ClipKey {
                        property: KeyProperty::Scale,
                        at: 0.5,
                        value: 1.0,
                        ease: KeyEase([f64::NAN, 0.0, 1.0, 1.0]),
                    }],
                    ..Clip::default()
                },
            ),
            (
                "the speed curve's slope",
                Clip {
                    speed_curve: Some(vec![crate::model::SpeedPoint {
                        at: 0.5,
                        speed: 1.0,
                        slope: Some(f64::NAN),
                    }]),
                    ..Clip::default()
                },
            ),
            (
                "the text style",
                Clip {
                    text: Some(crate::model::TextStyle {
                        font_size: f64::NAN,
                        ..crate::model::TextStyle::default()
                    }),
                    ..Clip::default()
                },
            ),
            (
                "the background's blur",
                Clip {
                    background: Some(Background::Blur { amount: f64::NAN }),
                    ..Clip::default()
                },
            ),
        ];
        assert_eq!(
            cases.len(),
            19,
            "one row per surface, added to as fields are"
        );
        for (surface, clip) in cases {
            let project = project_with(clip);
            let error = match to_document(&settings(), &project) {
                Ok(_) => panic!("{surface}: saved, and would have written null"),
                Err(error) => error,
            };
            let said = error.to_string();
            assert!(said.contains("cannot be written"), "{surface}: {said}");
        }
    }
}
