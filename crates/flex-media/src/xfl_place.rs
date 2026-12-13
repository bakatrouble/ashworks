#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Shared placement helpers for XFL sprite/button lowering,
//! plus multi-shape merge construction (slice J).

use crate::xfl::shape_payload;
use crate::xfl_sprite::Lowerer;
use flex_xfl::{InstanceColor, Layer, LayerType, Matrix2d};
use std::collections::HashMap;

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

/// Convert an element's parsed `<filters>` to SWF filters.
/// `None` gates (unknown filter kind); an empty vec means the
/// element carries no filters. Drop-shadow defaults are the
/// paired-export ones (angle 45°, color black opaque, distance
/// 0, strength 1, quality 3 passes, composite source on).
pub(crate) fn element_filters(element: &flex_xfl::TimelineElement) -> Option<Vec<swf::Filter>> {
    if element.filters.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::with_capacity(element.filters.len());
    for entry in &element.filters {
        let flex_xfl::FilterKind::DropShadow(data) = &entry.kind else {
            return None;
        };
        let (r, g, b) = data
            .color
            .as_deref()
            .and_then(crate::xfl::parse_color)
            .unwrap_or((0, 0, 0));
        let alpha = (data.alpha.unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let passes =
            u8::try_from(data.quality.unwrap_or(3.0).round().clamp(0.0, 31.0) as i32).ok()?;
        let mut flags = swf::DropShadowFilterFlags::from_passes(passes);
        flags.set(
            swf::DropShadowFilterFlags::COMPOSITE_SOURCE,
            !data.hide_object,
        );
        flags.set(swf::DropShadowFilterFlags::KNOCKOUT, data.knockout);
        flags.set(swf::DropShadowFilterFlags::INNER_SHADOW, data.inner);
        out.push(swf::Filter::DropShadowFilter(Box::new(
            swf::DropShadowFilter {
                color: swf::Color { r, g, b, a: alpha },
                blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(0.0)),
                blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(0.0)),
                angle: swf::Fixed16::from_f64(data.angle.unwrap_or(45.0).to_radians()),
                distance: swf::Fixed16::from_f64(data.distance.unwrap_or(0.0)),
                strength: swf::Fixed8::from_f64(data.strength.unwrap_or(1.0)),
                flags,
            },
        )));
    }
    Some(out)
}

/// One computed placement at a depth (owned, comparable).
#[derive(PartialEq)]
pub(crate) struct Placement<'a> {
    pub(crate) character: u16,
    pub(crate) matrix: swf::Matrix,
    pub(crate) color_transform: Option<swf::ColorTransform>,
    pub(crate) name: Option<&'a str>,
    pub(crate) filters: Option<Vec<swf::Filter>>,
    /// Mask clip depth (slice M): set on the mask shape's own
    /// placement, clipping placements at depths (depth, clip].
    pub(crate) clip_depth: Option<u16>,
    /// XFL `blendMode` for spec-corroborated values (add/overlay;
    /// see `xfl_sprite::place_element`).
    pub(crate) blend_mode: Option<swf::BlendMode>,
}

pub(crate) fn place_tag<'a>(
    action: swf::PlaceObjectAction,
    depth: u16,
    placement: &Placement<'a>,
    include_matrix: bool,
    include_filters: bool,
    include_blend: bool,
) -> swf::Tag<'a> {
    let name = placement.name.map(swf::SwfStr::from_utf8_str);
    let filters = (include_filters && placement.filters.is_some())
        .then(|| placement.filters.clone())
        .flatten();
    let blend_mode = (include_blend && placement.blend_mode.is_some())
        .then_some(placement.blend_mode)
        .flatten();
    swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
        version: u8::from(filters.is_some() || blend_mode.is_some()) + 2,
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
        is_bitmap_cached: None,
        is_visible: None,
        amf_data: None,
    }))
}

pub(crate) fn collect_slot_keys(
    element: &flex_xfl::TimelineElement,
    slot: &str,
    out: &mut Vec<String>,
) {
    // Groups consume no depth (measured: VigourCounter stats
    // text places at depth 1 inside its group).
    if element.kind != flex_xfl::ElementKind::Group {
        out.push(slot.to_string());
    }
    for (i, member) in element.members.iter().enumerate() {
        collect_slot_keys(member, &format!("{slot}/{i}"), out);
    }
}

pub(crate) fn flatten_layers<'a>(layers: &'a [Layer], out: &mut Vec<&'a Layer>) -> Option<()> {
    for layer in layers {
        match layer.layer_type {
            LayerType::Folder => flatten_layers(&layer.children, out)?,
            LayerType::Guide => {}
            LayerType::Mask | LayerType::Masked => return None,
            _ => out.push(layer),
        }
    }
    Some(())
}

pub(crate) fn covering_frame(layer: &Layer, frame_index: usize) -> Option<&flex_xfl::Frame> {
    layer
        .frames
        .iter()
        .filter(|f| f.index <= frame_index && frame_index < f.index + f.duration as usize)
        .max_by_key(|f| f.index)
}

pub(crate) fn emit_transition<'a>(
    previous: &HashMap<u16, Placement<'a>>,
    active: &HashMap<u16, Placement<'a>>,
    tags: &mut Vec<swf::Tag<'a>>,
    label: Option<(&'a str, bool)>,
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
    // Flash emits the frame label after removes and before
    // placements (measured on BreastExpPlus Tan Fill/Skin Fill).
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
            )),
            Some(prev) if prev.character != next.character => {
                // Flash omits the matrix (and filter list) on
                // Replace when they are unchanged.
                tags.push(place_tag(
                    swf::PlaceObjectAction::Replace(next.character),
                    depth,
                    next,
                    prev.matrix != next.matrix,
                    prev.filters != next.filters,
                    prev.blend_mode != next.blend_mode,
                ));
            }
            Some(prev) if prev != next => {
                tags.push(place_tag(
                    swf::PlaceObjectAction::Modify,
                    depth,
                    next,
                    true,
                    prev.filters != next.filters,
                    prev.blend_mode != next.blend_mode,
                ));
            }
            Some(_) => {}
        }
    }
}

fn union_rect(
    a: &swf::Rectangle<swf::Twips>,
    b: &swf::Rectangle<swf::Twips>,
) -> swf::Rectangle<swf::Twips> {
    let tw = |v: i32| swf::Twips::new(v);
    swf::Rectangle {
        x_min: tw(a.x_min.get().min(b.x_min.get())),
        x_max: tw(a.x_max.get().max(b.x_max.get())),
        y_min: tw(a.y_min.get().min(b.y_min.get())),
        y_max: tw(a.y_max.get().max(b.y_max.get())),
    }
}

/// Merge lowered shapes into one publish shape (slice J pins:
/// FinishesCounter, thumbIcon): first styles lead, each later
/// shape follows a new-styles marker (move (0,0), slots reset 0)
/// with its full tables; bounds union; version at least 2.
pub(crate) fn merge_shapes(first: swf::Shape, rest: Vec<swf::Shape>) -> swf::Shape {
    let iter = rest.into_iter();
    let mut merged = swf::Shape {
        version: first.version.max(2),
        id: 0,
        shape_bounds: first.shape_bounds,
        edge_bounds: first.edge_bounds,
        flags: first.flags,
        styles: first.styles,
        shape: first.shape,
    };
    for part in iter {
        merged.version = merged.version.max(part.version);
        merged.shape_bounds = union_rect(&merged.shape_bounds, &part.shape_bounds);
        merged.edge_bounds = union_rect(&merged.edge_bounds, &part.edge_bounds);
        merged.flags |= part.flags;
        merged.shape.push(swf::ShapeRecord::StyleChange(Box::new(
            swf::StyleChangeData {
                move_to: Some(swf::Point {
                    x: swf::Twips::new(0),
                    y: swf::Twips::new(0),
                }),
                fill_style_0: Some(0),
                fill_style_1: Some(0),
                line_style: Some(0),
                new_styles: Some(part.styles),
            },
        )));
        merged.shape.extend(part.shape);
    }
    merged
}

/// One shape held from a frame walk until the frame finishes.
/// `reserved` = id reserved at the frame's first shape (+ defs
/// index then), preserving Flash's id/def order for the char.
pub(crate) struct FrameShape {
    pub depth: u16,
    pub matrix: swf::Matrix,
    pub filters: Option<Vec<swf::Filter>>,
    pub lowered: swf::Shape,
    pub payload: Vec<u8>,
    pub reserved: Option<(u16, usize)>,
    /// Mask/masked-layer shapes never merge (slice M: paired
    /// mask shapes stay separate DefineShapes).
    pub no_merge: bool,
}

impl<'a> Lowerer<'a> {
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

    /// Finish one frame's held shapes: 2+ filterless shapes merge
    /// into one char at the last shape's depth; else separate.
    pub(crate) fn finish_frame_shapes(
        &mut self,
        shapes: &mut Vec<FrameShape>,
        active: &mut HashMap<u16, Placement<'a>>,
    ) -> Option<()> {
        if shapes.is_empty() {
            return Some(());
        }
        let mergeable =
            shapes.len() > 1 && shapes.iter().all(|s| s.filters.is_none() && !s.no_merge);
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
                },
            );
            return Some(());
        }
        for entry in shapes.drain(..) {
            let FrameShape {
                depth,
                matrix,
                filters,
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
                    blend_mode: None,
                },
            );
        }
        Some(())
    }
}
