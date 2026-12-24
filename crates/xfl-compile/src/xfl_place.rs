#![expect(
    clippy::cast_possible_truncation,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Shared placement helpers for XFL sprite/button lowering,
//! plus multi-shape merge construction.

use crate::xfl::shape_payload;
use crate::xfl_sprite::Lowerer;
use ash_xfl::{InstanceColor, Layer, LayerType, Matrix2d};
use std::collections::{HashMap, HashSet};

/// Maximum recursion depth for the XFL lowering walks (folder
/// layers, group members, symbol-instance nesting, frame-script
/// collection). Real exports nest a handful of levels; beyond
/// this the walks gate (`None`) or truncate instead of
/// overflowing the stack. Matches
/// flex-xfl's parse cap so parsed trees always pass.
pub(crate) const MAX_NESTING_DEPTH: usize = 128;

pub(crate) fn twips(value: f64) -> i32 {
    (value * 20.0).round() as i32
}

pub(crate) fn swf_matrix(m: &Matrix2d) -> swf::Matrix {
    swf::Matrix {
        a: swf::Fixed16::from_f32(m.a as f32),
        b: swf::Fixed16::from_f32(m.b as f32),
        c: swf::Fixed16::from_f32(m.c as f32),
        d: swf::Fixed16::from_f32(m.d as f32),
        tx: swf::Twips::new(twips(m.tx)),
        ty: swf::Twips::new(twips(m.ty)),
    }
}

pub(crate) fn compose(outer: &Matrix2d, inner: &Matrix2d) -> Matrix2d {
    Matrix2d {
        a: outer.a * inner.a + outer.c * inner.b,
        b: outer.b * inner.a + outer.d * inner.b,
        c: outer.a * inner.c + outer.c * inner.d,
        d: outer.b * inner.c + outer.d * inner.d,
        tx: outer.a * inner.tx + outer.c * inner.ty + outer.tx,
        ty: outer.b * inner.tx + outer.d * inner.ty + outer.ty,
    }
}

pub(crate) fn cxform(color: &InstanceColor) -> Option<swf::ColorTransform> {
    let mult = |v: Option<f64>| swf::Fixed8::from_f32(v.unwrap_or(1.0) as f32);
    let off = |v: Option<f64>| (v.unwrap_or(0.0).clamp(-255.0, 255.0)) as i16;
    let ct = swf::ColorTransform {
        r_multiply: mult(color.red_multiplier),
        g_multiply: mult(color.green_multiplier),
        b_multiply: mult(color.blue_multiplier),
        a_multiply: mult(color.alpha_multiplier),
        r_add: off(color.red_offset),
        g_add: off(color.green_offset),
        b_add: off(color.blue_offset),
        a_add: off(color.alpha_offset),
    };
    (ct != swf::ColorTransform::IDENTITY).then_some(ct)
}

/// One computed placement at a depth (owned, comparable).
#[derive(PartialEq)]
pub(crate) struct Placement<'a> {
    pub(crate) character: u16,
    pub(crate) matrix: swf::Matrix,
    pub(crate) color_transform: Option<swf::ColorTransform>,
    pub(crate) name: Option<&'a str>,
    pub(crate) filters: Option<Vec<swf::Filter>>,
    /// Mask clip depth: set on the mask shape's own
    /// placement, clipping placements at depths (depth, clip].
    pub(crate) clip_depth: Option<u16>,
    /// XFL `blendMode` for values with a SWF byte (see
    /// `xfl_sprite::place_element`).
    pub(crate) blend_mode: Option<swf::BlendMode>,
    /// Authored `cacheAsBitmap="true"` (PO3 cache flag).
    pub(crate) is_bitmap_cached: Option<bool>,
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "include_* flags mirror the PO2/PO3 delta fields emit_transition decides per field"
)]
pub(crate) fn place_tag<'a>(
    action: swf::PlaceObjectAction,
    depth: u16,
    placement: &Placement<'a>,
    include_matrix: bool,
    include_filters: bool,
    include_blend: bool,
    include_cache: bool,
) -> swf::Tag<'a> {
    let name = placement.name.map(swf::SwfStr::from_utf8_str);
    let filters = (include_filters && placement.filters.is_some())
        .then(|| placement.filters.clone())
        .flatten();
    let blend_mode = (include_blend && placement.blend_mode.is_some())
        .then_some(placement.blend_mode)
        .flatten();
    let is_bitmap_cached = (include_cache && placement.is_bitmap_cached.is_some())
        .then_some(placement.is_bitmap_cached)
        .flatten();
    swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
        version: u8::from(filters.is_some() || blend_mode.is_some() || is_bitmap_cached.is_some())
            + 2,
        action,
        depth,
        matrix: include_matrix.then_some(placement.matrix),
        color_transform: placement.color_transform,
        ratio: None,
        name,
        clip_depth: placement.clip_depth,
        class_name: None,
        filters,
        background_color: None,
        blend_mode,
        clip_actions: None,
        has_image: false,
        is_bitmap_cached,
        is_visible: None,
        amf_data: None,
    }))
}

pub(crate) fn collect_slot_keys(
    element: &ash_xfl::TimelineElement,
    slot: &str,
    out: &mut Vec<String>,
    nesting: usize,
) -> Option<()> {
    if nesting > MAX_NESTING_DEPTH {
        return None;
    }
    // Groups consume no depth.
    if element.kind != ash_xfl::ElementKind::Group {
        out.push(slot.to_string());
    }
    for (i, member) in element.members.iter().enumerate() {
        collect_slot_keys(member, &format!("{slot}/{i}"), out, nesting + 1)?;
    }
    Some(())
}

pub(crate) fn flatten_layers<'a>(
    layers: &'a [Layer],
    out: &mut Vec<&'a Layer>,
    nesting: usize,
) -> Option<()> {
    if nesting > MAX_NESTING_DEPTH {
        return None;
    }
    for layer in layers {
        match layer.layer_type {
            LayerType::Folder => flatten_layers(&layer.children, out, nesting + 1)?,
            LayerType::Guide => {}
            LayerType::Mask | LayerType::Masked => return None,
            _ => out.push(layer),
        }
    }
    Some(())
}

/// Span start for a covering frame: at a tween end keyframe
/// the covering frame is the span's last frame, so elapsed
/// counts from the preceding tween span frame when present.
pub(crate) fn span_start_index(layer: &Layer, frame: &ash_xfl::Frame) -> usize {
    layer
        .frames
        .iter()
        .rev()
        .find(|p| {
            p.index < frame.index
                && p.index + p.duration as usize == frame.index
                && matches!(
                    p.tween_type.as_deref(),
                    Some("motion" | "classic" | "shape" | "motion object")
                )
        })
        .map_or(frame.index, |p| p.index)
}

pub(crate) fn covering_frame(layer: &Layer, frame_index: usize) -> Option<&ash_xfl::Frame> {
    layer
        .frames
        .iter()
        .filter(|f| {
            f.index <= frame_index && frame_index < f.index.saturating_add(f.duration as usize)
        })
        .max_by_key(|f| f.index)
}

pub(crate) fn emit_transition<'a>(
    previous: &HashMap<u16, Placement<'a>>,
    active: &HashMap<u16, Placement<'a>>,
    tags: &mut Vec<swf::Tag<'a>>,
    label: Option<(&'a str, bool)>,
    sprite_chars: &HashSet<u16>,
) {
    let mut removed: Vec<u16> = previous
        .keys()
        .filter(|d| !active.contains_key(d))
        .copied()
        .collect();
    removed.sort_unstable();
    for depth in removed {
        tags.push(swf::Tag::RemoveObject(swf::RemoveObject {
            depth,
            character_id: None,
        }));
    }
    // Flash emits the frame label after removes and before placements.
    if let Some((name, is_anchor)) = label {
        tags.push(swf::Tag::FrameLabel(swf::FrameLabel {
            label: swf::SwfStr::from_utf8_str(name),
            is_anchor,
        }));
    }
    let mut depths: Vec<u16> = active.keys().copied().collect();
    depths.sort_unstable();
    for depth in depths {
        let next = &active[&depth];
        match previous.get(&depth) {
            None => tags.push(place_tag(
                swf::PlaceObjectAction::Place(next.character),
                depth,
                next,
                true,
                true,
                true,
                true,
            )),
            Some(prev) if prev.character != next.character => {
                if sprite_chars.contains(&prev.character) || sprite_chars.contains(&next.character)
                {
                    // Players ignore a Move (Replace) placement that
                    // swaps in a sprite character: the existing
                    // child instance is kept across goto replay and
                    // sequential playback. Remove + fresh Place
                    // swaps reliably in both.
                    tags.push(swf::Tag::RemoveObject(swf::RemoveObject {
                        depth,
                        character_id: None,
                    }));
                    tags.push(place_tag(
                        swf::PlaceObjectAction::Place(next.character),
                        depth,
                        next,
                        true,
                        true,
                        true,
                        true,
                    ));
                } else {
                    // Flash omits the matrix (and filter list) on
                    // Replace when they are unchanged.
                    tags.push(place_tag(
                        swf::PlaceObjectAction::Replace(next.character),
                        depth,
                        next,
                        prev.matrix != next.matrix,
                        prev.filters != next.filters,
                        prev.blend_mode != next.blend_mode,
                        prev.is_bitmap_cached != next.is_bitmap_cached,
                    ));
                }
            }
            Some(prev) if prev != next => {
                tags.push(place_tag(
                    swf::PlaceObjectAction::Modify,
                    depth,
                    next,
                    true,
                    prev.filters != next.filters,
                    prev.blend_mode != next.blend_mode,
                    prev.is_bitmap_cached != next.is_bitmap_cached,
                ));
            }
            Some(_) => {}
        }
    }
}

pub(crate) use crate::xfl_merge::{FrameShape, merge_shapes};

impl<'a> Lowerer<'a> {
    /// Character ids lowered as sprites (symbol sprites, graphic
    /// variants, buttons): character swaps involving these cannot
    /// use Move (Replace) placements (see `emit_transition`).
    pub(crate) fn sprite_char_set(&self) -> HashSet<u16> {
        self.sprite_ids
            .values()
            .chain(self.graphic_variants.values())
            .copied()
            .collect()
    }

    /// Register a lowered shape (dedup by payload), honoring a
    /// reserved id/def slot when present; returns its char id.
    fn register_shape(
        &mut self,
        mut shape: swf::Shape,
        payload: Vec<u8>,
        reserved: Option<(u16, usize)>,
    ) -> Option<u16> {
        if let Some(id) = self.shape_ids.get(&payload).copied() {
            return Some(id);
        }
        let (id, at) = match reserved {
            Some((id, at)) => (id, Some(at)),
            None => (self.alloc()?, None),
        };
        shape.id = id;
        self.shape_ids.insert(payload, id);
        let tag = swf::Tag::DefineShape(Box::new(shape));
        match at {
            Some(at) => self.defs.insert(at, tag),
            None => self.defs.push(tag),
        }
        Some(id)
    }

    /// Finish one frame's held shapes: 2+ filterless, unblended,
    /// uncached shapes merge into one char at the last shape's
    /// depth; else separate (each placement carries its own
    /// filters/blend/cache flag).
    pub(crate) fn finish_frame_shapes(
        &mut self,
        shapes: &mut Vec<FrameShape>,
        active: &mut HashMap<u16, Placement<'a>>,
    ) -> Option<()> {
        if shapes.is_empty() {
            return Some(());
        }
        let mergeable = shapes.len() > 1
            && shapes.iter().all(|s| {
                s.filters.is_none()
                    && s.blend_mode.is_none()
                    && s.is_bitmap_cached.is_none()
                    && !s.no_merge
            });
        let reserved = shapes.first().and_then(|s| s.reserved);
        if mergeable {
            let Some(last) = shapes.last() else {
                return Some(());
            };
            let (depth, matrix) = (last.depth, last.matrix);
            let mut parts = shapes.drain(..).map(|s| s.lowered);
            let Some(first) = parts.next() else {
                return Some(());
            };
            let merged = merge_shapes(first, parts.collect());
            let payload = shape_payload(&merged)?;
            let character = self.register_shape(merged, payload, reserved)?;
            active.insert(
                depth,
                Placement {
                    character,
                    matrix,
                    color_transform: None,
                    name: None,
                    filters: None,
                    clip_depth: None,
                    blend_mode: None,
                    is_bitmap_cached: None,
                },
            );
            return Some(());
        }
        for entry in shapes.drain(..) {
            let FrameShape {
                depth,
                matrix,
                filters,
                blend_mode,
                is_bitmap_cached,
                lowered,
                payload,
                reserved,
                no_merge: _,
            } = entry;
            let character = self.register_shape(lowered, payload, reserved)?;
            active.insert(
                depth,
                Placement {
                    character,
                    matrix,
                    color_transform: None,
                    name: None,
                    filters,
                    clip_depth: None,
                    blend_mode,
                    is_bitmap_cached,
                },
            );
        }
        Some(())
    }
}
