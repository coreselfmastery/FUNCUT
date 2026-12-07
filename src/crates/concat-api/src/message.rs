// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What crosses the API boundary: a [`Request`] in, a [`Response`] out,
//! and [`Event`]s along the way.
//!
//! All three are serde types with a fixed JSON shape, and that shape is the
//! contract: a transport is free to carry it over stdin, a socket or a
//! function call, but never to reinterpret it. Requests are tagged by
//! `method`, events by `event`, and a response is `{"result": ...}` or
//! `{"error": {"code": ..., "message": ...}}`. Fields are camelCase,
//! matching the document and the command layer, so a caller learns one
//! spelling. On a line or a socket the three travel inside the JSON-RPC 2.0
//! envelope [`crate::rpc`] describes, which adds an id to tie a response to
//! its request and nothing else.
//!
//! A method that takes longer than a caller should wait - an export - is a
//! job: the response names it at once, and everything that happens to it
//! comes back as [`Event`]s carrying that name, ending in `export.done` or
//! `export.failed`. A refusal is an [`ApiError`]: a [`ErrorCode`] a program
//! can branch on and the sentence a person would be shown.
//!
//! The edit vocabulary is not redefined here. [`Request::EditApply`] carries
//! a `concat_project` [`Command`] as it is, so every operation the window
//! can perform is one an API caller can perform, with the same clamps and
//! the same refusals, and a new command needs nothing added here.

use concat_host::export::Progress;
use concat_host::media::MediaSummary;
use concat_host::session::EditorView;
use concat_host::templates::TemplateInfo;
use concat_host::{AppDirs, ProjectInfo};
use concat_project::Command;
use concat_project::model::VideoSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The version of this contract. Bumped when a method's shape changes in a
/// way a caller written against the previous one would misread; adding a
/// method or an optional field does not bump it.
pub const API_VERSION: &str = "0.2";

/// The default an omitted licence word answers: the restrictive way. A
/// bare `openvid.import` refuses rather than imports research stock an
/// unattended caller never said was licensed.
fn default_true() -> bool {
    true
}

/// What a caller asks for. One variant per method, named `area.verb`.
///
/// Every method that touches a project names it by its folder, the same
/// path [`Request::ProjectOpen`] took; the API keeps one session per folder
/// and a method on a folder that is not open is an error, not a silent
/// open, so a caller always knows what it is editing.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "method", rename_all_fields = "camelCase")]
pub enum Request {
    /// The API's version, the build behind it, and what that build
    /// serves. The one method to call first: its reply's `capabilities`
    /// names the transports and optional features this server has, so a
    /// caller knows what to ask for before it asks.
    #[serde(rename = "version")]
    Version,

    /// Creates a project folder under `location`, named `name`, and opens
    /// it. Refuses a folder that already holds a project.
    #[serde(rename = "project.create")]
    ProjectCreate {
        /// The directory the project folder is made in.
        location: String,
        /// The project's name; the folder is named after it.
        name: String,
        /// Frame and rate; 1080p at 30 when absent.
        #[serde(default)]
        video: Option<VideoSettings>,
    },
    /// Opens a project folder. Opening one already open returns its state
    /// as it stands, edits and all.
    #[serde(rename = "project.open")]
    ProjectOpen {
        /// The project folder.
        path: String,
    },
    /// Closes an open project, saving first when asked. Unsaved edits are
    /// dropped otherwise.
    #[serde(rename = "project.close")]
    ProjectClose {
        /// The project folder.
        path: String,
        /// Whether to write the document before closing.
        #[serde(default)]
        save: bool,
    },
    /// The projects this machine opened most recently, newest first.
    #[serde(rename = "project.list")]
    ProjectList,
    /// The state of an open project.
    #[serde(rename = "project.get")]
    ProjectGet {
        /// The project folder.
        path: String,
    },
    /// The document exactly as a save would write it.
    #[serde(rename = "project.document")]
    ProjectDocument {
        /// The project folder.
        path: String,
    },
    /// Writes the document to the project folder.
    #[serde(rename = "project.save")]
    ProjectSave {
        /// The project folder.
        path: String,
        /// A new name for the project, when renaming.
        #[serde(default)]
        name: Option<String>,
    },
    /// Sets the active timeline's frame and rate, as an undoable edit.
    #[serde(rename = "project.setVideo")]
    ProjectSetVideo {
        /// The project folder.
        path: String,
        /// The frame and rate.
        video: VideoSettings,
    },

    /// Applies one edit command. The command's own notes say what each
    /// does; a refusal comes back as the sentence the window would show.
    #[serde(rename = "edit.apply")]
    EditApply {
        /// The project folder.
        path: String,
        /// The edit. Boxed because a command is the largest thing a
        /// request carries; the JSON is the command as it is.
        command: Box<Command>,
        /// The caller's own name for this exact batch (IDEM): a second
        /// apply carrying a key this project already answered returns the
        /// recorded view without applying again - the net for a run that
        /// died between the apply and its reply, or pressed on through
        /// without hearing one. Absent, the apply is a fresh edit exactly
        /// as before. The remembered answers live with the API's own
        /// life; an undo does not evict them, because a re-sent key after
        /// an undo is a caller asking for what it already got - and gets.
        #[serde(default)]
        idempotency_key: Option<String>,
    },
    /// Steps the history back one edit.
    #[serde(rename = "edit.undo")]
    EditUndo {
        /// The project folder.
        path: String,
    },
    /// Steps the history forward one edit.
    #[serde(rename = "edit.redo")]
    EditRedo {
        /// The project folder.
        path: String,
    },

    /// Reports what is inside a media file without touching any project.
    #[serde(rename = "media.probe")]
    MediaProbe {
        /// The file.
        path: String,
    },
    /// Probes a file and adds it to a project's bin: what dropping a file
    /// on the window does. A path already in the bin is a no-op.
    #[serde(rename = "media.import")]
    MediaImport {
        /// The project folder.
        path: String,
        /// The file to import.
        file: String,
    },

    /// The OpenVid stock library's state: whether its local index is on
    /// this machine yet, how far along it is while it comes down, and how
    /// many clips it holds when it is ready. The one `openvid` method that
    /// works before the index is down; every other one refuses until it
    /// is, with words that say so.
    #[serde(rename = "openvid.status")]
    OpenvidStatus,

    /// Starts the OpenVid index's one-time download in the background and
    /// returns at once; `openvid.status` reports how far it has got. The
    /// index is ~435 MB, checked against a digest on arrival. Nothing is
    /// downloaded by any other method: they refuse until this has finished.
    #[serde(rename = "openvid.prepare")]
    OpenvidPrepare,

    /// Searches the OpenVid stock library - 937,957 stock clips with
    /// captions and quality scores - and returns the best matches with the
    /// caption, the scores, the camera motion, the duration and the fetch
    /// cost in bytes. Stop words are dropped; when an exact AND match
    /// returns nothing, the search retries once with OR terms and a small
    /// visual-concept lexicon, BM25 ranking exact matches first. Caption
    /// text is not a visual embedding: use `stock_contact_sheet` to LOOK at
    /// candidates before importing them. Every filter is optional; a
    /// search with none set is the library as it comes, which is also what
    /// `sort` is for.
    #[serde(rename = "openvid.search")]
    OpenvidSearch {
        /// Words to find in captions. ANDed and prefix-matched:
        /// "ocean sunset" finds captions holding both a word starting
        /// "ocean" and one starting "sunset", best matches first.
        #[serde(default)]
        query: Option<String>,
        /// Aesthetic score (0-6, higher is better-looking) at least this.
        #[serde(default)]
        min_aesthetic: Option<f64>,
        /// Motion score at least this (0-131 in this library). The
        /// snake_case `motion_min` is accepted as the same floor, so a
        /// caller following the footage brief's spelling lands here too.
        #[serde(default, alias = "motion_min")]
        min_motion: Option<f64>,
        /// Motion score at most this.
        #[serde(default)]
        max_motion: Option<f64>,
        /// Temporal consistency (0-1, higher is steadier) at least this.
        #[serde(default)]
        min_temporal: Option<f64>,
        /// Seconds at least this.
        #[serde(default)]
        min_seconds: Option<f64>,
        /// Seconds at most this.
        #[serde(default)]
        max_seconds: Option<f64>,
        /// Frames a second at least this.
        #[serde(default)]
        min_fps: Option<f64>,
        /// Only this camera motion, exactly as the library names it:
        /// "static", "zoom_in", "pan_left", "tilt_up",
        /// "pan_left+tilt_up", "Undetermined", ...
        #[serde(default)]
        camera: Option<String>,
        /// Only this shelf: "pixabay", "pexels", "celebv" or "other".
        #[serde(default)]
        source: Option<String>,
        /// None of these shelves, whatever their captions score: the
        /// likeness shelf named `celebv` is the one a published edit
        /// must not spend without its own release, so the auto-edit's
        /// gather names it here rather than hoping the ranking buries
        /// it. The snake_case `exclude_sources` is accepted as the same
        /// list, so a caller following the footage brief's spelling
        /// lands here too.
        #[serde(default, alias = "exclude_sources")]
        exclude_sources: Vec<String>,
        /// Only clips whose measured frame size is this shape:
        /// "vertical", "horizontal" or "square". A frame size is measured
        /// by reading the clip's own MP4 header the first time it is
        /// asked for, so this filter narrows to the clips measured so far;
        /// `openvid.status` says how many that is. What the measurements
        /// say: the pixabay, pexels and celebv shelves are 512x512
        /// squares, the other (WebVid) shelf is 720p and 1080p landscape,
        /// so "horizontal" finds that one and "vertical" nothing yet -
        /// each answer honest rather than everything returned quietly.
        #[serde(default)]
        orientation: Option<String>,
        /// How to order: "relevance" (the default with `query`),
        /// "aesthetic", "motion", "temporal", "shortest", "longest" or
        /// "surprise" (a different order every call).
        #[serde(default)]
        sort: Option<String>,
        /// At most this many clips, 1-100; 20 when absent.
        #[serde(default)]
        limit: Option<u32>,
        /// Skip this many from the front, for the next page.
        #[serde(default)]
        offset: Option<u32>,
        /// The clip ids this edit already used: none of them come back,
        /// whatever they score, and the filter works before the ranking
        /// does - an excluded id is not ordered lower, it is not there.
        /// At most 500 a search. The snake_case `exclude_ids` is accepted
        /// as the same list, so a caller following the footage brief's
        /// spelling lands here too.
        #[serde(default, alias = "exclude_ids")]
        exclude_ids: Vec<i64>,
        /// The query's meaning as one vector, in the mobileclip2-s0 space
        /// `sense.py embed` writes: the nearest captions by cosine join
        /// the FIRST page ahead of the keyword matches, when the
        /// embeddings file beside the index has been built (`sense.py
        /// embedbuild`). The reply's `notes` say whether the pool joined
        /// and how many, or why it did not. At most 4096 numbers.
        #[serde(default)]
        semantic: Option<Vec<f32>>,
    },

    /// Everything about one or more clips by id, including the frame size
    /// each clip's own MP4 header names - measured on first ask, one small
    /// network read a clip, and remembered after. At most 20 ids a call.
    #[serde(rename = "openvid.get")]
    OpenvidGet {
        /// The clip ids, as `openvid.search` gave them.
        ids: Vec<i64>,
    },

    /// Fetches one clip from the Hub into the app's own cache - a single
    /// ranged read of the clip's own bytes, `clip.bytes` of them - and
    /// says where it landed. Nothing is added to any project; import the
    /// file with `openvid.import` (or `media.import` on the path) when it
    /// is wanted on a timeline.
    #[serde(rename = "openvid.fetch")]
    OpenvidFetch {
        /// The clip's id.
        id: i64,
    },

    /// Fetches clips from the Hub and adds them to an open project's bin,
    /// each copied into the project's own `openvid` folder first so the
    /// project owns its files. With `start` they are also laid on one
    /// lane in the order given, as one undoable step; without it they
    /// wait in the bin for `clips_add_sequence` or `clip_add`. Returns
    /// the media ids they were given. Refuses outright when `monetized`
    /// is true: OpenVid is a research dataset whose index carries no
    /// per-clip licence record, so no clip has a verified licence a
    /// monetised edit could import against.
    #[serde(rename = "openvid.import")]
    OpenvidImport {
        /// The project folder.
        path: String,
        /// The clip ids, in the order they should play.
        ids: Vec<i64>,
        /// Lay them on the timeline from this moment, in sequence.
        #[serde(default)]
        start: Option<f64>,
        /// The lane to lay them on; the first lane with room when absent.
        #[serde(default)]
        track: Option<String>,
        /// True when the edit's creativeBrief says `monetized` - the
        /// import is then refused: the OpenVid index carries no licence
        /// column, author or release information
        /// (docs/STOCK_LICENSING.md), so no clip has a verified licence
        /// record. Clear the clip yourself and import it with
        /// `media.import`, or plan the edit non-monetized. Default true:
        /// research stock is an explicit `monetized: false` opt-in, never
        /// the unattended default - a call that does not say must not
        /// ship footage nobody licensed.
        #[serde(default = "default_true")]
        monetized: bool,
    },

    /// `stock.search`: the live rights-cleared shelves - Pexels and
    /// Pixabay - searched with this machine's own key, over the machine's
    /// own proxy routing. Every hit carries the licence its provider
    /// grants (commercial use allowed, redistribution as stock refused),
    /// so a monetized edit may import what it finds - the door OpenVid's
    /// own import keeps shut. The key is `apiKey` when the caller hands
    /// one, else the provider's own environment variable
    /// (`PEXELS_API_KEY`, `PIXABAY_API_KEY`); without either the refusal
    /// names both places the key could be.
    #[serde(rename = "stock.search")]
    StockSearch {
        /// Which live shelf: "pexels" or "pixabay".
        provider: String,
        /// The words to find. Both providers treat them as their own
        /// search does - Pexels matches them against tags and alt text,
        /// Pixabay against its keyword set.
        #[serde(default)]
        query: Option<String>,
        /// The frame shape to keep: "vertical", "horizontal" or
        /// "square" - spelled the way `openvid.search`'s orientation
        /// filter spells it, mapped to each provider's own dialect.
        #[serde(default)]
        orientation: Option<String>,
        /// At most this many hits, 1-40; 20 when absent.
        #[serde(default)]
        limit: Option<u32>,
        /// The providers' own page to fetch, 1-based; 1 when absent.
        #[serde(default)]
        page: Option<u32>,
        /// The provider's API key, when the caller holds one; the
        /// environment's own otherwise. Never echoed back.
        #[serde(default)]
        api_key: Option<String>,
        /// Which aisle to walk: "video" (the default, the shelf the
        /// AUTO EDIT has always shopped) or "photo" (the stills aisle -
        /// a still lands as an image clip that holds its frame for the
        /// gap it fills).
        #[serde(default)]
        kind: Option<String>,
    },

    /// `stock.fetch`: one clip from its own URL - the exact file the
    /// search page described - into the app's own cache
    /// (`<data>/stock/<provider>/`), where `stock.import` (or
    /// `media.import` on the path) finds it. Nothing is added to any
    /// project. A clip already cached answers as it lies.
    #[serde(rename = "stock.fetch")]
    StockFetch {
        /// Which live shelf the clip is on: "pexels" or "pixabay".
        provider: String,
        /// The clip's id on that shelf, as `stock.search` gave it.
        id: String,
        /// The download URL `stock.search` gave for the chosen file.
        url: String,
    },

    /// `stock.import`: fetches one clip (if its bytes are not on this
    /// machine yet), copies it into an open project's own `stock`
    /// folder, and imports it into the bin - with `start` it is also laid
    /// on the timeline at that moment, as one undoable step. The live
    /// shelves' licences allow commercial use, so a monetized edit is
    /// served, not refused: the licence each clip carries travels in
    /// the reply.
    #[serde(rename = "stock.import")]
    StockImport {
        /// The project folder.
        path: String,
        /// Which live shelf the clip is on: "pexels" or "pixabay".
        provider: String,
        /// The clip's id on that shelf, as `stock.search` gave it.
        id: String,
        /// The download URL `stock.search` gave for the chosen file.
        url: String,
        /// Who shot the clip, when the search named them - the credit
        /// the licence asks to keep, written into the document beside
        /// the file.
        #[serde(default)]
        author: Option<String>,
        /// Lay it on the timeline from this moment, in sequence.
        #[serde(default)]
        start: Option<f64>,
        /// The lane to lay it on; the first lane with room when absent.
        #[serde(default)]
        track: Option<String>,
    },

    /// Searches the built-in sound library - 530 CC0 sounds: whooshes,
    /// impacts, risers, ambiences, music beds, UI clicks, motion pops,
    /// notifications, keyboards, glitches, foley and writing - and returns
    /// the matches best first, with everything an agent needs to pick one
    /// without hearing it: the name, the category, the duration, the fetch
    /// cost in bytes, a description of what the sound is, the use-for lines
    /// the manifest carries, and whether the file is already on this
    /// machine. `query` words are ANDed and prefix-matched against the
    /// name, the id, the category, the tags, the use-for lines and the
    /// description, and where a word matched says how high its sound
    /// stands: the name counts most, then the tags, then the description,
    /// so "fast whoosh" puts a *Whoosh, fast* ahead of a whoosh merely
    /// tagged fast, and "card transition" finds a swipe its use-for lines
    /// suggest. `category` is one of Whoosh, Impact, Riser, Ambience,
    /// Music, UI, Motion, Notification, Keyboard, Digital, Foley or
    /// Writing, case-insensitive; `limit` (1-100, 20 when absent) and
    /// `offset` page through them. With nothing set, the whole library in
    /// manifest order.
    #[serde(rename = "sounds.search")]
    SoundsSearch {
        /// Words to find, ANDed and prefix-matched against each sound's
        /// name, id, category, tags, use-for lines and description, best
        /// match first.
        #[serde(default)]
        query: Option<String>,
        /// Only this category, case-insensitive: Whoosh, Impact, Riser,
        /// Ambience, Music, UI, Motion, Notification, Keyboard, Digital,
        /// Foley or Writing.
        #[serde(default)]
        category: Option<String>,
        /// At most this many sounds, 1-100; 20 when absent.
        #[serde(default)]
        limit: Option<u32>,
        /// Skip this many from the front, for the next page.
        #[serde(default)]
        offset: Option<u32>,
    },

    /// Adds a built-in sound to an open project: downloaded into the
    /// app's cache when it is not there yet (checked against the
    /// manifest's digest), copied into the project's own `audio` folder so
    /// the project owns its files, and imported into the bin. With `start`
    /// it is also laid on a lane as one undoable step - `track` names the
    /// lane, or the first with room when absent; without it, it waits in
    /// the bin for `clip_add`. Returns the media id, the clip id when one
    /// was laid, and where the copy landed.
    #[serde(rename = "sounds.add")]
    SoundsAdd {
        /// The project folder.
        path: String,
        /// The sound's id, as `sounds.search` gave it; absent when
        /// `file` names a local file instead.
        #[serde(default)]
        id: Option<String>,
        /// Lay it on the timeline at this moment.
        #[serde(default)]
        start: Option<f64>,
        /// The lane to lay it on; the first lane with room when absent.
        #[serde(default)]
        track: Option<String>,
        /// A local audio file to import instead of a shelf id - a
        /// generated accent, or any file the caller already owns. It is
        /// copied into the project's `audio` folder the way a shelf
        /// sound is, so the project owns its files either way.
        #[serde(default)]
        file: Option<String>,
    },

    /// Every effect package the build knows, with its parameters, so a
    /// The background-music library's state: both shelves - FreePD (the
    /// Internet Archive's mirror of Kevin MacLeod's CC0 library, ~1,000
    /// tracks) and Lo-Fi (Moby's MobyGratis instrumentals as the OpenLo-Fi
    /// pack, 166 tracks) - each "missing" (its list is not on this machine
    /// yet; `bgm.prepare` brings it, a few MB and a one-time measuring of
    /// the Lo-Fi zip, then poll this until "ready"), "loading" (with
    /// `percent`, the Lo-Fi census), "ready" (with `tracks`, how many it
    /// holds) or "failed" (with `error"). The one `bgm` method that works
    /// before a shelf is ready.
    #[serde(rename = "bgm.status")]
    BgmStatus,

    /// Starts both shelves' one-time catalog fetches in the background and
    /// returns at once; `bgm.status` reports how far they have got. The
    /// lists are a few MB and are kept, so a second call on a warm machine
    /// does nothing; every other `bgm` method refuses until the shelf it
    /// reads is ready, with words that say so. `source` narrows the
    /// prepare to one shelf - worth it when the other is down and only
    /// one is wanted.
    #[serde(rename = "bgm.prepare")]
    BgmPrepare {
        /// One shelf only: "freepd" or "lofi"; both when absent.
        #[serde(default)]
        source: Option<String>,
    },

    /// Searches the background-music library - 1,191 whole tracks across
    /// both shelves (FreePD CC0; the Lo-Fi shelf is MobyGratis,
    /// non-commercial), with titles, artists, categories and lengths -
    /// and returns the best matches with everything a caller needs to pick
    /// one without hearing it: the artist, the grouping, the seconds, the
    /// fetch cost in bytes, whether it is already on this machine. Every
    /// filter is optional; a search with none of them set is the library
    /// as it comes, which is also what `sort` is for.
    #[serde(rename = "bgm.search")]
    BgmSearch {
        /// Words to find in titles, artists and categories. ANDed and
        /// prefix-matched: "city rain" finds tracks holding both a word
        /// starting "city" and one starting "rain", best matches first.
        #[serde(default)]
        query: Option<String>,
        /// One shelf only: "freepd" or "lofi"; both when absent.
        #[serde(default)]
        source: Option<String>,
        /// One category only, as the shelf spells it: FreePD's folders
        /// ("upbeat", "epic", "comedy", "scoring", "world", …) or the
        /// Lo-Fi pack's own ("chillhop", "late-night",
        /// "ambient-lofi", …); any when absent.
        #[serde(default)]
        category: Option<String>,
        /// Seconds at least this.
        #[serde(default)]
        min_seconds: Option<f64>,
        /// Seconds at most this.
        #[serde(default)]
        max_seconds: Option<f64>,
        /// How to order: "relevance" (the default with `query`),
        /// "shortest", "longest" or "surprise" (a different order every
        /// call). A track whose length is unknown goes last, either way
        /// round, rather than first.
        #[serde(default)]
        sort: Option<String>,
        /// At most this many tracks, 1-100; 20 when absent.
        #[serde(default)]
        limit: Option<u32>,
        /// Skip this many from the front, for the next page.
        #[serde(default)]
        offset: Option<u32>,
    },

    /// Fetches one track into the app's own cache - FreePD as its own
    /// file from the Archive, Lo-Fi as one ranged read of exactly that
    /// track's span out of the pack's 554 MB zip, inflated and checked
    /// against the CRC the zip itself carries - and says where it landed.
    /// `track.bytes` of bandwidth, nothing else. Nothing is added to any
    /// project; import the file with `bgm.import` (or `media.import` on
    /// the path) when it is wanted on a timeline.
    #[serde(rename = "bgm.fetch")]
    BgmFetch {
        /// The track's id, as `bgm.search` gave it.
        id: String,
    },

    /// Fetches tracks and adds them to an open project's bin, each copied
    /// into the project's own `bgm` folder first so the project owns its
    /// files. With `start` they are also laid on one lane in the order
    /// given, as one undoable step; without it they wait in the bin for
    /// `clips_add_sequence` or `clip_add`. Returns the media ids they were
    /// given. At most 20 tracks a call. MobyGratis (lofi) tracks are
    /// refused when `monetized` is true: the shelf is free for
    /// non-commercial use only; FreePD's CC0 passes.
    #[serde(rename = "bgm.import")]
    BgmImport {
        /// The project folder.
        path: String,
        /// The track ids, in the order they should play; empty when
        /// `file` names a local track instead.
        #[serde(default)]
        ids: Vec<String>,
        /// A local audio file to import instead of shelf ids - a
        /// generated bed, or any file the caller already owns. Copied
        /// into the project's `bgm` folder the way a shelf track is.
        #[serde(default)]
        file: Option<String>,
        /// Lay them on the timeline from this moment, in sequence.
        #[serde(default)]
        start: Option<f64>,
        /// The lane to lay them on; the first lane with room when absent.
        #[serde(default)]
        track: Option<String>,
        /// True when the edit's creativeBrief says `monetized` -
        /// MobyGratis (lofi) tracks are then refused, the shelf being
        /// free for non-commercial use only; FreePD's CC0-1.0 passes.
        /// Default false.
        #[serde(default)]
        monetized: bool,
    },

    /// The sticker shelf's state: whether its index is on this
    /// machine yet, how far along it is while it comes down, and how many
    /// pictures it holds when it is ready. The one `magick` method that
    /// works before the index is down; every other one refuses until it
    /// is, with words that say so.
    #[serde(rename = "magick.status")]
    MagickStatus,

    /// Starts the sticker shelf's one-time index download in the
    /// background and returns at once; `magick.status` reports how far
    /// it has got. The index is ~135 KB checked against a digest baked
    /// into the build. Nothing is downloaded by any other method: they
    /// refuse until the shelf is ready.
    #[serde(rename = "magick.prepare")]
    MagickPrepare,

    /// Searches the sticker shelf - Microsoft's Fluent Emoji, 1,285 3D
    /// PNGs under the MIT licence - and returns the best matches with
    /// everything an agent needs to pick one without seeing it: the
    /// caption, the shelf, and whether the picture's PNG is already on
    /// this machine. `query` words are ANDed and prefix-matched against
    /// the names and keywords together, ranked by where the words
    /// matched and how rare they are, with the whole phrase said as one
    /// run of words counting most; `source` narrows to "fluent" (the
    /// old names, "magick" and "openmoji", still answer), `favourites`
    /// to the heart's list, and `limit` (1-100, 20 when absent) and
    /// `offset` page through them. Every result carries the licence
    /// its picture carries - `MIT` for the whole set.
    #[serde(rename = "magick.search")]
    MagickSearch {
        /// Words to find in captions, ANDed and prefix-matched, best
        /// match first.
        #[serde(default)]
        query: Option<String>,
        /// Only this shelf: "fluent" (the old names, "magick" and
        /// "openmoji", still answer); the one shelf when absent.
        #[serde(default)]
        source: Option<String>,
        /// Only the pictures the heart was pressed on.
        #[serde(default)]
        favourites: Option<bool>,
        /// At most this many, 1-100; 20 when absent.
        #[serde(default)]
        limit: Option<u32>,
        /// Skip this many from the front, for the next page.
        #[serde(default)]
        offset: Option<u32>,
    },

    /// Everything about one or more stickers by id, from whichever shelf
    /// holds each: the caption and the shelf, and where the picture's
    /// PNG is on this machine when it has been fetched. At most 20 ids a
    /// call.
    #[serde(rename = "magick.get")]
    MagickGet {
        /// The sticker ids, as `magick.search` gave them.
        ids: Vec<String>,
    },

    /// Fetches one picture's PNG into the app's own cache - one plain
    /// GET, ~1 MB for a MAGICK picture, a few KB for an emoji - checked
    /// to be a PNG that can hold transparency before it is kept - and
    /// says where it landed. Nothing is added to any project; `magick.add`
    /// is what puts one in an edit.
    #[serde(rename = "magick.fetch")]
    MagickFetch {
        /// The picture's id.
        id: String,
    },

    /// Fetches a picture, copies it into the project's own `magick`
    /// folder, and lays it on the timeline *over* the picture - the
    /// first free lane above the highest one occupied over its span, as
    /// a title lands - so a sticker never hides beneath the video. The
    /// placement fields are optional: `start` (seconds; without it the
    /// picture only reaches the bin), `duration` (seconds; the still's
    /// default hold when absent), `track` (a lane by name, in which case
    /// it is taken as `clip_add` takes one, no overlay walk), `scale`
    /// (0.05-8, 1 fills the frame), `offsetX`/`offsetY` (fractions of
    /// the frame from the centre, positive right/down) and `rotation`
    /// (degrees). The placement, when any is given, lands as one
    /// undoable step beside the clip's own.
    #[serde(rename = "magick.add")]
    MagickAdd {
        /// The project folder.
        path: String,
        /// The picture's id, as `magick.search` gave it.
        id: String,
        /// Lay it on the timeline from this moment.
        #[serde(default)]
        start: Option<f64>,
        /// How long it stays, in seconds; the still's default hold when
        /// absent.
        #[serde(default)]
        duration: Option<f64>,
        /// The lane to lay it on, by name. Without it, the overlay walk:
        /// the first free lane above the highest occupied.
        #[serde(default)]
        track: Option<String>,
        /// Scale, 1 filling the frame.
        #[serde(default)]
        scale: Option<f64>,
        /// Horizontal placement as a fraction of frame width from the
        /// centre, positive right.
        #[serde(default)]
        offset_x: Option<f64>,
        /// Vertical placement as a fraction of frame height from the
        /// centre, positive down.
        #[serde(default)]
        offset_y: Option<f64>,
        /// Rotation in degrees.
        #[serde(default)]
        rotation: Option<f64>,
    },

    /// Every effect package the build knows, with its parameters, so a
    /// caller can build a valid chain without reading a manifest.
    #[serde(rename = "catalogue.list")]
    CatalogueList {
        /// Restrict to one kind: "effect", "filter", "audio", "transition"
        /// or "generator".
        #[serde(default)]
        kind: Option<String>,
    },

    /// The template library.
    #[serde(rename = "template.list")]
    TemplateList,
    /// Makes a project from a template with every slot filled, and opens
    /// it. Every slot must be filled; a set that leaves one empty makes
    /// nothing.
    #[serde(rename = "template.instantiate")]
    TemplateInstantiate {
        /// The template bundle folder.
        template: String,
        /// The directory the project folder is made in.
        location: String,
        /// The project's name.
        name: String,
        /// The file for each slot.
        fills: Vec<Fill>,
    },
    /// Packs an open project into a new template bundle.
    #[serde(rename = "template.save")]
    TemplateSave {
        /// The project folder.
        path: String,
        /// The template's name.
        name: String,
    },

    /// Renders an open project's active timeline to a file, exactly as
    /// the window's Export does: cutouts analysed, stabilized clips'
    /// camera shake measured, titles painted, then the
    /// frame loop and the mix. Returns at once with the job's name; the
    /// render runs on its own thread and reports through [`Event`]s, ending
    /// in [`Event::ExportDone`] or [`Event::ExportFailed`]. One export runs
    /// at a time; a second is refused as [`ErrorCode::Busy`]. The spec's
    /// `audioOnly` is the probe's own small export: the timeline's mix
    /// alone, with none of the picture's work run.
    #[serde(rename = "export.run")]
    ExportRun {
        /// The project folder.
        path: String,
        /// How to render it.
        #[serde(flatten)]
        spec: ExportSpec,
    },
    /// Stops a running export at its next frame. The job then ends with
    /// [`Event::ExportFailed`] carrying [`ErrorCode::Cancelled`].
    #[serde(rename = "export.cancel")]
    ExportCancel {
        /// The job [`Started`] named.
        job: String,
    },
    /// How a job stands: running and how far along, or how it ended. The
    /// same news the events carry, for a caller that was not listening
    /// when it came; the last few finished jobs are remembered.
    ///
    /// The job is named, or what it was started on is: a caller that never
    /// held a name - an unattended run whose program was written before the
    /// job was minted - asks for the newest job on `path` instead. The path
    /// is the project folder for an export, the file for an analysis.
    #[serde(rename = "export.status")]
    ExportStatus {
        /// The job [`Started`] named. The precise ask; `path` is ignored
        /// when this is given.
        #[serde(default)]
        job: Option<String>,
        /// What the job was started on: the project folder for an export,
        /// the file for an analysis. The newest job for it answers - a
        /// running one first, else the last one that finished.
        #[serde(default)]
        path: Option<String>,
        // The transcript ask: `transcript: true` answers the path's own
        // transcribe job, not its newest job of any kind - a whole run
        // measures the repair, the signals and the silence on the same
        // take after it transcribed, and the words a verify compares are
        // the transcriber's own. The doc line is the schema's, and the
        // surface's budget pays for it: keep it terse.
        /// The path's own transcript, not its newest job of any kind.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        transcript: bool,
    },

    /// Composites the true frame at one instant. Written as a PNG to
    /// `output` when there is one, and handed back inline as a
    /// [`Picture`] otherwise, for a caller on the far side of a socket.
    #[serde(rename = "preview.frame")]
    PreviewFrame {
        /// The project folder.
        path: String,
        /// The timeline instant, in seconds.
        time: f64,
        /// The file to write; absent means the picture comes back inline.
        #[serde(default)]
        output: Option<String>,
        /// Frame width; the timeline's when absent.
        #[serde(default)]
        width: Option<u32>,
        /// Frame height; the timeline's when absent.
        #[serde(default)]
        height: Option<u32>,
    },

    /// Finds where one shot becomes another in a video, on a job of its
    /// own: the scenes a watcher would call, as {start, end} seconds. The
    /// result, once the job ends, is the status's `output` as JSON. Needs
    /// the Python extras once - the reply names the pip line when they are
    /// missing.
    #[serde(rename = "analysis.scenes")]
    AnalysisScenes {
        /// The video to watch.
        path: String,
        /// How big a change counts as a cut, 3.0 the default; higher finds
        /// fewer cuts.
        #[serde(default)]
        threshold: Option<f64>,
        /// "adaptive" (the default), "content" or "threshold".
        #[serde(default)]
        detector: Option<String>,
        /// Cuts closer together than this many seconds are one scene; 0.6
        /// when absent.
        #[serde(default)]
        min_scene_len: Option<f64>,
    },
    /// Finds a piece of music's tempo, beat grid and onsets, on a job of
    /// its own: the numbers a cut aligned to the beat is cut by. The
    /// result, once the job ends, is the status's `output` as JSON
    /// (`beatsMs`, `downbeatsMs`, `onsetsMs`, `bpm`).
    #[serde(rename = "analysis.beats")]
    AnalysisBeats {
        /// The audio to hear.
        path: String,
    },
    /// Finds a recording's silent spans - the dead air to cut - on a job
    /// of its own: `spans` (and their complement, `speech`) in seconds,
    /// the shape `edit.apply`'s `removeSpans` takes.
    #[serde(rename = "analysis.silence")]
    AnalysisSilence {
        /// The recording to measure.
        path: String,
        /// How far below full scale counts as quiet, 35 dB the default;
        /// 30 for a hot voice, 40 for a noisy room.
        #[serde(default)]
        threshold_db: Option<f64>,
        /// Spans shorter than this are not silence worth cutting; 500 ms
        /// the default.
        #[serde(default)]
        min_silence_ms: Option<i64>,
    },
    /// Transcribes a recording: the words with their times, as caption
    /// segments, on a job of its own. The result, once the job ends, is the
    /// status's `output` as JSON. Needs the whisper model downloaded - the
    /// reply says which is missing when it is.
    #[serde(rename = "speech.transcribe")]
    SpeechTranscribe {
        /// The media to hear.
        path: String,
        /// The whisper model. Multilingual "base" when absent, so Whisper
        /// detects the language; "small" when the request names a
        /// non-English language. An English-only ".en" model is refused
        /// against a non-English language.
        #[serde(default)]
        model: Option<String>,
        /// Optional Whisper language hint: an ISO language code or BCP-47
        /// tag (its primary language is used), or `auto`. English-only
        /// models refuse explicit non-English hints.
        #[serde(default)]
        language: Option<String>,
        /// Optional glossary for Whisper's initial prompt: the proper
        /// nouns, acronyms and jargon the take uses, so the first window
        /// of words establishes the spelling the whole run keeps. At most
        /// 200 characters; absent is Whisper's own cold start.
        #[serde(default)]
        initial_prompt: Option<String>,
    },
    /// Speaks `text` as a WAV in the project's own audio folder, on a job
    /// of its own - a voiceover in one call. The waited status's `output`
    /// is the WAV's path and its length. Needs the voice model downloaded;
    /// Kokoro is the one that fits a small machine.
    #[serde(rename = "speech.generate")]
    SpeechGenerate {
        /// The project that will own the WAV.
        project: String,
        /// What to say.
        text: String,
        /// The voice: an id from `models.list`'s `voices`, which names every
        /// one this build reads with - Kokoro's speakers 0-52 (2 af_bella,
        /// 8 af_river, 11 am_adam) and Pocket's own ids - each with the
        /// family whose model must be on disk before it can speak.
        voice: i32,
        /// Speaking rate, 1.0 when absent.
        #[serde(default)]
        speed: Option<f64>,
        /// The voice model, "kokoro-int8-multi-lang-v1_0" when absent.
        #[serde(default)]
        model: Option<String>,
        /// Delivery / emotional style. One of neutral, conversational,
        /// urgent, excited, calm, awed, somber, authoritative. Each sets a
        /// speaking rate and a breath length between sentences; an explicit
        /// `speed` or `pauses` wins over the preset. Absent reads naturally.
        #[serde(default)]
        delivery: Option<String>,
        /// Breath between sentences as sherpa scales it: 0 runs sentences
        /// together, 1 is a long pause, 0.2 is the engine's own. Overrides
        /// `delivery`. Kokoro and Pocket honour it.
        #[serde(default)]
        pauses: Option<f64>,
        /// Pocket's flow-matching steps: more is a cleaner voice and a
        /// longer wait, 5 is the engine's own and 16 its ceiling.
        /// Ignored by other families.
        #[serde(default)]
        steps: Option<i32>,
    },
    /// The speech and transcriber models this build knows, with which are
    /// on disk, and the voices those models read with. The model ids are
    /// what `models.download` takes; the voice ids are what
    /// `speech.generate` takes as `voice`.
    #[serde(rename = "models.list")]
    ModelsList,
    /// Downloads one model from Concat's mirror on a job of its own - the
    /// headless way to the voices and transcribers, which the window
    /// otherwise reaches through Settings. Wait with `export.status`; a
    /// model already on disk is a no-op that ends at once.
    #[serde(rename = "models.download")]
    ModelsDownload {
        /// Which family: "tts", "whisper", "sound", "picture", "vlm" - or
        /// "all", the whole shelf in one job: every missing model, walked
        /// in the settings sheet's own order, with the already-present
        /// rows passed by and each refusal named in the job's answer. The
        /// "vlm" family takes a vision critic profile id (mini, image,
        /// minicpm) and lands the two GGUFs its setup call starts from.
        kind: String,
        /// The model's id, from `models.list` - the word "all" when the
        /// kind is "all".
        id: String,
    },

    /// Moves the window's playhead - the editor's own scrub, driven by a
    /// caller. Only a window that shares its playhead serves this: the
    /// headless API answers with the honest refusal instead.
    #[serde(rename = "window.seek")]
    WindowSeek {
        /// Where to move the playhead, in seconds on the timeline.
        time: f64,
        /// The project folder the caller means, when it knows it. The
        /// window holds one project; a `path` that is not the one it
        /// holds is refused with the held project named, so a caller
        /// never scrubs a timeline it cannot see.
        #[serde(default)]
        path: Option<String>,
    },
}

/// One template slot and the file that takes it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    /// The placeholder's media id in the template.
    pub media_id: String,
    /// The file to put there; probed on the way in.
    pub file: String,
}

/// How an export is rendered. Everything but the output is optional and
/// defaults to what the window's sheet defaults to.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSpec {
    /// The file to write.
    pub output: String,
    /// Constant rate factor; lower is better and bigger. 20 when absent.
    #[serde(default)]
    pub crf: Option<u8>,
    /// The x264 preset name. "medium" when absent.
    #[serde(default)]
    pub preset: Option<String>,
    /// The keyframe interval - the GOP length - in frames. Two seconds
    /// of the frame rate (60 at 30 fps) is what a seeking player and a
    /// platform's chunker ask for; the encoder's own when absent, which
    /// is x264's 250.
    #[serde(default)]
    pub keyint: Option<u32>,
    /// Output width; the timeline's when absent.
    #[serde(default)]
    pub width: Option<u32>,
    /// Output height; the timeline's when absent.
    #[serde(default)]
    pub height: Option<u32>,
    /// Frame rate numerator; the timeline's when absent.
    #[serde(default)]
    pub rate_num: Option<i64>,
    /// Frame rate denominator; the timeline's when absent.
    #[serde(default)]
    pub rate_den: Option<i64>,
    /// "h264", "hevc" or "av1". H.264 when absent - HEVC for an HDR file,
    /// which H.264 does not carry.
    #[serde(default)]
    pub codec: Option<String>,
    /// Ten bits a channel. Eight when absent.
    #[serde(default)]
    pub ten_bit: Option<bool>,
    /// "limited" (16-235, what every player and YouTube expect) or "full"
    /// (0-255, for screen content bound for a PC player that reads the
    /// tag). Limited when absent.
    /// https://github.com/jub0t/Concat/issues/103
    #[serde(default)]
    pub color_range: Option<String>,
    /// For an HDR timeline: written as HDR, its own HLG or PQ in ten bits
    /// (true, the default), or tone-mapped to SDR (false). Nothing for an
    /// SDR timeline.
    #[serde(default)]
    pub hdr: Option<bool>,
    /// Write the timeline's sound alone, as one audio file - the mix a
    /// full render would make, with no picture decoded and no frame
    /// drawn - for a loudness probe before the real export. A `.wav`
    /// output lands as PCM, anything else as AAC. The picture's knobs
    /// (codec, preset, crf, tenBit, hdr, colorRange, width, height) are
    /// not read and are refused by name; the frame rate still sets the
    /// grid the mix is cut on.
    #[serde(default)]
    pub audio_only: Option<bool>,
}

/// What a request hands back. Serialised as the payload alone: the variant
/// is implied by the method, so a caller that sent `project.get` reads an
/// editor view and nothing wraps it.
#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Reply {
    /// [`Request::Version`].
    Version(VersionInfo),
    /// The project after a change, or as it stands.
    View(Box<EditorView>),
    /// [`Request::ProjectList`].
    Projects(Vec<ProjectInfo>),
    /// [`Request::ProjectDocument`].
    Document(Value),
    /// [`Request::MediaProbe`].
    Media(MediaSummary),
    /// [`Request::OpenvidStatus`] and [`Request::OpenvidPrepare`].
    Openvid(OpenvidState),
    /// [`Request::OpenvidSearch`].
    OpenvidFound(OpenvidFound),
    /// [`Request::OpenvidGet`] and [`Request::OpenvidFetch`].
    OpenvidClips(Vec<OpenvidClip>),
    /// [`Request::OpenvidImport`].
    OpenvidImported(OpenvidImport),
    /// [`Request::StockSearch`].
    StockFound(StockFound),
    /// [`Request::StockFetch`].
    StockFetched(StockFetched),
    /// [`Request::StockImport`].
    StockImported(StockImported),
    /// [`Request::SoundsSearch`].
    SoundsFound(SoundsFound),
    /// [`Request::SoundsAdd`].
    SoundsAdded(SoundsAdded),
    /// [`Request::BgmStatus`] and [`Request::BgmPrepare`].
    Bgm(BgmState),
    /// [`Request::BgmSearch`].
    BgmFound(BgmFound),
    /// [`Request::BgmFetch`].
    BgmTrack(BgmTrack),
    /// [`Request::BgmImport`].
    BgmImported(BgmImport),
    /// [`Request::MagickStatus`] and [`Request::MagickPrepare`].
    Magick(MagickState),
    /// [`Request::MagickSearch`].
    MagickFound(MagickFound),
    /// [`Request::MagickGet`] and [`Request::MagickFetch`].
    MagickStickers(Vec<MagickEntry>),
    /// [`Request::MagickAdd`].
    MagickAdded(MagickAdd),
    /// [`Request::CatalogueList`].
    Packages(Vec<PackageInfo>),
    /// [`Request::TemplateList`].
    Templates(Vec<TemplateInfo>),
    /// [`Request::TemplateSave`].
    Template(TemplateInfo),
    /// [`Request::ExportRun`]: the job that is now running.
    Started(Started),
    /// [`Request::ExportStatus`].
    Job(JobStatus),
    /// [`Request::ModelsList`].
    #[cfg(feature = "speech")]
    Models(ModelsState),
    /// [`Request::WindowSeek`].
    WindowSeek(WindowSought),
    /// [`Request::PreviewFrame`] with an output: the file written.
    Written(Written),
    /// [`Request::PreviewFrame`] without one: the picture itself.
    Picture(Picture),
    /// Methods with nothing to say beyond having worked.
    Done(Done),
}

/// What `models.list` reports: every voice and transcriber model this
/// build knows, and which are on disk. The tts entries carry the voice
/// families their ids read with; the transcriber entries say which are
/// English-only.
#[cfg(feature = "speech")]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsState {
    /// The voice models, as the settings panel shows them.
    pub tts: Vec<concat_speech::tts::ModelStatus>,
    /// Every voice this build reads with: the id `tts_generate` takes as
    /// `voice`, the name it is called by, and the family whose model must
    /// be on disk before it can speak. Published because it never was:
    /// the settings panel's own voice table was built on every status
    /// read and thrown away by this reply, so an agent that wanted to
    /// speak had to guess that 8 meant af_river - or read the source.
    pub voices: Vec<concat_speech::tts::VoiceInfo>,
    /// The transcriber models.
    pub transcriber: Vec<concat_speech::transcribe::ModelStatus>,
    /// The sound sets: CLAP and YAMNet, and the three generators. The ids
    /// are the ones `models.download` takes with `kind: "sound"`.
    pub sound: Vec<SoundModelStatus>,
    /// The picture reader's first-edit set, one row the same shape as the
    /// sound rows: the id is the one `models.download` takes with
    /// `kind: "picture"`. Absent from nothing - a machine that has not
    /// fetched it is shown the row missing, never told it is not there.
    pub visual: Vec<SoundModelStatus>,
    /// The local vision critic's profiles, one row each: the ids are the
    /// ones `models.download` takes with `kind: "vlm"` and `local_vlm`
    /// takes as `profile`. The default profile rides the whole-registry
    /// download, so the one setup call a cold machine makes covers the
    /// critic's weights too.
    pub vlm: Vec<SoundModelStatus>,
}

/// One downloadable sound set, as `models.list` shows it: a row of the
/// settings sheet, and a `models.download` id.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundModelStatus {
    /// The row id: `sound-models`, `sfx-small`, `sfx-large` or `bgm`.
    pub id: String,
    /// What the set is for.
    pub label: String,
    /// The licence every file in it comes under.
    pub licence: String,
    /// The bytes a full set takes.
    pub bytes: u64,
    /// The bytes still to fetch.
    pub missing_bytes: u64,
    /// Whether every file is on disk and whole.
    pub downloaded: bool,
}

/// What a successful `window.seek` answers: where the playhead now is,
/// and the project whose timeline it moved on.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSought {
    /// The project folder the window holds.
    pub path: String,
    /// Where the playhead is now, in seconds.
    pub time: f64,
}

/// The OpenVid library's state, as `openvid.status` reports it and
/// `openvid.prepare` starts it towards.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenvidState {
    /// "missing" (the index is not on this machine yet; `openvid.prepare`
    /// brings it), "downloading", "ready", or "failed" (with `error`).
    pub state: String,
    /// How far the download has got, 0-100.
    pub percent: u32,
    /// How many clips the library holds, when it is ready.
    pub rows: Option<u64>,
    /// How many clips' frame sizes have been measured so far - the honest
    /// number behind the orientation filter.
    pub measured: u64,
    /// The semantic half of `openvid.search`: the local MobileCLIP2-S0
    /// model that re-orders a relevance page by what the clips show.
    /// Its absence is not an error - BM25 alone answers - but a director
    /// that knows it is missing can lean on `stock_contact_sheet` for
    /// the looking instead of trusting an unranked page.
    pub rerank: OpenvidRerank,
    /// Why the library is not usable, when it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The semantic rerank's state, as `openvid.status` reports it: whether
/// the two MobileCLIP2-S0 ONNX files are on this machine, and where to
/// put them when they are not. The same directories `analysis/rerank.py`
/// looks in, so what this reports is what the search will do.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenvidRerank {
    /// Whether both ONNX files are in place, so the rerank runs.
    pub available: bool,
    /// Where the files were found, or where to put them, as a path a
    /// person can act on.
    pub dir: String,
    /// The two files it looks for, named for the message that names them.
    pub files: [&'static str; 2],
}

/// What `openvid.search` found.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenvidFound {
    /// The clips, `limit` of them from `offset` in the order asked for.
    pub clips: Vec<OpenvidClip>,
    /// How many match in all, this page aside.
    pub total: u64,
    /// The search's sticky notes, one line each: how the semantic pool
    /// joined this page, or why it did not - no embeddings file, a query
    /// vector of another width, a first page it does not join. A search
    /// that asked for no meaning carries no notes at all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// One clip of the OpenVid library, as every `openvid` method hands it
/// back. Everything but `localPath` comes from the library's index;
/// `localPath` says where the clip's MP4 was fetched to, when it has been.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenvidClip {
    /// The clip's id in the library, and the id every verb takes back.
    pub id: i64,
    /// The clip's file name, without its extension.
    pub name: String,
    /// What the clip shows, in the dataset's own words.
    pub caption: String,
    /// Visual quality, 0-6, higher better.
    pub aesthetic: f64,
    /// How much moves, higher more.
    pub motion: f64,
    /// Frame-to-frame stability, 0-1, higher steadier.
    pub temporal: f64,
    /// "static", "zoom_in", "pan_left+tilt_up", ... .
    pub camera: String,
    /// Frames a second.
    pub fps: f64,
    /// Seconds.
    pub seconds: f64,
    /// The MP4's size in bytes: what fetching the clip costs.
    pub bytes: u64,
    /// The shelf the clip came from: "pixabay", "pexels", "celebv" or
    /// "other".
    pub source: String,
    /// Width and height once read from the clip's own MP4 header, and not
    /// before: `[512, 512]`, or absent when not yet measured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dims: Option<(u32, u32)>,
    /// The clip's semantic closeness to the query vector, when the
    /// search brought one and this clip was scored against it: the
    /// cosine of the two vectors. `None` is "not scored", never 0
    /// dressed as one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub semantic: Option<f64>,
    /// Where the clip's MP4 is on this machine, once fetched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
}

impl OpenvidClip {
    /// The library's own clip, as the API hands it back: the same
    /// numbers, the shelf and the frame size as words, and - when the
    /// clip's bytes are on this machine - where they are.
    pub fn of(
        clip: &concat_host::openvid::Clip,
        dims: Option<(u32, u32)>,
        local: Option<&std::path::Path>,
    ) -> OpenvidClip {
        OpenvidClip {
            id: clip.id,
            name: clip.name.clone(),
            caption: clip.caption.clone(),
            aesthetic: clip.aesthetic,
            motion: clip.motion,
            temporal: clip.temporal,
            camera: clip.camera.clone(),
            fps: clip.fps,
            seconds: clip.seconds,
            bytes: clip.bytes,
            source: match clip.source {
                concat_host::openvid::Source::Pixabay => "pixabay",
                concat_host::openvid::Source::Pexels => "pexels",
                concat_host::openvid::Source::CelebV => "celebv",
                concat_host::openvid::Source::Other => "other",
            }
            .to_owned(),
            dims,
            semantic: clip.semantic,
            local_path: local.map(|path| path.to_string_lossy().into_owned()),
        }
    }
}

/// What `openvid.import` did.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenvidImport {
    /// The media ids the clips were given in the project's bin, in the
    /// order the ids were given in.
    pub media_ids: Vec<String>,
    /// The project as it now stands.
    pub view: Box<EditorView>,
}

/// What `stock.search` found, on the live rights-cleared shelves.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockFound {
    /// The hits, normalized out of the provider's own dialect: what they
    /// show, how long they run, the file chosen for them, the licence
    /// they carry.
    pub hits: Vec<StockHit>,
    /// How many match in all, this page aside.
    pub total: u64,
    /// Which shelf answered: "pexels" or "pixabay".
    pub provider: String,
    /// What the shelf's licence allows - the words every hit's own
    /// licence field repeats, said once for the page.
    pub license: String,
}

/// One clip of a live shelf, as every `stock` method hands it back.
/// The `url` is the exact file the sizes describe - the thing `fetch`
/// and `import` take back, so a hit and its verbs agree.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockHit {
    /// The clip's id on its shelf, and the id every verb takes back.
    pub id: String,
    /// Which live shelf: "pexels" or "pixabay".
    pub provider: String,
    /// What the clip shows, in the provider's own words.
    pub caption: String,
    /// A name for the bin: the caption's first words, as a file name
    /// can carry them.
    pub name: String,
    /// How long the clip runs, seconds.
    pub seconds: f64,
    /// The chosen file's frame width.
    pub width: u32,
    /// The chosen file's frame height.
    pub height: u32,
    /// The chosen file's frame rate, when the provider said one.
    pub fps: Option<f64>,
    /// The download URL of the chosen file - the exact thing
    /// `stock.fetch` and `stock.import` take.
    pub url: String,
    /// The provider's own thumbnail of the clip.
    pub preview: String,
    /// Who shot it, when the provider named them.
    pub author: String,
    /// Whether this hit is a still from the photo aisle: a still lands
    /// as an image clip that holds its frame for the gap it fills, and
    /// no run of seconds constrains it.
    pub photo: bool,
    /// The licence the clip carries, spelled by the shelf itself.
    pub license: String,
    /// The clip's MP4 is already in this machine's cache.
    pub cached: bool,
    /// Where it is, when it is: the cache path a second fetch answers
    /// with without another round trip.
    pub local_path: Option<String>,
}

/// What `stock.fetch` did.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockFetched {
    /// The clip's id on its shelf.
    pub id: String,
    /// Which live shelf: "pexels" or "pixabay".
    pub provider: String,
    /// Where the clip's MP4 landed on this machine.
    pub path: String,
    /// The bytes that landed, when the shelf's own headers said.
    pub bytes: u64,
}

/// What `stock.import` did.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockImported {
    /// The media id the clip was given in the project's bin.
    pub media_ids: Vec<String>,
    /// The licence the clip carries, the words the import stands on.
    pub license: String,
    /// Who shot the clip, when the search named them: the credit the
    /// licence asks to keep, now written into the document beside the
    /// file and carried back here for the receipt's own record.
    pub author: String,
    /// The project as it now stands.
    pub view: Box<EditorView>,
}

/// What `sounds.search` found.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundsFound {
    /// The sounds, `limit` of them from `offset`, best match first -
    /// by where the query's words matched - or in manifest order
    /// when the query is empty.
    pub sounds: Vec<SoundEntry>,
    /// How many match in all, this page aside.
    pub total: u64,
}

/// One sound of the built-in library, as every `sounds` method hands it
/// back. Everything but `localPath` comes from the manifest; `localPath`
/// says where the sound's file is on this machine, when it has been
/// downloaded already.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundEntry {
    /// The sound's id in the library, and the id `sounds.add` takes back.
    pub id: String,
    /// What the shelf's row shows.
    pub name: String,
    /// Whoosh, Impact, Riser, Ambience, Music, UI, Motion, Notification,
    /// Keyboard, Digital, Foley or Writing.
    pub category: String,
    /// Words the search narrows by, beyond the name.
    pub tags: Vec<String>,
    /// Seconds.
    pub duration: f64,
    /// The file's size in bytes: what downloading the sound costs.
    pub bytes: u64,
    /// CC0-1.0: the licence every sound in the library carries.
    pub license: String,
    /// Who made it.
    pub author: String,
    /// What the sound is, in a sentence: what a person hears told to the
    /// one who cannot. Empty when the manifest carries none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// What the sound is for, as short lines the manifest carries:
    /// "Whip pans", "Fast cuts between scenes". Empty when it carries
    /// none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub use_for: Vec<String>,
    /// Seconds into the file the sound lands its peak: where a move
    /// should meet it, when the manifest says - place the sound this
    /// much before the moment it is for. Absent when it does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_at: Option<f64>,
    /// Where the sound's file is on this machine, once downloaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
}

/// What `sounds.add` did.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundsAdded {
    /// The media id the sound was given in the project's bin.
    pub media_id: String,
    /// The clip's id, when the sound was laid on a lane.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip_id: Option<String>,
    /// Where the sound's copy landed inside the project.
    pub file: String,
    /// The project as it now stands.
    pub view: Box<EditorView>,
}

/// The background-music library's state, as `bgm.status` reports it and
/// `bgm.prepare` starts it towards. Both shelves, because a search reads
/// both.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BgmState {
    /// The FreePD shelf (the Internet Archive's mirror of Kevin MacLeod's
    /// CC0 library): "missing", "loading" (with that shelf's `percent`),
    /// "ready" or "failed" (with `freepdError`).
    pub freepd: String,
    /// The Lo-Fi shelf (Moby's MobyGratis instrumentals, as the OpenLo-Fi
    /// pack): "missing", "loading" (with that shelf's `percent`), "ready"
    /// or "failed" (with `lofiError`).
    pub lofi: String,
    /// How far the slower shelf's one-time work has got, 0-100: the Lo-Fi
    /// census, which measures every track's place and length out of the
    /// pack's zip with one small ranged read a track.
    pub percent: u32,
    /// How many tracks the FreePD shelf holds, when it is ready.
    pub freepd_tracks: Option<u64>,
    /// How many tracks the Lo-Fi shelf holds, when it is ready.
    pub lofi_tracks: Option<u64>,
    /// Why a shelf is not usable, when it is not. The shelf's own name
    /// prefixes the words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// What `bgm.search` found.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BgmFound {
    /// The tracks, `limit` of them from `offset` in the order asked for.
    pub tracks: Vec<BgmTrack>,
    /// How many match in all, this page aside.
    pub total: u64,
}

/// The licence a music shelf's tracks carry, as every `bgm` method
/// states it: the one fact a monetised edit needs before it shops
/// here. FreePD is Kevin MacLeod's CC0 library; the Lo-Fi shelf is
/// Moby's MobyGratis instrumentals, free for non-commercial use only
/// (docs/STOCK_LICENSING.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum BgmLicense {
    /// CC0 1.0: no attribution required, commercial use permitted.
    #[serde(rename = "CC0-1.0")]
    Cc0,
    /// MobyGratis: free for non-commercial use only - never in a
    /// monetised or client edit.
    #[serde(rename = "MobyGratis-NonCommercial")]
    MobyGratisNonCommercial,
}

impl BgmLicense {
    /// Which shelf's terms a track carries.
    pub fn of(source: concat_host::bgm::Source) -> BgmLicense {
        match source {
            concat_host::bgm::Source::FreePd => BgmLicense::Cc0,
            concat_host::bgm::Source::Lofi => BgmLicense::MobyGratisNonCommercial,
        }
    }

    /// Whether a monetised edit may use a track under these terms.
    pub fn permits_commercial_use(self) -> bool {
        matches!(self, BgmLicense::Cc0)
    }
}

/// One track of the background-music library, as every `bgm` method hands
/// it back. Everything but `localPath` comes from the shelf's catalog; the
/// bytes arrive only when the track is fetched.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BgmTrack {
    /// The track's id, and the id every verb takes back.
    pub id: String,
    /// Which shelf the track is on: "freepd" or "lofi".
    pub source: String,
    /// What the card says.
    pub title: String,
    /// Who made it, when the catalog says.
    pub artist: String,
    /// The shelf's own grouping, lowercase: "upbeat", "comedy",
    /// "late-night", ... .
    pub category: String,
    /// Seconds, as the catalog gives them; `0` when the Lo-Fi census
    /// could not measure a track, and a duration filter passes such a
    /// track by rather than guessing at it.
    pub seconds: f64,
    /// The track's size in bytes: what fetching it costs.
    pub bytes: u64,
    /// The licence the track's shelf carries: `CC0-1.0` (FreePD) or
    /// `MobyGratis-NonCommercial` (the Lo-Fi shelf) - the one fact a
    /// monetised edit needs before it shops here, and what
    /// `bgm.import`'s `monetized` gate refuses on.
    pub license: BgmLicense,
    /// Where the track's file is on this machine, once fetched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
}

impl BgmTrack {
    /// The library's own track, as the API hands it back: the same
    /// numbers, the shelf as a word, and - when the track's bytes are on
    /// this machine - where they are.
    pub fn of(track: &concat_host::bgm::Track, local: Option<&std::path::Path>) -> BgmTrack {
        BgmTrack {
            id: track.id.clone(),
            source: match track.source {
                concat_host::bgm::Source::FreePd => "freepd",
                concat_host::bgm::Source::Lofi => "lofi",
            }
            .to_owned(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            category: track.category.clone(),
            seconds: track.duration,
            bytes: track.bytes,
            license: BgmLicense::of(track.source),
            local_path: local.map(|path| path.to_string_lossy().into_owned()),
        }
    }
}

/// What `bgm.import` did.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BgmImport {
    /// The media ids the tracks were given in the project's bin, in the
    /// order the ids were given in.
    pub media_ids: Vec<String>,
    /// The project as it now stands.
    pub view: Box<EditorView>,
}

/// The sticker library's state, as `magick.status` reports it and
/// `magick.prepare` starts it towards. The one shelf, in the field the
/// wire has always carried.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MagickState {
    /// The sticker shelf - Microsoft's Fluent Emoji, 1,285 3D PNGs under
    /// the MIT licence: "missing", "downloading" (with `percent`),
    /// "ready" or "failed" (with `error`).
    pub magick: String,
    /// How far the shelf's download has got, 0-100.
    pub percent: u32,
    /// How many pictures the shelf holds, when it is ready.
    pub magick_rows: Option<u64>,
    /// Why the shelf is not usable, when it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// What `magick.search` found.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MagickFound {
    /// The stickers, `limit` of them from `offset`, best match first.
    pub stickers: Vec<MagickEntry>,
    /// How many match in all, this page aside.
    pub total: u64,
}

/// One picture of the sticker library, as every `magick` method hands it
/// back. Everything but `localPath` comes from the shelf's index; the
/// picture's own bytes arrive only when it is fetched.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MagickEntry {
    /// The picture's id in the library, and the id every verb takes
    /// back.
    pub id: String,
    /// Which shelf it is on: "fluent".
    pub source: String,
    /// What the picture shows, in the set's own words: the CLDR name
    /// the search read.
    pub subject: String,
    /// The licence the picture carries, as the index read it: "MIT" for
    /// every emoji in the set. A field, not a footnote, so the answer
    /// to "can this ship" travels with the result.
    pub license: String,
    /// Where the picture's PNG is on this machine, once fetched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
}

impl MagickEntry {
    /// The library's own sticker, as the API hands it back: the same
    /// words, the shelf as a word, and - when the picture's bytes are on
    /// this machine - where they are.
    pub fn of(
        sticker: &concat_host::magick::Sticker,
        local: Option<&std::path::Path>,
    ) -> MagickEntry {
        MagickEntry {
            id: sticker.id.clone(),
            source: match sticker.source {
                concat_host::magick::Source::Fluent => "fluent",
            }
            .to_owned(),
            subject: sticker.subject.clone(),
            license: sticker.license.clone(),
            local_path: local.map(|path| path.to_string_lossy().into_owned()),
        }
    }
}

/// What `magick.add` did.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MagickAdd {
    /// The media id the picture was given in the project's bin.
    pub media_id: String,
    /// The clip's id, when the picture was laid on a lane.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip_id: Option<String>,
    /// Where the picture's copy landed inside the project.
    pub file: String,
    /// The project as it now stands.
    pub view: Box<EditorView>,
}

/// The build and the contract it speaks.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    /// [`API_VERSION`].
    pub api_version: String,
    /// The Concat build.
    pub concat: String,
    /// Where this machine keeps recents, templates and models.
    pub dirs: Dirs,
    /// What this build serves, as names a caller tests for membership:
    /// what the API itself provides in every build, `events`, and what
    /// only some builds do, `gpu` when frames composite on one; then what
    /// the transport around it adds, `json-rpc`, `unix-socket` and `grpc`
    /// for each of the socket transports listening. A name absent from
    /// the list is not served, whatever the build; a name added later is
    /// not a version bump, so a caller ignores names it does not know.
    pub capabilities: Vec<String>,
}

/// The app's directories, as paths.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dirs {
    /// Small state: recents, settings, the template library.
    pub config: String,
    /// Large state: downloaded models, painted titles.
    pub data: String,
}

impl From<&AppDirs> for Dirs {
    fn from(dirs: &AppDirs) -> Self {
        Dirs {
            config: dirs.config.to_string_lossy().into_owned(),
            data: dirs.data.to_string_lossy().into_owned(),
        }
    }
}

/// A file the API wrote.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Written {
    /// The file's path.
    pub path: String,
    /// Its picture size.
    pub width: u32,
    /// Its picture size.
    pub height: u32,
}

/// A job the API has begun. Every event about it carries `job`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    /// The job's name, unique for the life of the API: "j1", "j2", ...
    pub job: String,
    /// The project it works on.
    pub path: String,
    /// The file it will write.
    pub output: String,
}

/// Where a job is in its life.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    /// Still working.
    Running,
    /// Wrote its file.
    Done,
    /// Stopped by [`Request::ExportCancel`].
    Cancelled,
    /// Ended without its file; `error` says why.
    Failed,
}

/// How one job stands: [`Request::ExportStatus`]'s reply.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobStatus {
    /// The job's name.
    pub job: String,
    /// The project it works on.
    pub path: String,
    /// The file it writes.
    pub output: String,
    /// Running, or how it ended.
    pub state: JobState,
    /// What it is doing: "cutout" while masks are found, "stabilize" while
    /// shake is measured, then "rendering", "mixing audio" and "muxing".
    /// Absent until it has said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Frames rendered, in the video stage.
    pub frame: i64,
    /// Frames in all, in the video stage; 0 until known.
    pub total: i64,
    /// How far along the current stage is, `0..=1`; 1 once done.
    pub fraction: f64,
    /// The written file's picture size, once done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The written file's picture size, once done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Why it failed, or that it was cancelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ApiError>,
    /// What the job is, for an ask that picks by kind: "export",
    /// "transcribe", "tts", "models", or the analysis's own name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

impl JobStatus {
    /// A job that has just begun.
    pub fn running(job: &str, path: &str, output: &str) -> JobStatus {
        JobStatus {
            job: job.to_owned(),
            path: path.to_owned(),
            output: output.to_owned(),
            state: JobState::Running,
            stage: None,
            frame: 0,
            total: 0,
            fraction: 0.0,
            width: None,
            height: None,
            error: None,
            kind: None,
        }
    }

    /// A job that has just begun, saying what it is: `kind` is the word
    /// [`Request::ExportStatus`](crate::Request::ExportStatus) picks a
    /// path's job by, because a whole run starts more than one job on
    /// the same file and "the newest" is not always the one being asked
    /// for.
    pub fn running_as(job: &str, path: &str, output: &str, kind: &str) -> JobStatus {
        let mut status = JobStatus::running(job, path, output);
        status.kind = Some(kind.to_owned());
        status
    }
}

/// A frame handed back without touching the disk.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    /// Its picture size.
    pub width: u32,
    /// Its picture size.
    pub height: u32,
    /// The PNG, base64 in the standard alphabet with padding.
    pub png: String,
}

/// The empty reply, an object so every reply is one.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Done {}

/// One effect package, as a caller building a chain needs it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageInfo {
    /// The id a clip's chain stores, `author.name`.
    pub id: String,
    /// What the catalogue card says.
    pub name: String,
    /// "effect", "filter", "audio", "transition" or "generator".
    pub kind: String,
    /// The shelf the card sits on.
    pub category: String,
    /// A sentence about it.
    pub description: String,
    /// The parameter the simple view shows as the one slider, if any.
    pub intensity: Option<String>,
    /// The knobs, in the order the inspector shows them.
    pub params: Vec<ParamInfo>,
}

/// One parameter of a package.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamInfo {
    /// The key a chain entry's `params` stores it under.
    pub key: String,
    /// What the control is labelled.
    pub label: String,
    /// "float", "int", "bool", "enum", "color" or "point".
    #[serde(rename = "type")]
    pub kind: String,
    /// Lowest value.
    pub min: f64,
    /// Highest value.
    pub max: f64,
    /// The value an untouched control means.
    pub default: f64,
    /// Slider increment; 0 means continuous.
    pub step: f64,
    /// Displayed after the number.
    pub unit: String,
    /// Whether the control can carry keyframes.
    pub animate: bool,
    /// For "enum": the values the document may hold.
    pub values: Vec<f64>,
    /// For "enum": what each value is called, in `values` order.
    pub labels: Vec<String>,
}

/// Why a request has no reply, as a program reads it. The JSON-RPC number
/// each maps to is [`ErrorCode::number`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// The line was not JSON.
    Parse,
    /// The JSON was not a request: a missing or ill-typed field, a value
    /// out of range.
    Invalid,
    /// The method named is not one this API carries. JSON-RPC 2.0's own
    /// -32601, so a spec-strict client that keys on the difference
    /// between "no such method" and "bad parameters" is answered
    /// honestly.
    MethodNotFound,
    /// The project named is not open; open it first.
    NotOpen,
    /// A job, template or package named does not exist.
    NotFound,
    /// The edit layer said no. The message is the sentence the window
    /// would show, and the state is as it was.
    Refused,
    /// A one-at-a-time job is already running.
    Busy,
    /// The job was stopped by [`Request::ExportCancel`].
    Cancelled,
    /// The transport wanted a token and did not get the right one. Never
    /// raised by the API itself.
    Unauthorized,
    /// Everything else: a file that could not be read or written, a decode
    /// that failed, a model that did not download.
    Failed,
}

impl ErrorCode {
    /// The code's JSON-RPC 2.0 number: the standard ones for the standard
    /// meanings, and server-defined ones (-32000 downwards) for the rest.
    pub fn number(self) -> i64 {
        match self {
            ErrorCode::Parse => -32700,
            ErrorCode::Invalid => -32600,
            ErrorCode::MethodNotFound => -32601,
            ErrorCode::Failed => -32000,
            ErrorCode::NotOpen => -32001,
            ErrorCode::NotFound => -32002,
            ErrorCode::Refused => -32003,
            ErrorCode::Busy => -32004,
            ErrorCode::Cancelled => -32005,
            ErrorCode::Unauthorized => -32006,
        }
    }
}

/// A refusal: what kind, and the sentence a person would be shown.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    /// What kind of refusal.
    pub code: ErrorCode,
    /// The sentence.
    pub message: String,
}

impl ApiError {
    /// An error of `code` saying `message`.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> ApiError {
        ApiError {
            code,
            message: message.into(),
        }
    }

    /// [`ErrorCode::Invalid`].
    pub fn invalid(message: impl Into<String>) -> ApiError {
        ApiError::new(ErrorCode::Invalid, message)
    }

    /// [`ErrorCode::Failed`].
    pub fn failed(message: impl Into<String>) -> ApiError {
        ApiError::new(ErrorCode::Failed, message)
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

/// A request's outcome. `{"result": ...}` when it worked, `{"error":
/// {"code": ..., "message": ...}}` when it did not.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum Response {
    /// The reply.
    Result(Reply),
    /// Why there is none.
    Error(ApiError),
}

impl From<Result<Reply, ApiError>> for Response {
    fn from(result: Result<Reply, ApiError>) -> Self {
        match result {
            Ok(reply) => Response::Result(reply),
            Err(error) => Response::Error(error),
        }
    }
}

/// Something that happened to a job. A transport forwards these to every
/// caller as they come; each names its job and its project, so a caller
/// keeps the ones it asked for and ignores the rest.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all_fields = "camelCase")]
pub enum Event {
    /// A cutout's masks are being found ahead of an export.
    #[serde(rename = "cutout.progress")]
    CutoutProgress {
        /// The job.
        job: String,
        /// The project folder.
        path: String,
        /// The media being analysed.
        media_id: String,
        /// True while a model downloads, false while it runs.
        fetching: bool,
        /// How far along, `0..=1`.
        fraction: f32,
    },
    /// A stabilized clip's media is being measured ahead of an export.
    #[serde(rename = "stabilize.progress")]
    StabilizeProgress {
        /// The job.
        job: String,
        /// The project folder.
        path: String,
        /// The media being measured.
        media_id: String,
        /// How far along, `0..=1`.
        fraction: f32,
    },
    /// The export moved on.
    #[serde(rename = "export.progress")]
    ExportProgress {
        /// The job.
        job: String,
        /// The project folder.
        path: String,
        /// Frames done.
        frame: i64,
        /// Frames in total.
        total: i64,
        /// "video", "audio" or "mux".
        stage: String,
    },
    /// The export wrote its file. The job is over.
    #[serde(rename = "export.done")]
    ExportDone {
        /// The job.
        job: String,
        /// The project folder.
        path: String,
        /// The file written.
        output: String,
        /// Its picture size.
        width: u32,
        /// Its picture size.
        height: u32,
    },
    /// The export did not write its file. The job is over.
    #[serde(rename = "export.failed")]
    ExportFailed {
        /// The job.
        job: String,
        /// The project folder.
        path: String,
        /// Why: [`ErrorCode::Cancelled`] when asked to stop, otherwise what
        /// went wrong.
        error: ApiError,
    },
    /// An analysis or speech job ended with its result: `output` is the
    /// JSON it printed - a scene list, a beat grid, a transcript - or
    /// the file a voice was written to. The job is over.
    #[serde(rename = "analysis.done")]
    AnalysisDone {
        /// The job.
        job: String,
        /// What it worked on: the media it read, or the project.
        path: String,
        /// The result, as JSON text.
        output: String,
    },
    /// An analysis or speech job did not finish. The job is over.
    #[serde(rename = "analysis.failed")]
    AnalysisFailed {
        /// The job.
        job: String,
        /// What it worked on.
        path: String,
        /// Why: [`ErrorCode::Cancelled`] when asked to stop, otherwise what
        /// went wrong - a missing model, a missing Python extra.
        error: ApiError,
    },
}

impl Event {
    /// [`Event::ExportProgress`] for one report from the renderer.
    pub fn progress(job: &str, path: &str, progress: Progress) -> Event {
        Event::ExportProgress {
            job: job.to_owned(),
            path: path.to_owned(),
            frame: progress.frame,
            total: progress.total,
            stage: progress.stage.to_owned(),
        }
    }

    /// The job this event is about.
    pub fn job(&self) -> &str {
        match self {
            Event::CutoutProgress { job, .. }
            | Event::StabilizeProgress { job, .. }
            | Event::ExportProgress { job, .. }
            | Event::ExportDone { job, .. }
            | Event::ExportFailed { job, .. }
            | Event::AnalysisDone { job, .. }
            | Event::AnalysisFailed { job, .. } => job,
        }
    }
}
