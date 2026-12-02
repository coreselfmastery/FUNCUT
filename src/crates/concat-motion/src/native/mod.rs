// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The native engine: the project's own compositor, in process.
//!
//! One [`CompEngine`] implementation behind the same trait the Geneva
//! sidecar sits behind, drawing the document itself rather than handing
//! it to a binary: shapes, vector paths (fills, strokes, dash draw-ons,
//! trims, morphs), text through the shaped-run path `concat-text`
//! provides, stills, nested comps, masks, track mattes, adjustment
//! layers, the nine blends, multi-sample motion blur, the shadow, glow,
//! blur and aberration effects, and the 2.5D/3D transform chain -
//! rotations about either screen axis, depth with perspective, a
//! six-degree-of-freedom camera with depth of field - every pixel
//! composited in linear light, the way `concat-render` composites on
//! the GPU.
//!
//! What it does not draw it says in [`Baked::warnings`], never silently:
//! markup (Geneva's alone), Lottie features outside the rasterlottie support
//! profile, shader packages (the GPU catalogue's). What Geneva cannot draw - paths,
//! shape gradients, adjustments, mattes, a scaled or rotated parent -
//! this engine draws whole, which is the fallback story the preference
//! keeps: a machine without the sidecar still bakes every comp that
//! carries no markup.
//!
//! The engine is deterministic by construction - no clock, no
//! randomness, one thread, the same faces in the same order - so the
//! same comp, assets and frame rate bake the same bytes on every
//! machine that has the fonts the comp names. A comp that wants its
//! text pinned across machines pins the font as an asset, the same
//! rule titles follow.

mod boolean;
mod images;
mod raster;
mod scene;
mod shapes;
mod taper;
mod text;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::comp::Comp;
use crate::engine::{
    BakeRequest, Baked, CompEngine, EngineKind, MotionError, Probe, bake_assets_key, bake_cache_hit,
};
use images::Pictures;

/// Bumped whenever the renderer's pixels could change, so a cache
/// entry an older revision wrote stops matching and re-bakes. The
/// package version alone is not enough - a fix to a blend's math is a
/// new render of every comp, without a new package.
const RENDERER_REVISION: u8 = 3;

/// The native engine. Owns the faces a bake shapes text with, loaded
/// once and kept - building one per bake would re-read the machine's
/// fonts every time, which is the slowest thing this engine does.
pub struct Native {
    /// The faces: the system's, the bundled set, and every font file
    /// the comps this engine has drawn named as an asset.
    fonts: Mutex<concat_text::Fonts>,
    /// The font files already registered, so a re-bake of the same
    /// comp does not register its faces twice and double the database.
    registered: Mutex<HashSet<PathBuf>>,
}

impl Default for Native {
    fn default() -> Self {
        Native::new()
    }
}

impl Native {
    /// The engine, with the machine's faces and the bundled set loaded.
    /// One per process is the intended lifetime; a [`CompEngine`] takes
    /// `&self`, so one instance serves every bake and every frame.
    pub fn new() -> Native {
        Native {
            fonts: Mutex::new(concat_text::Fonts::new()),
            registered: Mutex::new(HashSet::new()),
        }
    }

    /// The engine's version, which a cache entry records and matches.
    fn version() -> String {
        format!(
            "concat-motion {}+raster{RENDERER_REVISION}",
            env!("CARGO_PKG_VERSION")
        )
    }

    /// Every font file the comp tree names as an asset, registered
    /// once. A font that will not load is left to the shaped-run
    /// path's own fallback, which the warnings of the text itself
    /// already cover: a missing face is a fallback, not a hole.
    fn register_font_assets(&self, comp: &Comp, source_dir: &Path) {
        fn walk(engine: &Native, comp: &Comp, source_dir: &Path, seen: &mut HashSet<String>) {
            for asset in comp.assets.values() {
                if !matches!(asset.kind, Some(crate::comp::AssetKind::Font)) {
                    continue;
                }
                if !seen.insert(asset.src.clone()) {
                    continue;
                }
                let path = source_dir.join(&asset.src);
                if engine
                    .registered
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner())
                    .insert(path.clone())
                {
                    engine
                        .fonts
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner())
                        .add_file(&path);
                }
            }
            for sub in comp.comps.values() {
                walk(engine, sub, source_dir, seen);
            }
        }
        let mut seen = HashSet::new();
        walk(self, comp, source_dir, &mut seen);
    }

    /// One frame of one comp: the whole pipeline, background to
    /// composite, as a pixmap of the asked-for size.
    fn draw(
        &self,
        comp: &Comp,
        at: f64,
        width: u32,
        height: u32,
        source_dir: &Path,
        warnings: &mut Vec<String>,
        pictures: &mut Pictures,
    ) -> Result<tiny_skia::Pixmap, MotionError> {
        let scale = if comp.width > 0 {
            f64::from(width) / f64::from(comp.width)
        } else {
            1.0
        };
        let fonts = self
            .fonts
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut scene = scene::Scene {
            comp,
            source_dir: source_dir.to_path_buf(),
            fonts: &fonts,
            pictures,
            warnings,
            frame: (f64::from(width), f64::from(height)),
            scale,
        };
        Ok(scene.draw(at))
    }
}

impl CompEngine for Native {
    fn kind(&self) -> EngineKind {
        EngineKind::Native
    }

    fn probe(&self) -> Probe {
        Probe {
            available: true,
            version: Some(Native::version()),
            detail: "the in-process raster compositor: tiny-skia paths, concat-text shaping, \
                     linear-light blending"
                .into(),
        }
    }

    fn bake(&self, comp: &Comp, request: &BakeRequest, dir: &Path) -> Result<Baked, MotionError> {
        let problems = comp.validate();
        if !problems.is_empty() {
            return Err(MotionError::Invalid {
                diagnostics: problems,
            });
        }
        let version = Native::version();
        let source_dir = if request.source_dir.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            request.source_dir.clone()
        };
        // The cache answers before anything is rendered: an unchanged
        // comp at the same size and rate has nothing new to say.
        if let Some(hit) = bake_cache_hit(dir, comp, request, EngineKind::Native, &version) {
            return Ok(hit);
        }
        // An audio reaction expands into ordinary tracks before anything
        // renders: the bindings become keys, one a frame, and every
        // engine downstream reads them as keyframes.
        let expanded = crate::audio::expand(comp, &source_dir)?;
        let comp = &expanded;
        self.register_font_assets(comp, &source_dir);
        let (width, height) = (request.width(comp), request.height(comp));
        let fps = request.fps(comp);
        let count = ((comp.duration * fps).round() as u32).max(1);
        // A ranged bake renders its shard; the manifest is a whole
        // bake's promise, and a shard's manifest would count as one -
        // a cache entry ten frames deep in a sixty-frame comp. Shards
        // write frames only, and the merge that asked for them knows
        // what it asked for.
        let (first, last) = request
            .frames
            .map(|(from, to)| (from.max(1), to.min(count)))
            .unwrap_or((1, count));

        let frames = dir.join("frames");
        // A bake counts what the render wrote, so a stale `frames/`
        // left by an interrupted run must not survive into the count -
        // and the manifest of the bake before it must not survive into
        // this one either: a cache hit reads the manifest and counts the
        // frames, so a manifest that outlives its frames would answer a
        // hit while this bake is still writing them. The manifest comes
        // back last, whole, as the bake's own sentinel.
        let _ = std::fs::remove_file(dir.join("manifest.json"));
        let _ = std::fs::remove_dir_all(&frames);
        std::fs::create_dir_all(&frames).map_err(|source| MotionError::Io {
            doing: "creating".into(),
            path: frames.clone(),
            source,
        })?;
        let mut warnings: Vec<String> = Vec::new();
        // Still assets are immutable for the duration of a bake. Keep
        // decoded pixels across frames instead of rebuilding the cache
        // for every call to draw().
        let mut pictures = Pictures::default();
        let mut written = 0_usize;
        for index in first..=last.max(first) {
            let at = f64::from(index - 1) / fps;
            let frame = self.draw(
                comp,
                at,
                width,
                height,
                &source_dir,
                &mut warnings,
                &mut pictures,
            )?;
            // Each frame appears in one piece - written beside its name
            // and renamed in - the same publish discipline the manifest
            // and every cache entry already keep, so a concurrent reader
            // (another process, a farm worker) never counts a frame that
            // is still being written.
            let path = frames.join(Baked::frame_name(index));
            let part = crate::cache::part_path(&path);
            frame.save_png(&part).map_err(|source| MotionError::Io {
                doing: "writing".into(),
                path: part.clone(),
                source: std::io::Error::other(source.to_string()),
            })?;
            crate::cache::publish(&part, &path).map_err(|source| MotionError::Io {
                doing: "publishing".into(),
                path,
                source,
            })?;
            written += 1;
        }
        if written == 0 {
            return Err(MotionError::Engine {
                code: None,
                message: "the render wrote no frames".into(),
                path: None,
                help: Some(
                    "the bake directory is left as it is; baking into a fresh one answers \
                     whether the comp is at fault"
                        .into(),
                ),
            });
        }
        let baked = Baked {
            dir: frames.clone(),
            frames: written,
            width,
            height,
            fps,
            hash: comp.hash(),
            assets: bake_assets_key(comp, &source_dir),
            engine: EngineKind::Native,
            engine_version: version,
            alpha: request.alpha,
            warnings,
            cached: false,
        };
        if request.frames.is_some() {
            // A shard: no manifest, for the reason the range above
            // gives. The caller that asked for shards merges them.
            return Ok(baked);
        }
        let manifest = serde_json::to_string_pretty(&baked).unwrap_or_default();
        // The manifest is the bake's sentinel: written after the
        // frames, and renamed in from a temp file, so a concurrent
        // render either sees no manifest or a whole one.
        let manifest_path = dir.join("manifest.json");
        let manifest_part = crate::cache::part_path(&manifest_path);
        std::fs::write(&manifest_part, manifest).map_err(|source| MotionError::Io {
            doing: "writing the bake manifest".into(),
            path: manifest_path.clone(),
            source,
        })?;
        crate::cache::publish(&manifest_part, &manifest_path).map_err(|source| {
            MotionError::Io {
                doing: "publishing the bake manifest".into(),
                path: manifest_path.clone(),
                source,
            }
        })?;
        Ok(baked)
    }

    fn frame(
        &self,
        comp: &Comp,
        at: f64,
        width: Option<u32>,
        source_dir: &Path,
    ) -> Result<PathBuf, MotionError> {
        let problems = comp.validate();
        if !problems.is_empty() {
            return Err(MotionError::Invalid {
                diagnostics: problems,
            });
        }
        self.register_font_assets(comp, source_dir);
        let width = width.unwrap_or(comp.width).max(1);
        let height = ((f64::from(width) / f64::from(comp.width.max(1))) * f64::from(comp.height))
            .round()
            .max(1.0) as u32;
        // One scratch directory a call, so two frames asked for one
        // comp do not write the same file over each other.
        static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let scratch = std::env::temp_dir().join(format!(
            "concat-motion-native-{}-{}-{}",
            comp.hash(),
            std::process::id(),
            CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&scratch).map_err(|source| MotionError::Io {
            doing: "creating".into(),
            path: scratch.clone(),
            source,
        })?;
        let mut warnings = Vec::new();
        let mut pictures = Pictures::default();
        let drawn = self.draw(
            comp,
            at,
            width,
            height,
            source_dir,
            &mut warnings,
            &mut pictures,
        )?;
        let out = scratch.join("frame.png");
        drawn.save_png(&out).map_err(|source| MotionError::Io {
            doing: "writing".into(),
            path: out.clone(),
            source: std::io::Error::other(source.to_string()),
        })?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::{
        Asset, AssetKind, Blend, Effect, Fit, Length, Mask, MaskShape, MotionBlur, Node, NodeKind,
        Paint, Point, Rgba, Stroke, TextNode, Transform,
    };
    use crate::track::{Key, Track, Value};

    /// One engine for the whole test module: the faces load once.
    fn native() -> &'static Native {
        static ENGINE: std::sync::OnceLock<Native> = std::sync::OnceLock::new();
        ENGINE.get_or_init(Native::new)
    }

    fn comp_of(id: &str, nodes: Vec<Node>) -> Comp {
        Comp {
            format: crate::comp::FORMAT,
            id: id.into(),
            name: String::new(),
            width: 64,
            height: 48,
            fps: 10.0,
            duration: 1.0,
            background: Rgba::new(0.0, 0.0, 0.0, 0.0),
            assets: Default::default(),
            curves: Default::default(),
            nodes,
            comps: Default::default(),
            slots: Vec::new(),
        }
    }

    fn node(id: &str, kind: NodeKind) -> Node {
        Node {
            id: id.into(),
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
        }
    }

    fn rect(fill: Rgba) -> NodeKind {
        NodeKind::Rect {
            width: Length::Px(32.0),
            height: Length::Px(24.0),
            fill: Some(Paint::Solid { color: fill }),
            radius: 0.0,
        }
    }

    /// Bakes into a kept temp dir and decodes frame 1, with the comp's
    /// own frame and rate. The directory is kept - promoted out of the
    /// tempdir's delete-on-drop - because a test that reads a later
    /// frame reads it after this returns.
    fn first_frame(comp: &Comp) -> (Baked, tiny_skia::Pixmap) {
        let engine = native();
        let dir = tempfile::tempdir().expect("a temp dir").keep();
        let baked = engine
            .bake(comp, &BakeRequest::default(), &dir)
            .expect("the bake");
        let png = std::fs::read(baked.frame_path(1)).expect("frame 1 on disk");
        let pixmap = tiny_skia::Pixmap::decode_png(&png).expect("a decodable frame");
        (baked, pixmap)
    }

    #[test]
    fn native_engine_renders_vector_lottie_assets() {
        const SOLID_LOTTIE: &str = r##"{
            "v":"5.7.6","fr":30,"ip":0,"op":30,"w":32,"h":32,
            "layers":[{"nm":"Red star","ind":1,"ty":4,"shapes":[{"ty":"gr","it":[
              {"ty":"sr","sy":1,"d":1,"pt":{"a":0,"k":5},"p":{"a":0,"k":[16,16]},
               "r":{"a":0,"k":0},"or":{"a":0,"k":14},"os":{"a":0,"k":0},
               "ir":{"a":0,"k":7},"is":{"a":0,"k":0}},
              {"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},
              {"ty":"tr","a":{"a":0,"k":[0,0]},"p":{"a":0,"k":[0,0]},
               "s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"o":{"a":0,"k":100}}
            ]}]}]
        }"##;
        let dir = tempfile::tempdir().expect("asset directory");
        std::fs::write(dir.path().join("animation.json"), SOLID_LOTTIE).unwrap();
        let mut comp = comp_of(
            "lottie",
            vec![node(
                "animation",
                NodeKind::Lottie {
                    asset: "animation".into(),
                    r#loop: false,
                },
            )],
        );
        comp.assets.insert(
            "animation".into(),
            Asset {
                src: "animation.json".into(),
                kind: Some(AssetKind::Lottie),
            },
        );
        let output = native()
            .frame(&comp, 0.0, None, dir.path())
            .expect("native Lottie frame");
        let png = std::fs::read(output).expect("rendered PNG");
        let frame = tiny_skia::Pixmap::decode_png(&png).expect("valid PNG frame");
        let centre = frame.pixel(32, 24).expect("canvas centre");
        assert!(centre.red() > 240, "{centre:?}");
        assert!(centre.green() < 10, "{centre:?}");
        assert_eq!(centre.alpha(), 255);
    }

    #[test]
    fn the_probe_is_always_available_with_a_version() {
        let probe = native().probe();
        assert!(probe.available);
        assert!(
            probe
                .version
                .as_deref()
                .unwrap_or_default()
                .contains("concat-motion")
        );
    }

    #[test]
    fn a_rectangle_bakes_over_the_background() {
        let comp = comp_of(
            "r",
            vec![node(
                "box",
                NodeKind::Rect {
                    width: Length::Px(64.0),
                    height: Length::Px(48.0),
                    fill: Some(Paint::Solid {
                        color: Rgba::new(0.0, 1.0, 0.0, 1.0),
                    }),
                    radius: 0.0,
                },
            )],
        );
        let (baked, frame) = first_frame(&comp);
        assert_eq!(baked.frames, 10, "one second at ten frames a second");
        assert_eq!(frame.width(), 64);
        let centre = frame.pixel(32, 24).unwrap();
        assert!(centre.green() > 240, "{centre:?}");
        assert_eq!(centre.alpha(), 255);
    }

    #[test]
    fn a_scene3d_node_bakes() {
        let comp = comp_of(
            "scene",
            vec![node(
                "scene",
                NodeKind::Scene3D {
                    scene: crate::scene3d::Scene::showcase(64, 48),
                },
            )],
        );
        let (baked, frame) = first_frame(&comp);
        assert_eq!(baked.frames, 10);
        let painted = frame
            .data()
            .chunks_exact(4)
            .filter(|pixel| pixel[3] > 0)
            .count();
        assert!(painted > 100, "the 3D scene paints the frame");
    }

    #[test]
    fn an_offscreen_node_leaves_its_span_blank() {
        let mut late = node("late", rect(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        late.start = 0.5;
        let comp = comp_of("late", vec![late]);
        let (baked, frame) = first_frame(&comp);
        assert_eq!(baked.frames, 10);
        // Frame 1 is at t=0, before the node's span: transparent.
        assert_eq!(frame.pixel(32, 24).unwrap().alpha(), 0);
        let png = std::fs::read(baked.frame_path(6)).expect("frame 6 on disk");
        let later = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!(later.pixel(32, 24).unwrap().red(), 255);
    }

    #[test]
    fn a_position_places_the_anchor() {
        let mut placed = node("box", rect(Rgba::new(1.0, 1.0, 1.0, 1.0)));
        placed.transform.position = Some(Point { x: 16.0, y: 12.0 });
        let comp = comp_of("p", vec![placed]);
        let (_, frame) = first_frame(&comp);
        // The default anchor is the box's centre, so the box runs
        // 0..32 across and 0..24 down: a 16x12 frame's centre is
        // inside it, the far corner is not.
        assert_eq!(frame.pixel(8, 6).unwrap().alpha(), 255);
        assert_eq!(frame.pixel(48, 36).unwrap().alpha(), 0);
    }

    #[test]
    fn a_rotation_spins_about_the_anchor() {
        let mut spun = node("box", rect(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        spun.transform.rotation = 45.0;
        let comp = comp_of("spin", vec![spun]);
        let (_, frame) = first_frame(&comp);
        // A 32x24 box at the frame's centre, rotated 45 degrees: the
        // centre stays covered, and the old bottom-right corner of the
        // box is now outside it.
        assert_eq!(frame.pixel(32, 24).unwrap().alpha(), 255);
        assert!(frame.pixel(46, 34).unwrap().alpha() < 250);
    }

    #[test]
    fn an_opacity_track_fades_the_node_in() {
        let mut fading = node("box", rect(Rgba::new(1.0, 1.0, 1.0, 1.0)));
        fading.tracks.insert(
            "opacity".into(),
            Track::new(vec![
                Key::new(0.0, Value::number(0.0)),
                Key::new(1.0, Value::number(1.0)),
            ]),
        );
        let comp = comp_of("fade", vec![fading]);
        let (baked, _) = first_frame(&comp);
        let read = |index: u32| {
            let png = std::fs::read(baked.frame_path(index)).unwrap();
            let frame = tiny_skia::Pixmap::decode_png(&png).unwrap();
            frame.pixel(32, 24).unwrap().alpha()
        };
        assert_eq!(read(1), 0, "transparent at its start");
        assert!(read(5) > 60 && read(5) < 200, "halfway there");
        // The last frame samples at 0.9s of a 1s span: nine tenths of
        // the way to opaque, which is what a frame at (n-1)/fps is.
        assert!((225..=235).contains(&read(10)), "nine tenths: {}", read(10));
    }

    #[test]
    fn a_parent_transform_carries_its_children() {
        let mut parent = node(
            "group",
            NodeKind::Group {
                children: vec!["child".into()],
            },
        );
        parent.transform.position = Some(Point { x: 32.0, y: 24.0 });
        let mut child = node("child", rect(Rgba::new(0.0, 0.0, 1.0, 1.0)));
        child.parent = Some("group".into());
        child.transform.position = Some(Point { x: 32.0, y: 24.0 });
        let comp = comp_of("nest", vec![parent, child]);
        let (_, frame) = first_frame(&comp);
        // A group's frame hangs off its position: the child's own
        // position (32,24) in the group's frame lands at the group's
        // position plus it in the comp's - (64,48) - with the 32x24
        // box pulled back toward the frame, so the far corner of the
        // box shows and the near corner does not.
        assert_eq!(frame.pixel(60, 40).unwrap().alpha(), 255);
        assert_eq!(frame.pixel(4, 4).unwrap().alpha(), 0);
    }

    #[test]
    fn a_translucent_child_of_a_group_composites_once() {
        let group = node(
            "group",
            NodeKind::Group {
                children: vec!["child".into()],
            },
        );
        let mut child = node("child", rect(Rgba::new(1.0, 0.0, 0.0, 0.5)));
        child.parent = Some("group".into());
        let comp = comp_of("once", vec![group, child]);
        let (_, frame) = first_frame(&comp);
        let over = frame.pixel(32, 24).unwrap();
        // Half-opacity red over a transparent frame, composited once:
        // the alpha lands near 128, not near the 192 the same child
        // drawn a second time on its own row would read as.
        assert!(
            over.alpha() > 112 && over.alpha() < 144,
            "a half-opacity child of a group composites once: {over:?}"
        );
        assert!(over.red() > over.green() && over.red() > over.blue());
    }

    #[test]
    fn a_matte_source_inside_a_group_draws_nothing_of_its_own() {
        let mut fill = node(
            "fill",
            NodeKind::Rect {
                width: Length::Px(64.0),
                height: Length::Px(48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(0.0, 1.0, 0.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        fill.matte = Some(crate::comp::Matte {
            source: "stencil".into(),
            mode: crate::comp::MatteMode::Alpha,
        });
        let group = node(
            "group",
            NodeKind::Group {
                children: vec!["stencil".into()],
            },
        );
        let mut stencil = node(
            "stencil",
            NodeKind::Rect {
                width: Length::Px(16.0),
                height: Length::Px(48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 1.0, 1.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        stencil.parent = Some("group".into());
        stencil.transform.position = Some(Point { x: 16.0, y: 24.0 });
        let comp = comp_of("grouped-matte", vec![fill, group, stencil]);
        let (_, frame) = first_frame(&comp);
        // The stencil is a matte source, so it draws nothing of its own
        // inside the group either: the fill shows as the matted green,
        // not with the group's own copy of the white stencil over it.
        let seen = frame.pixel(12, 24).unwrap();
        assert_eq!(seen.alpha(), 255);
        assert!(
            seen.green() > 200 && seen.red() < 100 && seen.blue() < 100,
            "the matte source leaves the fill's own colour: {seen:?}"
        );
        assert_eq!(frame.pixel(40, 24).unwrap().alpha(), 0);
    }

    #[test]
    fn a_positionless_child_of_a_positioned_group_sits_at_the_group() {
        let mut group = node(
            "group",
            NodeKind::Group {
                children: vec!["child".into()],
            },
        );
        group.transform.position = Some(Point { x: 32.0, y: 24.0 });
        let mut child = node("child", rect(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        child.parent = Some("group".into());
        let comp = comp_of("carried", vec![group, child]);
        let (_, frame) = first_frame(&comp);
        // The child has no position of its own, so it rides the group's
        // to the group's origin, its 32x24 box centred on (32,24) - the
        // same folded placement the Geneva timeline gives it - and not
        // on the comp frame's centre the old fallback read as (64,48).
        assert_eq!(frame.pixel(32, 24).unwrap().alpha(), 255);
        assert_eq!(frame.pixel(24, 20).unwrap().alpha(), 255);
        assert_eq!(frame.pixel(8, 24).unwrap().alpha(), 0);
        assert_eq!(frame.pixel(60, 40).unwrap().alpha(), 0);
    }

    #[test]
    fn a_vector_path_fills_and_strokes() {
        let path = node(
            "mark",
            NodeKind::Path {
                commands: vec![
                    crate::comp::PathCommand::MoveTo {
                        point: Point { x: 8.0, y: 8.0 },
                    },
                    crate::comp::PathCommand::LineTo {
                        point: Point { x: 56.0, y: 8.0 },
                    },
                    crate::comp::PathCommand::LineTo {
                        point: Point { x: 8.0, y: 40.0 },
                    },
                    crate::comp::PathCommand::Close,
                ],
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.5, 0.0, 1.0),
                }),
                stroke: Some(Stroke {
                    color: Rgba::new(0.0, 0.0, 0.0, 1.0),
                    width: 2.0,
                }),
                dash: None,
                trim: None,
                morph: None,
                boolean: None,
                taper: None,
            },
        );
        let comp = comp_of("mark", vec![path]);
        let (_, frame) = first_frame(&comp);
        // The ink's bounds (8..56 by 8..40) centre on (32,24), so the
        // whole mark shifts +4 from its own pixels: the fill inside,
        // the stroke on the top edge at y=12.
        let inside = frame.pixel(24, 19).unwrap();
        assert!(inside.red() > 200 && inside.green() > 60, "{inside:?}");
        let edge = frame.pixel(30, 12).unwrap();
        assert!(edge.alpha() == 255);
    }

    #[test]
    fn a_trim_cuts_a_strokes_walk() {
        let stroked = |trim: Option<(f64, f64)>| {
            let mut node = node(
                "line",
                NodeKind::Path {
                    commands: vec![
                        crate::comp::PathCommand::MoveTo {
                            point: Point { x: 4.0, y: 24.0 },
                        },
                        crate::comp::PathCommand::LineTo {
                            point: Point { x: 60.0, y: 24.0 },
                        },
                    ],
                    fill: None,
                    stroke: Some(Stroke {
                        color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                        width: 4.0,
                    }),
                    dash: None,
                    trim,
                    morph: None,
                    boolean: None,
                    taper: None,
                },
            );
            node.tracks.insert(
                "trim".into(),
                Track::new(vec![Key::new(0.0, Value::Point { x: 0.0, y: 0.5 })]),
            );
            comp_of("trim", vec![node])
        };
        let (_, half) = first_frame(&stroked(Some((0.0, 1.0))));
        // The track holds 0..0.5: the left half drawn, the right not.
        // The bounds-anchored box keeps the line on its own y=24.
        assert_eq!(half.pixel(10, 24).unwrap().alpha(), 255);
        assert_eq!(half.pixel(50, 24).unwrap().alpha(), 0);
    }

    #[test]
    fn a_morph_blends_between_two_shapes() {
        let morphing = |t: f64| {
            let mut node = node(
                "morph",
                NodeKind::Path {
                    commands: vec![
                        crate::comp::PathCommand::MoveTo {
                            point: Point { x: 8.0, y: 8.0 },
                        },
                        crate::comp::PathCommand::LineTo {
                            point: Point { x: 56.0, y: 40.0 },
                        },
                    ],
                    fill: None,
                    stroke: Some(Stroke {
                        color: Rgba::new(0.0, 1.0, 0.0, 1.0),
                        width: 3.0,
                    }),
                    dash: None,
                    trim: None,
                    morph: Some(vec![
                        crate::comp::PathCommand::MoveTo {
                            point: Point { x: 8.0, y: 40.0 },
                        },
                        crate::comp::PathCommand::LineTo {
                            point: Point { x: 56.0, y: 8.0 },
                        },
                    ]),
                    boolean: None,
                    taper: None,
                },
            );
            node.tracks.insert(
                "morph".into(),
                Track::new(vec![Key::new(0.0, Value::number(t))]),
            );
            comp_of("morph", vec![node])
        };
        let (_, start) = first_frame(&morphing(0.0));
        assert!(
            start.pixel(30, 23).unwrap().alpha() > 0,
            "on the first line"
        );
        let (_, end) = first_frame(&morphing(1.0));
        assert!(end.pixel(30, 25).unwrap().alpha() > 0, "on the second line");
    }

    #[test]
    fn a_mask_keeps_only_what_it_covers() {
        // A rectangle mask is the node's own box, so it masks nothing a
        // box-filling rect shows; a path mask smaller than the box is
        // where a mask earns its keep.
        let mut masked = node(
            "box",
            NodeKind::Rect {
                width: Length::Px(64.0),
                height: Length::Px(48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.0, 1.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        masked.mask = Some(Mask {
            shape: MaskShape::Path {
                commands: vec![
                    crate::comp::PathCommand::MoveTo {
                        point: Point { x: 16.0, y: 8.0 },
                    },
                    crate::comp::PathCommand::LineTo {
                        point: Point { x: 32.0, y: 40.0 },
                    },
                    crate::comp::PathCommand::LineTo {
                        point: Point { x: 0.0, y: 40.0 },
                    },
                    crate::comp::PathCommand::Close,
                ],
            },
            radius: 0.0,
            feather: 0.0,
            invert: false,
            expansion: 0.0,
        });
        let comp = comp_of("masked", vec![masked]);
        let (_, frame) = first_frame(&comp);
        // The mask path is in the node's own pixels, and the rect's box
        // is the whole 64x48 frame from (0,0): the triangle keeps the
        // left of the frame, the right is cut away.
        assert_eq!(frame.pixel(16, 30).unwrap().alpha(), 255);
        assert_eq!(frame.pixel(52, 24).unwrap().alpha(), 0);
    }

    #[test]
    fn a_track_matte_stencils_through_its_source() {
        let mut fill = node(
            "fill",
            NodeKind::Rect {
                width: Length::Px(64.0),
                height: Length::Px(48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(0.0, 1.0, 0.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        fill.matte = Some(crate::comp::Matte {
            source: "stencil".into(),
            mode: crate::comp::MatteMode::Alpha,
        });
        let mut stencil = node(
            "stencil",
            NodeKind::Rect {
                width: Length::Px(16.0),
                height: Length::Px(48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 1.0, 1.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        stencil.transform.position = Some(Point { x: 16.0, y: 24.0 });
        let comp = comp_of("matte", vec![fill, stencil]);
        let (_, frame) = first_frame(&comp);
        // The fill shows only where the stencil's alpha is: the left
        // quarter, centred on x=16.
        assert_eq!(frame.pixel(12, 24).unwrap().alpha(), 255);
        assert_eq!(frame.pixel(40, 24).unwrap().alpha(), 0);
    }

    #[test]
    fn a_glow_effect_halos_the_node() {
        let mut glowing = node(
            "box",
            NodeKind::Rect {
                width: Length::Px(8.0),
                height: Length::Px(8.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 1.0, 1.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        glowing.effects.push(Effect::Glow {
            radius: 6.0,
            intensity: 1.0,
            color: Rgba::new(0.0, 0.0, 1.0, 1.0),
        });
        let comp = comp_of("glow", vec![glowing]);
        let (_, frame) = first_frame(&comp);
        // Beside the box, the halo: blue where the frame was empty.
        let beside = frame.pixel(30, 14).unwrap();
        assert!(beside.blue() > 8, "{beside:?}");
    }

    #[test]
    fn a_shadow_effect_falls_behind_the_node() {
        let mut shadowed = node(
            "box",
            NodeKind::Rect {
                width: Length::Px(20.0),
                height: Length::Px(20.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 1.0, 1.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        shadowed.effects.push(Effect::Shadow {
            x: 6.0,
            y: 6.0,
            blur: 2.0,
            color: Rgba::new(0.0, 0.0, 0.0, 1.0),
        });
        let comp = comp_of("shadow", vec![shadowed]);
        let (_, frame) = first_frame(&comp);
        // Under the box's bottom-right edge, the shadow's darkness:
        // the pixel there is the shadow over transparency, grey not
        // than empty.
        let under = frame.pixel(40, 32).unwrap();
        assert!(under.alpha() > 10, "{under:?}");
    }

    #[test]
    fn an_adjustment_blurs_what_is_beneath_it() {
        let mut sharp = node(
            "box",
            NodeKind::Rect {
                width: Length::Px(4.0),
                height: Length::Px(4.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        sharp.transform.position = Some(Point { x: 32.0, y: 24.0 });
        let mut grade = node("grade", NodeKind::Adjustment);
        grade.effects.push(Effect::Blur { radius: 4.0 });
        let comp = comp_of("graded", vec![sharp, grade]);
        let (_, frame) = first_frame(&comp);
        // A 4x4 box blurred by 4, twice over: the pixel six away from
        // its edge is no longer empty.
        let spread = frame.pixel(40, 24).unwrap();
        assert!(spread.alpha() > 0, "{spread:?}");
    }

    /// A6-03: the layer each node draws into is a window of its own
    /// box now, not the frame. The ink must not move with it: a card
    /// clipped at the frame's edge keeps exactly the clip it had - the
    /// window clips at the frame and nowhere else.
    #[test]
    fn a_windowed_layer_lands_where_the_full_frame_did() {
        let mut clipped = node(
            "clipped",
            NodeKind::Rect {
                width: Length::Px(32.0),
                height: Length::Px(24.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        // The box's centre (its default anchor) at (-8, 6): the box
        // spans (-24, -6)..(8, 18), and the frame keeps (0, 0)..(8, 18).
        clipped.transform.position = Some(Point { x: -8.0, y: 6.0 });
        let comp = comp_of("window", vec![clipped]);
        let (_, frame) = first_frame(&comp);
        // Inside the kept corner, red at both of its edges.
        for (x, y) in [(0u32, 0u32), (7, 17), (0, 17), (7, 0)] {
            let kept = frame.pixel(x, y).unwrap();
            assert_eq!(kept.alpha(), 255, "({x}, {y}) is inside the card: {kept:?}");
            assert!(
                kept.red() > 250 && kept.green() < 5,
                "({x}, {y}) is the card's red: {kept:?}"
            );
        }
        // Past the clip: nothing, and the frame's centre stays empty.
        for (x, y) in [(8u32, 17u32), (8, 18), (32, 24), (63, 47)] {
            let past = frame.pixel(x, y).unwrap();
            assert_eq!(past.alpha(), 0, "({x}, {y}) is outside the card: {past:?}");
        }
    }

    /// A6-03: a window that folds to nothing - a node drawn wholly
    /// outside the frame - draws an empty layer, which composites
    /// nothing: exactly what the full-frame transparent layer did.
    #[test]
    fn a_node_drawn_wholly_outside_the_frame_is_wholly_invisible() {
        let mut outside = node(
            "outside",
            NodeKind::Rect {
                width: Length::Px(8.0),
                height: Length::Px(8.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        outside.transform.position = Some(Point {
            x: -400.0,
            y: -400.0,
        });
        let comp = comp_of("outside", vec![outside]);
        let (_, frame) = first_frame(&comp);
        let mut ink = 0;
        for y in 0..frame.height() {
            for x in 0..frame.width() {
                if frame.pixel(x, y).unwrap().alpha() > 0 {
                    ink += 1;
                }
            }
        }
        assert_eq!(ink, 0, "{ink} pixels of ink from a card off the frame");
    }

    /// A6-03: the window is padded by the reach of every effect, so a
    /// blur's halo lands where the full-frame layer put it - the window
    /// must not become the blur's own frame.
    #[test]
    fn a_windowed_blur_halo_reaches_past_the_windowed_box() {
        let mut card = node(
            "card",
            NodeKind::Rect {
                width: Length::Px(4.0),
                height: Length::Px(4.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        card.transform.position = Some(Point { x: 32.0, y: 24.0 });
        card.effects.push(Effect::Blur { radius: 4.0 });
        let comp = comp_of("halo", vec![card]);
        let (_, frame) = first_frame(&comp);
        // A 4x4 box at the centre, blurred by 4 twice over: the pixel
        // six past its edge is no longer empty, exactly as the
        // full-frame layer left it.
        for (x, y) in [(40u32, 24u32), (24, 24), (32, 30), (32, 18)] {
            let spread = frame.pixel(x, y).unwrap();
            assert!(spread.alpha() > 0, "({x}, {y}) is the halo: {spread:?}");
        }
    }

    #[test]
    fn a_blend_multiplies_what_is_under_it() {
        let mut red = node(
            "red",
            NodeKind::Rect {
                width: Length::Px(64.0),
                height: Length::Px(48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        red.start = 0.0;
        let mut white = node(
            "white",
            NodeKind::Rect {
                width: Length::Px(64.0),
                height: Length::Px(48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 1.0, 1.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        white.blend = Blend::Multiply;
        white.start = 0.0;
        let comp = comp_of("blend", vec![red, white]);
        let (_, frame) = first_frame(&comp);
        let pixel = frame.pixel(32, 24).unwrap();
        assert!(
            pixel.red() > 200,
            "white multiplied over red keeps red: {pixel:?}"
        );
        assert!(pixel.green() < 30, "{pixel:?}");
    }

    #[test]
    fn text_draws_through_the_shaped_run_path() {
        let mut text = node(
            "words",
            NodeKind::Text(Box::new(TextNode {
                text: "HELLO".into(),
                font: "Bebas Neue".into(),
                size: 40.0,
                weight: 400,
                color: Rgba::new(1.0, 1.0, 1.0, 1.0),
                ..TextNode::default()
            })),
        );
        text.transform.position = Some(Point { x: 32.0, y: 24.0 });
        let comp = comp_of("text", vec![text]);
        let (baked, frame) = first_frame(&comp);
        assert_eq!(baked.warnings.len(), 0, "{:?}", baked.warnings);
        // Ink somewhere near the centre: five glyphs at size 40 in a
        // 64-wide frame will clip, but they will draw.
        let mut ink = 0;
        for y in 0..frame.height() {
            for x in 0..frame.width() {
                if frame.pixel(x, y).unwrap().alpha() > 0 {
                    ink += 1;
                }
            }
        }
        assert!(ink > 40, "{ink} pixels of ink");
    }

    #[test]
    fn a_word_that_has_not_been_spoken_is_held_in_place() {
        let mut text = node(
            "karaoke",
            NodeKind::Text(Box::new(TextNode {
                words: vec![
                    crate::comp::Word {
                        text: "ONE".into(),
                        start: 0.0,
                        end: Some(0.5),
                        confidence: None,
                    },
                    crate::comp::Word {
                        text: "TWO".into(),
                        start: 0.5,
                        end: None,
                        confidence: None,
                    },
                ],
                font: "Bebas Neue".into(),
                size: 30.0,
                color: Rgba::new(1.0, 1.0, 1.0, 1.0),
                ..TextNode::default()
            })),
        );
        text.transform.position = Some(Point { x: 32.0, y: 24.0 });
        let comp = comp_of("karaoke", vec![text]);
        let (baked, _) = first_frame(&comp);
        let read = |index: u32| {
            let png = std::fs::read(baked.frame_path(index)).unwrap();
            let frame = tiny_skia::Pixmap::decode_png(&png).unwrap();
            let mut ink = 0;
            for y in 0..frame.height() {
                for x in 0..frame.width() {
                    if frame.pixel(x, y).unwrap().alpha() > 0 {
                        ink += 1;
                    }
                }
            }
            ink
        };
        let early = read(1);
        let late = read(6);
        assert!(early > 20, "the first word is drawn: {early}");
        assert!(
            late > early + 20,
            "the second word arrived: {early} -> {late}"
        );
    }

    #[test]
    fn a_nested_comp_places_its_own_frame() {
        let mut sub = comp_of(
            "sub",
            vec![node("dot", rect(Rgba::new(0.0, 0.0, 1.0, 1.0)))],
        );
        sub.width = 32;
        sub.height = 24;
        sub.duration = 1.0;
        let mut comp = comp_of(
            "parent",
            vec![node("sting", NodeKind::Composition { comp: "sub".into() })],
        );
        comp.comps.insert("sub".into(), sub);
        let (_, frame) = first_frame(&comp);
        // The sub-comp draws its 32x24 blue frame into the parent's
        // 64x48, at its own frame's size, centre default.
        assert_eq!(frame.pixel(32, 24).unwrap().blue(), 255);
        assert_eq!(frame.pixel(4, 4).unwrap().alpha(), 0);
    }

    #[test]
    fn an_image_asset_is_drawn_from_the_source_dir() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let mut picture = tiny_skia::Pixmap::new(8, 8).unwrap();
        picture.fill(tiny_skia::Color::from_rgba8(255, 128, 0, 255));
        std::fs::write(dir.path().join("logo.png"), picture.encode_png().unwrap()).unwrap();
        let mut comp = comp_of(
            "pic",
            vec![node(
                "logo",
                NodeKind::Image {
                    asset: "logo".into(),
                    fit: Fit::Contain,
                },
            )],
        );
        comp.assets.insert(
            "logo".into(),
            crate::comp::Asset {
                src: "logo.png".into(),
                kind: Some(crate::comp::AssetKind::Image),
            },
        );
        let engine = native();
        let request = BakeRequest {
            source_dir: dir.path().into(),
            ..BakeRequest::default()
        };
        let baked = engine
            .bake(&comp, &request, dir.path().join("out").as_path())
            .expect("the bake");
        assert_eq!(baked.warnings.len(), 0, "{:?}", baked.warnings);
        let png = std::fs::read(baked.frame_path(1)).unwrap();
        let frame = tiny_skia::Pixmap::decode_png(&png).unwrap();
        let pixel = frame.pixel(32, 24).unwrap();
        assert!(pixel.red() > 200 && pixel.green() > 60, "{pixel:?}");
    }

    #[test]
    fn markup_and_lottie_and_shaders_are_refused_with_a_warning_not_a_hole() {
        let mut comp = comp_of(
            "warned",
            vec![
                node(
                    "html",
                    NodeKind::Html {
                        markup: "<div>x</div>".into(),
                        css: String::new(),
                        width: Length::Auto,
                        height: Length::Auto,
                    },
                ),
                node(
                    "lottie",
                    NodeKind::Lottie {
                        asset: "anim".into(),
                        r#loop: false,
                    },
                ),
                {
                    let mut shader = node("shaded", rect(Rgba::new(1.0, 1.0, 1.0, 1.0)));
                    shader.effects.push(Effect::Shader {
                        id: "concat.bloom-pulse".into(),
                        params: Default::default(),
                    });
                    shader
                },
                {
                    let mut tracked = node("tracked", rect(Rgba::new(1.0, 1.0, 1.0, 1.0)));
                    tracked
                        .tracks
                        .insert("wobble".into(), Track::constant(Value::number(1.0)));
                    tracked
                },
            ],
        );
        comp.assets.insert(
            "anim".into(),
            crate::comp::Asset {
                src: "anim.json".into(),
                kind: Some(crate::comp::AssetKind::Lottie),
            },
        );
        let (baked, _) = first_frame(&comp);
        let said = baked.warnings.join("\n");
        assert!(said.contains("markup"), "{said}");
        assert!(said.contains("Lottie"), "{said}");
        assert!(said.contains("shader"), "{said}");
        assert!(said.contains("wobble"), "{said}");
    }

    #[test]
    fn an_invalid_comp_is_refused_before_any_render() {
        let mut comp = comp_of("bad", vec![node("orphan", rect(Rgba::hex("#ffffff")))]);
        comp.duration = 0.0;
        let engine = native();
        let dir = tempfile::tempdir().expect("a temp dir");
        let error = engine
            .bake(&comp, &BakeRequest::default(), dir.path())
            .expect_err("an invalid comp is refused");
        assert!(matches!(error, MotionError::Invalid { .. }), "{error}");
    }

    #[test]
    fn a_second_bake_of_the_same_comp_is_served_from_the_cache() {
        let comp = comp_of("cached", vec![node("box", rect(Rgba::hex("#0f0")))]);
        let engine = native();
        let dir = tempfile::tempdir().expect("a temp dir");
        let first = engine
            .bake(&comp, &BakeRequest::default(), dir.path())
            .expect("bake one");
        assert!(!first.cached);
        let second = engine
            .bake(&comp, &BakeRequest::default(), dir.path())
            .expect("bake two");
        assert!(second.cached, "the manifest answers");
        assert_eq!(second.frames, first.frames);
        // A changed comp re-renders: the hash is the cache key.
        let mut moved = comp.clone();
        if let NodeKind::Rect { width, .. } = &mut moved.nodes[0].kind {
            *width = Length::Px(16.0);
        }
        let third = engine
            .bake(&moved, &BakeRequest::default(), dir.path())
            .expect("bake three");
        assert!(!third.cached);
    }

    #[test]
    fn two_bakes_of_one_comp_write_identical_frames() {
        let comp = comp_of("same", vec![node("box", rect(Rgba::hex("#0000ff")))]);
        let engine = native();
        let one = tempfile::tempdir().expect("a temp dir");
        let two = tempfile::tempdir().expect("a temp dir");
        let first = engine
            .bake(&comp, &BakeRequest::default(), one.path())
            .expect("bake one");
        let second = engine
            .bake(&comp, &BakeRequest::default(), two.path())
            .expect("bake two");
        for index in 1..=first.frames.min(second.frames) {
            let a = std::fs::read(first.frame_path(index as u32)).unwrap();
            let b = std::fs::read(second.frame_path(index as u32)).unwrap();
            assert_eq!(a, b, "frame {index} differs between two bakes");
        }
    }

    #[test]
    fn a_bake_at_half_width_renders_the_same_picture_small() {
        let comp = comp_of("half", vec![node("box", rect(Rgba::hex("#ff0000")))]);
        let engine = native();
        let dir = tempfile::tempdir().expect("a temp dir");
        let request = BakeRequest {
            width: Some(32),
            height: Some(24),
            ..BakeRequest::default()
        };
        let baked = engine.bake(&comp, &request, dir.path()).expect("the bake");
        assert_eq!((baked.width, baked.height), (32, 24));
        let png = std::fs::read(baked.frame_path(1)).unwrap();
        let frame = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!(frame.pixel(16, 12).unwrap().red(), 255);
    }

    #[test]
    fn a_ranged_bake_renders_its_shard_without_a_manifest() {
        let comp = comp_of("shard", vec![node("box", rect(Rgba::hex("#ffffff")))]);
        let engine = native();
        let dir = tempfile::tempdir().expect("a temp dir");
        let request = BakeRequest {
            frames: Some((4, 6)),
            ..BakeRequest::default()
        };
        let baked = engine.bake(&comp, &request, dir.path()).expect("the bake");
        assert_eq!(baked.frames, 3);
        assert!(dir.path().join("frames/0004.png").exists());
        assert!(dir.path().join("frames/0006.png").exists());
        assert!(
            !dir.path().join("frames/0003.png").exists(),
            "the shard renders only its range"
        );
        assert!(
            !dir.path().join("manifest.json").exists(),
            "a shard writes no manifest, which is a whole bake's promise"
        );
    }

    #[test]
    fn a_frame_call_answers_one_png_at_the_asked_width() {
        let comp = comp_of("frame", vec![node("box", rect(Rgba::hex("#ff0")))]);
        let engine = native();
        let out = engine
            .frame(&comp, 0.0, Some(32), Path::new("."))
            .expect("the frame");
        let png = std::fs::read(&out).expect("the png on disk");
        let frame = tiny_skia::Pixmap::decode_png(&png).expect("a decodable frame");
        assert_eq!(frame.width(), 32);
        assert_eq!(frame.height(), 24, "the comp's own aspect");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn a_motion_blurred_move_smears_rather_than_strobes() {
        let mut moving = node("box", rect(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        moving.motion_blur = Some(MotionBlur {
            samples: 8,
            shutter: 1.0,
            adaptive: false,
        });
        moving.tracks.insert(
            "position".into(),
            Track::new(vec![
                Key::new(0.0, Value::Point { x: 20.0, y: 24.0 }),
                Key::new(1.0, Value::Point { x: 40.0, y: 24.0 }),
            ]),
        );
        let comp = comp_of("smeared", vec![moving.clone()]);
        let (baked, _) = first_frame(&comp);
        let _ = baked;
        // The fifth frame sits mid-comp, t=0.4s, where the shutter's
        // span [0.35, 0.45] is unclamped. The honest comparison is the
        // same move without the blur: the smear paints wider.
        let columns = |comp: &Comp| {
            let (baked, _) = first_frame(comp);
            let png = std::fs::read(baked.frame_path(5)).expect("frame 5 on disk");
            let frame = tiny_skia::Pixmap::decode_png(&png).expect("a decodable frame");
            (0..frame.width())
                .filter(|x| frame.pixel(*x, 24).unwrap().alpha() > 0)
                .count()
        };
        let mut sharp_moving = moving;
        sharp_moving.motion_blur = None;
        let sharp_comp = comp_of("sharp", vec![sharp_moving]);
        let smeared_columns = columns(&comp);
        let sharp_columns = columns(&sharp_comp);
        assert!(
            smeared_columns > sharp_columns,
            "the smear paints {smeared_columns}, the sharp box {sharp_columns}"
        );
        assert!(smeared_columns >= 34, "{smeared_columns} columns painted");
    }

    /// How many pixels of the frame carry ink.
    fn ink_of(frame: &tiny_skia::Pixmap) -> usize {
        frame
            .data()
            .chunks_exact(4)
            .filter(|pixel| pixel[3] > 0)
            .count()
    }

    /// A 2.5D pitch stands the card up: the same rectangle, tipped 60
    /// degrees about its horizontal axis, covers about half the flat
    /// card's area - the height cosines down while the width holds.
    #[test]
    fn a_pitched_card_covers_less_of_the_frame() {
        let flat = comp_of("flat", vec![node("card", rect(Rgba::hex("#ff4433")))]);
        let mut tipped = node("card", rect(Rgba::hex("#ff4433")));
        tipped.transform.rotate_x = 60.0;
        let pitched = comp_of("pitched", vec![tipped]);
        let (_, flat_frame) = first_frame(&flat);
        let (_, tipped_frame) = first_frame(&pitched);
        let (flat_ink, tipped_ink) = (ink_of(&flat_frame), ink_of(&tipped_frame));
        assert!(
            tipped_ink < flat_ink * 9 / 10,
            "a 60-degree pitch stands the card up: flat {flat_ink}, tipped {tipped_ink}"
        );
        assert!(tipped_ink > 0, "the card still draws");
    }

    /// Depth scales through the perspective divide: with the eye 200px
    /// behind the plane, a card pushed 100px toward the viewer doubles.
    #[test]
    fn depth_scales_through_the_perspective_divide() {
        let flat = comp_of("flat", vec![node("card", rect(Rgba::hex("#33aaff")))]);
        let mut near = node("card", rect(Rgba::hex("#33aaff")));
        near.transform.perspective = 200.0;
        near.transform.z = 100.0;
        let comp = comp_of("near", vec![near]);
        let (_, flat_frame) = first_frame(&flat);
        let (_, near_frame) = first_frame(&comp);
        let (flat_ink, near_ink) = (ink_of(&flat_frame), ink_of(&near_frame));
        assert!(
            near_ink > flat_ink * 3,
            "the divide scales the card by 1/(1 - z/perspective): flat {flat_ink}, near {near_ink}"
        );
    }

    /// A card turned past edge-on shows its back, and a back is culled:
    /// 180 degrees of yaw leaves the frame empty.
    #[test]
    fn a_turned_away_card_is_culled() {
        let mut turned = node("card", rect(Rgba::hex("#ff4433")));
        turned.transform.rotate_y = 180.0;
        let comp = comp_of("turned", vec![turned]);
        let (_, frame) = first_frame(&comp);
        assert_eq!(ink_of(&frame), 0, "the back of a card draws nothing");
    }

    /// Depth orders the placements: a nearer node draws over a farther
    /// one whatever the paint order says. The red card is painted first
    /// and stands nearer, so it wins the centre.
    #[test]
    fn a_nearer_node_draws_over_a_farther_one() {
        let mut near = node("near", rect(Rgba::hex("#ff0000")));
        near.transform.z = 50.0;
        let far = node("far", rect(Rgba::hex("#0000ff")));
        let comp = comp_of("z", vec![near, far]);
        let (_, frame) = first_frame(&comp);
        let centre = frame.pixel(32, 24).expect("canvas centre");
        assert!(centre.red() > 200, "the nearer card wins: {centre:?}");
        assert!(
            centre.blue() < 10,
            "the farther card is under it: {centre:?}"
        );
    }

    /// Depth of field: the layer on the focal plane holds its edge, the
    /// one 40px off it with the aperture open softens past where the
    /// flat card ever reached.
    #[test]
    fn depth_of_field_blurs_what_sits_off_the_focal_plane() {
        let camera = |aperture: f64| {
            let mut card = node("card", rect(Rgba::hex("#ffffff")));
            card.transform.z = 6.0;
            comp_of(
                "dof",
                vec![
                    node(
                        "lens",
                        NodeKind::Camera {
                            rig: crate::camera::Camera3D::default(),
                            dof: Some(crate::comp::DepthOfField {
                                focal_distance: 0.0,
                                aperture,
                            }),
                        },
                    ),
                    card,
                ],
            )
        };
        let (_, sharp) = first_frame(&camera(0.0));
        let (_, soft) = first_frame(&camera(0.5));
        // The card's right edge sits at x=48; four columns past it are
        // ink only once the lens has softened the edge.
        let edge = |frame: &tiny_skia::Pixmap| frame.pixel(52, 24).expect("past the edge").alpha();
        assert_eq!(edge(&sharp), 0, "the sharp card ends at its edge");
        assert!(edge(&soft) > 0, "the defocused card bleeds past its edge");
    }

    /// A camera flown closer magnifies the frame about its centre: the
    /// resting camera's distance halved doubles the card.
    #[test]
    fn a_camera_flown_closer_magnifies_the_frame() {
        let resting_z = (48.0 / 2.0) / (crate::camera::DEFAULT_FOV / 2.0).to_radians().tan();
        let card = |w: f64, h: f64| NodeKind::Rect {
            width: Length::Px(w),
            height: Length::Px(h),
            fill: Some(Paint::Solid {
                color: Rgba::hex("#33aaff"),
            }),
            radius: 0.0,
        };
        let flat = comp_of("flat", vec![node("card", card(16.0, 12.0))]);
        let flown = comp_of(
            "flown",
            vec![
                node(
                    "lens",
                    NodeKind::Camera {
                        rig: crate::camera::Camera3D {
                            path: vec![crate::camera::CameraStop {
                                at: 0.0,
                                x: 32.0,
                                y: 24.0,
                                z: resting_z / 2.0,
                                curve: None,
                            }],
                            ..Default::default()
                        },
                        dof: None,
                    },
                ),
                node("card", card(16.0, 12.0)),
            ],
        );
        let (_, flat_frame) = first_frame(&flat);
        let (_, flown_frame) = first_frame(&flown);
        let (flat_ink, flown_ink) = (ink_of(&flat_frame), ink_of(&flown_frame));
        assert!(
            flown_ink > flat_ink * 3,
            "half the distance, twice the size in each axis: flat {flat_ink}, flown {flown_ink}"
        );
    }

    /// A camera standing exactly at rest photographs the z = 0 plane
    /// one-to-one - the same bytes a camera-less comp bakes, which is
    /// the compatibility promise the whole 3D chain is built on.
    #[test]
    fn a_camera_at_rest_draws_the_comp_it_always_drew() {
        let resting_z = (48.0 / 2.0) / (crate::camera::DEFAULT_FOV / 2.0).to_radians().tan();
        let plain = comp_of("plain", vec![node("card", rect(Rgba::hex("#dd44ff")))]);
        let with_lens = comp_of(
            "lensed",
            vec![
                node(
                    "lens",
                    NodeKind::Camera {
                        rig: crate::camera::Camera3D {
                            path: vec![crate::camera::CameraStop {
                                at: 0.0,
                                x: 32.0,
                                y: 24.0,
                                z: resting_z,
                                curve: None,
                            }],
                            ..Default::default()
                        },
                        dof: None,
                    },
                ),
                node("card", rect(Rgba::hex("#dd44ff"))),
            ],
        );
        let (plain_baked, _) = first_frame(&plain);
        let (lens_baked, _) = first_frame(&with_lens);
        let plain_png = std::fs::read(plain_baked.frame_path(1)).expect("plain frame");
        let lens_png = std::fs::read(lens_baked.frame_path(1)).expect("lensed frame");
        assert_eq!(
            plain_png, lens_png,
            "a resting camera changes not one byte of the frame"
        );
    }

    /// The distortion catalogue draws, and each of its members is named
    /// in what Geneva cannot: a comp that carries one routes native.
    #[test]
    fn the_distortions_draw_and_route_native() {
        let distortions = [
            Effect::Ripple {
                amplitude: 4.0,
                wavelength: 16.0,
                speed: 1.0,
            },
            Effect::Wave {
                amplitude: 4.0,
                wavelength: 20.0,
                angle: 0.0,
                speed: 1.0,
            },
            Effect::Bulge {
                amount: 0.5,
                radius: 20.0,
            },
            // A size that does not divide the card's own edges, so
            // the mosaic's blocks straddle them rather than tiling
            // inside them.
            Effect::Pixelate { size: 5.0 },
            Effect::Scanlines {
                count: 12,
                opacity: 0.5,
            },
            Effect::Tracking {
                amount: 4.0,
                speed: 8.0,
            },
            Effect::Kaleidoscope {
                segments: 4,
                rotation: 0.0,
            },
        ];
        let plain = comp_of("plain", vec![node("card", rect(Rgba::hex("#ff4433")))]);
        let (_, plain_frame) = first_frame(&plain);
        for effect in distortions {
            let mut card = node("card", rect(Rgba::hex("#ff4433")));
            // Off-centre, so the symmetric folds - a kaleidoscope about
            // the frame's own centre - have an asymmetry to fold.
            card.transform.position = Some(Point::new(20.0, 20.0));
            card.effects.push(effect.clone());
            let comp = comp_of("distorted", vec![card]);
            assert!(comp.validate().is_empty(), "{effect:?}");
            assert!(
                comp.geneva_inexpressible().contains(&"a distortion effect"),
                "{effect:?}"
            );
            let (_, frame) = first_frame(&comp);
            assert!(ink_of(&frame) > 0, "{effect:?} draws something");
            assert!(
                frame.data() != plain_frame.data(),
                "{effect:?} is not a no-op over the plain frame"
            );
        }
    }

    /// A distortion with impossible numbers is refused before the bake,
    /// with a pointer into the effects list.
    #[test]
    fn a_distortion_with_impossible_numbers_is_refused() {
        let mut card = node("card", rect(Rgba::hex("#ffffff")));
        card.effects.push(Effect::Pixelate { size: 0.0 });
        let comp = comp_of("bad", vec![card]);
        let found = comp.validate();
        assert!(
            found
                .iter()
                .any(|d| d.path == "/nodes/0/effects" && d.message.contains("pixelation")),
            "{found:?}"
        );
    }

    /// An adaptive blur renders a still node once: the frame is the plain
    /// frame, byte for byte, however many samples the field allows.
    #[test]
    fn an_adaptive_blur_renders_a_still_node_once() {
        let plain = comp_of("plain", vec![node("card", rect(Rgba::hex("#33aa55")))]);
        let mut still = node("card", rect(Rgba::hex("#33aa55")));
        still.motion_blur = Some(MotionBlur {
            samples: 16,
            shutter: 0.5,
            adaptive: true,
        });
        let blurred = comp_of("still", vec![still]);
        let (_, plain_frame) = first_frame(&plain);
        let (_, still_frame) = first_frame(&blurred);
        assert_eq!(
            plain_frame.data(),
            still_frame.data(),
            "a still node's adaptive blur is the plain frame"
        );
    }

    /// A moving node spends the samples: the adaptive smear differs from
    /// both the plain frame and the same node without the blur.
    #[test]
    fn an_adaptive_blur_smears_a_moving_node() {
        let mut moving = node("card", rect(Rgba::hex("#33aa55")));
        moving.tracks.insert(
            "position".into(),
            Track::new(vec![
                Key::new(0.0, Value::Point { x: 0.0, y: 24.0 }),
                Key::new(1.0, Value::Point { x: 64.0, y: 24.0 }),
            ]),
        );
        let plain = comp_of("moving", vec![moving.clone()]);
        moving.motion_blur = Some(MotionBlur {
            samples: 16,
            shutter: 0.5,
            adaptive: true,
        });
        let blurred = comp_of("moving-blurred", vec![moving]);
        let (_, plain_frame) = first_frame(&plain);
        let (_, blurred_frame) = first_frame(&blurred);
        assert_ne!(
            plain_frame.data(),
            blurred_frame.data(),
            "the moving node smears where the plain frame does not"
        );
    }

    /// A boolean cut takes a bite out of a filled square: the middle
    /// goes, the rim stays.
    #[test]
    fn a_boolean_cut_takes_a_bite() {
        let square = |x0: f64, y0: f64, size: f64| {
            vec![
                crate::comp::PathCommand::MoveTo {
                    point: Point { x: x0, y: y0 },
                },
                crate::comp::PathCommand::LineTo {
                    point: Point {
                        x: x0 + size,
                        y: y0,
                    },
                },
                crate::comp::PathCommand::LineTo {
                    point: Point {
                        x: x0 + size,
                        y: y0 + size,
                    },
                },
                crate::comp::PathCommand::LineTo {
                    point: Point {
                        x: x0,
                        y: y0 + size,
                    },
                },
                crate::comp::PathCommand::Close,
            ]
        };
        let mark = node(
            "mark",
            NodeKind::Path {
                commands: square(8.0, 8.0, 48.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(1.0, 0.5, 0.0, 1.0),
                }),
                stroke: None,
                dash: None,
                trim: None,
                morph: None,
                boolean: Some(crate::comp::BooleanCombine {
                    operand: square(24.0, 16.0, 16.0),
                    op: crate::comp::BooleanOp::Subtract,
                }),
                taper: None,
            },
        );
        let comp = comp_of("cut", vec![mark]);
        let (_, frame) = first_frame(&comp);
        // The rim of the mark is orange, the bitten middle is not.
        let rim = frame.pixel(12, 24).unwrap();
        assert!(rim.red() > 200 && rim.green() > 60, "{rim:?}");
        let below = frame.pixel(32, 40).unwrap();
        assert!(below.red() > 200 && below.green() > 60, "{below:?}");
        let bite = frame.pixel(32, 16).unwrap();
        assert_eq!(bite.alpha(), 0, "{bite:?}");
    }

    /// A rig poses its bones for a target and carries its attached
    /// child: the chain bends toward the keyed target, and the artwork
    /// riding the tip lands rotated with its bone.
    #[test]
    fn a_rig_reaches_and_carries() {
        let mut rig = node(
            "arm",
            NodeKind::Rig {
                bones: vec![
                    crate::ik::Bone {
                        length: 20.0,
                        rest: 0.0,
                        limits: None,
                        attach: None,
                    },
                    crate::ik::Bone {
                        length: 20.0,
                        rest: 0.0,
                        limits: None,
                        attach: Some("hand".into()),
                    },
                ],
                fill: None,
                stroke: Some(Stroke {
                    color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                    width: 2.0,
                }),
            },
        );
        rig.tracks.insert(
            "target".into(),
            Track::new(vec![Key::new(0.0, Value::Point { x: 30.0, y: 10.0 })]),
        );
        let hand = node(
            "hand",
            NodeKind::Rect {
                width: Length::Px(6.0),
                height: Length::Px(6.0),
                fill: Some(Paint::Solid {
                    color: Rgba::new(0.0, 0.0, 1.0, 1.0),
                }),
                radius: 0.0,
            },
        );
        let hand = {
            let mut hand = hand;
            hand.parent = Some("arm".into());
            // The hand sits at its own origin, so the bone's transform
            // is the whole ride: the default a parentless node gets
            // would carry the frame's centre along.
            hand.transform.position = Some(Point { x: 0.0, y: 0.0 });
            hand
        };
        let comp = comp_of("rig", vec![rig, hand]);
        let (_, frame) = first_frame(&comp);
        // The chain's own bounds centre on the node's position, so the
        // local target (30, 10) lands around (47, 28) on the frame: a
        // 20+20 chain reaching 31.6 bends, and its tip's ink lands
        // there.
        let mut reached = false;
        for x in 43..=51 {
            for y in 24..=32 {
                let pixel = frame.pixel(x, y).unwrap();
                if pixel.red() > 150 && pixel.alpha() == 255 {
                    reached = true;
                }
            }
        }
        assert!(reached, "the rig's ink never reached its target");
        // The hand rides the tip: blue ink near the same landing, from
        // the child the bone carries.
        let mut carried = false;
        for x in 39..=55 {
            for y in 20..=36 {
                let pixel = frame.pixel(x, y).unwrap();
                if pixel.blue() > 150 && pixel.red() < 100 {
                    carried = true;
                }
            }
        }
        assert!(carried, "the attached hand never rode the bone");
    }

    /// A tapered stroke grows from its tip and lands an arrow head:
    /// thin where it starts, fat where it ends, flanked at the landing.
    #[test]
    fn a_tapered_stroke_grows_and_lands() {
        let arrow = node(
            "arrow",
            NodeKind::Path {
                commands: vec![
                    crate::comp::PathCommand::MoveTo {
                        point: Point { x: 4.0, y: 24.0 },
                    },
                    crate::comp::PathCommand::LineTo {
                        point: Point { x: 56.0, y: 24.0 },
                    },
                ],
                fill: None,
                stroke: Some(Stroke {
                    color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                    width: 4.0,
                }),
                dash: None,
                trim: None,
                morph: None,
                boolean: None,
                taper: Some(crate::comp::StrokeTaper {
                    start: 0.0,
                    end: 1.0,
                    arrow: Some(crate::comp::ArrowHead {
                        length: 1.5,
                        width: 3.0,
                    }),
                }),
            },
        );
        let comp = comp_of("arrow", vec![arrow]);
        let (_, frame) = first_frame(&comp);
        // The tip at x=4 is a point: nothing to draw a pixel or two in.
        let tip = frame.pixel(5, 24).unwrap();
        assert_eq!(tip.alpha(), 0, "{tip:?}");
        // The tail runs at the stroke's whole width.
        let tail = frame.pixel(54, 24).unwrap();
        assert!(tail.red() > 200, "{tail:?}");
        // The head flanks past the ribbon's own width: the triangle's
        // base (x=56) spans 18..=30 where the ribbon spans 22..=26, so
        // a pixel one step in from the base, outside the ribbon, is
        // the head's own ink.
        let flank = frame.pixel(58, 27).unwrap();
        assert!(flank.red() > 200, "{flank:?}");
    }
}
