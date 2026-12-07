// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Engines: how a comp becomes frames.
//!
//! Three implementations, one trait, and the timeline never knows which one
//! drew a comp:
//!
//! - [`EngineKind::Native`] - the project's own compositor. No sidecar, no
//!   extra install, and the default for everything the native path can draw.
//! - [`EngineKind::Chromium`] - the chromium motion engine: headless
//!   Chromium driven over CDP against a frozen virtual clock, spoken to
//!   over its JSON timeline and its `--format json` report. It is what
//!   makes design-grade markup comps possible - the whole web platform,
//!   not a browserless subset - and it is the default engine for comps
//!   that carry markup.
//! - [`EngineKind::Lottie`] - a Lottie or dotLottie file rasterised to RGBA
//!   frames. The importer for motion graphics made elsewhere.
//!
//! Choosing is a preference, not a dependency: a project records the engine
//! and its version in the bake manifest, so re-opening an old project on a
//! machine without that engine fails loudly at bake time with the frames still
//! in the cache, rather than quietly drawing something else.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::comp::Comp;

/// Which engine draws a comp.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EngineKind {
    /// The project's own compositor: `concat-render` plus `concat-text`.
    Native,
    /// The chromium motion engine: the `geneva-chromium` wrapper driving
    /// headless Chromium. Documents written before the swap recorded this
    /// engine as `"geneva"`, which still deserialises here as this same
    /// engine - one engine, two historical spellings of its name.
    #[serde(alias = "geneva")]
    Chromium,
    /// A Lottie or dotLottie player.
    Lottie,
}

impl EngineKind {
    /// Every engine, in the order the editor lists them.
    pub const ALL: [EngineKind; 3] = [EngineKind::Chromium, EngineKind::Native, EngineKind::Lottie];

    /// The name used in documents, settings and diagnostics.
    pub fn as_str(self) -> &'static str {
        match self {
            EngineKind::Native => "native",
            EngineKind::Chromium => "chromium",
            EngineKind::Lottie => "lottie",
        }
    }

    /// Whether this engine is the one that draws markup.
    pub fn draws_markup(self) -> bool {
        matches!(self, EngineKind::Chromium)
    }
}

/// What this install prefers, and where to find the sidecar.
///
/// Chromium is the default: it is the engine that draws a comp as written,
/// including the CSS a template or an agent authors, and it costs one
/// wrapper plus a headless browser the engine's installer stages. The
/// native engine takes over per comp when a project asks it to, or when
/// the engine is not installed.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct EnginePreference {
    /// The engine to use for a comp that does not name one.
    pub default: EngineKind,
    /// Where the chromium engine's wrapper lives, when it is not on `PATH`.
    #[serde(alias = "geneva")]
    pub chromium: Option<PathBuf>,
    /// Where bakes are cached. `None` means the project's own `cache/comps`.
    pub cache: Option<PathBuf>,
}

impl Default for EnginePreference {
    fn default() -> Self {
        EnginePreference {
            default: EngineKind::Chromium,
            chromium: None,
            cache: None,
        }
    }
}

impl EnginePreference {
    /// The engine to draw `comp` with, given what this install can actually
    /// run and what the comp is made of.
    ///
    /// A comp of nothing but shapes, images and text does not need the
    /// sidecar, so on a machine without one it falls back to the native
    /// engine - the comps it can draw - rather than failing to open the
    /// project. A comp with markup does not get that fallback: the native
    /// engine cannot draw markup, so keeping Chromium makes the bake fail
    /// loudly with the sidecar's install instructions in the message
    /// rather than quietly drawing something else. Asking for an engine
    /// that is not installed is not an error here: it becomes one at bake
    /// time, with the comp's id in the message.
    pub fn engine_for(&self, comp: &Comp, chromium_available: bool) -> EngineKind {
        if self.default == EngineKind::Chromium && !comp.needs_markup() {
            // Prefer the native compositor when Chromium's own mapper says a
            // feature would be dropped or approximated. This keeps the
            // default engine from silently trading fidelity for availability.
            if !chromium_available || !comp.chromium_inexpressible().is_empty() {
                return EngineKind::Native;
            }
        }
        self.default
    }

    /// The one-engine route for `comp`: the surface the product promises
    /// (Chromium by default) and the renderer that will actually draw it.
    ///
    /// The surface is what the user and the agent see; the renderer is the
    /// honest internal answer. A Chromium surface delegates native-only
    /// features to the native compositor instead of exposing a second
    /// engine choice, so a comp with paths, mattes, 3D, rigs or Lottie still
    /// bakes under the one engine name.
    pub fn route(&self, comp: &Comp, sidecar: Sidecar) -> Route {
        let mut delegated = comp.chromium_inexpressible();
        let markup = comp.needs_markup();
        let lottie = comp.needs_lottie();
        if lottie && !delegated.contains(&"a Lottie asset") {
            delegated.push("a Lottie asset");
        }

        if self.default != EngineKind::Chromium {
            return Route {
                surface: self.default,
                renderer: self.default,
                reason: RouteReason::Requested,
                delegated: Vec::new(),
                note: None,
            };
        }

        if markup {
            let reason = if delegated.is_empty() {
                RouteReason::Markup
            } else {
                RouteReason::MarkupWithUnsupported
            };
            let note = if !delegated.is_empty() {
                Some(
                    "this markup comp also uses features the flattened Chromium timeline cannot \
                     draw; Chromium will refuse the bake rather than silently degrade the output"
                        .to_owned(),
                )
            } else {
                match sidecar {
                    Sidecar::Ready => None,
                    Sidecar::Missing => Some(
                        "the chromium engine is not installed; this comp needs markup and \
                         will refuse the bake with its install instructions"
                            .to_owned(),
                    ),
                    Sidecar::Failing { failures } => Some(format!(
                        "the chromium engine failed {failures} times in the last minute; this comp needs \
                         markup, so it keeps Chromium and will refuse rather than draw the \
                         wrong thing"
                    )),
                }
            };
            return Route {
                surface: EngineKind::Chromium,
                renderer: EngineKind::Chromium,
                reason,
                delegated,
                note,
            };
        }

        if lottie {
            return Route {
                surface: EngineKind::Chromium,
                renderer: EngineKind::Native,
                reason: RouteReason::Lottie,
                delegated,
                note: Some(
                    "Chromium has no Lottie player; the one engine delegates this comp to the \
                     native rasterizer, which draws the vector/solid subset and warns about \
                     the rest"
                        .to_owned(),
                ),
            };
        }

        if !delegated.is_empty() {
            return Route {
                surface: EngineKind::Chromium,
                renderer: EngineKind::Native,
                reason: RouteReason::NativeOnly,
                delegated,
                note: Some(
                    "Chromium's flattened timeline would drop or approximate a native-only \
                     feature; the one engine delegates this comp to the native rasterizer \
                     to preserve fidelity"
                        .to_owned(),
                ),
            };
        }

        match sidecar {
            Sidecar::Ready => Route {
                surface: EngineKind::Chromium,
                renderer: EngineKind::Chromium,
                reason: RouteReason::Simple,
                delegated,
                note: None,
            },
            Sidecar::Missing => Route {
                surface: EngineKind::Chromium,
                renderer: EngineKind::Native,
                reason: RouteReason::SidecarMissing,
                delegated,
                note: Some(
                    "the chromium engine is not installed; drawing this comp on the native \
                     engine"
                        .to_owned(),
                ),
            },
            Sidecar::Failing { failures } => Route {
                surface: EngineKind::Chromium,
                renderer: EngineKind::Native,
                reason: RouteReason::SidecarFailing,
                delegated,
                note: Some(format!(
                    "the chromium engine failed {failures} times in the last minute; drawing this comp \
                     on the native engine while its circuit breaker is open"
                )),
            },
        }
    }

    /// The engine to draw `comp` with, given the sidecar's state *right
    /// now* - which is [`engine_for`] plus the circuit breaker: a sidecar
    /// that has failed three times in a minute is treated exactly like a
    /// missing one for every comp the native engine can draw, and the
    /// note a caller is asked to log says so, because a fallback nobody
    /// can see is a fallback nobody can trust.
    ///
    /// A markup comp keeps Chromium even on a tripped breaker, for the same
    /// reason it keeps it on a missing sidecar: the native engine cannot
    /// draw markup, and the honest answer is the refusal - now a fast
    /// one, answered by the breaker, rather than a minute spent learning
    /// the sidecar is not answering.
    pub fn choose(&self, comp: &Comp, sidecar: Sidecar) -> Choice {
        match sidecar {
            Sidecar::Ready => {
                let engine = self.engine_for(comp, true);
                let note = if engine == EngineKind::Native
                    && self.default == EngineKind::Chromium
                    && !comp.needs_markup()
                {
                    Some(
                        concat!(
                            "the chromium engine would drop or approximate a feature in this comp; ",
                            "drawing it on the native engine to preserve fidelity"
                        )
                        .to_owned(),
                    )
                } else if engine == EngineKind::Chromium
                    && self.default == EngineKind::Chromium
                    && comp.needs_markup()
                    && !comp.chromium_inexpressible().is_empty()
                {
                    Some(
                        concat!(
                            "this markup comp also uses native-only features; ",
                            "Chromium will refuse the bake rather than silently degrade the output"
                        )
                        .to_owned(),
                    )
                } else {
                    None
                };
                Choice { engine, note }
            }
            Sidecar::Missing => Choice {
                engine: self.engine_for(comp, false),
                note: (!comp.needs_markup() && self.default == EngineKind::Chromium).then(|| {
                    "the chromium engine is not installed; drawing this comp on the native \
                     engine"
                        .to_owned()
                }),
            },
            Sidecar::Failing { failures } => Choice {
                engine: self.engine_for(comp, false),
                note: (!comp.needs_markup() && self.default == EngineKind::Chromium).then(|| {
                    format!(
                        "the chromium engine failed {failures} times in the last minute; drawing this \
                         comp on the native engine while its circuit breaker is open"
                    )
                }),
            },
        }
    }
}

/// What state the Chromium sidecar is in, for [`EnginePreference::choose`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sidecar {
    /// Installed, versioned, and its breaker closed.
    Ready,
    /// Not installed, or not the binary it should be.
    Missing,
    /// Installed but failing: its circuit breaker is open, after three
    /// failures in a minute.
    Failing {
        /// How many failures tripped it.
        failures: usize,
    },
}

/// An engine choice, with the sentence to log when the choice is a
/// fallback: a fallback nobody can see is a fallback nobody can trust.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Choice {
    /// The engine to draw with.
    pub engine: EngineKind,
    /// Why, when the choice is news: `None` for the ordinary case.
    pub note: Option<String>,
}

/// Why a comp was routed to its renderer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteReason {
    /// A comp Chromium draws as written, with the sidecar ready.
    Simple,
    /// Markup: Chromium is the only engine that draws it.
    Markup,
    /// Markup plus a feature the flattened Chromium timeline cannot draw.
    MarkupWithUnsupported,
    /// A native-only feature (path, matte, 3D, rig, adjustment, effect...).
    NativeOnly,
    /// A Lottie node: Chromium has no player, native rasterlottie does.
    Lottie,
    /// The sidecar is not installed; native takes the comps it can draw.
    SidecarMissing,
    /// The sidecar's breaker is open; native takes the comps it can draw.
    SidecarFailing,
    /// The preference asked for a specific engine.
    Requested,
}

impl RouteReason {
    /// The stable word a reply or a log carries.
    pub fn as_str(self) -> &'static str {
        match self {
            RouteReason::Simple => "simple",
            RouteReason::Markup => "markup",
            RouteReason::MarkupWithUnsupported => "markup-with-unsupported",
            RouteReason::NativeOnly => "native-only",
            RouteReason::Lottie => "lottie",
            RouteReason::SidecarMissing => "sidecar-missing",
            RouteReason::SidecarFailing => "sidecar-failing",
            RouteReason::Requested => "requested",
        }
    }
}

/// The one-engine answer: what the product promises and what will draw it.
///
/// `surface` is the engine the user or agent asked for (Chromium by default).
/// `renderer` is the engine that will actually bake the comp. When they
/// differ, the one Chromium surface has delegated the comp to the native
/// rasterizer, and `reason`/`delegated` say exactly why.
#[derive(Clone, Debug, Serialize)]
pub struct Route {
    /// The product-facing engine.
    pub surface: EngineKind,
    /// The renderer that will draw the comp.
    pub renderer: EngineKind,
    /// Why this renderer was chosen.
    pub reason: RouteReason,
    /// Native-only features the Chromium surface delegated, when any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delegated: Vec<&'static str>,
    /// A human sentence for the reply, when the route is news.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// How a comp is to be baked.
#[derive(Clone, PartialEq, Debug)]
pub struct BakeRequest {
    /// Frame width; the comp's authoring width when `None`.
    pub width: Option<u32>,
    /// Frame height.
    pub height: Option<u32>,
    /// Frame rate; the comp's own when `None`.
    pub fps: Option<f64>,
    /// Keep the alpha channel: an overlay for a layer above.
    ///
    /// A key's field and a manifest's, honest about what it moves: the
    /// engines that bake RGBA honour it in the frames themselves, and a
    /// metadata-only engine (Chromium's PNG sequence is always RGBA, so the
    /// flag changes nothing it draws) still compares and stores it - the
    /// audit's finding 7, said where the field lives rather than left
    /// for a reader to mistake for a promise the renderer never made.
    pub alpha: bool,
    /// Encoder quality for engines that encode, 0 to 51, lower is better.
    pub crf: u8,
    /// Only these frames, for a parallel bake across machines.
    pub frames: Option<(u32, u32)>,
    /// Where the comp's asset paths resolve from - the folder the comp
    /// document lives in. Assets are copied from here into the bake, because
    /// an engine is never given a path that leaves its own directory.
    pub source_dir: std::path::PathBuf,
}

impl Default for BakeRequest {
    fn default() -> Self {
        BakeRequest {
            width: None,
            height: None,
            fps: None,
            alpha: true,
            crf: 18,
            frames: None,
            source_dir: std::path::PathBuf::new(),
        }
    }
}

impl BakeRequest {
    /// The width this bake will produce.
    pub fn width(&self, comp: &Comp) -> u32 {
        self.width.unwrap_or(comp.width)
    }

    /// The height this bake will produce.
    pub fn height(&self, comp: &Comp) -> u32 {
        self.height.unwrap_or(comp.height)
    }

    /// The frame rate this bake will produce.
    pub fn fps(&self, comp: &Comp) -> f64 {
        self.fps.unwrap_or(comp.fps)
    }
}

/// A finished bake: what is on disk, and enough about it to trust the cache.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Baked {
    /// The directory holding `0001.png` upwards.
    pub dir: PathBuf,
    /// How many frames were written.
    pub frames: usize,
    /// Frame width.
    pub width: u32,
    /// Frame height.
    pub height: u32,
    /// Frame rate.
    pub fps: f64,
    /// The comp's content hash, which is also the cache key.
    pub hash: u64,
    /// The content key of every **file** the bake consumed, when it
    /// consumed any: the comp's own hash covers the document, this covers
    /// the bytes it points at. A comp whose `logo.png` was re-saved under
    /// the same name is a different bake - the "changed logo, still the
    /// old logo" bug is a cache key that forgot the file. `None` on a
    /// comp with no assets, and on every manifest written before the
    /// field existed - which are exactly the asset-free entries it would
    /// otherwise have matched, so no cache in the wild misses for the
    /// upgrade.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<u64>,
    /// Which engine drew it.
    pub engine: EngineKind,
    /// Which version of that engine, so a cache entry can be invalidated when
    /// the engine changes.
    pub engine_version: String,
    /// Whether the frames carry alpha.
    pub alpha: bool,
    /// What the engine could not draw as written - the mapper's warnings,
    /// kept with the bake so a caller can show what a render skipped
    /// instead of logging it where nobody reads it. Empty when the comp was
    /// drawn whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// Set in memory when this bake answered from the cache instead of a
    /// fresh render; never persisted, so a manifest always reads as a
    /// description of the bake it was written for.
    #[serde(skip)]
    pub cached: bool,
}

impl Baked {
    /// The file name of frame `index`, 1-based, as the sequence writes it.
    pub fn frame_name(index: u32) -> String {
        format!("{index:04}.png")
    }

    /// The path of frame `index`, 1-based.
    pub fn frame_path(&self, index: u32) -> PathBuf {
        self.dir.join(Baked::frame_name(index))
    }
}

/// The content key of every **file** a bake consumed: the comp's own hash
/// covers the document, this covers the bytes it points at, and neither
/// alone is enough - an unchanged document over changed bytes is exactly
/// the stale bake the key exists to refuse. Sub-compositions point at files
/// of their own, so one scoped walk covers every scope. `None` on a comp
/// with no assets; a file that is not there hashes as `missing`, because a
/// bake that could not read an asset is a bake a later re-render with the
/// file present must not be served in place of.
pub fn bake_assets_key(comp: &Comp, source_dir: &Path) -> Option<u64> {
    let mut walk: BTreeMap<String, &str> = BTreeMap::new();
    fn gather<'a>(comp: &'a Comp, scope: &str, walk: &mut BTreeMap<String, &'a str>) {
        for (id, asset) in &comp.assets {
            walk.insert(format!("{scope}{id}"), asset.src.as_str());
        }
        for (name, sub) in &comp.comps {
            gather(sub, &format!("{scope}{name}::"), walk);
        }
    }
    gather(comp, "", &mut walk);
    if walk.is_empty() {
        return None;
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    eat(b"concat-motion/bake-assets/1");
    for (id, src) in &walk {
        eat(id.as_bytes());
        eat(b"\0");
        match crate::cache::stream_hash("concat-motion/bake-assets/1", &source_dir.join(src)) {
            Some(file) => eat(&file.to_le_bytes()),
            None => eat(b"missing"),
        }
    }
    Some(hash)
}

/// A bake that already sits in `dir`, when its manifest matches the comp,
/// the **assets the comp points at**, the engine, the engine's version,
/// the size, the rate and the alpha - and the frames it promises are
/// actually still on disk. The comp's hash is the document's key and the
/// assets key is the files' key; neither alone is enough, because an
/// unchanged document over changed bytes is exactly the stale bake this
/// check exists to refuse. Shared by every `CompEngine`: the manifest is
/// the same shape whichever engine wrote it, so the cache is too.
pub(crate) fn bake_cache_hit(
    dir: &Path,
    comp: &Comp,
    request: &BakeRequest,
    engine: EngineKind,
    version: &str,
) -> Option<Baked> {
    if request.frames.is_some() {
        // A ranged (parallel) bake is not a full cache entry; render it.
        return None;
    }
    let source_dir = if request.source_dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        request.source_dir.clone()
    };
    let manifest: Baked =
        serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json")).ok()?).ok()?;
    if manifest.hash != comp.hash()
        || manifest.assets != bake_assets_key(comp, &source_dir)
        || manifest.engine != engine
        || manifest.engine_version != version
        || manifest.width != request.width(comp)
        || manifest.height != request.height(comp)
        || manifest.fps != request.fps(comp)
        || manifest.alpha != request.alpha
        || manifest.frames == 0
    {
        return None;
    }
    // The manifest's own `dir` was written relative to wherever the bake
    // ran; count the frames where this caller says the bake lives, so a
    // moved project or a trimmed cache misses instead of lying.
    let frames_dir = dir.join("frames");
    let present = std::fs::read_dir(&frames_dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "png"))
        .count();
    if present < manifest.frames {
        return None;
    }
    let mut hit = manifest;
    hit.cached = true;
    // A served bake counts as used: the comps sweep keys on the
    // manifest's clock, and a hit that never touched it would be the
    // first evicted by its own popularity's opposite.
    crate::cache::touch_file(&dir.join("manifest.json"));
    Some(hit)
}

/// Whether an engine can run here.
#[derive(Clone, PartialEq, Debug)]
pub struct Probe {
    /// Whether it can.
    pub available: bool,
    /// Its version, when it reports one.
    pub version: Option<String>,
    /// What was found, for the settings page and for a bug report.
    pub detail: String,
}

/// One way of drawing a comp.
pub trait CompEngine {
    /// Which engine this is.
    fn kind(&self) -> EngineKind;

    /// Whether it can run on this machine, and what version it is.
    fn probe(&self) -> Probe;

    /// Draw every frame of `comp` into `dir`, and say what was written.
    ///
    /// The frames are PNGs with alpha, which is the one shape every engine
    /// and every downstream consumer agrees on: the compositor samples them
    /// like any other picture, and the sidecar encodes them to a video file
    /// when a project wants one. Alpha is the PNG sequence's to keep: the
    /// sidecar's video codecs - H.264, VP9, ProRes - carry none, which the
    /// agent CLI's `--encode` says as a note on every transparent comp.
    fn bake(&self, comp: &Comp, request: &BakeRequest, dir: &Path) -> Result<Baked, MotionError>;

    /// Draw one frame at `at` seconds, for the stage's scrub and for a
    /// poster.
    ///
    /// `source_dir` is where the comp's asset paths resolve from - the
    /// folder the comp document lives in - which a frame needs as much as a
    /// bake does: without it a comp that points at a picture stages nothing
    /// and frames with a hole where the picture was.
    fn frame(
        &self,
        comp: &Comp,
        at: f64,
        width: Option<u32>,
        source_dir: &Path,
    ) -> Result<PathBuf, MotionError>;
}

/// What went wrong.
#[derive(Debug)]
pub enum MotionError {
    /// The document is wrong. The diagnostics point into it.
    Invalid {
        /// What is wrong, where, and what to do.
        diagnostics: Vec<crate::comp::Diagnostic>,
    },
    /// An engine that is not installed, or not where the setting says.
    Missing {
        /// Which engine.
        engine: EngineKind,
        /// What was looked for.
        detail: String,
    },
    /// An engine ran and refused.
    Engine {
        /// The engine's own diagnostic code, e.g. `E302`.
        code: Option<String>,
        /// What it said.
        message: String,
        /// Where in the document it stopped, as the engine names it: a
        /// JSON pointer into the timeline (`/layers/1/clips/1/start`),
        /// or a file and line for a markup problem.
        path: Option<String>,
        /// What it suggested.
        help: Option<String>,
    },
    /// An engine call outlived its limit and was killed. The process is
    /// gone and the call abandoned - nothing hangs, and the caller hears
    /// which call, and after how long.
    TimedOut {
        /// What the call was: `rendering`, `planning`, `probing`...
        what: String,
        /// The per-call limit that was reached, in seconds.
        limit: f64,
    },
    /// The circuit breaker around an engine is open: it failed too many
    /// times too close together, and further calls are refused for a
    /// while rather than spent on a sidecar that is not answering. The
    /// message says what to do - a comp the native compositor can draw
    /// is drawn by it; a markup comp or a reel waits for the breaker to
    /// close (or for the sidecar to be fixed).
    CircuitOpen {
        /// How many failures tripped it.
        failures: usize,
        /// The window they happened in, in seconds.
        window: f64,
    },
    /// A file could not be written or read.
    Io {
        /// What was being done.
        doing: String,
        /// The path involved.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The comp asks for something this engine cannot draw.
    Unsupported {
        /// The node's id.
        node: String,
        /// What it is.
        what: String,
        /// Which engine refused.
        engine: EngineKind,
    },
}

impl std::fmt::Display for MotionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MotionError::Invalid { diagnostics } => {
                write!(f, "the comp is not valid: {} problem(s)", diagnostics.len())?;
                for diagnostic in diagnostics.iter().take(4) {
                    write!(f, "; {}: {}", diagnostic.path, diagnostic.message)?;
                }
                Ok(())
            }
            MotionError::Missing { engine, detail } => {
                write!(f, "{} is not available: {detail}", engine.as_str())
            }
            MotionError::Engine {
                code,
                message,
                path,
                help,
            } => {
                match code {
                    Some(code) => write!(f, "{code}: {message}")?,
                    None => write!(f, "{message}")?,
                }
                if let Some(path) = path {
                    write!(f, " (at {path})")?;
                }
                if let Some(help) = help {
                    write!(f, " ({help})")?;
                }
                Ok(())
            }
            MotionError::TimedOut { what, limit } => write!(
                f,
                "the chromium engine did not finish {what} within {limit:.1}s and was killed - the call \
                 is abandoned, not hung"
            ),
            MotionError::CircuitOpen { failures, window } => write!(
                f,
                "the chromium engine has failed {failures} times in the last {window:.0}s and its circuit \
                 breaker is open: calls are refused for a while instead of spent on a sidecar \
                 that is not answering. A comp without markup is drawn by the native \
                 engine meanwhile; a markup comp or a reel waits for the breaker to close"
            ),
            MotionError::Io {
                doing,
                path,
                source,
            } => {
                write!(f, "{doing} {}: {source}", path.display())
            }
            MotionError::Unsupported { node, what, engine } => {
                write!(f, "{} cannot draw {what} (node {node:?})", engine.as_str())
            }
        }
    }
}

impl std::error::Error for MotionError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::{Blend, Comp, HtmlExtra, Length, Node, NodeKind, Paint, Rgba, Transform};

    fn comp_with(kind: NodeKind) -> Comp {
        Comp {
            format: crate::comp::FORMAT,
            id: "t".into(),
            name: String::new(),
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration: 2.0,
            background: Rgba::new(0.0, 0.0, 0.0, 0.0),
            assets: Default::default(),
            curves: Default::default(),
            nodes: vec![Node {
                id: "n".into(),
                parent: None,
                start: 0.0,
                duration: 0.0,
                transform: Transform::default(),
                opacity: 1.0,
                blend: Blend::Normal,
                mask: None,
                matte: None,
                motion_blur: None,
                effects: Vec::new(),
                tracks: Default::default(),
                kind,
            }],
            comps: Default::default(),
            slots: Vec::new(),
        }
    }

    #[test]
    fn geneva_is_the_default_engine() {
        assert_eq!(EnginePreference::default().default, EngineKind::Chromium);
    }

    #[test]
    fn a_markup_comp_stays_with_geneva_when_the_sidecar_is_missing() {
        let comp = comp_with(NodeKind::Html {
            extra: HtmlExtra::default(),
            markup: "<div>x</div>".into(),
            css: String::new(),
            width: Length::Auto,
            height: Length::Auto,
        });
        let preference = EnginePreference::default();
        assert_eq!(preference.engine_for(&comp, true), EngineKind::Chromium);
        // Native cannot draw markup, so the fallback would quietly draw
        // the wrong thing: the comp stays with Chromium and the bake says
        // the sidecar is missing, with the install instructions.
        assert_eq!(preference.engine_for(&comp, false), EngineKind::Chromium);
    }

    #[test]
    fn a_shape_comp_falls_back_to_native_when_the_sidecar_is_missing() {
        let comp = comp_with(NodeKind::Rect {
            width: Length::px(10.0),
            height: Length::px(10.0),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#fff"),
            }),
            radius: 0.0,
        });
        let preference = EnginePreference::default();
        assert_eq!(preference.engine_for(&comp, true), EngineKind::Chromium);
        // A comp the native engine can draw falls back to it when the
        // sidecar is missing, as the crate docs promise.
        assert_eq!(preference.engine_for(&comp, false), EngineKind::Native);
    }

    #[test]
    fn nested_markup_stays_on_geneva_when_the_sidecar_is_missing() {
        let mut outer = comp_with(NodeKind::Composition {
            comp: "inner".into(),
        });
        let inner = comp_with(NodeKind::Html {
            extra: HtmlExtra::default(),
            markup: "<div>nested</div>".into(),
            css: String::new(),
            width: Length::Auto,
            height: Length::Auto,
        });
        outer.comps.insert("inner".into(), inner);
        assert!(outer.needs_markup());
        assert_eq!(
            EnginePreference::default().engine_for(&outer, false),
            EngineKind::Chromium
        );
    }

    #[test]
    fn mixed_markup_selection_explains_the_safe_refusal() {
        let mut comp = comp_with(NodeKind::Html {
            extra: HtmlExtra::default(),
            markup: "<div>title</div>".into(),
            css: String::new(),
            width: Length::Auto,
            height: Length::Auto,
        });
        let mut gradient = comp_with(NodeKind::Ellipse {
            width: Length::px(100.0),
            height: Length::px(100.0),
            fill: Some(Paint::Gradient {
                stops: vec![(0.0, Rgba::hex("#ff0000")), (1.0, Rgba::hex("#0000ff"))],
                ramp: Default::default(),
                angle: 90.0,
                from: 0.0,
                to: 1.0,
            }),
        })
        .nodes
        .remove(0);
        gradient.id = "gradient".into();
        comp.nodes.push(gradient);
        let choice = EnginePreference::default().choose(&comp, Sidecar::Ready);
        assert_eq!(choice.engine, EngineKind::Chromium);
        assert!(
            choice
                .note
                .as_deref()
                .unwrap_or_default()
                .contains("refuse the bake")
        );
    }

    #[test]
    fn nested_native_only_features_select_the_native_compositor() {
        let mut outer = comp_with(NodeKind::Composition {
            comp: "inner".into(),
        });
        let inner = comp_with(NodeKind::Ellipse {
            width: Length::px(100.0),
            height: Length::px(100.0),
            fill: Some(Paint::Gradient {
                stops: vec![(0.0, Rgba::hex("#ff0000")), (1.0, Rgba::hex("#0000ff"))],
                ramp: Default::default(),
                angle: 90.0,
                from: 0.0,
                to: 1.0,
            }),
        });
        outer.comps.insert("inner".into(), inner);
        assert_eq!(
            EnginePreference::default().engine_for(&outer, true),
            EngineKind::Native
        );
    }

    #[test]
    fn a_shape_gradient_uses_native_instead_of_genevas_solid_colour_approximation() {
        let comp = comp_with(NodeKind::Ellipse {
            width: Length::px(100.0),
            height: Length::px(100.0),
            fill: Some(Paint::Gradient {
                stops: vec![(0.0, Rgba::hex("#ff0000")), (1.0, Rgba::hex("#0000ff"))],
                ramp: Default::default(),
                angle: 90.0,
                from: 0.0,
                to: 1.0,
            }),
        });
        let preference = EnginePreference::default();
        // A sidecar is installed, but its shape mapper would average this
        // gradient to one colour. The native compositor draws the real ramp.
        assert_eq!(preference.engine_for(&comp, true), EngineKind::Native);
        let choice = preference.choose(&comp, Sidecar::Ready);
        assert_eq!(choice.engine, EngineKind::Native);
        assert!(
            choice
                .note
                .as_deref()
                .unwrap_or_default()
                .contains("preserve fidelity")
        );
        // Missing-sidecar behaviour remains the same.
        assert_eq!(preference.engine_for(&comp, false), EngineKind::Native);
    }

    #[test]
    fn a_lottie_comp_uses_native_instead_of_dropping_the_animation() {
        let comp = comp_with(NodeKind::Lottie {
            asset: "animation".into(),
            r#loop: false,
        });
        assert_eq!(
            EnginePreference::default().engine_for(&comp, true),
            EngineKind::Native
        );
    }

    #[test]
    fn a_scene3d_comp_uses_native() {
        let comp = comp_with(NodeKind::Scene3D {
            scene: crate::scene3d::Scene::showcase(1920, 1080),
        });
        assert_eq!(
            EnginePreference::default().engine_for(&comp, true),
            EngineKind::Native
        );
    }

    #[test]
    fn a_scaled_or_rotated_group_uses_native_for_its_children() {
        let mut comp = comp_with(NodeKind::Group {
            children: vec!["child".into()],
        });
        comp.nodes[0].transform.scale = 1.5;
        let mut child = comp_with(NodeKind::Rect {
            width: Length::px(10.0),
            height: Length::px(10.0),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#fff"),
            }),
            radius: 0.0,
        })
        .nodes
        .remove(0);
        child.id = "child".into();
        child.parent = Some("n".into());
        comp.nodes.push(child);
        assert_eq!(
            EnginePreference::default().engine_for(&comp, true),
            EngineKind::Native
        );
    }

    #[test]
    fn a_positioned_parent_with_an_unpositioned_child_uses_geneva_after_translation_flattening() {
        let mut comp = comp_with(NodeKind::Group {
            children: vec!["child".into()],
        });
        comp.nodes[0].transform.position = Some(crate::comp::Point::new(80.0, 40.0));
        let mut child = comp_with(NodeKind::Rect {
            width: Length::px(10.0),
            height: Length::px(10.0),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#fff"),
            }),
            radius: 0.0,
        })
        .nodes
        .remove(0);
        child.id = "child".into();
        child.parent = Some("n".into());
        // Chromium now folds the static ancestor translation into the child's
        // flattened position, including the child's implicit (0, 0) origin.
        comp.nodes.push(child);
        assert_eq!(
            EnginePreference::default().engine_for(&comp, true),
            EngineKind::Chromium
        );
    }

    #[test]
    fn a_plain_shape_still_uses_geneva_when_it_preserves_fidelity() {
        let comp = comp_with(NodeKind::Rect {
            width: Length::px(10.0),
            height: Length::px(10.0),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#fff"),
            }),
            radius: 0.0,
        });
        assert_eq!(
            EnginePreference::default().engine_for(&comp, true),
            EngineKind::Chromium
        );
    }

    #[test]
    fn a_request_falls_back_to_the_comps_own_geometry() {
        let comp = comp_with(NodeKind::Group {
            children: Vec::new(),
        });
        let request = BakeRequest::default();
        assert_eq!(request.width(&comp), 1920);
        assert_eq!(request.fps(&comp), 30.0);
    }

    #[test]
    fn frames_are_named_the_way_the_sequence_writes_them() {
        assert_eq!(Baked::frame_name(1), "0001.png");
        assert_eq!(Baked::frame_name(1200), "1200.png");
    }

    #[test]
    fn a_failing_sidecar_is_a_missing_one_for_every_comp_the_native_engine_draws() {
        let preference = EnginePreference::default();
        let shapes = comp_with(NodeKind::Rect {
            width: Length::px(10.0),
            height: Length::px(10.0),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#fff"),
            }),
            radius: 0.0,
        });
        // Ready: Chromium, and nothing to log.
        let ready = preference.choose(&shapes, Sidecar::Ready);
        assert_eq!(ready.engine, EngineKind::Chromium);
        assert_eq!(ready.note, None);
        // Missing: native, with a note that says so.
        let missing = preference.choose(&shapes, Sidecar::Missing);
        assert_eq!(missing.engine, EngineKind::Native);
        assert!(
            missing
                .note
                .as_deref()
                .unwrap_or_default()
                .contains("not installed")
        );
        // Failing: native again, and the note names the failures - a
        // fallback nobody can see is a fallback nobody can trust.
        let failing = preference.choose(&shapes, Sidecar::Failing { failures: 3 });
        assert_eq!(failing.engine, EngineKind::Native);
        let note = failing.note.expect("the fallback is said");
        assert!(note.contains("failed 3 times"), "{note}");
        assert!(note.contains("native engine"), "{note}");
    }

    #[test]
    fn a_markup_comp_keeps_geneva_even_when_the_breaker_is_open() {
        let preference = EnginePreference::default();
        let markup = comp_with(NodeKind::Html {
            extra: HtmlExtra::default(),
            markup: "<div>x</div>".into(),
            css: String::new(),
            width: Length::Auto,
            height: Length::Auto,
        });
        // The native engine cannot draw markup, so the fallback would
        // quietly draw the wrong thing: the comp stays with Chromium and
        // the next call is answered by the breaker - fast, with the
        // fallback story - instead of by another minute of silence.
        let failing = preference.choose(&markup, Sidecar::Failing { failures: 3 });
        assert_eq!(failing.engine, EngineKind::Chromium);
        assert_eq!(failing.note, None);
        let missing = preference.choose(&markup, Sidecar::Missing);
        assert_eq!(missing.engine, EngineKind::Chromium);
        assert_eq!(missing.note, None);
    }

    #[test]
    fn the_one_engine_surface_routes_markup_to_geneva() {
        let comp = comp_with(NodeKind::Html {
            extra: HtmlExtra::default(),
            markup: "<div>title</div>".into(),
            css: String::new(),
            width: Length::Auto,
            height: Length::Auto,
        });
        let route = EnginePreference::default().route(&comp, Sidecar::Ready);
        assert_eq!(route.surface, EngineKind::Chromium);
        assert_eq!(route.renderer, EngineKind::Chromium);
        assert_eq!(route.reason, RouteReason::Markup);
        assert!(route.delegated.is_empty());
    }

    #[test]
    fn a_native_only_feature_is_delegated_under_the_geneva_surface() {
        let comp = comp_with(NodeKind::Ellipse {
            width: Length::px(100.0),
            height: Length::px(100.0),
            fill: Some(Paint::Gradient {
                stops: vec![(0.0, Rgba::hex("#ff0000")), (1.0, Rgba::hex("#0000ff"))],
                ramp: Default::default(),
                angle: 90.0,
                from: 0.0,
                to: 1.0,
            }),
        });
        let route = EnginePreference::default().route(&comp, Sidecar::Ready);
        assert_eq!(route.surface, EngineKind::Chromium);
        assert_eq!(route.renderer, EngineKind::Native);
        assert_eq!(route.reason, RouteReason::NativeOnly);
        assert!(
            route
                .delegated
                .iter()
                .any(|feature| feature.contains("gradient")),
            "{:?}",
            route.delegated
        );
    }

    #[test]
    fn a_lottie_comp_routes_to_the_native_rasterizer() {
        let comp = comp_with(NodeKind::Lottie {
            asset: "spinner".into(),
            r#loop: false,
        });
        let route = EnginePreference::default().route(&comp, Sidecar::Ready);
        assert_eq!(route.surface, EngineKind::Chromium);
        assert_eq!(route.renderer, EngineKind::Native);
        assert_eq!(route.reason, RouteReason::Lottie);
        assert!(
            route.note.as_deref().unwrap_or_default().contains("Lottie"),
            "{route:?}"
        );
    }

    #[test]
    fn a_missing_sidecar_delegates_only_what_native_can_draw() {
        let preference = EnginePreference::default();
        let simple = comp_with(NodeKind::Rect {
            width: Length::px(10.0),
            height: Length::px(10.0),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#fff"),
            }),
            radius: 0.0,
        });
        let routed = preference.route(&simple, Sidecar::Missing);
        assert_eq!(routed.surface, EngineKind::Chromium);
        assert_eq!(routed.renderer, EngineKind::Native);
        assert_eq!(routed.reason, RouteReason::SidecarMissing);

        let markup = comp_with(NodeKind::Html {
            extra: HtmlExtra::default(),
            markup: "<div>x</div>".into(),
            css: String::new(),
            width: Length::Auto,
            height: Length::Auto,
        });
        let kept = preference.route(&markup, Sidecar::Missing);
        assert_eq!(kept.surface, EngineKind::Chromium);
        assert_eq!(kept.renderer, EngineKind::Chromium);
        assert_eq!(kept.reason, RouteReason::Markup);
        assert!(
            kept.note.as_deref().unwrap_or_default().contains("refuse"),
            "{kept:?}"
        );
    }

    #[test]
    fn a_requested_native_surface_is_reported_as_requested() {
        let comp = comp_with(NodeKind::Rect {
            width: Length::px(10.0),
            height: Length::px(10.0),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#fff"),
            }),
            radius: 0.0,
        });
        let preference = EnginePreference {
            default: EngineKind::Native,
            ..EnginePreference::default()
        };
        let route = preference.route(&comp, Sidecar::Ready);
        assert_eq!(route.surface, EngineKind::Native);
        assert_eq!(route.renderer, EngineKind::Native);
        assert_eq!(route.reason, RouteReason::Requested);
    }
}
