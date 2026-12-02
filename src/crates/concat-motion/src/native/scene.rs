// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The walk that turns one comp at one moment into one frame: nodes in
//! paint order under their composed transforms, each through the same
//! layer pipeline - content, mask, matte, effects, motion blur, then
//! the blend and opacity onto what is under it.
//!
//! The semantics here are the document's, which the Geneva sidecar
//! approximates on its flattened timeline: a parent's position, scale
//! and rotation are inherited by its children (a scaled or rotated
//! parent is a divergence Geneva refuses to draw, so the comps that
//! use them arrive here), percentages resolve against the nearest box
//! ancestor and otherwise the comp's frame, and every pixel blends in
//! linear light the way the project's compositor blends.
//!
//! On top of that flat chain sits the 3D one, and the two are kept
//! apart deliberately. A node's `rotate_x`, `rotate_y`, `z` and
//! `perspective` compose into a 4x4 bracket that hinges at the anchor;
//! the bracket is conjugated through the node's affine world so it
//! turns in its own placed space, the parent's bracket rides on top of
//! that, and a camera node's view-projection rides on top of the
//! whole chain. The composed 4x4 reduces to a 3x3 homography on the
//! layer's plane and is drawn by one projective blit ([`raster::warp`]);
//! the affine path every flat comp takes is untouched, so the same
//! document renders the same pixels it always did. Depth orders the
//! placements (nearer over farther, whatever the paint order says) and
//! feeds the camera's depth of field; a layer turned past edge-on is
//! culled as the back of the card it is.

use std::collections::{HashMap, HashSet};

use glam::DMat4;
use tiny_skia::{Pixmap, Transform};

use crate::comp::{
    Blend, Comp, DepthOfField, Effect, Fit, Length, Mask, MaskShape, MatteMode, Node, NodeKind,
    Paint, Point, Rgba, TextNode,
};
use crate::native::images::Pictures;
use crate::native::raster;
use crate::native::shapes;
use crate::native::text;
use crate::track::Value;

/// One comp, one moment, one canvas: everything a frame needs, held
/// across the nodes that share it.
pub(crate) struct Scene<'a> {
    /// The document being drawn.
    pub comp: &'a Comp,
    /// Where the comp's asset paths resolve from.
    pub source_dir: std::path::PathBuf,
    /// The faces a text node is set in.
    pub fonts: &'a concat_text::Fonts,
    /// The stills this bake has decoded, shared across frames.
    pub pictures: &'a mut Pictures,
    /// What could not be drawn as written, named per node.
    pub warnings: &'a mut Vec<String>,
    /// The output canvas, in pixels.
    pub frame: (f64, f64),
    /// The uniform comp-to-output scale.
    pub scale: f64,
}

/// A node's box: its size and where the ink starts, both in output
/// pixels. The anchor fractions read the size; the origin is where the
/// box's top-left sits in the content's own pixels, which is `(0, 0)`
/// for everything the builders draw and the bounds' corner for a path.
type NodeBox = ((f64, f64), (f64, f64));

/// A node's layer window: the rectangle of the *target* its own ink
/// can land in, `(x0, y0, x1, y1)` in whole target pixels, top-left
/// inclusive and bottom-right exclusive, or `None` for the full frame
/// (A6-03).
///
/// The layer pipeline draws a node into a pixmap of its window instead
/// of the frame it sits on - a caption card is a few hundred thousand
/// pixels, not the two million a full frame is, and a bake pays for
/// every node of every frame. The window is the node's own box through
/// its world transform, padded by everything that throws ink past the
/// box (a blur, a shadow, a glow, the lens), and never larger than the
/// frame: ink outside the frame was invisible before and stays that
/// way, byte for byte, because the window is whole-pixel aligned and
/// every placement rides the same shifted world the full-frame layer
/// rode.
///
/// `None` is the honest frame for every node whose ink a box cannot
/// bound: a group's or a rig's children, a path's stroke, taper and
/// boolean second outline, a Lottie's or an HTML comp's own frame, and
/// anything whose ink rides its own clock (a motion-blur sample
/// renders its own content, a `morph` or `size` track redraws past the
/// box the walk measured). Every *target* stays frame-coordinated -
/// only leaf content is windowed - so a window's origin in frame
/// pixels is the rect's own origin, which is what a matte stencil
/// reads (see [`apply_matte`]). A window that folds to nothing is a
/// node drawn outside the frame: an empty layer that composites no
/// pixels, exactly what the full-frame transparent layer did before.
type Window = Option<(f64, f64, f64, f64)>;

/// A stroke as the content carries it: colour, width in local pixels,
/// and the dash `(pattern, offset)` when it draws on.
type Pen = (Rgba, f64, Option<(Vec<f64>, f64)>);

/// A posed rig, as the content carries it: the chain as one path
/// (every bone a subpath from its joint to its tip), the paints the
/// bones draw with, and the transforms the attached nodes compose
/// onto, keyed by the node each carries.
struct RigPose {
    /// The chain: every bone one subpath.
    bones: tiny_skia::Path,
    /// What the bones fill with, when they fill.
    fill: Option<Paint>,
    /// What the bones stroke with, in local pixels.
    stroke: Option<Pen>,
    /// `(node id, bone transform)` for every bone that carries a node.
    attach: Vec<(String, Transform)>,
}

/// A node's content, rendered and ready to place.
enum Content {
    /// A shape or path, in its own pixels: the path, what fills it,
    /// what strokes it, and whether a missing fill means white (the
    /// shapes' default) or nothing (a stroke-only path).
    Shape {
        /// The outline, local pixels.
        path: tiny_skia::Path,
        /// The fill, when it has one.
        fill: Option<Paint>,
        /// The stroke, when it has one: colour, width in local pixels,
        /// and the dash `(pattern, offset)` when it draws on.
        stroke: Option<Pen>,
        /// Whether the shape fills with white when its paint is `None`:
        /// true for rectangles and ellipses, false for a path, which is
        /// an outline first.
        default_fill: bool,
        /// A tapered stroke's ribbon, drawn as a filled polygon in
        /// addition to the shape's own fill: the stroke it replaces.
        /// Boxed to keep the variant from dwarfing the others.
        ribbon: Option<Box<(tiny_skia::Path, Rgba)>>,
    },
    /// A posed bone rig: the bones as one path of subpaths, the paints
    /// they draw with, and each bone's transform for the node it
    /// carries at its tip.
    Rig(Box<RigPose>),
    /// Text, as the passes that composite it.
    Text(Box<text::TextPasses>),
    /// A picture, blitted through a fit transform.
    Image {
        /// The picture, at its own pixels.
        pixmap: Pixmap,
        /// Maps picture pixels onto the node's box, which is the frame
        /// the comp draws: the placement the sequence path has always
        /// given a picture.
        fit: Transform,
    },
    /// A sub-comp, rendered at its own frame.
    Composition(Pixmap),
    /// A CPU 3D scene, rendered at the output frame.
    Scene3D(Pixmap),
    /// Nothing of its own: a group, or a kind this engine declines.
    Nothing,
}

impl Scene<'_> {
    /// The frame at `at` seconds: background, then every node in paint
    /// order through the layer pipeline.
    ///
    /// Two passes, because a track matte reads a source that may sit
    /// anywhere in paint order: the first walk renders every matte
    /// source aside - and, while it is at it, remembers every node's
    /// content and world so the second walk places rather than
    /// re-renders.
    pub fn draw(&mut self, at: f64) -> Pixmap {
        let mut frame = Pixmap::new(self.frame.0 as u32, self.frame.1 as u32)
            .unwrap_or_else(|| Pixmap::new(1, 1).expect("a 1x1 pixmap always allocates"));
        if self.comp.background.a > 0.0 {
            frame.fill(shapes::color_skia(self.comp.background));
        }
        // A matte source draws nothing of its own while it is a matte;
        // its pixels are rendered aside and read as a stencil.
        let matte_sources: HashSet<String> = self
            .comp
            .nodes
            .iter()
            .filter_map(|node| node.matte.as_ref().map(|matte| matte.source.clone()))
            .collect();
        // Whose box someone else reads: a node with children places
        // them through its own transform, so its box has to be known
        // even when it draws nothing itself.
        let parents: HashSet<&str> = self
            .comp
            .nodes
            .iter()
            .filter_map(|node| node.parent.as_deref())
            .collect();
        // The 3D machinery, woken only when the document asks for it: a
        // camera covering this moment, a layer transform that speaks z,
        // or a track driving one. Without any of these - the comp every
        // existing document is - the walk below is the exact one it
        // always was, pixel for pixel.
        let camera = self.camera_at(at);
        let camera_vp = camera.map(|(rig, _)| {
            let vp = rig.view_projection(
                at,
                self.comp.duration,
                f64::from(self.comp.width),
                f64::from(self.comp.height),
            );
            // The chain this joins works in output pixels; conjugate the
            // comp-pixel matrix by the bake's own scale.
            let scale = DMat4::from_scale(glam::DVec3::splat(self.scale));
            scale * vp * scale.inverse()
        });
        let camera_dof = camera.and_then(|(_, dof)| dof);
        let depth_3d = camera.is_some()
            || self
                .comp
                .nodes
                .iter()
                .any(|node| speaks_z(node) || node.tracks.keys().any(|name| is_3d_track(name)));
        let mut stencils: HashMap<String, Pixmap> = HashMap::new();
        let mut worlds: HashMap<String, Transform> = HashMap::new();
        let mut rendered: HashMap<String, Content> = HashMap::new();
        let mut boxes: HashMap<String, NodeBox> = HashMap::new();
        // The 3D residuals and depths, filled only when `depth_3d`: the
        // 4x4 a node's own bracket and every ancestor's amount to, and
        // how far down the camera's axis its anchor sits.
        let mut residuals: HashMap<String, Option<DMat4>> = HashMap::new();
        let mut depths: HashMap<String, f64> = HashMap::new();
        for node in self.comp.paint_order() {
            let parent_world = node
                .parent
                .as_deref()
                .and_then(|parent| worlds.get(parent))
                .copied()
                .unwrap_or(Transform::identity());
            let parent_residual = node
                .parent
                .as_deref()
                .and_then(|parent| residuals.get(parent))
                .copied()
                .flatten();
            let needs_content =
                parents.contains(node.id.as_str()) || matte_sources.contains(&node.id);
            if needs_content || node.covers(at, self.comp.duration) {
                let content = self.content_of(node, at, 0);
                let box_of = self.box_of(node, &content);
                let reference = node_transform_reference(self, node);
                let world =
                    parent_world.pre_concat(self.local_transform(node, at, reference, box_of));
                rendered.insert(node.id.clone(), content);
                boxes.insert(node.id.clone(), box_of);
                worlds.insert(node.id.clone(), world);
                if depth_3d {
                    // The node's own bracket, conjugated so it turns about
                    // the anchor the flat chain placed - the same point the
                    // flat chain's own rotation and scale turn about - with
                    // the parent's whole residual riding on top. Hinging at
                    // the anchor's placed point rather than at the world
                    // transform's origin is what keeps a card's pitch a
                    // card's pitch: a bracket conjugated by the affine
                    // alone turns about the box's corner.
                    let residual = match self.bracket_3d(node, at) {
                        Some(own) => {
                            let hinge = hinge_of(&world, node, box_of);
                            let conjugated = hinge * own * hinge.inverse();
                            match parent_residual {
                                Some(chain) => Some(chain * conjugated),
                                None => Some(conjugated),
                            }
                        }
                        None => parent_residual,
                    };
                    // The anchor's place on the depth axis, read from the
                    // residual's own z row and never from the camera:
                    // depth is a property of the scene - the same number
                    // a lens focuses at - not of wherever the eye stands.
                    if let Some(matrix) = residual {
                        let anchor = anchor_of(node, box_of);
                        depths.insert(
                            node.id.clone(),
                            (matrix * glam::DVec4::new(anchor.0, anchor.1, 0.0, 1.0)).z,
                        );
                    }
                    residuals.insert(node.id.clone(), residual);
                }
                if matte_sources.contains(&node.id) {
                    let content = rendered.remove(&node.id);
                    if let Some(mut stencil) = self.node_layer_at(
                        node,
                        at,
                        parent_world,
                        content,
                        box_of,
                        &HashMap::new(),
                        &mut rendered,
                        0,
                        // A matte stencil is drawn full-frame: the frame's
                        // own pixels are the language every matted layer
                        // reads it in, whatever window the layer itself
                        // draws into (A6-03).
                        None,
                    ) {
                        // A matte source's own 3D turns its stencil with
                        // it, hinged at its anchor the same way its own
                        // placement is; the consumer's chain is applied
                        // when the matted layer is placed. The stencil is
                        // full-frame (A6-03), so its warp needs no window.
                        if let Some(own) = self.bracket_3d(node, at) {
                            let hinge = hinge_of(&world, node, box_of);
                            stencil =
                                warp_pixmap(&stencil, &(hinge * own * hinge.inverse()), (0.0, 0.0));
                        }
                        stencils.insert(node.id.clone(), stencil);
                    }
                }
            } else {
                // Nothing places it and nothing hangs off it: the world
                // it would have had is read by no one.
                worlds.insert(node.id.clone(), parent_world);
                if depth_3d {
                    residuals.insert(node.id.clone(), parent_residual);
                }
            }
        }
        // A child of a group is drawn by its group's own layer, which
        // the second walk below places whole; placing the child again
        // on its own row would composite it a second time - a
        // translucent child of a group reads as nearly solid, and a
        // blended one doubles its effect. Only a group that is placed
        // this frame (it covers `at`) draws its children this way; one
        // outside its span leaves them to their own rows, as before.
        let placed_groups: HashSet<&str> = self
            .comp
            .nodes
            .iter()
            .filter(|node| {
                matches!(node.kind, NodeKind::Group { .. }) && node.covers(at, self.comp.duration)
            })
            .map(|node| node.id.as_str())
            .collect();
        // The placements, collected so depth can order them: a nearer
        // layer draws over a farther one whatever the paint order says.
        // A flat comp keeps its authored order exactly - every depth is
        // zero and the sort never runs.
        let mut placements: Vec<(&Node, Transform, NodeBox, f64, usize)> = Vec::new();
        for (index, node) in self.comp.paint_order().iter().enumerate() {
            if matte_sources.contains(&node.id) {
                continue;
            }
            if node
                .parent
                .as_deref()
                .is_some_and(|parent| placed_groups.contains(parent))
            {
                continue;
            }
            if !node.covers(at, self.comp.duration) {
                continue;
            }
            // A camera photographs; it is not itself placed. The walk
            // found the one covering this moment above.
            if matches!(node.kind, NodeKind::Camera { .. }) {
                continue;
            }
            let parent_world = node
                .parent
                .as_deref()
                .and_then(|parent| worlds.get(parent))
                .copied()
                .unwrap_or(Transform::identity());
            let box_of = boxes
                .get(&node.id)
                .copied()
                .unwrap_or((self.frame, (0.0, 0.0)));
            let depth = depths.get(&node.id).copied().unwrap_or(0.0);
            placements.push((node, parent_world, box_of, depth, index));
        }
        if depth_3d {
            placements.sort_by(|a, b| a.3.total_cmp(&b.3).then(a.4.cmp(&b.4)));
        }
        for (node, parent_world, box_of, depth, _) in placements {
            if matches!(node.kind, NodeKind::Adjustment) {
                self.apply_adjustment(node, at, &mut frame);
                continue;
            }
            let content = rendered.remove(&node.id);
            // The warp this placement draws through: the camera's
            // view-projection over the node's whole residual chain.
            let warp = match &camera_vp {
                Some(vp) => Some(
                    *vp * residuals
                        .get(&node.id)
                        .copied()
                        .flatten()
                        .unwrap_or(DMat4::IDENTITY),
                ),
                None => residuals.get(&node.id).copied().flatten(),
            };
            self.place(
                node,
                at,
                parent_world,
                content,
                box_of,
                &mut frame,
                &stencils,
                &mut rendered,
                0,
                warp,
                depth,
                camera_dof,
            );
        }
        frame
    }

    /// One node onto a target: content into a layer, mask, matte,
    /// effects and motion blur through it, then the composite. The
    /// content arrives rendered when the walk already had it.
    ///
    /// The `warp` is the 3D half of the placement: the camera's
    /// view-projection over the node's whole residual chain, drawn as
    /// one projective blit of the finished layer. `None`, or a matrix
    /// that reads as the identity, takes the flat composite the walk
    /// has always taken. `z_depth` is where the node's anchor sits on
    /// the depth axis, which a camera's `dof` turns into blur.
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        node: &Node,
        at: f64,
        parent_world: Transform,
        content: Option<Content>,
        box_of: NodeBox,
        target: &mut Pixmap,
        stencils: &HashMap<String, Pixmap>,
        rendered: &mut HashMap<String, Content>,
        depth: usize,
        warp: Option<DMat4>,
        z_depth: f64,
        dof: Option<DepthOfField>,
    ) {
        // The depth-of-field blur every sample of the node shares: the
        // whole layer sits at one depth, so the lens blurs it once. The
        // radius is read before the closure so the closure borrows
        // nothing of `self` the walk below needs.
        let defocus_radius =
            dof.map(|dof| dof.aperture * (z_depth - dof.focal_distance * self.scale).abs());
        let defocus = |layer: &mut Pixmap| {
            if let Some(radius) = defocus_radius
                && radius >= 0.5
            {
                raster::blur(layer, radius);
            }
        };
        // A6-03: the window this node's layer draws into - its own box
        // through its world, padded by everything that throws ink
        // past it, or the full frame for every node a box cannot bound
        // (a motion-blurred node among them: its samples render their
        // own content on their own clock, and the window the walk
        // measured at `at` would clip the smear they draw).
        let window = self.window_of(
            node,
            at,
            parent_world,
            box_of,
            defocus_radius.unwrap_or(0.0),
        );
        let window_offset = window.map_or((0.0, 0.0), |rect| (rect.0, rect.1));
        // Motion blur wraps everything else the node does: the whole
        // subtree, sampled across the shutter and averaged. An adaptive
        // blur spends the samples where the motion is: the node's anchor
        // is placed at this frame and the next, the distance between
        // the two is the velocity in pixels per frame, and the samples
        // follow it - a still node renders once, however many the field
        // allows, and a fast one spends them all.
        if let Some(blur) = &node.motion_blur {
            let samples = if blur.adaptive {
                let dt = 1.0 / self.comp.fps.max(1e-6);
                let reference = node_transform_reference(self, node);
                let anchor = anchor_of(node, box_of);
                let place_at = |t: f64| {
                    let local = self.local_transform(node, t, reference, box_of);
                    let mut point = tiny_skia::Point {
                        x: anchor.0 as f32,
                        y: anchor.1 as f32,
                    };
                    parent_world.pre_concat(local).map_point(&mut point);
                    (f64::from(point.x), f64::from(point.y))
                };
                let (x0, y0) = place_at(at);
                let (x1, y1) = place_at(at + dt);
                let velocity = (x1 - x0).hypot(y1 - y0);
                // One more sample for every six pixels of travel, from
                // one to the field's own cap - the smear a hand keys and
                // the pin-sharp rest, from one field.
                ((velocity / 6.0).ceil() as usize)
                    .clamp(1, 16)
                    .min(blur.samples.max(2) as usize)
            } else {
                blur.samples.clamp(2, 64) as usize
            };
            let half = (blur.shutter.clamp(0.0, 2.0) / self.comp.fps.max(1e-6)) / 2.0;
            let mut sum: Option<Vec<f32>> = None;
            let mut size = (self.frame.0.max(1.0) as u32, self.frame.1.max(1.0) as u32);
            for sample in 0..samples {
                // One sample is the shutter's own centre: a still node's
                // adaptive render is the plain frame, not a divide by
                // the zero a second sample would need.
                let t = if samples == 1 {
                    at
                } else {
                    at + half * (sample as f64 / (samples - 1) as f64 * 2.0 - 1.0)
                };
                let Some(layer) = self.node_layer_at(
                    node,
                    t,
                    parent_world,
                    None,
                    box_of,
                    stencils,
                    rendered,
                    depth,
                    window,
                ) else {
                    continue;
                };
                // The 3D warp rides every sample - a node turning in
                // depth smears through its own rotation. The warp is the
                // one baked at `at`; a sub-frame's own bracket is the
                // approximation, and a cheap one beside the samples it
                // saves.
                let layer = match &warp {
                    Some(matrix) if !near_identity(&homography_of(matrix)) => {
                        warp_pixmap(&layer, matrix, window_offset)
                    }
                    _ => layer,
                };
                size = (layer.width(), layer.height());
                match sum.as_mut() {
                    None => {
                        sum = Some(layer.data().iter().map(|byte| f32::from(*byte)).collect());
                    }
                    Some(accumulated) => {
                        for (into, from) in accumulated.iter_mut().zip(layer.data()) {
                            *into += f32::from(*from);
                        }
                    }
                }
            }
            if let Some(accumulated) = sum {
                let averaged: Vec<u8> = accumulated
                    .iter()
                    .map(|value| (value / samples as f32).round().clamp(0.0, 255.0) as u8)
                    .collect();
                if let Some(size) = tiny_skia::IntSize::from_wh(size.0, size.1)
                    && let Some(mut layer) = Pixmap::from_vec(averaged, size)
                {
                    let opacity = node_opacity(node, at, self.comp.duration);
                    defocus(&mut layer);
                    raster::composite(target, &layer, node.blend, opacity as f32);
                }
            }
            return;
        }
        if let Some(mut layer) = self.node_layer_at(
            node,
            at,
            parent_world,
            content,
            box_of,
            stencils,
            rendered,
            depth,
            window,
        ) {
            let opacity = node_opacity(node, at, self.comp.duration);
            defocus(&mut layer);
            match warp.as_ref() {
                Some(matrix) if !near_identity(&homography_of(matrix)) => {
                    // A6-03: the homography maps full-frame layer pixels
                    // onto the target; a windowed layer is the same map
                    // read from its own origin - the homography composed
                    // with the window's translation.
                    let homography = match window_offset {
                        (0.0, 0.0) => homography_of(matrix),
                        offset => mul3(&homography_of(matrix), &translate3(offset.0, offset.1)),
                    };
                    raster::warp(target, &layer, &homography, node.blend, opacity as f32);
                }
                _ => {
                    // A6-03: the windowed layer lands at its own offset;
                    // the full-frame layer over the full-frame target
                    // keeps the same-size composite the walk always took
                    // (the transparent fast path lives there).
                    if window_offset == (0.0, 0.0)
                        && layer.width() == target.width()
                        && layer.height() == target.height()
                    {
                        raster::composite(target, &layer, node.blend, opacity as f32);
                    } else {
                        raster::blit(
                            target,
                            &layer,
                            Transform::from_translate(
                                window_offset.0 as f32,
                                window_offset.1 as f32,
                            ),
                            node.blend,
                            opacity as f32,
                        );
                    }
                }
            }
        }
    }

    /// The node's layer with its own transform folded in but the
    /// composite held back: what a matte source reads, what a motion
    /// blur sample is, and the body of [`Scene::place`]. The content
    /// arrives rendered when the walk already had it, and is drawn
    /// once - a text node's passes cost two renders a frame, not four.
    /// `window` is the layer's own window (A6-03); `None` draws the
    /// full frame the walk always drew.
    #[allow(clippy::too_many_arguments)]
    fn node_layer_at(
        &mut self,
        node: &Node,
        at: f64,
        parent_world: Transform,
        content: Option<Content>,
        box_of: NodeBox,
        stencils: &HashMap<String, Pixmap>,
        rendered: &mut HashMap<String, Content>,
        depth: usize,
        window: Window,
    ) -> Option<Pixmap> {
        if depth > 8 {
            return None;
        }
        self.warn_unknown_tracks(node);
        let reference = node_transform_reference(self, node);
        let (content, box_of) = match content {
            Some(content) => (content, box_of),
            None => match rendered.remove(&node.id) {
                Some(content) => (content, box_of),
                None => {
                    let content = self.content_of(node, at, depth);
                    let box_of = self.box_of(node, &content);
                    (content, box_of)
                }
            },
        };
        let world = parent_world.pre_concat(self.local_transform(node, at, reference, box_of));
        self.layer_from(
            node, at, world, box_of, content, stencils, rendered, depth, window,
        )
    }

    /// The drawn, masked, matted and effected layer, from a world
    /// transform, the node's box, and the content already rendered.
    /// `window` is the layer's own window (A6-03): the drawing world is
    /// shifted by the window's origin, so every placement below - the
    /// shapes, the children, the mask, the effects - lands in the window
    /// exactly where the full-frame layer landed in the frame.
    #[allow(clippy::too_many_arguments)]
    fn layer_from(
        &mut self,
        node: &Node,
        at: f64,
        world: Transform,
        box_of: NodeBox,
        content: Content,
        stencils: &HashMap<String, Pixmap>,
        rendered: &mut HashMap<String, Content>,
        depth: usize,
        window: Window,
    ) -> Option<Pixmap> {
        let box_size = box_of.0;
        // A6-03: the layer is the node's own window, not the frame - a
        // full-frame pixmap per node per frame was the audit's core
        // perf trap. A window that folded to nothing (the node sits
        // entirely outside the frame) draws an empty layer: `None`,
        // and nothing is composited, exactly what a transparent
        // full-frame layer would have done.
        let (width, height) = match window {
            Some((x0, y0, x1, y1)) => ((x1 - x0) as u32, (y1 - y0) as u32),
            None => (self.frame.0 as u32, self.frame.1 as u32),
        };
        let offset = window.map_or((0.0, 0.0), |rect| (rect.0, rect.1));
        let mut layer = Pixmap::new(width, height)?;
        let world = world.pre_concat(Transform::from_translate(
            -offset.0 as f32,
            -offset.1 as f32,
        ));
        match content {
            Content::Shape {
                path,
                fill,
                stroke,
                default_fill,
                ribbon,
            } => {
                self.draw_shape(
                    &mut layer,
                    &path,
                    &world,
                    fill.as_ref(),
                    stroke.as_ref(),
                    default_fill,
                );
                // A tapered stroke is a filled polygon, not a stroke:
                // the ribbon paints after the shape's own fill, the way
                // the stroke it replaces would have.
                if let Some((ribbon, color)) = ribbon.as_deref() {
                    self.draw_shape(
                        &mut layer,
                        ribbon,
                        &world,
                        Some(&Paint::Solid { color: *color }),
                        None,
                        false,
                    );
                }
            }
            Content::Rig(posed) => {
                // The bones draw as one chain, under the same world the
                // node itself was placed with.
                self.draw_shape(
                    &mut layer,
                    &posed.bones,
                    &world,
                    posed.fill.as_ref(),
                    posed.stroke.as_ref(),
                    false,
                );
                // The children the rig carries: an attached child
                // composes onto its bone's transform, an unattached one
                // sits in the rig's own world the way a group's child
                // does.
                let children: Vec<&Node> = self
                    .comp
                    .nodes
                    .iter()
                    .filter(|child| child.parent.as_deref() == Some(node.id.as_str()))
                    .collect();
                for child in children {
                    if !child.covers(at, self.comp.duration) {
                        continue;
                    }
                    if stencils.contains_key(&child.id) {
                        continue;
                    }
                    if !rendered.contains_key(&child.id) {
                        let content = self.content_of(child, at, depth + 1);
                        rendered.insert(child.id.clone(), content);
                    }
                    let (child_box, child_content) = match rendered.remove(&child.id) {
                        Some(content) => (self.box_of(child, &content), Some(content)),
                        None => (((0.0, 0.0), (0.0, 0.0)), None),
                    };
                    let child_world = match posed.attach.iter().find(|(id, _)| id == &child.id) {
                        Some((_, bone)) => world.pre_concat(*bone),
                        None => world,
                    };
                    self.place(
                        child,
                        at,
                        child_world,
                        child_content,
                        child_box,
                        &mut layer,
                        stencils,
                        rendered,
                        depth + 1,
                        None,
                        0.0,
                        None,
                    );
                }
            }
            Content::Text(passes) => {
                // The canvas the text was rendered into maps onto the
                // node's box: its block centre is the box's centre.
                let to_box = Transform::from_translate(
                    (box_size.0 / 2.0 - passes.centre.0) as f32,
                    (box_size.1 / 2.0 - passes.centre.1) as f32,
                );
                let placed = world.pre_concat(to_box);
                if let Some(plate) = &passes.plate {
                    raster::blit(&mut layer, plate, placed, Blend::Normal, 1.0);
                }
                if let Some(shadow) = &passes.shadow {
                    raster::blit(&mut layer, shadow, placed, Blend::Normal, 1.0);
                }
                raster::blit(&mut layer, &passes.glyphs, placed, Blend::Normal, 1.0);
            }
            Content::Image { pixmap, fit } => {
                raster::blit(
                    &mut layer,
                    &pixmap,
                    world.pre_concat(fit),
                    Blend::Normal,
                    1.0,
                );
            }
            Content::Composition(rendered) => {
                let (sub_w, sub_h) = (f64::from(rendered.width()), f64::from(rendered.height()));
                let to_box = if sub_w > 0.0 && sub_h > 0.0 {
                    Transform::from_scale((box_size.0 / sub_w) as f32, (box_size.1 / sub_h) as f32)
                } else {
                    Transform::identity()
                };
                raster::blit(
                    &mut layer,
                    &rendered,
                    world.pre_concat(to_box),
                    Blend::Normal,
                    1.0,
                );
            }
            Content::Scene3D(rendered) => {
                let (rendered_w, rendered_h) =
                    (f64::from(rendered.width()), f64::from(rendered.height()));
                let to_box = if rendered_w > 0.0 && rendered_h > 0.0 {
                    Transform::from_scale(
                        (box_size.0 / rendered_w) as f32,
                        (box_size.1 / rendered_h) as f32,
                    )
                } else {
                    Transform::identity()
                };
                raster::blit(
                    &mut layer,
                    &rendered,
                    world.pre_concat(to_box),
                    Blend::Normal,
                    1.0,
                );
            }
            Content::Nothing => {
                // A group: its children, into the same layer, so the
                // group's blend and opacity take them as one.
                let children: Vec<&Node> = self
                    .comp
                    .nodes
                    .iter()
                    .filter(|child| child.parent.as_deref() == Some(node.id.as_str()))
                    .collect();
                for child in children {
                    if !child.covers(at, self.comp.duration) {
                        continue;
                    }
                    // A matte source draws nothing of its own while it is
                    // a matte - the same pass-two rule - and the first
                    // walk already holds its pixels aside as a stencil.
                    if stencils.contains_key(&child.id) {
                        continue;
                    }
                    if !rendered.contains_key(&child.id) {
                        let content = self.content_of(child, at, depth + 1);
                        rendered.insert(child.id.clone(), content);
                    }
                    let (child_box, child_content) = match rendered.get(&child.id) {
                        Some(content) => (self.box_of(child, content), rendered.remove(&child.id)),
                        None => (((0.0, 0.0), (0.0, 0.0)), None),
                    };
                    // The child's own 3D bracket only, hinged at the
                    // child's own anchor as its own placement placed it:
                    // the parent's residual and the camera ride when the
                    // group's own layer is placed, warping the children
                    // with it - applying the chain here too would turn
                    // every child twice. A flat child draws as it always
                    // did.
                    let child_warp = self.bracket_3d(child, at).map(|own| {
                        let reference = node_transform_reference(self, child);
                        let child_world =
                            world.pre_concat(self.local_transform(child, at, reference, child_box));
                        let hinge = hinge_of(&child_world, child, child_box);
                        hinge * own * hinge.inverse()
                    });
                    self.place(
                        child,
                        at,
                        world,
                        child_content,
                        child_box,
                        &mut layer,
                        stencils,
                        rendered,
                        depth + 1,
                        child_warp,
                        // The group's own placement blurs the whole layer
                        // at the group's depth once; a child must not
                        // blur inside it a second time.
                        0.0,
                        None,
                    );
                }
            }
        }
        // A mask in the node's own box: built under the same world.
        if let Some(mask) = &node.mask
            && let Some(stencil) =
                self.mask_stencil(node, mask, &world, box_of, (layer.width(), layer.height()))
        {
            apply_stencil(&mut layer, &stencil);
        }
        // A track matte: the source's pixels, read as alpha or luma.
        // The stencil is full-frame, so the windowed layer reads it
        // through its own origin (A6-03).
        if let Some(matte) = &node.matte {
            match stencils.get(matte.source.as_str()) {
                Some(source) => apply_matte(&mut layer, source, matte.mode, offset),
                None => self.warnings.push(format!(
                    "node {:?}: its track matte source {:?} is not on the comp, so the node \
                     draws unmatted",
                    node.id, matte.source
                )),
            }
        }
        // Effects, in the order the document lists them.
        let under = self.apply_effects(node, at, &mut layer, box_size, world);
        if let Some(under) = under {
            let mut together = Pixmap::new(layer.width(), layer.height())?;
            raster::composite(&mut together, &under, Blend::Normal, 1.0);
            raster::composite(&mut together, &layer, Blend::Normal, 1.0);
            return Some(together);
        }
        Some(layer)
    }

    /// The node's effects over a layer: the blur on the layer itself,
    /// the shadow and glow as halos under it, the aberration as a
    /// channel split, the shader as a named refusal. Returns the
    /// underlay, when the effects built one.
    fn apply_effects(
        &mut self,
        node: &Node,
        at: f64,
        layer: &mut Pixmap,
        box_size: (f64, f64),
        world: Transform,
    ) -> Option<Pixmap> {
        let mut under: Option<Pixmap> = None;
        for effect in &node.effects {
            match effect {
                Effect::Blur { radius } => {
                    let tracked = node.property(
                        "blur",
                        at,
                        self.comp.duration,
                        Value::Number { value: *radius },
                    );
                    let radius = match tracked {
                        Value::Number { value } => value,
                        _ => *radius,
                    };
                    raster::blur(layer, radius * self.scale);
                }
                Effect::Shadow { x, y, blur, color } => {
                    let mut halo = raster::tinted_alpha(layer, *color);
                    raster::blur(&mut halo, *blur * self.scale);
                    let under_layer = under.get_or_insert_with(|| {
                        Pixmap::new(layer.width(), layer.height()).unwrap_or_else(|| {
                            Pixmap::new(1, 1).expect("a 1x1 pixmap always allocates")
                        })
                    });
                    raster::blit(
                        under_layer,
                        &halo,
                        Transform::from_translate(
                            *x as f32 * self.scale as f32,
                            *y as f32 * self.scale as f32,
                        ),
                        Blend::Normal,
                        1.0,
                    );
                }
                Effect::Glow {
                    radius,
                    intensity,
                    color,
                } => {
                    let mut halo = raster::tinted_alpha(layer, *color);
                    raster::blur(&mut halo, *radius * self.scale);
                    let strength = intensity.clamp(0.0, 8.0) as f32;
                    let under_layer = under.get_or_insert_with(|| {
                        Pixmap::new(layer.width(), layer.height()).unwrap_or_else(|| {
                            Pixmap::new(1, 1).expect("a 1x1 pixmap always allocates")
                        })
                    });
                    raster::composite(under_layer, &halo, Blend::Screen, strength);
                }
                Effect::Aberration { amount } => {
                    let mut centre = tiny_skia::Point {
                        x: (box_size.0 / 2.0) as f32,
                        y: (box_size.1 / 2.0) as f32,
                    };
                    world.map_point(&mut centre);
                    raster::aberrate(
                        layer,
                        amount * self.scale,
                        (f64::from(centre.x), f64::from(centre.y)),
                    );
                }
                Effect::Ripple {
                    amplitude,
                    wavelength,
                    speed,
                } => raster::ripple(
                    layer,
                    amplitude * self.scale,
                    wavelength * self.scale,
                    *speed,
                    at,
                ),
                Effect::Wave {
                    amplitude,
                    wavelength,
                    angle,
                    speed,
                } => raster::wave(
                    layer,
                    amplitude * self.scale,
                    wavelength * self.scale,
                    *angle,
                    *speed,
                    at,
                ),
                Effect::Bulge { amount, radius } => {
                    raster::bulge(layer, *amount, radius * self.scale)
                }
                Effect::Pixelate { size } => raster::pixelate(layer, size * self.scale),
                Effect::Scanlines { count, opacity } => raster::scanlines(layer, *count, *opacity),
                Effect::Tracking { amount, speed } => {
                    raster::tracking(layer, amount * self.scale, *speed, at)
                }
                Effect::Kaleidoscope { segments, rotation } => {
                    raster::kaleidoscope(layer, *segments, *rotation)
                }
                Effect::Shader { id, .. } => {
                    self.warnings.push(format!(
                        "node {:?}: shader {id:?} is a project package the native engine does \
                         not draw; the node renders without it",
                        node.id
                    ));
                }
            }
        }
        under
    }

    /// An adjustment layer: its effects, over everything painted
    /// beneath it in this comp, in place.
    fn apply_adjustment(&mut self, node: &Node, at: f64, target: &mut Pixmap) {
        let mut graded = target.clone();
        let under = self.apply_effects(node, at, &mut graded, self.frame, Transform::identity());
        if let Some(under) = under {
            let mut together = Pixmap::new(graded.width(), graded.height())
                .unwrap_or_else(|| Pixmap::new(1, 1).expect("a 1x1 pixmap always allocates"));
            raster::composite(&mut together, &under, Blend::Normal, 1.0);
            raster::composite(&mut together, &graded, Blend::Normal, 1.0);
            graded = together;
        }
        *target = graded;
    }

    /// Says which tracks this engine does not draw, once per node: the
    /// names neither the placement nor any effect reads.
    fn warn_unknown_tracks(&mut self, node: &Node) {
        for name in node.tracks.keys() {
            let known = matches!(
                name.as_str(),
                "position"
                    | "scale"
                    | "rotation"
                    | "opacity"
                    | "blur"
                    | "dash"
                    | "trim"
                    | "morph"
                    | "rotate-x"
                    | "rotate-y"
                    | "z"
                    | "perspective"
                    | "path-offset"
                    | "target"
                    | "pole"
                    | "fill"
                    | "ink"
                    | "plate"
                    | "stroke-color"
                    | "gradient-offset"
                    | "size"
            );
            if known {
                continue;
            }
            if name.starts_with("param:") {
                self.warnings.push(format!(
                    "node {:?}: the {name:?} track drives a shader package, which the native \
                     engine does not draw",
                    node.id
                ));
            } else {
                self.warnings.push(format!(
                    "node {:?}: the {name:?} track is not a property the native engine draws",
                    node.id
                ));
            }
        }
    }

    /// What a node draws, before any placing.
    fn content_of(&mut self, node: &Node, at: f64, depth: usize) -> Content {
        match &node.kind {
            NodeKind::Group { .. }
            | NodeKind::Adjustment
            | NodeKind::Camera { .. }
            | NodeKind::Audio { .. } => Content::Nothing,
            NodeKind::Rig {
                bones,
                fill,
                stroke,
            } => {
                if bones.is_empty() {
                    self.warnings
                        .push(format!("node {:?}: its rig has no bones to pose", node.id));
                    return Content::Nothing;
                }
                let root = Point::new(0.0, 0.0);
                // The chain at rest: where the target track's fallback
                // sits, so an unkeyed rig stands at its rest.
                let rest_tip = crate::ik::pose(bones, root, Point::new(0.0, 0.0), 90.0)
                    .last()
                    .map(|last| last.tip)
                    .unwrap_or(root);
                let fallback = match &node.tracks.get("target") {
                    Some(track) => track
                        .keys
                        .first()
                        .map(|key| match &key.value {
                            Value::Point { x, y } => Point::new(*x, *y),
                            _ => rest_tip,
                        })
                        .unwrap_or(rest_tip),
                    None => rest_tip,
                };
                let target = match node.property(
                    "target",
                    at,
                    self.comp.duration,
                    Value::Point {
                        x: fallback.x,
                        y: fallback.y,
                    },
                ) {
                    Value::Point { x, y } => Point::new(x, y),
                    _ => fallback,
                };
                let pole = match node.property(
                    "pole",
                    at,
                    self.comp.duration,
                    Value::Number { value: 90.0 },
                ) {
                    Value::Number { value } => value,
                    _ => 90.0,
                };
                let posed = crate::ik::pose(bones, root, target, pole);
                // The chain as one path: every bone a subpath from its
                // joint to its tip.
                let mut builder = tiny_skia::PathBuilder::new();
                for bone in &posed {
                    builder.move_to(bone.joint.x as f32, bone.joint.y as f32);
                    builder.line_to(bone.tip.x as f32, bone.tip.y as f32);
                }
                let bones_path = builder.finish();
                let mut attach = Vec::new();
                for (bone, pose) in bones.iter().zip(&posed) {
                    let Some(id) = &bone.attach else {
                        continue;
                    };
                    let angle =
                        ((pose.tip.y - pose.joint.y).atan2(pose.tip.x - pose.joint.x)).to_degrees();
                    let carried = Transform::from_translate(pose.tip.x as f32, pose.tip.y as f32)
                        .pre_concat(Transform::from_rotate(angle as f32));
                    attach.push((id.clone(), carried));
                }
                let (fill, stroke) = (fill.clone(), stroke.clone());
                match bones_path {
                    Some(bones) => Content::Rig(Box::new(RigPose {
                        bones,
                        fill,
                        stroke: stroke
                            .map(|stroke| (stroke.color, stroke.width * self.scale, None)),
                        attach,
                    })),
                    None => Content::Nothing,
                }
            }
            NodeKind::Rect {
                width,
                height,
                fill,
                radius,
            } => {
                let (reference, _) = self.reference_of(node);
                // A size track carries frame pixels the way a position
                // track does, overriding the field's own length for as
                // long as it runs - a bar growing to its number is a
                // track, not a re-authored rectangle per frame.
                let (w, h) = sized(node, at, self.comp.duration, || {
                    (
                        shapes::resolve_px(*width, reference.0, self.scale, 0.0),
                        shapes::resolve_px(*height, reference.1, self.scale, 0.0),
                    )
                });
                match shapes::rounded_rect(w, h, radius * self.scale) {
                    Some(path) => Content::Shape {
                        path,
                        fill: self.paint_at(node, at, fill),
                        stroke: None,
                        ribbon: None,
                        default_fill: true,
                    },
                    None => {
                        self.warnings
                            .push(format!("node {:?}: its rectangle is degenerate", node.id));
                        Content::Nothing
                    }
                }
            }
            NodeKind::Ellipse {
                width,
                height,
                fill,
            } => {
                let (reference, _) = self.reference_of(node);
                let (w, h) = sized(node, at, self.comp.duration, || {
                    (
                        shapes::resolve_px(*width, reference.0, self.scale, 0.0),
                        shapes::resolve_px(*height, reference.1, self.scale, 0.0),
                    )
                });
                match shapes::oval(w, h) {
                    Some(path) => Content::Shape {
                        path,
                        fill: self.paint_at(node, at, fill),
                        stroke: None,
                        ribbon: None,
                        default_fill: true,
                    },
                    None => {
                        self.warnings
                            .push(format!("node {:?}: its ellipse is degenerate", node.id));
                        Content::Nothing
                    }
                }
            }
            NodeKind::Path {
                commands,
                fill,
                stroke,
                dash,
                trim,
                morph,
                boolean,
                taper,
            } => {
                let mut commands = commands.clone();
                if let Some(target) = morph
                    && t_of(node, "morph", at, self.comp.duration) > 0.0
                {
                    commands = shapes::morphed(
                        &commands,
                        target,
                        t_of(node, "morph", at, self.comp.duration),
                    );
                }
                // A boolean combine folds the second outline in before
                // the trim narrows the walk: the cut shape is what gets
                // trimmed, not the two shapes each on their own.
                if let Some(combine) = boolean {
                    commands =
                        crate::native::boolean::combine(&commands, &combine.operand, combine.op);
                }
                // A trim track moves the window the field opens: either
                // one is enough, and the track's value wins.
                if trim.is_some() || node.tracks.contains_key("trim") {
                    let (fallback_from, fallback_to) = trim.unwrap_or((0.0, 1.0));
                    let (from, to) = match node.property(
                        "trim",
                        at,
                        self.comp.duration,
                        Value::Point {
                            x: fallback_from,
                            y: fallback_to,
                        },
                    ) {
                        Value::Point { x, y } => (x, y),
                        _ => (fallback_from, fallback_to),
                    };
                    commands = shapes::trimmed(&commands, from, to);
                }
                let dashing = dash.map(|(on, off)| {
                    let offset = t_of(node, "dash", at, self.comp.duration);
                    (vec![on * self.scale, off * self.scale], offset * self.scale)
                });
                match shapes::path_of(&commands) {
                    Some(path) => {
                        // A tapered stroke is a ribbon - a filled polygon
                        // the width profile carries - so the stroke it
                        // replaces steps aside for it.
                        let ribbon = match (stroke.as_ref(), taper) {
                            (Some(stroke), Some(taper)) => crate::native::taper::ribbon(
                                &commands,
                                stroke.width * self.scale,
                                taper,
                            )
                            .and_then(|commands| shapes::path_of(&commands))
                            .map(|path| {
                                let color =
                                    stroked_colour(node, at, self.comp.duration, stroke.color);
                                Box::new((path, color))
                            }),
                            _ => None,
                        };
                        let stroked = if ribbon.is_some() {
                            None
                        } else {
                            stroke.as_ref().map(|stroke| {
                                (
                                    stroked_colour(node, at, self.comp.duration, stroke.color),
                                    stroke.width * self.scale,
                                    dashing.clone(),
                                )
                            })
                        };
                        Content::Shape {
                            path,
                            fill: self.paint_at(node, at, fill),
                            stroke: stroked,
                            default_fill: false,
                            ribbon,
                        }
                    }
                    None => {
                        self.warnings.push(format!(
                            "node {:?}: its path has no commands that draw",
                            node.id
                        ));
                        Content::Nothing
                    }
                }
            }
            NodeKind::Text(inner) => Content::Text(Box::new(text::passes(
                node,
                &inked(node, inner, at, self.comp.duration),
                at,
                self.frame,
                self.scale,
                self.fonts,
            ))),
            NodeKind::Image { asset, fit } => match self.picture_of(node, asset) {
                Some(pixmap) => {
                    let (pw, ph) = (f64::from(pixmap.width()), f64::from(pixmap.height()));
                    let (fw, fh) = self.frame;
                    let fit_transform = match fit {
                        Fit::None => Transform::identity(),
                        Fit::Fill => Transform::from_scale((fw / pw) as f32, (fh / ph) as f32),
                        Fit::Contain | Fit::Cover => {
                            let (sx, sy) = (fw / pw, fh / ph);
                            let pick = if matches!(fit, Fit::Contain) {
                                sx.min(sy)
                            } else {
                                sx.max(sy)
                            };
                            let overflow_x = (pw * pick - fw) / 2.0;
                            let overflow_y = (ph * pick - fh) / 2.0;
                            Transform::from_translate(-overflow_x as f32, -overflow_y as f32)
                                .pre_concat(Transform::from_scale(pick as f32, pick as f32))
                        }
                    };
                    Content::Image {
                        pixmap,
                        fit: fit_transform,
                    }
                }
                None => Content::Nothing,
            },
            NodeKind::Lottie { asset, r#loop } => {
                let source = self.comp.assets.get(asset).map(|found| found.src.clone());
                match source {
                    Some(source) => {
                        let path = self.source_dir.join(&source);
                        match self
                            .pictures
                            .lottie_frame(&path, (at - node.start).max(0.0), *r#loop)
                        {
                            Ok(pixmap) => {
                                let (pw, ph) =
                                    (f64::from(pixmap.width()), f64::from(pixmap.height()));
                                let (fw, fh) = self.frame;
                                let scale = (fw / pw).min(fh / ph);
                                let fit = Transform::from_translate(
                                    ((fw - pw * scale) / 2.0) as f32,
                                    ((fh - ph * scale) / 2.0) as f32,
                                )
                                .pre_concat(Transform::from_scale(scale as f32, scale as f32));
                                Content::Image { pixmap, fit }
                            }
                            Err(error) => {
                                self.warnings.push(format!(
                                    "node {:?}: Lottie asset {:?} could not be rendered: {error}",
                                    node.id, source
                                ));
                                Content::Nothing
                            }
                        }
                    }
                    None => {
                        self.warnings.push(format!(
                            "node {:?}: Lottie asset {asset:?} is missing from the comp asset table",
                            node.id
                        ));
                        Content::Nothing
                    }
                }
            }
            NodeKind::Scene3D { scene } => Content::Scene3D(scene.render(
                self.frame.0 as u32,
                self.frame.1 as u32,
                at,
                self.comp.duration,
                self.scale,
            )),
            NodeKind::Html { .. } => {
                self.warnings.push(format!(
                    "node {:?}: markup is drawn by the Geneva engine; the native engine draws \
                     the rest of the comp and leaves this node out",
                    node.id
                ));
                Content::Nothing
            }
            NodeKind::Composition { comp } => match self.comp.comps.get(comp) {
                Some(sub) if depth < 8 => {
                    let mut sub_scene = Scene {
                        comp: sub,
                        source_dir: self.source_dir.clone(),
                        fonts: self.fonts,
                        pictures: self.pictures,
                        warnings: self.warnings,
                        frame: (
                            f64::from(sub.width) * self.scale,
                            f64::from(sub.height) * self.scale,
                        ),
                        scale: self.scale,
                    };
                    Content::Composition(sub_scene.draw(at))
                }
                Some(_) => {
                    self.warnings.push(format!(
                        "node {:?}: the composition {comp:?} sits deeper than the engine's \
                         eight levels of nesting",
                        node.id
                    ));
                    Content::Nothing
                }
                None => {
                    self.warnings.push(format!(
                        "node {:?}: the composition {comp:?} is not one this comp carries",
                        node.id
                    ));
                    Content::Nothing
                }
            },
        }
    }

    /// The picture an image node names, decoded from the comp's assets.
    fn picture_of(&mut self, node: &Node, asset: &str) -> Option<Pixmap> {
        let found = self.comp.assets.get(asset)?;
        let path = self.source_dir.join(&found.src);
        match self.pictures.picture(&path) {
            Some(pixmap) => Some(pixmap.clone()),
            None => {
                self.warnings.push(format!(
                    "node {:?}: the image asset {:?} ({}) could not be read as a still",
                    node.id,
                    found.src,
                    path.display()
                ));
                None
            }
        }
    }

    /// The box a node occupies, in output pixels: what its anchor
    /// fractions read against and what a mask is inscribed in. The
    /// origin is where the box's top-left sits in the content's own
    /// pixels - `(0, 0)` for everything the builders draw from the
    /// corner, the tight bounds' corner for a path. A group has no box
    /// of its own: its transform is its position, rotation and scale,
    /// and its children are placed from its origin.
    fn box_of(&self, node: &Node, content: &Content) -> NodeBox {
        match (&node.kind, content) {
            (NodeKind::Group { .. }, _)
            | (NodeKind::Adjustment, _)
            | (NodeKind::Camera { .. }, _) => ((0.0, 0.0), (0.0, 0.0)),
            (NodeKind::Scene3D { .. }, _) => (self.frame, (0.0, 0.0)),
            (NodeKind::Rect { width, height, .. }, _)
            | (NodeKind::Ellipse { width, height, .. }, _) => {
                let (reference, _) = self.reference_of(node);
                (
                    (
                        shapes::resolve_px(*width, reference.0, self.scale, 0.0),
                        shapes::resolve_px(*height, reference.1, self.scale, 0.0),
                    ),
                    (0.0, 0.0),
                )
            }
            (NodeKind::Rig { .. }, Content::Rig(posed)) => {
                let bounds = posed.bones.compute_tight_bounds();
                match bounds {
                    Some(rect) => (
                        (
                            (f64::from(rect.right()) - f64::from(rect.left())).max(0.0)
                                * self.scale,
                            (f64::from(rect.bottom()) - f64::from(rect.top())).max(0.0)
                                * self.scale,
                        ),
                        (
                            f64::from(rect.left()) * self.scale,
                            f64::from(rect.top()) * self.scale,
                        ),
                    ),
                    None => ((0.0, 0.0), (0.0, 0.0)),
                }
            }
            (NodeKind::Rig { .. }, _) => ((0.0, 0.0), (0.0, 0.0)),
            (NodeKind::Path { commands, .. }, _) => {
                let bounds = shapes::path_of(commands).and_then(|path| path.compute_tight_bounds());
                match bounds {
                    Some(rect) => (
                        (
                            (f64::from(rect.right()) - f64::from(rect.left())).max(0.0)
                                * self.scale,
                            (f64::from(rect.bottom()) - f64::from(rect.top())).max(0.0)
                                * self.scale,
                        ),
                        (
                            f64::from(rect.left()) * self.scale,
                            f64::from(rect.top()) * self.scale,
                        ),
                    ),
                    None => ((0.0, 0.0), (0.0, 0.0)),
                }
            }
            (_, Content::Text(passes)) => (passes.block, (0.0, 0.0)),
            (_, Content::Image { .. }) => (self.frame, (0.0, 0.0)),
            (NodeKind::Composition { comp }, _) => {
                let sub = self.comp.comps.get(comp);
                (
                    (
                        sub.map(|sub| f64::from(sub.width))
                            .unwrap_or(self.frame.0 / self.scale.max(1e-9))
                            * self.scale,
                        sub.map(|sub| f64::from(sub.height))
                            .unwrap_or(self.frame.1 / self.scale.max(1e-9))
                            * self.scale,
                    ),
                    (0.0, 0.0),
                )
            }
            _ => (self.frame, (0.0, 0.0)),
        }
    }

    /// The layer window a node draws into (A6-03): its own box through
    /// its world transform, padded by everything that throws ink past
    /// the box - the blur and shadow and glow reaches, a text's own
    /// shadow and plate, the lens' defocus - and never larger than the
    /// frame. `None` is the full frame, for the nodes whose ink a box
    /// cannot bound and for the ones whose ink rides its own clock: a
    /// motion-blur sample renders its own content, and a `morph` or
    /// `size` track redraws past the box the walk measured.
    fn window_of(
        &self,
        node: &Node,
        at: f64,
        parent_world: Transform,
        box_of: NodeBox,
        defocus: f64,
    ) -> Window {
        if node.motion_blur.is_some()
            || node.tracks.contains_key("morph")
            || node.tracks.contains_key("size")
            || node.effects.iter().any(frame_anchored)
        {
            return None;
        }
        match &node.kind {
            // The kinds whose ink sits inside the box the walk measured:
            // a rectangle, an ellipse, a text's block, a sub-comp's own
            // frame. Everything else - a group's children, a rig's bones
            // and the nodes hanging off them, a path's stroke and taper
            // and boolean second outline, a picture, a Lottie, a 3D
            // scene, an HTML comp - keeps the frame.
            NodeKind::Rect { .. }
            | NodeKind::Ellipse { .. }
            | NodeKind::Text(_)
            | NodeKind::Composition { .. } => {}
            _ => return None,
        }
        let (size, origin) = box_of;
        if !size.0.is_finite()
            || !size.1.is_finite()
            || size.0 <= 0.0
            || size.1 <= 0.0
            || !origin.0.is_finite()
            || !origin.1.is_finite()
        {
            return None;
        }
        let reach = self.ink_reach(node, at, defocus);
        let reference = node_transform_reference(self, node);
        let world = parent_world.pre_concat(self.local_transform(node, at, reference, box_of));
        let corners = [
            (origin.0, origin.1),
            (origin.0 + size.0, origin.1),
            (origin.0, origin.1 + size.1),
            (origin.0 + size.0, origin.1 + size.1),
        ]
        .map(|(x, y)| {
            let mut point = tiny_skia::Point {
                x: x as f32,
                y: y as f32,
            };
            world.map_point(&mut point);
            (f64::from(point.x), f64::from(point.y))
        });
        if corners
            .iter()
            .any(|corner| !corner.0.is_finite() || !corner.1.is_finite())
        {
            return None;
        }
        let x0 = corners
            .iter()
            .map(|corner| corner.0)
            .fold(f64::MAX, f64::min)
            - reach;
        let x1 = corners
            .iter()
            .map(|corner| corner.0)
            .fold(f64::MIN, f64::max)
            + reach;
        let y0 = corners
            .iter()
            .map(|corner| corner.1)
            .fold(f64::MAX, f64::min)
            - reach;
        let y1 = corners
            .iter()
            .map(|corner| corner.1)
            .fold(f64::MIN, f64::max)
            + reach;
        // Whole pixels, so the windowed layer lands exactly where the
        // full-frame one did: a fractional window would resample its own
        // composite, and the frame has always been whole pixels.
        let x0 = x0.floor().max(0.0);
        let y0 = y0.floor().max(0.0);
        let x1 = x1.ceil().min(self.frame.0);
        let y1 = y1.ceil().min(self.frame.1);
        if x1 <= x0 || y1 <= y0 {
            // Entirely outside the frame: an empty window, an empty
            // layer, and nothing composited - what a transparent
            // full-frame layer would have drawn.
            return Some((0.0, 0.0, 0.0, 0.0));
        }
        Some((x0, y0, x1, y1))
    }

    /// How far past its own box a node can put ink, in output pixels:
    /// the effects that spread (a blur runs its box twice, so a radius
    /// `r` reaches `2r`), a text's shadow and plates, and the lens'
    /// defocus. The `blur` effect's radius is track-driven, so the track
    /// is read the same way the effect itself reads it.
    fn ink_reach(&self, node: &Node, at: f64, defocus: f64) -> f64 {
        // Antialiasing spills a pixel past every edge, and the window is
        // worth a pixel of margin of its own.
        let mut reach = 2.0 + 2.0 * defocus;
        for effect in &node.effects {
            let spread = match effect {
                Effect::Blur { radius } => {
                    let tracked = node.property(
                        "blur",
                        at,
                        self.comp.duration,
                        Value::Number { value: *radius },
                    );
                    match tracked {
                        Value::Number { value } => value,
                        _ => *radius,
                    }
                    *2.0 * self.scale
                }
                Effect::Shadow { x, y, blur, .. } => (x.abs() + y.abs() + blur * 2.0) * self.scale,
                Effect::Glow { radius, .. } => radius * 2.0 * self.scale,
                // Aberration displaces about an explicit centre the
                // world already carries, so a window keeps it honest.
                Effect::Aberration { amount } => amount * self.scale,
                Effect::Scanlines { .. } | Effect::Shader { .. } => 0.0,
                // The frame-anchored effects never reach this code -
                // `window_of` refuses a window for them first - and the
                // match stays exhaustive so a new effect must pick a
                // side.
                Effect::Ripple { .. }
                | Effect::Wave { .. }
                | Effect::Bulge { .. }
                | Effect::Pixelate { .. }
                | Effect::Tracking { .. }
                | Effect::Kaleidoscope { .. } => 0.0,
            };
            reach = reach.max(spread);
        }
        if let NodeKind::Text(text) = &node.kind {
            // A text's own shadow and plates sit past its block: the
            // shadow by twice its blur and its offset, a span's
            // backplate by the touch of blur it is softened with, and
            // the whole thing by the padding a plate draws with.
            let mut spread = (text.padding * 2.0 + text.size * 0.2) * self.scale;
            if let Some(shadow) = &text.shadow {
                spread =
                    spread.max((shadow.blur * 2.0 + shadow.x.abs() + shadow.y.abs()) * self.scale);
            }
            reach = reach.max(spread);
        }
        reach
    }

    /// The frame a node's lengths and position resolve against: its
    /// nearest box ancestor's box, the comp's frame otherwise. In comp
    /// pixels.
    fn reference_of(&self, node: &Node) -> ((f64, f64), bool) {
        let mut parent = node.parent.as_deref();
        let mut depth = 0;
        while let Some(id) = parent {
            depth += 1;
            if depth > 32 {
                break;
            }
            match self.comp.node(id) {
                Some(found) => match &found.kind {
                    NodeKind::Rect { width, height, .. }
                    | NodeKind::Ellipse { width, height, .. } => {
                        return (
                            (
                                resolve_reference(*width, f64::from(self.comp.width)),
                                resolve_reference(*height, f64::from(self.comp.height)),
                            ),
                            true,
                        );
                    }
                    _ => parent = found.parent.as_deref(),
                },
                None => break,
            }
        }
        (
            (f64::from(self.comp.width), f64::from(self.comp.height)),
            false,
        )
    }

    /// The node's own placement: the anchor point of its box at its
    /// position, rotated and scaled about it. A group has no box, so
    /// its anchor is its own origin and its default position is the
    /// parent's origin rather than the parent's centre - a group with
    /// nothing set leaves its children exactly where they were, which
    /// is what a grouping is for.
    fn local_transform(
        &self,
        node: &Node,
        at: f64,
        reference: (f64, f64),
        box_of: NodeBox,
    ) -> Transform {
        let model = &node.transform;
        let grouped = matches!(node.kind, NodeKind::Group { .. } | NodeKind::Adjustment);
        // A positionless child of a positioned ancestor rides the
        // ancestor's transform to the ancestor's origin - the same
        // folded placement the Geneva timeline gives it (the static
        // ancestor translations the sidecar folds into child
        // positions), so the one comp both engines claim renders the
        // same pixels whichever of the two draws it. The comp frame's
        // centre stays the fallback only when no ancestor carries a
        // position.
        let carried = !grouped && self.inherits_position(node);
        let fallback = if grouped || carried {
            Point { x: 0.0, y: 0.0 }
        } else {
            Point {
                x: reference.0 / 2.0,
                y: reference.1 / 2.0,
            }
        };
        let (mut px, mut py) = match model.position {
            Some(point) => (point.x, point.y),
            None => (fallback.x, fallback.y),
        };
        let mut scale = model.scale;
        let mut rotation = model.rotation;
        let fraction = node.fraction(at, self.comp.duration);
        if let Some(track) = node.tracks.get("position")
            && let Some(Value::Point { x, y }) = track.sample(fraction)
        {
            px = x;
            py = y;
        }
        if let Some(track) = node.tracks.get("scale")
            && let Some(Value::Number { value }) = track.sample(fraction)
        {
            scale = value;
        }
        if let Some(track) = node.tracks.get("rotation")
            && let Some(Value::Number { value }) = track.sample(fraction)
        {
            rotation = value;
        }
        let anchor = model.anchor.unwrap_or(Point { x: 0.5, y: 0.5 });
        let (ax, ay) = (
            box_of.1.0 + anchor.x * box_of.0.0,
            box_of.1.1 + anchor.y * box_of.0.1,
        );
        let place =
            Transform::from_translate(px as f32 * self.scale as f32, py as f32 * self.scale as f32);
        // Degrees: tiny-skia's `from_rotate` converts from degrees
        // itself, clockwise on the screen.
        let spin = Transform::from_rotate(rotation as f32);
        let grow = Transform::from_scale(scale as f32, scale as f32);
        let to_anchor = Transform::from_translate(-ax as f32, -ay as f32);
        place
            .pre_concat(spin)
            .pre_concat(grow)
            .pre_concat(to_anchor)
    }

    /// Whether an ancestor within the graph's depth bound carries a
    /// position of its own: the case the Geneva timeline answers by
    /// folding the ancestor's position into a positionless child, which
    /// this engine's composed transforms answer the same way once the
    /// child's own fallback is the ancestor's origin rather than the
    /// comp frame's centre.
    fn inherits_position(&self, node: &Node) -> bool {
        let mut cursor = node.parent.as_deref();
        let mut depth = 0;
        while let Some(parent) = cursor {
            if depth >= 32 {
                return false;
            }
            let Some(parent_node) = self.comp.node(parent) else {
                return false;
            };
            if parent_node.transform.position.is_some() {
                return true;
            }
            cursor = parent_node.parent.as_deref();
            depth += 1;
        }
        false
    }

    /// The camera covering this moment, if the comp carries one that is
    /// doing anything: the first in paint order whose span holds `at`.
    /// A resting rig with no depth of field draws the comp exactly as a
    /// camera-less one does, and reads as `None` so the walk stays on
    /// its flat path.
    fn camera_at(&self, at: f64) -> Option<(&crate::camera::Camera3D, Option<DepthOfField>)> {
        self.comp.nodes.iter().find_map(|node| {
            if !node.covers(at, self.comp.duration) {
                return None;
            }
            match &node.kind {
                NodeKind::Camera { rig, dof } if !rig.is_resting() || dof.is_some() => {
                    Some((rig, *dof))
                }
                _ => None,
            }
        })
    }

    /// The node's 3D bracket: the yaw, then the pitch, then the push
    /// out to `z`, then the perspective divide, all hinging at
    /// `transform_origin_z` and turning about the anchor the flat chain
    /// has already carried to the origin. `None` when the node is flat,
    /// the case that must cost nothing, because it is every node of
    /// every comp that came before the third axis.
    fn bracket_3d(&self, node: &Node, at: f64) -> Option<DMat4> {
        let tracked = |name: &str, base: f64| match node.property(
            name,
            at,
            self.comp.duration,
            Value::Number { value: base },
        ) {
            Value::Number { value } => value,
            _ => base,
        };
        let rotate_x = tracked("rotate-x", node.transform.rotate_x);
        let rotate_y = tracked("rotate-y", node.transform.rotate_y);
        let z = tracked("z", node.transform.z);
        let perspective = tracked("perspective", node.transform.perspective);
        let origin_z = node.transform.transform_origin_z;
        if rotate_x == 0.0 && rotate_y == 0.0 && z == 0.0 && perspective == 0.0 && origin_z == 0.0 {
            return None;
        }
        // Depth, hinge and viewing distance are comp pixels; the chain
        // this bracket joins works in output pixels, so they scale.
        let scale = self.scale;
        let hinge = DMat4::from_translation(glam::DVec3::new(0.0, 0.0, -origin_z * scale));
        // y runs down the frame, so glam's right-handed rotation about
        // +y sends the right edge away from the viewer - the card's yaw
        // is the negation of it, the way CSS turns a card.
        let yaw = DMat4::from_rotation_y(-rotate_y.to_radians());
        let pitch = DMat4::from_rotation_x(rotate_x.to_radians());
        let push = DMat4::from_translation(glam::DVec3::new(0.0, 0.0, z * scale));
        let perspective = if perspective > 0.0 {
            crate::camera::from_rows([
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, -1.0 / (perspective * scale), 1.0],
            ])
        } else {
            DMat4::IDENTITY
        };
        Some(perspective * push * pitch * yaw * hinge)
    }

    /// The stencil of a mask: the shape in the node's own box, expanded
    /// or shrunk, feathered, inverted.
    fn mask_stencil(
        &mut self,
        node: &Node,
        mask: &Mask,
        world: &Transform,
        box_of: NodeBox,
        // The layer's own size, which the stencil is drawn to match:
        // a windowed layer takes a windowed stencil, under the same
        // shifted world (A6-03).
        layer: (u32, u32),
    ) -> Option<Pixmap> {
        let box_size = box_of.0;
        let mut stencil = Pixmap::new(layer.0, layer.1)?;
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(tiny_skia::Color::from_rgba8(255, 255, 255, 255));
        paint.anti_alias = true;
        let shape = match &mask.shape {
            MaskShape::Rect => {
                shapes::rounded_rect(box_size.0, box_size.1, mask.radius * self.scale)?
            }
            MaskShape::Ellipse => shapes::oval(box_size.0, box_size.1)?,
            MaskShape::Path { commands } => shapes::path_of(commands)?,
        };
        // The mask sits in the node's own box, ink included: a path
        // whose commands start away from the origin masks from there.
        let world = world.pre_concat(Transform::from_translate(
            box_of.1.0 as f32,
            box_of.1.1 as f32,
        ));
        if mask.expansion > 0.01 {
            // Grow: the shape plus a stroke around it, together.
            let pen = tiny_skia::Stroke {
                width: (mask.expansion * 2.0 * self.scale) as f32,
                line_cap: tiny_skia::LineCap::Round,
                line_join: tiny_skia::LineJoin::Round,
                ..tiny_skia::Stroke::default()
            };
            stencil
                .as_mut()
                .stroke_path(&shape, &paint, &pen, world, None);
        }
        stencil
            .as_mut()
            .fill_path(&shape, &paint, tiny_skia::FillRule::Winding, world, None);
        if mask.expansion < -0.01 {
            // Shrink: a stroke around the shape, taken away from it.
            let mut grown = Pixmap::new(layer.0, layer.1)?;
            let pen = tiny_skia::Stroke {
                width: (-mask.expansion * 2.0 * self.scale) as f32,
                line_cap: tiny_skia::LineCap::Round,
                line_join: tiny_skia::LineJoin::Round,
                ..tiny_skia::Stroke::default()
            };
            grown
                .as_mut()
                .stroke_path(&shape, &paint, &pen, world, None);
            let carved = stencil.data_mut();
            for (fill, cut) in carved.chunks_exact_mut(4).zip(grown.data().chunks_exact(4)) {
                let keep = u16::from(fill[3]).saturating_sub(u16::from(cut[3]));
                fill[0] = ((u16::from(fill[0]) * keep + 127) / 255) as u8;
                fill[1] = ((u16::from(fill[1]) * keep + 127) / 255) as u8;
                fill[2] = ((u16::from(fill[2]) * keep + 127) / 255) as u8;
                fill[3] = keep.clamp(0, 255) as u8;
            }
        }
        if mask.feather > 0.0 {
            raster::blur(&mut stencil, mask.feather * self.scale);
        }
        if mask.invert {
            for pixel in stencil.data_mut().chunks_exact_mut(4) {
                let alpha = 255 - pixel[3];
                pixel[0] = ((u16::from(pixel[0]) * u16::from(alpha) + 127) / 255) as u8;
                pixel[1] = ((u16::from(pixel[1]) * u16::from(alpha) + 127) / 255) as u8;
                pixel[2] = ((u16::from(pixel[2]) * u16::from(alpha) + 127) / 255) as u8;
                pixel[3] = alpha;
            }
        }
        let _ = node;
        Some(stencil)
    }

    /// Draws a shape into a layer: the fill, then the stroke over it.
    fn draw_shape(
        &mut self,
        layer: &mut Pixmap,
        path: &tiny_skia::Path,
        world: &Transform,
        fill: Option<&Paint>,
        stroke: Option<&Pen>,
        default_fill: bool,
    ) {
        match fill {
            Some(fill) => {
                if let Some(shader) = shapes::shader_of(fill, self.frame.0, self.frame.1) {
                    let paint = tiny_skia::Paint {
                        shader,
                        anti_alias: true,
                        ..tiny_skia::Paint::default()
                    };
                    layer.as_mut().fill_path(
                        path,
                        &paint,
                        tiny_skia::FillRule::Winding,
                        *world,
                        None,
                    );
                }
            }
            None if default_fill => {
                // A rectangle or an ellipse without a paint is white,
                // the default the document names.
                let mut paint = tiny_skia::Paint::default();
                paint.set_color(tiny_skia::Color::from_rgba8(255, 255, 255, 255));
                paint.anti_alias = true;
                layer
                    .as_mut()
                    .fill_path(path, &paint, tiny_skia::FillRule::Winding, *world, None);
            }
            None => {}
        }
        if let Some((color, width, dash)) = stroke {
            let paint = tiny_skia::Paint {
                shader: tiny_skia::Shader::SolidColor(shapes::color_skia(*color)),
                anti_alias: true,
                ..tiny_skia::Paint::default()
            };
            // A motion-graphics stroke rounds where it turns and where
            // it ends: an underline that ends square looks cut, not
            // drawn.
            let mut pen = tiny_skia::Stroke {
                width: *width as f32,
                line_cap: tiny_skia::LineCap::Round,
                line_join: tiny_skia::LineJoin::Round,
                ..tiny_skia::Stroke::default()
            };
            if let Some((array, offset)) = dash
                && array.len() >= 2
                && array.iter().all(|value| *value >= 0.0)
            {
                let pattern: Vec<f32> = array.iter().map(|value| *value as f32).collect();
                pen.dash = tiny_skia::StrokeDash::new(pattern, *offset as f32);
            }
            layer.as_mut().stroke_path(path, &paint, &pen, *world, None);
        }
    }
}

/// A node's opacity, from its field and its track.
fn node_opacity(node: &Node, at: f64, duration: f64) -> f64 {
    match node.property(
        "opacity",
        at,
        duration,
        Value::Number {
            value: node.opacity,
        },
    ) {
        Value::Number { value } => value,
        _ => node.opacity,
    }
}

/// A number track's value at `at`, or zero.
fn t_of(node: &Node, name: &str, at: f64, duration: f64) -> f64 {
    match node.property(name, at, duration, Value::Number { value: 0.0 }) {
        Value::Number { value } => value,
        _ => 0.0,
    }
}

/// A colour track's value at `at`, or the fallback the field holds.
///
/// A key of the wrong kind steps at halfway the way every mismatched
/// track does - which the validator refuses before it ever gets here,
/// so the fallback is only for a node with no track at all.
fn colour_at(node: &Node, name: &str, at: f64, duration: f64, fallback: Rgba) -> Rgba {
    match node.property(
        name,
        at,
        duration,
        Value::Color {
            r: fallback.r,
            g: fallback.g,
            b: fallback.b,
            a: fallback.a,
        },
    ) {
        Value::Color { r, g, b, a } => Rgba { r, g, b, a },
        _ => fallback,
    }
}

/// A stroke's colour at `at`: the field's own, or the `stroke-color`
/// track's.
fn stroked_colour(node: &Node, at: f64, duration: f64, fallback: Rgba) -> Rgba {
    colour_at(node, "stroke-color", at, duration, fallback)
}

/// The width and height a box draws at `at`: the fields' own resolution,
/// or the `size` track's frame pixels. A track of the wrong kind falls
/// back to the fields - again, the validator refuses that document
/// before a render sees it.
fn sized(node: &Node, at: f64, duration: f64, fields: impl FnOnce() -> (f64, f64)) -> (f64, f64) {
    let (fallback_w, fallback_h) = fields();
    if !node.tracks.contains_key("size") {
        return (fallback_w, fallback_h);
    }
    match node.property(
        "size",
        at,
        duration,
        Value::Size {
            width: fallback_w,
            height: fallback_h,
        },
    ) {
        Value::Size { width, height } => (width, height),
        _ => (fallback_w, fallback_h),
    }
}

/// A paint with this node's `fill` colour track and `gradient-offset`
/// sweep applied, or the paint as authored when neither track rides it.
///
/// The colour track rewrites a solid paint and leaves a gradient drawn
/// as authored - animating one stop of many is a different feature, and
/// half of it silently would be the exact wrong this engine refuses
/// everywhere else. The sweep moves a gradient's tile along its own
/// angle by the track's fraction of the box, which is what a shine
/// passing over a card is.
fn paint_at(paint: &Paint, colour: Option<Rgba>, sweep: f64) -> Paint {
    match paint {
        Paint::Solid { color } => match colour {
            Some(colour) => Paint::Solid { color: colour },
            None => Paint::Solid { color: *color },
        },
        Paint::Gradient {
            stops,
            ramp,
            angle,
            from,
            to,
        } => Paint::Gradient {
            stops: stops.clone(),
            ramp: *ramp,
            angle: *angle,
            from: from + sweep,
            to: to + sweep,
        },
    }
}

impl Scene<'_> {
    /// A shape fill as it draws at `at`: the field's paint with the
    /// node's `fill` and `gradient-offset` tracks applied. A `fill`
    /// track on a node whose field is a gradient is a colour the
    /// document could not express, so the gradient draws as authored -
    /// the same line the validator draws for tracks of the wrong kind.
    /// A `fill` track on a node with no paint of its own colours the
    /// white a default fill draws, because a track is the opinion that
    /// wins.
    fn paint_at(&self, node: &Node, at: f64, paint: &Option<Paint>) -> Option<Paint> {
        let fallback = paint.as_ref().and_then(|paint| match paint {
            Paint::Solid { color } => Some(*color),
            Paint::Gradient { .. } => None,
        });
        let colour = if node.tracks.contains_key("fill") {
            Some(colour_at(
                node,
                "fill",
                at,
                self.comp.duration,
                fallback.unwrap_or_else(|| Rgba::new(1.0, 1.0, 1.0, 1.0)),
            ))
        } else {
            None
        };
        let sweep = if node.tracks.contains_key("gradient-offset") {
            t_of(node, "gradient-offset", at, self.comp.duration)
        } else {
            0.0
        };
        if colour.is_none() && sweep == 0.0 {
            return paint.clone();
        }
        match paint {
            None => colour.map(|color| Paint::Solid { color }),
            Some(paint) => Some(paint_at(paint, colour, sweep)),
        }
    }
}

/// A text node as it draws at `at`: the `ink` track re-colours the
/// words (one opinion, the way the ink op is - a gradient over the
/// glyphs steps aside for it), the `plate` track re-colours the plate,
/// and a `gradient-offset` sweep moves a gradient ink along its angle.
fn inked(node: &Node, inner: &TextNode, at: f64, duration: f64) -> TextNode {
    let mut text = inner.clone();
    if node.tracks.contains_key("ink") {
        text.color = colour_at(node, "ink", at, duration, inner.color);
        text.fill = None;
    }
    if node.tracks.contains_key("plate") {
        text.background = colour_at(node, "plate", at, duration, inner.background);
    }
    if node.tracks.contains_key("gradient-offset")
        && text
            .fill
            .as_ref()
            .is_some_and(|paint| matches!(paint, Paint::Gradient { .. }))
    {
        let sweep = t_of(node, "gradient-offset", at, duration);
        // `from` and `to` ride along in the same pattern that takes the
        // paint, so nothing is borrowed out of `text.fill` when it goes.
        if let Some(Paint::Gradient {
            stops,
            ramp,
            angle,
            from,
            to,
        }) = text.fill.take()
        {
            text.fill = Some(Paint::Gradient {
                stops,
                ramp,
                angle,
                from: from + sweep,
                to: to + sweep,
            });
        }
    }
    text
}

/// The frame a percentage length resolves against, in comp pixels:
/// percentages pass through, pixels and autos read against the comp's
/// own frame so the reference is never zero.
fn resolve_reference(length: Length, frame: f64) -> f64 {
    match length {
        Length::Px(value) => value,
        Length::Percent(value) => frame * value / 100.0,
        Length::Auto => frame,
    }
}

/// The reference a node's *transform* resolves against, which is its
/// own reference frame: the nearest box ancestor's box when it has
/// one, the comp's frame otherwise.
fn node_transform_reference(scene: &Scene<'_>, node: &Node) -> (f64, f64) {
    scene.reference_of(node).0
}

/// Multiplies a layer's alpha by a stencil's alpha: the mask. The
/// colour channels scale with it, because a half-kept pixel keeps half
/// its ink - an alpha trim on premultiplied bytes is a colour trim too.
fn apply_stencil(layer: &mut Pixmap, stencil: &Pixmap) {
    let into = layer.data_mut();
    for (below, cover) in into.chunks_exact_mut(4).zip(stencil.data().chunks_exact(4)) {
        let keep = (u16::from(below[3]) * u16::from(cover[3]) + 127) / 255;
        below[0] = ((u16::from(below[0]) * keep + 127) / 255) as u8;
        below[1] = ((u16::from(below[1]) * keep + 127) / 255) as u8;
        below[2] = ((u16::from(below[2]) * keep + 127) / 255) as u8;
        below[3] = keep.clamp(0, 255) as u8;
    }
}

/// The luma of a premultiplied pixel, straight: what a luma matte reads.
fn luma_of(r: u8, g: u8, b: u8, a: u8) -> f64 {
    let alpha = f64::from(a) / 255.0;
    if alpha <= 0.0 {
        return 0.0;
    }
    let straight = |pre: u8| f64::from(pre) / 255.0 / alpha;
    0.2126 * straight(r) + 0.7152 * straight(g) + 0.0722 * straight(b)
}

/// Multiplies a layer's alpha by a matte source, read as the mode says.
/// The source is the full-frame stencil the first walk drew; `origin` is
/// the frame pixel this layer's `(0, 0)` is - the window's own origin -
/// so a windowed layer reads the stencil through it (A6-03). Reading
/// past the stencil reads transparency: the keep an inverted mode gives
/// a transparent source pixel, and the plain modes' zero.
fn apply_matte(layer: &mut Pixmap, source: &Pixmap, mode: MatteMode, origin: (f64, f64)) {
    let (width, height) = (layer.width() as usize, layer.height() as usize);
    let (source_w, source_h) = (source.width() as isize, source.height() as isize);
    let (ox, oy) = (origin.0.round() as isize, origin.1.round() as isize);
    let from = source.data();
    let into = layer.data_mut();
    for y in 0..height {
        let row = y as isize + oy;
        let source_row = if row >= 0 && row < source_h {
            Some(row as usize * source_w as usize * 4)
        } else {
            None
        };
        for x in 0..width {
            let column = x as isize + ox;
            let at = (y * width + x) * 4;
            let keep = match source_row
                .filter(|_| column >= 0 && column < source_w)
                .map(|row| row + column as usize * 4)
            {
                Some(byte) => match mode {
                    MatteMode::Alpha => u16::from(from[byte + 3]),
                    MatteMode::AlphaInverted => 255 - u16::from(from[byte + 3]),
                    MatteMode::Luma => {
                        (luma_of(from[byte], from[byte + 1], from[byte + 2], from[byte + 3])
                            .clamp(0.0, 1.0)
                            * 255.0) as u16
                    }
                    MatteMode::LumaInverted => {
                        ((1.0
                            - luma_of(from[byte], from[byte + 1], from[byte + 2], from[byte + 3])
                                .clamp(0.0, 1.0))
                            * 255.0) as u16
                    }
                },
                None => match mode {
                    MatteMode::AlphaInverted | MatteMode::LumaInverted => 255,
                    MatteMode::Alpha | MatteMode::Luma => 0,
                },
            };
            let masked = (u16::from(into[at + 3]) * keep + 127) / 255;
            into[at] = ((u16::from(into[at]) * masked + 127) / 255) as u8;
            into[at + 1] = ((u16::from(into[at + 1]) * masked + 127) / 255) as u8;
            into[at + 2] = ((u16::from(into[at + 2]) * masked + 127) / 255) as u8;
            into[at + 3] = masked.clamp(0, 255) as u8;
        }
    }
}

/// The 3D bracket's hinge: the node's anchor at the place the flat
/// chain put it, in layer pixels - the point the bracket's rotations,
/// depth and perspective divide turn about, which must be the same
/// point the flat chain's own rotation and scale turn about. The anchor
/// is read in the node's own content pixels and carried through the
/// world transform, because that is the journey the flat chain sends it
/// on; conjugating by the world affine alone would hinge the bracket at
/// the affine's origin instead, turning a card about its corner.
fn hinge_of(world: &Transform, node: &Node, box_of: NodeBox) -> DMat4 {
    let (ax, ay) = anchor_of(node, box_of);
    let mut placed = tiny_skia::Point {
        x: ax as f32,
        y: ay as f32,
    };
    world.map_point(&mut placed);
    DMat4::from_translation(glam::DVec3::new(
        f64::from(placed.x),
        f64::from(placed.y),
        0.0,
    ))
}

/// The 3x3 homography a 4x4 induces on the layer's own `z = 0` plane:
/// the x and y rows and the translation, with the matrix's own divide,
/// its fourth row, as the denominator. The z column never appears
/// because the plane is the layer itself, and the z row never does
/// because a perspective divide reads the w a matrix computes, not the
/// depth it passes along.
fn homography_of(matrix: &DMat4) -> [f64; 9] {
    let columns = matrix.to_cols_array();
    let at = |row: usize, column: usize| columns[column * 4 + row];
    [
        at(0, 0),
        at(0, 1),
        at(0, 3),
        at(1, 0),
        at(1, 1),
        at(1, 3),
        at(3, 0),
        at(3, 1),
        at(3, 3),
    ]
}

/// Whether a homography reads as the identity: the warp that is no
/// warp, whose layers take the flat composite the walk has always
/// taken - byte for byte, because the projective blit of an identity is
/// a copy but the copy has no reason to exist. A homography is its
/// action on the plane, not its numbers, so it is normalised by its own
/// bottom-right entry first: a camera at rest induces a scaled identity,
/// which is still the identity.
fn near_identity(homography: &[f64; 9]) -> bool {
    let scale = if homography[8].abs() > 1e-12 {
        homography[8]
    } else {
        1.0
    };
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    homography
        .iter()
        .zip(identity)
        .all(|(found, expected)| (found / scale - expected).abs() < 1e-9)
}

/// A layer warped by a 4x4 onto a cleared canvas of its own size: what
/// a motion-blur sample and a matte stencil are turned through before
/// they meet what is under them. `offset` is the layer's window origin
/// (A6-03): the matrix speaks the full frame's pixels, so a windowed
/// layer is conjugated through it - the same warp, read from the
/// window's own origin and written back to it.
fn warp_pixmap(source: &Pixmap, matrix: &DMat4, offset: (f64, f64)) -> Pixmap {
    let mut warped = Pixmap::new(source.width(), source.height())
        .unwrap_or_else(|| Pixmap::new(1, 1).expect("a 1x1 pixmap always allocates"));
    let mut homography = homography_of(matrix);
    if offset != (0.0, 0.0) {
        homography = mul3(
            &translate3(-offset.0, -offset.1),
            &mul3(&homography, &translate3(offset.0, offset.1)),
        );
    }
    raster::warp(&mut warped, source, &homography, Blend::Normal, 1.0);
    warped
}

/// A 3x3 matrix product, the book the window conjugations (A6-03) are
/// kept in: homographies are 3x3s here, and multiplying them through
/// `DMat4`s would round-trip the z row for nothing.
fn mul3(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let at = |m: &[f64; 9], row: usize, column: usize| m[column * 3 + row];
    let mut out = [0.0; 9];
    for row in 0..3 {
        for column in 0..3 {
            out[column * 3 + row] = at(a, row, 0) * at(b, 0, column)
                + at(a, row, 1) * at(b, 1, column)
                + at(a, row, 2) * at(b, 2, column);
        }
    }
    out
}

/// A translation as a 3x3 homography: the window conjugation's (A6-03)
/// other bookend.
fn translate3(x: f64, y: f64) -> [f64; 9] {
    [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0]
}

/// Whether a node's own transform speaks the third axis.
fn speaks_z(node: &Node) -> bool {
    let model = &node.transform;
    model.rotate_x != 0.0
        || model.rotate_y != 0.0
        || model.z != 0.0
        || model.perspective != 0.0
        || model.transform_origin_z != 0.0
}

/// Whether a track name drives one of the 3D fields.
fn is_3d_track(name: &str) -> bool {
    matches!(name, "rotate-x" | "rotate-y" | "z" | "perspective")
}

/// Whether an effect reads the layer's own geometry - its centre, its
/// grid, its phase - rather than spreading ink by an amount about a
/// point the world names. A window moves the geometry with it (a lens
/// bulges about the window's centre, not the frame's), so a node
/// wearing one of these keeps the full frame the effect was written
/// against (A6-03).
fn frame_anchored(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::Ripple { .. }
            | Effect::Wave { .. }
            | Effect::Bulge { .. }
            | Effect::Pixelate { .. }
            | Effect::Scanlines { .. }
            | Effect::Tracking { .. }
            | Effect::Kaleidoscope { .. }
    )
}

/// A node's anchor point in output pixels: the box's origin plus the
/// anchor fractions, the same place [`Scene::local_transform`] hinges
/// the flat chain.
fn anchor_of(node: &Node, box_of: NodeBox) -> (f64, f64) {
    let anchor = node.transform.anchor.unwrap_or(Point { x: 0.5, y: 0.5 });
    (
        box_of.1.0 + anchor.x * box_of.0.0,
        box_of.1.1 + anchor.y * box_of.0.1,
    )
}
