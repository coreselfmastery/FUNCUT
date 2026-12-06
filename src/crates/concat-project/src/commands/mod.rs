// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Every edit operation, as data.
//!
//! A [`Command`] is what the window sends; [`apply`] is the one place its
//! meaning lives. The clamps and tolerances documented on each variant are
//! the contract the window's gesture echo mirrors and tests against.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::model::{
    AppliedFilter, AudioTrack, Background, Clip, ClipKind, ClipMask, ColorRange, ColorSpace, Crop,
    CustomFont, Cutout, CutoutMode, Enhanced, Framing, KeyEase, KeyProperty, Marker, MediaItem,
    MediaKind, MediaOrigin, MotionClip, Project, RunStyle, ShapeStyle, SpeedPoint, Stabilize,
    StockSource, Stroke, TextStyle, Timeline, Track, Transition, VideoSettings,
};

mod audio;
mod clips;
pub use clips::{
    PlayheadSide, consolidation_clips, delete_to_playhead, roll_trim, slide_clip, slip_clip,
    trim_clips, why_not_merge,
};
mod companions;
mod media;
mod properties;
mod timelines;
mod tracks;

/// Fallback length for media whose container reports no duration.
const UNKNOWN_DURATION: f64 = 5.0;
/// How long a still lasts when first placed. Editorial default, not a fact.
const DEFAULT_IMAGE_DURATION: f64 = 5.0;
/// How long a title lasts when first placed.
const DEFAULT_TEXT_DURATION: f64 = 4.0;
/// How long a layer covers when first placed. Editorial default, not a fact.
const DEFAULT_LAYER_DURATION: f64 = 5.0;
/// Default hold for a freeze frame when the caller omits duration.
const DEFAULT_FREEZE_DURATION: f64 = 1.0;
/// How far a title's placement may sit from the centre of the frame, as a
/// frame-height fraction. The renderer moves a title's whole block by this
/// fraction of the frame height from the middle, so past half a frame the
/// block has no ink left inside the frame and shows nothing - silently, in
/// preview and export alike. 0.4 is the ceiling of the placement band the
/// director prompts document (0.30-0.40): a one-line title at the
/// recommended sizes (font 0.04-0.06) stays wholly inside the frame there,
/// and even the largest recommended two-line block keeps its anchor on
/// screen. Keyframes and [`Command::SetClipTransform`] are not held to it:
/// a title that flies in from off-frame is an animation, not a placement.
pub const MAX_TITLE_PLACEMENT: f64 = 0.4;
pub(crate) use crate::model::ranges::{
    MAX_OFFSET, MAX_SCALE, MAX_SPEED, MAX_STRETCH, MAX_TIME, MIN_CLIP_DURATION, MIN_SCALE,
    MIN_SPEED, MIN_STRETCH, wrap_rotation,
};

/// Every start an edit takes, held to the same line the document reader
/// holds a hand-edited file to: not negative, not past the hundred hours
/// of MAX_TIME. A start past it was finite and therefore passed
/// has_non_finite, and its frame number overflowed the export's arithmetic.
pub(super) fn within_timeline(start: f64) -> f64 {
    start.clamp(0.0, MAX_TIME)
}

/// Which end of a clip a trim drags. The two are not symmetric: see
/// [`Command::TrimClip`].
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrimEdge {
    /// The head. Trimming here moves the in-point with the edge, so the
    /// remaining frames stay where they were on the timeline.
    Start,
    /// The tail. Trimming here only lengthens or shortens the clip.
    End,
}

/// Which per-track toggle a [`Command::SetTrackFlag`] flips.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackFlag {
    /// [`Track::visible`]: whether the track's video reaches the composite.
    Visible,
    /// [`Track::muted`]: whether the track's audio is silenced.
    Muted,
}

/// Where one clip is going, in a multi-clip move.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipMove {
    /// The clip to move. An unknown id is skipped, not an error - the rest
    /// of the batch of moves still lands.
    pub clip_id: String,
    /// New timeline position in seconds, floored at 0.
    pub start: f64,
    /// Destination track. An unknown id moves the clip in time but leaves it
    /// on its current track.
    pub track_id: String,
}

/// A partial update to one clip. Every field optional; `transition_in` and
/// `text` are double-optional so "clear it" and "leave it alone" stay
/// distinct on the wire (absent = untouched, null = cleared).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipPatch {
    /// New display name, taken verbatim. A later `text` patch overwrites it
    /// with the title's first line.
    pub name: Option<String>,
    /// New gain; floored at 0, deliberately not capped at 1 - boosting quiet
    /// footage is legitimate.
    pub volume: Option<f64>,
    /// New fade-in length in seconds, floored at 0.
    pub fade_in: Option<f64>,
    /// New fade-out length in seconds, floored at 0.
    pub fade_out: Option<f64>,
    /// New opacity, clamped into 0..=1.
    pub opacity: Option<f64>,
    /// New pitch-preservation setting, taken as sent.
    pub preserve_pitch: Option<bool>,
    /// Whether the clip's own sound is silenced: true mutes it, false lets
    /// it play again. A detach sets this on the video it took the sound
    /// from, so this is also how a video whose detached sound was later
    /// deleted gets its voice back.
    #[serde(default)]
    pub muted: Option<bool>,
    /// Mirror left to right.
    #[serde(default)]
    pub flip_h: Option<bool>,
    /// Mirror top to bottom.
    #[serde(default)]
    pub flip_v: Option<bool>,
    /// The blend mode's name; empty is normal.
    #[serde(default)]
    pub blend: Option<String>,
    /// The crop, same three-way wire semantics as `transition_in`: absent
    /// leaves it alone, null takes it off, a value replaces it.
    #[serde(
        default,
        with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Option<Crop>"))]
    pub crop: Option<Option<Crop>>,
    /// The mask, same three-way wire semantics as `crop`: absent leaves it
    /// alone, null takes it off, a value replaces it, tidied on the way in.
    /// Its keys are the clip's own (`setClipKey` with `maskX` and on), and
    /// stay when it is taken off, for a mask put back on to ride again.
    #[serde(
        default,
        with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Option<ClipMask>"))]
    pub mask: Option<Option<ClipMask>>,
    /// Wholesale replacement of the audio filter chain - the UI sends the
    /// full list, not a diff.
    pub filters: Option<Vec<AppliedFilter>>,
    /// Wholesale replacement of the video effect chain, like `filters`.
    pub video_effects: Option<Vec<AppliedFilter>>,
    /// The transition on the cut into the clip: absent leaves it alone,
    /// null clears it, a value replaces it.
    #[serde(
        default,
        with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Option<Transition>"))]
    pub transition_in: Option<Option<Transition>>,
    /// The title styling, same three-way wire semantics as `transition_in`.
    /// Setting a style also renames the clip after its first line.
    #[serde(
        default,
        with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Option<TextStyle>"))]
    pub text: Option<Option<TextStyle>>,
    /// Which of the media's audio streams the clip plays, by stream index:
    /// absent leaves it alone, null goes back to the file's first, a value
    /// names one. See `Clip::audio_stream`.
    #[serde(
        default,
        with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Option<u32>"))]
    pub audio_stream: Option<Option<u32>>,
    /// The clip's own background over the timeline's: absent leaves it
    /// alone, null goes back to following the timeline's, a value - black
    /// included - is the clip's own. See `Clip::background`.
    #[serde(
        default,
        with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Option<Background>"))]
    pub background: Option<Option<Background>>,
    /// Re-points a motion clip at another comp: the document the motion
    /// tools baked, its cache key and the engine that drew it, exactly as
    /// `addMotionClip` names them. Absent leaves the clip's comp alone; a
    /// value replaces it - the replace hand a chat that wants to change
    /// one card's animation needs, so the card's place on the timeline,
    /// its trim and its keyframes all survive the swap. Only a motion
    /// clip takes it; any other kind ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<MotionClip>,
}

/// Whether a motion clip names a safe comp id and the 16-digit bake key
/// written by `motion_bake`. Comp ids are path components, never paths.
fn valid_motion_reference(comp: &str, hash: &str, engine: &str) -> bool {
    let comp = comp.trim();
    let hash = hash.trim();
    !comp.is_empty()
        && !matches!(comp, "." | "..")
        && comp.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
        && hash.len() == 16
        && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        && matches!(engine, "geneva" | "native" | "lottie" | "chromium")
}

/// `Option<Option<T>>` over JSON: absent → None, null → Some(None).
mod double_option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(
        value: &Option<Option<T>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(inner) => inner.serialize(serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Option::<T>::deserialize(deserializer).map(Some)
    }
}

/// A media item as probed by the host, before the model mints its id.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewMedia {
    /// Absolute path on disk. Adding a path already in the bin is a no-op,
    /// so re-imports cannot duplicate media.
    pub path: String,
    /// Display name for the bin, normally the file's basename.
    pub name: String,
    /// Seconds, or None when the container did not report one - clips of
    /// such media get a five-second fallback length.
    pub duration: Option<f64>,
    /// What the host's probe decided the file is.
    pub kind: MediaKind,
    /// Pixel width, when the probe found one.
    pub width: Option<u32>,
    /// Pixel height, same terms as `width`.
    pub height: Option<u32>,
    /// Frames per second as a decimal, for display.
    pub frame_rate: Option<f64>,
    /// The exact rate fraction the engine works in, e.g. "30000/1001".
    pub frame_rate_fraction: Option<String>,
    /// Codec name as probed, e.g. "h264". Informational.
    pub video_codec: Option<String>,
    /// Codec of the embedded audio, when there is any.
    pub audio_codec: Option<String>,
    /// Whether the file carries an audio stream.
    pub has_audio: bool,
    /// Every audio stream, in file order; see `MediaItem::audio_tracks`.
    /// Defaulted so a caller from before the list can still add media.
    #[serde(default)]
    pub audio_tracks: Vec<AudioTrack>,
    /// What made the file, when the editor did; see `MediaItem::origin`.
    /// Defaulted so an import, and a caller from before origins, says
    /// nothing.
    #[serde(default)]
    pub origin: Option<MediaOrigin>,
    /// What the probe found the picture recorded in; see
    /// `MediaItem::color_space`. Defaulted, for a caller from before it,
    /// to SDR.
    #[serde(default)]
    pub color_space: ColorSpace,
    /// Where the file came from when the editor fetched it from a live
    /// stock shelf; see `MediaItem::stock`. Defaulted, for a local import
    /// and for a caller from before it.
    #[serde(default)]
    pub stock: Option<StockSource>,
}

/// Every edit, as the window sends it: a tagged `op` plus camelCase
/// fields. [`apply`] is the single place each variant's meaning lives; the
/// notes here state the contract - clamps, tolerances, what gets minted -
/// so a caller need not read `apply` to know what a command will do.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
// A clip patch carries a whole text style, which is the largest variant by
// a couple of hundred bytes. Commands are made one at a time and kept only
// in the undo history, where a few hundred bytes each is nothing; boxing
// the patch would cost every caller for a saving nobody would measure.
#[allow(clippy::large_enum_variant)]
pub enum Command {
    /// Imports a file into the bin, minting an "m" id. A path already
    /// present is a tolerated no-op that mints nothing.
    AddMedia {
        /// The probed file, as described by the host.
        item: NewMedia,
    },
    /// Removes a bin item and every clip referencing it, on *all* timelines
    /// - a clip whose media is gone would linger as a dead reference.
    RemoveMedia {
        /// The bin item to remove. An unknown id is a no-op.
        media_id: String,
    },
    /// Marks a bin item as a template slot (or back to ordinary media),
    /// which is what [`Command::FillSlot`] requires of its target.
    SetMediaPlaceholder {
        /// The bin item to mark. An unknown id is a no-op.
        media_id: String,
        /// True to make it a slot, false to make it ordinary media again.
        placeholder: bool,
    },
    /// Swaps the user's file into a template slot in place. The slot keeps
    /// its id so clips keep working; start, duration and speed stay the
    /// template's, while the in-point resets and each clip's kind and name
    /// follow the new file, across all timelines. Errs if the id is unknown
    /// or the item is not a placeholder.
    FillSlot {
        /// The slot being filled - must have `placeholder` set.
        media_id: String,
        /// The user's file that takes the slot's place.
        item: NewMedia,
    },
    /// Several commands as one atomic edit: applied to a staged copy and
    /// committed only if every one succeeds, then recorded as a single undo
    /// step. The outcome carries the last id minted inside.
    Batch {
        /// The commands, applied in order. Nesting is legal.
        commands: Vec<Command>,
    },
    /// Places a clip of `media_id` on a named track, minting a "c" id.
    /// Duration comes from the media (five seconds for a still or unknown
    /// length); errs if the media or track no longer exists.
    AddClip {
        /// The bin item to cut from.
        media_id: String,
        /// The lane to place it on.
        track_id: String,
        /// Timeline position in seconds, floored at 0.
        start: f64,
        /// When true and the drop would overlap something on this track,
        /// every clip at or after `start` is shifted right by the new
        /// clip's duration, so the drop lands without covering anything.
        /// False for programmatic adds, true for a drop from the bin.
        #[serde(default)]
        ripple: bool,
    },
    /// [`Command::AddClip`] without naming a lane: the lowest track with
    /// nothing in the clip's span, the bottom track rather than a refusal.
    /// With `above`, the titles' walk instead - the first free lane over
    /// the highest occupied one, a new one at the top - which is what
    /// anything meant to sit over the picture wants.
    AddClipAtFirstFree {
        /// The bin item to cut from.
        media_id: String,
        /// Timeline position in seconds, floored at 0.
        start: f64,
        /// Over the picture rather than under it; see the variant's own
        /// words.
        #[serde(default)]
        above: bool,
    },
    /// Several bin items one after another on one lane, as one step: what
    /// a selection of cards dragged from the bin, or added at the playhead,
    /// lands as. Each clip starts where the one before it ends. Naming a
    /// lane puts the run there, each clip placed as [`Command::AddClip`]
    /// places one with the same `ripple`; without one, the run goes on the
    /// lowest lane free for its whole length, a new one when none is.
    AddClipsInSequence {
        /// The bin items, in the order they are laid down.
        media_ids: Vec<String>,
        /// The lane, or None for the lowest one free for the whole run.
        #[serde(default)]
        track_id: Option<String>,
        /// Where the first clip starts, in seconds, floored at 0.
        start: f64,
        /// On a named lane, make room as a drop does rather than take the
        /// nearest gap.
        #[serde(default)]
        ripple: bool,
    },
    /// Places a title: a clip with no media behind it, named after the
    /// text's first line, minting a "c" id.
    AddTextClip {
        /// The lane to place it on. None picks the first free track like
        /// [`Command::AddClipAtFirstFree`]; naming a vanished track errs.
        track_id: Option<String>,
        /// When `track_id` is None and this is true, the clip lands on the
        /// first free lane *above* the highest one occupied over its span,
        /// minting a new lane at the top when every one above is taken.
        /// What the editor sets for a caption and for a title alike, so
        /// words sit over the video rather than under it; false keeps the
        /// bottom-first walk of [`Command::AddClipAtFirstFree`]. Ignored
        /// when `track_id` names a track.
        #[serde(default)]
        above: bool,
        /// Timeline position in seconds, floored at 0.
        start: f64,
        /// The words and their look. None means [`TextStyle::default`].
        style: Option<TextStyle>,
        /// Seconds on the timeline; the editorial default when absent. Here
        /// so a caption run can land as one batch instead of add-then-trim
        /// per clip - a batch cannot trim a clip whose id it cannot know yet.
        #[serde(default)]
        duration: Option<f64>,
        /// Vertical placement as a frame-height fraction from the centre,
        /// positive down, held to the title-safe band; 0.35 is the
        /// lower third.
        #[serde(default)]
        offset_y: Option<f64>,
    },
    /// Places a shape: a clip with no media behind it that draws one
    /// figure over the picture, minting a "c" id. Lands the way a title
    /// does - above the picture - since a shape is drawn over it.
    AddShapeClip {
        /// The lane to place it on; None picks a lane as `above` says, as
        /// [`Command::AddTextClip`] does.
        track_id: Option<String>,
        /// See [`Command::AddTextClip::above`].
        #[serde(default)]
        above: bool,
        /// Timeline position in seconds, floored at 0.
        start: f64,
        /// The figure and its paint. None means [`ShapeStyle::default`].
        style: Option<ShapeStyle>,
        /// Seconds on the timeline; the editorial default when absent.
        #[serde(default)]
        duration: Option<f64>,
        /// What the lane calls it: the figure's name in the interface's
        /// language, which the document cannot know.
        name: String,
    },
    /// Add a motion clip.
    AddMotionClip {
        /// Timeline seconds.
        start: f64,
        /// Comp id.
        comp: String,
        /// Bake key: 16 hex digits.
        hash: String,
        /// The engine the bake was drawn on, as `motion_bake`'s reply
        /// says: `chromium`, `native` or `lottie` (`geneva` is the
        /// historical spelling of `chromium` and still opens). Absent
        /// keeps `chromium`, the engine a comp is authored for - the
        /// document records the truth when the caller knows it, and
        /// stays compatible when it predates the field.
        #[serde(default)]
        engine: Option<String>,
        /// The clip's length on the timeline, in seconds. Absent keeps the
        /// editorial default; a comp that knows its own duration passes it
        /// so the card is not cut off or left holding a dead frame.
        #[serde(default)]
        duration: Option<f64>,
    },
    /// Places a layer: a look or an effect over a span of the timeline that
    /// treats everything beneath it. No media; the chain starts as the one
    /// package named, at its defaults, and the clip's opacity is how hard it
    /// is applied.
    AddLayerClip {
        /// The lane to place it on. None picks the first free lane *above*
        /// the highest one occupied over its span, minting one at the top
        /// when every lane above is taken: a layer treats what is beneath
        /// it, so one under the picture would treat nothing.
        track_id: Option<String>,
        /// Timeline position in seconds, floored at 0.
        start: f64,
        /// Seconds on the timeline; the editorial default when absent.
        #[serde(default)]
        duration: Option<f64>,
        /// The package the layer applies, e.g. "concat.warm".
        effect_id: String,
        /// What the lane calls it.
        name: String,
    },
    /// Gives a clip a speed curve, or takes it away. The source covered is
    /// held constant, as a speed change does, so the clip's timeline length
    /// follows the curve's mean; `speed` is kept at that mean.
    SetClipSpeedCurve {
        /// The clip to retime.
        clip_id: String,
        /// The curve, or None for a constant rate at the current mean.
        curve: Option<Vec<SpeedPoint>>,
        /// When true - the magnetic timeline - the clips after it on its
        /// lane move by however far its end moved, either way, so a clip
        /// sped up closes up behind it as a magnetic trim does. False
        /// leaves the gap; later clips then only move out of the way of a
        /// clip that grew over them.
        #[serde(default)]
        ripple: bool,
    },
    /// Gives a clip everything another has but its place: its look and
    /// sound, keys, effects, crop, mask, cutout, stabilizing, background
    /// and enhancement - the whole clip, so a field added to [`Clip`] is
    /// carried without a list here to remember it in. The clip keeps its
    /// own id, lane, start, length, media, kind, in-point and speed, which
    /// say where it is and what it plays, and its own transition in and
    /// link to the picture its sound came off, which belong to its
    /// neighbours. What a copy, a paste and a duplicate end with.
    ///
    /// The window's alone: a whole clip from outside would be a way round
    /// every check the other commands make, so it never crosses the API.
    #[serde(skip)]
    MatchClip {
        /// The clip that takes everything on.
        clip_id: String,
        /// The clip it is made like.
        like: Box<Clip>,
    },
    /// Puts a key on one property at one point of a clip, replacing
    /// whichever key on that property was already within a hair of it.
    ///
    /// The value is the property's own - the number the inspector shows -
    /// not the relative factor the engine plays; see `model::ClipKey`.
    SetClipKey {
        /// The clip.
        clip_id: String,
        /// Which property is being keyed.
        property: KeyProperty,
        /// Where in the clip, `0..=1`.
        at: f64,
        /// The value there.
        value: f64,
        /// How the key is approached from the one before it.
        #[serde(default)]
        ease: KeyEase,
    },
    /// Takes the key at `at` off one property, if there is one there. The
    /// other half of the diamond: a filled diamond clicked is this.
    ClearClipKey {
        /// The clip.
        clip_id: String,
        /// Which property.
        property: KeyProperty,
        /// Where in the clip the key to remove sits, `0..=1`.
        at: f64,
    },
    /// Takes every key off one property, returning it to its constant.
    ClearClipKeys {
        /// The clip.
        clip_id: String,
        /// Which property.
        property: KeyProperty,
    },
    /// Puts a key on one parameter of one link of a clip's picture chain,
    /// replacing whichever key on it was already within a hair of `at`.
    /// The value is the parameter's own; the package's range is the
    /// caller's to keep, the model not knowing it.
    SetEffectKey {
        /// The clip.
        clip_id: String,
        /// Which link, as an index into `video_effects`. Out of range is a
        /// no-op.
        entry: usize,
        /// The parameter's manifest key.
        key: String,
        /// Where in the clip, `0..=1`.
        at: f64,
        /// The value there.
        value: f64,
        /// How the key is approached from the one before it.
        #[serde(default)]
        ease: KeyEase,
    },
    /// Takes the key at `at` off one parameter of one link, if there is one.
    ClearEffectKey {
        /// The clip.
        clip_id: String,
        /// Which link, as an index into `video_effects`.
        entry: usize,
        /// The parameter's manifest key.
        key: String,
        /// Where in the clip the key to remove sits, `0..=1`.
        at: f64,
    },
    /// Takes every key off one parameter of one link, returning it to the
    /// value it holds.
    ClearEffectKeys {
        /// The clip.
        clip_id: String,
        /// Which link, as an index into `video_effects`.
        entry: usize,
        /// The parameter's manifest key.
        key: String,
    },
    /// Sets or clears a picture's cutout: the mask that takes its
    /// background away. Tidied on the way in; see [`Cutout::tidy`].
    SetClipCutout {
        /// The clip. An unknown id is a no-op.
        clip_id: String,
        /// The cutout, or None to take it off.
        cutout: Option<Cutout>,
    },
    /// Turns a picture's stabilization on, sets its settings, or takes it
    /// off. Tidied on the way in; see [`Stabilize::tidy`]. The camera's
    /// movement is measured by the host the first time a clip of the
    /// media asks for it; until then the clip shows as shot.
    SetClipStabilize {
        /// The clip. An unknown id is a no-op.
        clip_id: String,
        /// The settings, or None to take stabilization off.
        stabilize: Option<Stabilize>,
    },
    /// Paints one stroke onto a clip's cutout. A clip with no cutout gets a
    /// custom one; an automatic cutout becomes custom, since a stroke is a
    /// correction to it. A stroke with no points is a no-op.
    AddCutoutStroke {
        /// The clip. An unknown id is a no-op.
        clip_id: String,
        /// The stroke, in source fractions.
        stroke: Stroke,
    },
    /// Repositions any number of clips in one edit - one undo step for a
    /// whole multi-selection drag. Unknown clips and tracks are tolerated
    /// per [`ClipMove`].
    MoveClips {
        /// Where each clip is going.
        moves: Vec<ClipMove>,
    },
    /// Drags one edge of a clip. A head trim moves the in-point with the
    /// edge (scaled by speed) so the remaining pixels do not slide; either
    /// edge stops at the sixtieth-of-a-second minimum duration. An unknown
    /// clip is a no-op.
    TrimClip {
        /// The clip to trim.
        clip_id: String,
        /// Which edge is being dragged.
        edge: TrimEdge,
        /// Signed seconds of timeline the edge moves: positive drags the
        /// head right (shortening) or the tail right (lengthening).
        delta: f64,
        /// When true the lane closes up behind the trim - the magnetic
        /// timeline. A tail trim moves every later clip on the track by
        /// the change in length. A head trim keeps the clip where it was
        /// (the in-point moves, the start does not) and moves every later
        /// clip by what was cut or restored, so the trimmed clip and the
        /// one behind it stay touching. False trims the clip alone.
        /// https://github.com/jub0t/Concat/issues/106
        #[serde(default)]
        ripple: bool,
    },
    /// Points a placed clip at a different in-point without moving it on
    /// the timeline or changing its length: the shot's first frame becomes
    /// the source second named, so an entrance can land on the movement a
    /// visual read found rather than on the clip's own zero. Clamped to the
    /// media the clip actually plays, counted at its own speed - the source
    /// the clip consumes, not its timeline span alone, so a slow clip
    /// cannot run off the end of the file and a fast one is not refused a
    /// tail the file has; a still has no source to move.
    SetClipSource {
        /// The clip to re-point.
        clip_id: String,
        /// The new in-point, in seconds, floored at 0 and at the media's end.
        source_start: f64,
    },
    /// Cuts each named clip in two at one playhead time. The head keeps the
    /// id and the transition; the tail is minted fresh and stays
    /// source-continuous. A clip the time misses (or grazes within the
    /// minimum duration) is skipped.
    SplitClips {
        /// The clips under the playhead - normally the selection.
        clip_ids: Vec<String>,
        /// The cut point, in timeline seconds.
        time: f64,
    },
    /// Cuts spans out of the middle of a clip, as pause removal does:
    /// spans are clamped into the clip, overlaps merge, and what is left
    /// is re-cut into source-continuous pieces, the first keeping the
    /// clip's id. Fades belong to the end pieces, as in a split; a piece
    /// too short to keep folds into the span beside it. With `ripple` the
    /// lane closes up behind every cut; without it the cuts leave gaps.
    /// Spans that leave nothing remove the clip; an unknown clip or spans
    /// that miss it are a no-op.
    RemoveSpans {
        /// The clip to cut.
        clip_id: String,
        /// The spans to cut, each `[from, to)` in seconds from the clip's
        /// start, in any order.
        spans: Vec<(f64, f64)>,
        /// Close the lane behind the cuts.
        #[serde(default)]
        ripple: bool,
    },
    /// Points a clip at another file - the enhanced or reversed copy of
    /// its media - adding the file to the bin first when it is not there.
    /// The clip's length, looks and name are kept, and its in-point unless
    /// `source_start` moves it: an enhanced copy stands in for the original
    /// frame for frame, a reversed one covers the span the clip showed and
    /// starts at its own zero. The bin keeps the original, since other
    /// clips may show it and undo may want it back. An unknown clip is a
    /// no-op.
    ReplaceClipMedia {
        /// The clip to re-point.
        clip_id: String,
        /// The probed copy, as described by the host.
        item: NewMedia,
        /// A new in-point in the copy, in seconds, floored at 0. Absent
        /// keeps the clip's.
        #[serde(default)]
        source_start: Option<f64>,
        /// The copy is the clip's Enhance: the clip keeps the media it
        /// showed before as the original, so Enhance can be switched off
        /// (see [`Command::SetClipEnhanced`]). Any other copy - a reversed
        /// one - ends the clip's Enhance, which was of the media now gone.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        enhanced: bool,
        /// With `enhanced`, the seconds into the original the copy starts
        /// at (see [`crate::model::Enhanced::offset`]); `source_start` is
        /// then the clip's in-point in the copy.
        #[serde(default)]
        offset: f64,
    },
    /// Shows a clip's enhanced copy, or its original again. A no-op for a
    /// clip Enhance has not made a copy for.
    SetClipEnhanced {
        /// The clip.
        clip_id: String,
        /// The copy when true, the original when false.
        on: bool,
    },
    /// A freeze frame at `time`: splits `clip_id`, inserts a still of
    /// `duration` on the same track, and ripples later clips on that track
    /// by `duration`. Video needs a probed `still` (host-extracted jpg);
    /// image clips may omit it and reuse their media. Audio and text are
    /// no-ops. `created_id` is the freeze clip.
    FreezeFrame {
        /// The picture clip under the playhead.
        clip_id: String,
        /// Timeline playhead; must fall strictly inside the clip.
        time: f64,
        /// Editorial length of the hold. Floored at [`MIN_CLIP_DURATION`];
        /// when absent or non-positive, uses [`DEFAULT_FREEZE_DURATION`].
        #[serde(default)]
        duration: Option<f64>,
        /// Probed still file. Required for video; ignored for image when
        /// reusing the existing media.
        #[serde(default)]
        still: Option<NewMedia>,
    },
    /// Rejoins split pieces into the earliest piece, which keeps its id.
    /// Errs with a user-facing sentence ([`why_not_merge`]) unless the
    /// pieces sit on one track, come from one file at one speed, touch
    /// within a microsecond, and are still in source order.
    MergeClips {
        /// The pieces to rejoin, any order.
        clip_ids: Vec<String>,
    },
    /// Replaces selected video clips with their host-rendered media, as one
    /// undoable edit. Keeps the earliest clip's id, track and timeline span;
    /// resets baked properties. The host must render only these clips first.
    ConsolidateClips {
        /// Two or more video clips on one track, in any order.
        clip_ids: Vec<String>,
        /// The completed, probed render stored in the project media folder.
        item: NewMedia,
    },
    /// Deletes clips from the active timeline. Unknown ids are ignored.
    RemoveClips {
        /// The clips to delete.
        clip_ids: Vec<String>,
        /// When true the deletion leaves no gap: on each track, every clip
        /// that starts after a removed span moves left by the length of the
        /// removed spans before it. A track the deletion never touched
        /// stays where it is, so a picture going from one lane does not
        /// pull the sound on another - the magnetic track, which is
        /// what was asked for. False leaves the hole.
        /// https://github.com/jub0t/Concat/issues/106
        #[serde(default)]
        ripple: bool,
    },
    /// Applies a [`ClipPatch`]: only the fields present change, with the
    /// clamps documented on the patch. An unknown clip is a no-op.
    UpdateClip {
        /// The clip to patch.
        clip_id: String,
        /// Which properties change, and to what.
        patch: ClipPatch,
    },
    /// Gives some of a title's words a look of their own: each field of
    /// `patch` is laid over the characters `start..end` of its words, and
    /// each it leaves out stays as it was there - the title's own look, or
    /// what an earlier run gave them. `start` and `end` count characters
    /// (Unicode scalar values), not bytes, and are clamped to the words; an
    /// empty range, an empty patch, a clip that is not a title or an
    /// unknown clip is a no-op. The title's own style is untouched, so the
    /// words left out keep following it. See `TextStyle::runs`.
    StyleTextRange {
        /// The title.
        clip_id: String,
        /// The first character to style.
        start: usize,
        /// One past the last.
        end: usize,
        /// The overrides to lay over them.
        patch: RunStyle,
    },
    /// Gives a title's words back to its own look: every run is cut out of
    /// the characters `start..end`, or out of all of them when either end
    /// is absent. Counted and clamped as in `styleTextRange`; a clip that
    /// is not a title or an unknown clip is a no-op.
    ClearTextStyles {
        /// The title.
        clip_id: String,
        /// The first character, absent for the start of the words.
        #[serde(default)]
        start: Option<usize>,
        /// One past the last, absent for the end of the words.
        #[serde(default)]
        end: Option<usize>,
    },
    /// Changes playback rate while holding the amount of source covered
    /// constant - the clip's timeline duration is what stretches, which is
    /// what makes this a speed change rather than a trim.
    SetClipSpeed {
        /// The clip to retime. An unknown id is a no-op.
        clip_id: String,
        /// The new rate, clamped into 0.0625..=16 (the engine's range).
        speed: f64,
        /// When true - the magnetic timeline - the clips after it on its
        /// lane move by however far its end moved, either way, so a clip
        /// sped up closes up behind it as a magnetic trim does. False
        /// leaves the gap; later clips then only move out of the way of a
        /// clip that grew over them.
        #[serde(default)]
        ripple: bool,
    },
    /// Adjusts the picture's placement. Each field is optional so a drag
    /// can send just the axis it moved; absent fields stay put.
    SetClipTransform {
        /// The clip to place. An unknown id is a no-op.
        clip_id: String,
        /// New scale, clamped into 0.05..=8.
        scale: Option<f64>,
        /// New horizontal offset as a frame-width fraction, clamped to ±3.
        offset_x: Option<f64>,
        /// New vertical offset as a frame-height fraction, clamped to ±3.
        offset_y: Option<f64>,
        /// New rotation in degrees, wrapped into (-180, 180] so a full drag
        /// never accumulates turns.
        rotation: Option<f64>,
        /// New width multiplier beyond the scale, clamped into 0.1..=10.
        #[serde(default)]
        stretch_x: Option<f64>,
        /// New height multiplier, on the same terms.
        #[serde(default)]
        stretch_y: Option<f64>,
    },
    /// Sizes a picture to the frame in one step: fitted whole inside it,
    /// or covering it, centred either way and unstretched (see
    /// [`crate::model::framing_scale`]; a turned picture is sized as turned).
    /// A scale or a position with keys gets a key at `at` rather than a new
    /// constant, the way every edit of a keyed property lands, so the rest
    /// of the ride is left as it was. A no-op for a clip that is not a video
    /// or a still, or whose media's size is unknown.
    FrameClip {
        /// The clip to size. An unknown id is a no-op.
        clip_id: String,
        /// Fit or fill.
        framing: Framing,
        /// Where in the clip, `0..=1`, a keyed property takes its key.
        #[serde(default)]
        at: f64,
    },
    /// Pulls a video clip's sound out into its own audio clip on a free
    /// lane (minting one if none is free), muting the video and moving its
    /// audio filters to the sound. A no-op unless the clip is an unmuted
    /// video whose media has audio and is not already detached.
    DetachAudio {
        /// The video clip to detach from.
        clip_id: String,
    },
    /// Undoes a detach: deletes the detached sound clip(s), unmutes the
    /// video and hands the sound's filters back. Accepts either the video's
    /// id or the sound's; a no-op when either side is gone.
    ReattachAudio {
        /// The video clip - or its detached sound.
        clip_id: String,
    },
    /// Links clips so they travel as one: a video and the sound detached
    /// out of it, back together after [#265] made the detach a clean
    /// separation. A linked pair moves as one ([`Command::MoveClips`], by
    /// the window's selection) and trims as one - a trim of one side trims
    /// the pair, on each side's own lane, until [`Command::UnlinkClips`]
    /// takes them apart. Fewer than two clips that exist is a no-op.
    /// Mints an "l" id the pair shares. J/L-cut vocabulary (Phase 6; audit
    /// Deep Dive 4, sketch 5).
    ///
    /// [#265]: https://github.com/jub0t/Concat/pull/265
    LinkClips {
        /// The clips to link. Unknown ids are skipped.
        clip_ids: Vec<String>,
    },
    /// Takes the link off clips. Unlinking some of a pair leaves the rest
    /// linked while any two remain; a link left holding one clip is no
    /// link, and is cleared too. Unknown ids are a no-op.
    UnlinkClips {
        /// The clips to unlink.
        clip_ids: Vec<String>,
    },
    /// Groups the named clips so they travel as one: a press on any of them
    /// selects the group (the window grows its selection through it, see
    /// [`Timeline::expanded_selection`]) and a drag moves the group as one
    /// shape ([`Command::MoveClips`]). Mints the next group number the
    /// timeline's own groups have not used. Fewer than two clips that
    /// exist is a no-op; a clip joining a new group leaves its old one
    /// whole (Phase 6; audit Deep Dive 4, sketch 6).
    GroupClips {
        /// The clips to group. Unknown ids are skipped.
        clip_ids: Vec<String>,
    },
    /// Takes the named clips out of their group. The rest keep what they
    /// still share; a group left holding one clip is no group, and is
    /// cleared too. Unknown ids are a no-op.
    UngroupClips {
        /// The clips to take out of their group.
        clip_ids: Vec<String>,
    },
    /// Adds a lane, minting a "t" id: on top of the stack, or with
    /// `bottom` under every other lane. Absent is the top, which is what
    /// the command did before it could do anything else.
    AddTrack {
        /// Under every other lane rather than on top of them.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bottom: bool,
    },
    /// Deletes a lane and every clip on it. Errs at the floor of one track.
    RemoveTrack {
        /// The lane to delete.
        track_id: String,
    },
    /// Flips one of a track's two toggles. An unknown id is a no-op.
    SetTrackFlag {
        /// The lane to change.
        track_id: String,
        /// Which toggle: visibility or mute.
        flag: TrackFlag,
        /// The new setting.
        value: bool,
    },
    /// Moves a lane to a new place in the stack - the reorder the document
    /// could never do, the only way to move one having been moving its
    /// clips one by one (Phase 6; audit Deep Dive 4, sketch 7). Clips stay
    /// on their lane: they move with it. Only where each lane sits in the
    /// stack changes, which is the order the lanes composite in - so this
    /// is an edit, recorded and undone as one, not the view order a
    /// [`Command::MoveTimeline`] tab is. An unknown id is a no-op.
    MoveTrack {
        /// The lane to move.
        track_id: String,
        /// Where it lands in the stack, 0-based, counted with the lane
        /// already removed from its old slot, as [`Command::MoveTimeline`]
        /// counts its tabs. 0 is the bottom of the stack - under every
        /// other lane - and clamped to the top, where the last track is
        /// the lane drawn on top (see [`Command::AddTrack`]).
        index: usize,
    },
    /// Adds a fresh timeline - four new lanes, "Timeline N" after the
    /// highest in use - and makes it active. Mints a "tl" id.
    AddTimeline,
    /// Deletes a timeline, moving the active tab to a neighbour if it was
    /// this one. Errs at the floor of one timeline.
    RemoveTimeline {
        /// The timeline to delete. An unknown id is a no-op.
        timeline_id: String,
    },
    /// Sets a timeline's output frame and rate. A term no frame could have,
    /// such as a zero dimension or a zero rate, is refused as a no-op rather
    /// than clamped: there is no nearest real size to a zero.
    SetTimelineVideo {
        /// The timeline. An unknown id is a no-op.
        timeline_id: String,
        /// The frame and the rate, together.
        video: VideoSettings,
    },
    /// Sets what fills a timeline's frame behind the pictures on its lowest
    /// picture lane; see `Timeline::background_of`. Tidied first: an amount
    /// held to `0..=1`, a colour that does not read made black.
    SetTimelineBackground {
        /// The timeline. An unknown id is a no-op.
        timeline_id: String,
        /// The background.
        background: Background,
    },
    /// Turns a timeline's linkage on or off: whether its other lanes follow
    /// an edit that closes up or opens its main lane. See
    /// `Timeline::linkage`.
    SetTimelineLinkage {
        /// The timeline. An unknown id is a no-op.
        timeline_id: String,
        /// On: the other lanes follow the main one.
        on: bool,
    },
    /// Renames a timeline tab. Whitespace-only names are ignored so a tab
    /// can never end up blank; unknown ids are tolerated.
    RenameTimeline {
        /// The timeline to rename.
        timeline_id: String,
        /// The new tab label; trimmed before it lands.
        name: String,
    },
    /// Switches which timeline subsequent commands act on. An unknown id
    /// leaves the selection where it was.
    SelectTimeline {
        /// The timeline to switch to.
        timeline_id: String,
    },
    /// Moves a timeline tab to a new position in the strip. Which timeline
    /// is active does not change - only the order of the tabs.
    MoveTimeline {
        /// The timeline to move. An unknown id is a no-op.
        timeline_id: String,
        /// Where it lands among its siblings, 0-based, counted with the
        /// timeline already removed from its old slot. Clamped to the end.
        index: usize,
    },
    /// Drops a marker on the ruler at `at`: a diamond the jump keys step to
    /// and the snap targets pull to, named whatever the person cutting calls
    /// the place. Mints an "mk" id, which [`Outcome::created_id`] returns
    /// so the window can start its label edit.
    AddMarker {
        /// Where the diamond sits, in timeline seconds, held to the same
        /// line every start is (not negative, not past `MAX_TIME`).
        at: f64,
        /// The label beside the diamond. Empty is still a marker.
        #[serde(default)]
        name: String,
        /// The diamond's colour, as a hex string. Absent keeps the
        /// timeline's own default.
        #[serde(default)]
        colour: Option<String>,
    },
    /// Takes a marker off the ruler. An unknown id is a no-op.
    RemoveMarker {
        /// The marker to take off.
        marker_id: String,
    },
    /// Renames a marker - or clears its name, with empty. An unknown id is
    /// a no-op.
    RenameMarker {
        /// The marker to rename.
        marker_id: String,
        /// The new label, trimmed before it lands; empty clears it.
        name: String,
    },
    /// Registers a font file for titles. A path already registered is a
    /// no-op, so re-adding cannot duplicate.
    AddFont {
        /// The family name titles will refer to.
        family: String,
        /// Where the font file lives on disk.
        path: String,
    },
    /// Unregisters a font family. Clips keep the family name: the face may
    /// come back when the file does.
    RemoveFont {
        /// The family to unregister.
        family: String,
    },
    /// Updates a media item's path on disk (relink). An unknown id is a no-op.
    UpdateMediaPath {
        /// The media item to update.
        media_id: String,
        /// The new absolute path on disk.
        new_path: String,
    },
    /// Says what levels a media file's picture really spans, over whatever
    /// the file claims: the fix for a screen recording written full range
    /// and tagged nothing, which plays grey where it should be black, or a
    /// video-range file tagged full, which crushes its shadows. Reaches
    /// every clip of the media, on every timeline, in the monitor and the
    /// export alike. An unknown id is a no-op.
    /// https://github.com/jub0t/Concat/issues/103
    SetMediaColorRange {
        /// The bin item.
        media_id: String,
        /// `limited` or `full`, or None to go back to reading the file's
        /// own tag.
        range: Option<ColorRange>,
    },
}

/// What a command produced, beyond the new state: the ids it minted, so the
/// UI can select what it just created, and whether anything changed at all.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// The id of what the command created - a clip, track, timeline, or
    /// media item - or, for a batch, the last id minted inside it. Absent
    /// when nothing was created, including tolerated no-ops.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_id: Option<String>,
    /// Whether the command actually changed the project. A tolerated no-op -
    /// a missing id, a field set to the value it already had - succeeds but
    /// reports false, which is how the editor knows not to record an undo
    /// snapshot for it. For a batch: whether any member changed anything.
    #[serde(default)]
    pub applied: bool,
}

/// Why a command was refused. Every variant renders through `Display` as the
/// exact user-facing sentence the UI shows - byte for byte the strings
/// the window treats as the contract; the enum only gives
/// those sentences names a host can match on.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum CommandError {
    /// [`Command::FillSlot`] named a media id no longer in the bin.
    #[error("That template slot no longer exists.")]
    SlotGone,
    /// [`Command::FillSlot`] targeted ordinary media rather than a slot.
    #[error("That media is not a template slot.")]
    NotASlot,
    /// A clip-placing command named media no longer in the bin.
    #[error("That media is no longer in the bin.")]
    MediaGone,
    /// A clip-placing command named a track no longer on the timeline.
    #[error("That track no longer exists.")]
    TrackGone,
    /// A first-free-track placement found a timeline with no tracks at all.
    #[error("There are no tracks.")]
    NoTracks,
    /// [`Command::MergeClips`] was refused, for whichever [`why_not_merge`]
    /// reason applied.
    #[error("{reason}")]
    CannotMerge {
        /// The [`why_not_merge`] sentence, verbatim.
        reason: String,
    },
    /// [`Command::RemoveTrack`] would have deleted the last track.
    #[error("A timeline needs at least one track.")]
    LastTrack,
    /// [`Command::RemoveTimeline`] would have deleted the last timeline.
    #[error("A project needs at least one timeline.")]
    LastTimeline,
    /// A number in the command is NaN or infinite. No edit means one, and
    /// one stored would poison every duration and key that touched it.
    #[error("A number in that edit is not finite.")]
    NotANumber,
    /// A motion clip command named an invalid comp id, digest or engine.
    #[error("That motion composition reference is invalid.")]
    InvalidMotion,
    /// [`Command::AddTextClip`], or an `updateClip` patching its `text`,
    /// carried a style whose words are empty or whitespace. A title with
    /// no words renders nothing yet reports itself placed; refused is
    /// louder than silently blank.
    #[error("That title has no words in it.")]
    NoWords,
}

/// Mints ids. Owned by the editor so restored projects advance it past every
/// id a file already uses - the collision class `adoptProject` fixed in the
/// UI is prevented here instead.
#[derive(Clone, Default, Debug)]
pub struct IdMint {
    counter: u64,
}

impl IdMint {
    /// The next fresh id: the prefix ("c", "t", "tl", "m", "mk") plus a
    /// counter shared across all prefixes, so no two ids ever share a number.
    pub fn next(&mut self, prefix: &str) -> String {
        self.counter += 1;
        format!("{prefix}{}", self.counter)
    }

    /// Advances the counter past `id`'s numeric suffix, if it has one.
    pub fn adopt(&mut self, id: &str) {
        let digits: String = id
            .chars()
            .rev()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if let Ok(value) = digits.parse::<u64>() {
            self.counter = self.counter.max(value);
        }
    }

    /// Adopts every id a restored project uses - media, timelines, tracks,
    /// clips, markers - so nothing minted afterwards can collide with the
    /// file.
    pub fn adopt_project(&mut self, project: &Project) {
        for item in &project.media {
            self.adopt(&item.id);
        }
        for timeline in &project.timelines {
            self.adopt(&timeline.id);
            for track in &timeline.tracks {
                self.adopt(&track.id);
            }
            for clip in &timeline.clips {
                self.adopt(&clip.id);
            }
            for marker in &timeline.markers {
                self.adopt(&marker.id);
            }
        }
    }
}

/// A one-line label for a block of text.
fn first_line(content: &str) -> String {
    let line = content
        .lines()
        .find(|candidate| !candidate.trim().is_empty())
        .unwrap_or("Text")
        .trim();
    let label: String = line.chars().take(40).collect();
    if label.is_empty() {
        "Text".to_owned()
    } else {
        label
    }
}

/// "Track 5" from the highest number already in use, not from the count.
/// Only names of the exact shape `"{name} N"` count: a renamed "Timeline 2
/// v10" is somebody's own name, not a number in the sequence.
fn next_numbered(name: &str, existing: impl Iterator<Item = String>) -> String {
    let highest = existing
        .filter_map(|candidate| {
            candidate
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix(' '))
                .and_then(|digits| digits.parse::<u64>().ok())
        })
        .max()
        .unwrap_or(0);
    format!("{name} {}", highest + 1)
}

impl Command {
    /// True for a command that changes what the person is looking at, not
    /// the edit: which timeline tab is showing and the order of the tabs.
    /// Saved with the document, never recorded in undo history.
    pub fn is_view_state(&self) -> bool {
        matches!(
            self,
            Command::SelectTimeline { .. } | Command::MoveTimeline { .. }
        )
    }

    /// True when any number in the command is NaN or infinite. JSON cannot
    /// spell one, but a caller in Rust can, and `NaN.clamp()` is NaN: one
    /// stored would poison every duration and key it touched, and the
    /// document reader would only repair it on the next load.
    pub fn has_non_finite(&self) -> bool {
        fn bad(values: impl IntoIterator<Item = f64>) -> bool {
            values.into_iter().any(|value| !value.is_finite())
        }
        fn bad_stroke(stroke: &Stroke) -> bool {
            bad([stroke.size]) || bad(stroke.at) || stroke.points.iter().any(|point| bad(*point))
        }
        fn bad_chain(chain: &[AppliedFilter]) -> bool {
            chain.iter().any(|entry| {
                bad(entry.params.values().copied())
                    || entry
                        .keys
                        .values()
                        .flatten()
                        .any(|key| bad([key.at, key.value]) || bad(key.ease.0))
            })
        }
        match self {
            Command::Batch { commands } => commands.iter().any(Command::has_non_finite),
            Command::AddMedia { item }
            | Command::FillSlot { item, .. }
            | Command::ConsolidateClips { item, .. } => bad(item.duration) || bad(item.frame_rate),
            Command::AddClip { start, .. }
            | Command::AddClipAtFirstFree { start, .. }
            | Command::AddClipsInSequence { start, .. } => bad([*start]),
            Command::SetClipSource { source_start, .. } => bad([*source_start]),
            Command::AddShapeClip {
                start,
                duration,
                style,
                ..
            } => {
                bad([*start])
                    || bad(*duration)
                    || style
                        .iter()
                        .any(|style| bad([style.size, style.stroke_width]))
            }
            Command::AddTextClip {
                start,
                duration,
                offset_y,
                style,
                ..
            } => {
                bad([*start])
                    || bad(*duration)
                    || bad(*offset_y)
                    || style.iter().any(|style| {
                        bad([
                            style.font_size,
                            style.font_weight,
                            style.opacity,
                            style.stroke_width,
                            style.background_radius,
                            style.background_padding_x,
                            style.background_padding_y,
                            style.line_height,
                            style.tracking,
                            style.max_width,
                            style.max_height,
                        ])
                    })
            }
            Command::AddLayerClip {
                start, duration, ..
            } => bad([*start]) || bad(*duration),
            Command::AddMotionClip {
                start, duration, ..
            } => bad([*start]) || duration.is_some_and(|duration| bad([duration])),
            Command::SetClipSpeedCurve { curve, .. } => {
                bad(curve
                    .iter()
                    .flatten()
                    .flat_map(|point| [point.at, point.speed]))
                    || curve.iter().flatten().any(|point| {
                        // A slope rides along with its point, and a non-finite one
                        // would save as null: the curve's smooth flag reads
                        // Some(null) as smooth-with-no-slope and the document stops
                        // making sense. Refused like the numbers beside it.
                        point.slope.is_some_and(|slope| !slope.is_finite())
                    })
            }
            Command::SetClipKey {
                at, value, ease, ..
            }
            | Command::SetEffectKey {
                at, value, ease, ..
            } => bad([*at, *value]) || bad(ease.0),
            Command::ClearClipKey { at, .. } | Command::ClearEffectKey { at, .. } => bad([*at]),
            Command::SetClipCutout { cutout, .. } => cutout.as_ref().is_some_and(|cutout| {
                bad([cutout.feather]) || cutout.strokes.iter().any(bad_stroke)
            }),
            Command::AddCutoutStroke { stroke, .. } => bad_stroke(stroke),
            Command::SetClipStabilize { stabilize, .. } => stabilize
                .as_ref()
                .is_some_and(|stabilize| bad([stabilize.smoothness, stabilize.max_zoom])),
            Command::MoveClips { moves } => bad(moves.iter().map(|wanted| wanted.start)),
            // The whole `like` clip is adopted, so the whole clip is
            // checked - every time, transform, key, chain and style field
            // - by the model's own scan. The identity fields the command
            // overwrites (id, track, start, ...) are re-set from the
            // target clip and cannot carry anything through.
            Command::MatchClip { like, .. } => like.has_non_finite(),
            Command::TrimClip { delta, .. } => bad([*delta]),
            Command::AddMarker { at, .. } => bad([*at]),
            Command::SplitClips { time, .. } => bad([*time]),
            Command::RemoveSpans { spans, .. } => {
                bad(spans.iter().flat_map(|&(from, to)| [from, to]))
            }
            Command::FreezeFrame { time, duration, .. } => bad([*time]) || bad(*duration),
            Command::ReplaceClipMedia {
                item,
                source_start,
                offset,
                ..
            } => {
                bad(item.duration)
                    || bad(item.frame_rate)
                    || bad(*source_start)
                    || bad([*offset])
                    || *offset < 0.0
            }
            Command::UpdateClip { patch, .. } => {
                bad(patch.volume)
                    || bad(patch.fade_in)
                    || bad(patch.fade_out)
                    || bad(patch.opacity)
                    || patch
                        .crop
                        .iter()
                        .flatten()
                        .any(|crop| bad([crop.left, crop.top, crop.right, crop.bottom]))
                    || patch.mask.iter().flatten().any(|mask| {
                        bad([
                            mask.x,
                            mask.y,
                            mask.width,
                            mask.height,
                            mask.rotation,
                            mask.roundness,
                            mask.feather,
                        ])
                    })
                    || patch.filters.as_deref().is_some_and(bad_chain)
                    || patch.video_effects.as_deref().is_some_and(bad_chain)
                    || patch
                        .transition_in
                        .iter()
                        .flatten()
                        .any(|tr| bad([tr.duration]) || tr.params.values().any(|v| !v.is_finite()))
                    || matches!(
                        patch.background,
                        Some(Some(Background::Blur { amount })) if !amount.is_finite()
                    )
                    || patch.text.iter().flatten().any(|style| {
                        bad([
                            style.font_size,
                            style.font_weight,
                            style.opacity,
                            style.stroke_width,
                            style.background_radius,
                            style.background_padding_x,
                            style.background_padding_y,
                            style.line_height,
                            style.tracking,
                            style.max_width,
                            style.max_height,
                        ])
                    })
            }
            Command::SetClipSpeed { speed, .. } => bad([*speed]),
            Command::FrameClip { at, .. } => bad([*at]),
            Command::SetTimelineBackground {
                background: Background::Blur { amount },
                ..
            } => bad([*amount]),
            Command::SetClipTransform {
                scale,
                offset_x,
                offset_y,
                rotation,
                stretch_x,
                stretch_y,
                ..
            } => bad([scale, offset_x, offset_y, rotation, stretch_x, stretch_y]
                .into_iter()
                .flatten()
                .copied()),
            _ => false,
        }
    }
}

/// Assigns `value` into `slot`, reporting whether that changed anything.
/// This is how command arms notice a field being set to the value it already
/// holds - which must count as "nothing happened" ([`Outcome::applied`]
/// false), or the undo history would record phantom edits.
fn assign<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        false
    } else {
        *slot = value;
        true
    }
}

/// Applies one command. Errors are [`CommandError`]s, each rendering as a
/// user-meaningful sentence; a command that legitimately does nothing (a
/// no-op rename, an out-of-range split) returns Ok with no created id and
/// [`Outcome::applied`] false.
pub fn apply(
    project: &mut Project,
    mint: &mut IdMint,
    command: Command,
) -> Result<Outcome, CommandError> {
    if command.has_non_finite() {
        return Err(CommandError::NotANumber);
    }
    match command {
        Command::Batch { commands } => {
            // All or nothing: apply to a staged copy and commit only a fully
            // successful run, so one bad command cannot leave a half-applied
            // batch behind (and the editor records it as one undo step).
            let mut staged = project.clone();
            let mut created = None;
            let mut applied = false;
            for command in commands {
                let outcome = apply(&mut staged, mint, command)?;
                if outcome.created_id.is_some() {
                    created = outcome.created_id;
                }
                applied |= outcome.applied;
            }
            *project = staged;
            Ok(Outcome {
                created_id: created,
                applied,
            })
        }

        command @ (Command::AddMedia { .. }
        | Command::SetMediaPlaceholder { .. }
        | Command::FillSlot { .. }
        | Command::RemoveMedia { .. }
        | Command::AddFont { .. }
        | Command::RemoveFont { .. }
        | Command::UpdateMediaPath { .. }
        | Command::SetMediaColorRange { .. }) => media::apply(project, mint, command),
        command @ (Command::AddClip { .. }
        | Command::AddClipAtFirstFree { .. }
        | Command::AddClipsInSequence { .. }
        | Command::AddTextClip { .. }
        | Command::AddShapeClip { .. }
        | Command::AddLayerClip { .. }
        | Command::AddMotionClip { .. }
        | Command::MoveClips { .. }
        | Command::TrimClip { .. }
        | Command::SetClipSource { .. }
        | Command::SplitClips { .. }
        | Command::RemoveSpans { .. }
        | Command::FreezeFrame { .. }
        | Command::ReplaceClipMedia { .. }
        | Command::SetClipEnhanced { .. }
        | Command::MergeClips { .. }
        | Command::ConsolidateClips { .. }
        | Command::RemoveClips { .. }) => clips::apply(project, mint, command),
        command @ (Command::UpdateClip { .. }
        | Command::StyleTextRange { .. }
        | Command::ClearTextStyles { .. }
        | Command::MatchClip { .. }
        | Command::SetClipSpeed { .. }
        | Command::SetClipCutout { .. }
        | Command::AddCutoutStroke { .. }
        | Command::SetClipStabilize { .. }
        | Command::SetClipKey { .. }
        | Command::ClearClipKey { .. }
        | Command::ClearClipKeys { .. }
        | Command::SetEffectKey { .. }
        | Command::ClearEffectKey { .. }
        | Command::ClearEffectKeys { .. }
        | Command::SetClipSpeedCurve { .. }
        | Command::SetClipTransform { .. }
        | Command::FrameClip { .. }) => properties::apply(project, mint, command),
        command @ (Command::DetachAudio { .. } | Command::ReattachAudio { .. }) => {
            audio::apply(project, mint, command)
        }
        command @ (Command::LinkClips { .. }
        | Command::UnlinkClips { .. }
        | Command::GroupClips { .. }
        | Command::UngroupClips { .. }) => companions::apply(project, mint, command),
        command @ (Command::AddTrack { .. }
        | Command::RemoveTrack { .. }
        | Command::SetTrackFlag { .. }
        | Command::MoveTrack { .. }) => tracks::apply(project, mint, command),
        command @ (Command::AddTimeline
        | Command::SetTimelineVideo { .. }
        | Command::SetTimelineBackground { .. }
        | Command::SetTimelineLinkage { .. }
        | Command::RemoveTimeline { .. }
        | Command::RenameTimeline { .. }
        | Command::SelectTimeline { .. }
        | Command::MoveTimeline { .. }
        | Command::AddMarker { .. }
        | Command::RemoveMarker { .. }
        | Command::RenameMarker { .. }) => timelines::apply(project, mint, command),
    }
}
