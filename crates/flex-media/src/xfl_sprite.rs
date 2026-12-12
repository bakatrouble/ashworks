#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! XFL symbol-instance lowering (phase-1 slice B): library symbols
//! -> `DefineSprite`s, static frame spans -> placement transitions,
//! shape-record dedup across symbols. Gated (`None`): tweened or
//! scripted frames, mask layers, buttons/components, gradients and
//! cubic/morph shapes (via `crate::xfl`), text/bitmap/unknown
//! elements, blend modes and filters on instances.

use crate::xfl::{lower_shape, shape_payload};
use flex_xfl::{
    DomDocument, ElementKind, InstanceColor, Layer, LayerType, Matrix2d, ShapeInterior, SymbolItem,
    SymbolType, Timeline,
};
use std::collections::{HashMap, HashSet};

fn twips(value: f64) -> i32 {
    (value * 20.0).round() as i32
}

fn swf_matrix(m: &Matrix2d) -> swf::Matrix {
    swf::Matrix {
        a: swf::Fixed16::from_f32(m.a as f32),
        b: swf::Fixed16::from_f32(m.b as f32),
        c: swf::Fixed16::from_f32(m.c as f32),
        d: swf::Fixed16::from_f32(m.d as f32),
        tx: swf::Twips::new(twips(m.tx)),
        ty: swf::Twips::new(twips(m.ty)),
    }
}

fn compose(outer: &Matrix2d, inner: &Matrix2d) -> Matrix2d {
    Matrix2d {
        a: outer.a * inner.a + outer.c * inner.b,
        b: outer.b * inner.a + outer.d * inner.b,
        c: outer.a * inner.c + outer.c * inner.d,
        d: outer.b * inner.c + outer.d * inner.d,
        tx: outer.a * inner.tx + outer.c * inner.ty + outer.tx,
        ty: outer.b * inner.tx + outer.d * inner.ty + outer.ty,
    }
}

fn cxform(color: &InstanceColor) -> Option<swf::ColorTransform> {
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
struct Placement<'a> {
    character: u16,
    matrix: swf::Matrix,
    color_transform: Option<swf::ColorTransform>,
    name: Option<&'a str>,
}

fn place_tag<'a>(
    action: swf::PlaceObjectAction,
    depth: u16,
    placement: &Placement<'a>,
    include_matrix: bool,
) -> swf::Tag<'a> {
    let name = placement.name.map(swf::SwfStr::from_utf8_str);
    swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
        version: 2,
        action,
        depth,
        matrix: include_matrix.then_some(placement.matrix),
        color_transform: placement.color_transform,
        ratio: None,
        name,
        clip_depth: None,
        class_name: None,
        filters: None,
        background_color: None,
        blend_mode: None,
        clip_actions: None,
        has_image: false,
        is_bitmap_cached: None,
        is_visible: None,
        amf_data: None,
    }))
}

/// Stateful XFL lowering context: character-id allocation in Flash
/// DFS post-order (children before their sprite), shape dedup by
/// payload, sprite dedup by symbol name.
pub struct Lowerer<'a> {
    next_id: u16,
    shape_ids: HashMap<Vec<u8>, u16>,
    sprite_ids: HashMap<String, u16>,
    in_progress: HashSet<String>,
    defs: Vec<swf::Tag<'a>>,
    symbols: HashMap<&'a str, &'a SymbolItem>,
}

impl<'a> Lowerer<'a> {
    #[must_use]
    pub fn new(symbols: &'a [SymbolItem]) -> Self {
        Self {
            next_id: 1,
            shape_ids: HashMap::new(),
            sprite_ids: HashMap::new(),
            in_progress: HashSet::new(),
            defs: Vec::new(),
            symbols: symbols
                .iter()
                .filter_map(|s| s.name.as_deref().map(|n| (n, s)))
                .collect(),
        }
    }

    /// Definition tags allocated so far, in id order.
    #[must_use]
    pub fn defs(&self) -> &[swf::Tag<'a>] {
        &self.defs
    }

    fn alloc(&mut self) -> Option<u16> {
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1)?;
        Some(id)
    }

    fn shape_char(&mut self, interior: &ShapeInterior) -> Option<u16> {
        let mut shape = lower_shape(interior)?;
        let payload = shape_payload(&shape)?;
        if let Some(id) = self.shape_ids.get(&payload) {
            return Some(*id);
        }
        let id = self.alloc()?;
        shape.id = id;
        self.shape_ids.insert(payload, id);
        self.defs.push(swf::Tag::DefineShape(Box::new(shape)));
        Some(id)
    }

    /// Lower (or fetch deduped) the sprite for one symbol.
    pub fn symbol_sprite(&mut self, symbol: &'a SymbolItem) -> Option<u16> {
        let name = symbol.name.as_deref()?;
        if let Some(id) = self.sprite_ids.get(name) {
            return Some(*id);
        }
        if matches!(
            symbol.symbol_type,
            SymbolType::Button | SymbolType::Component
        ) {
            return None;
        }
        if !self.in_progress.insert(name.to_string()) {
            return None;
        }
        let timeline = symbol.timeline.as_ref()?;
        let (tags, num_frames) = self.timeline_tags(timeline)?;
        self.in_progress.remove(name);
        let id = self.alloc()?;
        self.sprite_ids.insert(name.to_string(), id);
        self.defs.push(swf::Tag::DefineSprite(swf::Sprite {
            id,
            num_frames,
            tags,
        }));
        Some(id)
    }

    fn timeline_tags(&mut self, timeline: &'a Timeline) -> Option<(Vec<swf::Tag<'a>>, u16)> {
        let mut layers: Vec<&Layer> = Vec::new();
        flatten_layers(&timeline.layers, &mut layers)?;
        for layer in &layers {
            for frame in &layer.frames {
                if frame.tween_type.is_some() || frame.script.is_some() {
                    return None;
                }
            }
        }
        let total_frames = layers
            .iter()
            .flat_map(|l| l.frames.iter().map(|f| f.index + f.duration as usize))
            .max()
            .unwrap_or(0);
        if total_frames == 0 {
            return Some((vec![swf::Tag::ShowFrame], 1));
        }
        // Depth assignment: scan frames ascending, layers bottom-up;
        // each element slot gets the next depth on first sight.
        let bottom_up: Vec<&Layer> = layers.iter().rev().copied().collect();
        let mut depths: HashMap<String, u16> = HashMap::new();
        for f in 0..total_frames {
            for (li, layer) in bottom_up.iter().enumerate() {
                let Some(frame) = covering_frame(layer, f) else {
                    continue;
                };
                for (ei, element) in frame.elements.iter().enumerate() {
                    let mut slots = Vec::new();
                    collect_slot_keys(element, &format!("{li}:{ei}"), &mut slots);
                    for slot in slots {
                        if !depths.contains_key(&slot) {
                            let depth = u16::try_from(depths.len() + 1).ok()?;
                            depths.insert(slot, depth);
                        }
                    }
                }
            }
        }
        let mut tags = Vec::new();
        let mut previous: HashMap<u16, Placement<'a>> = HashMap::new();
        for f in 0..total_frames {
            let mut active: HashMap<u16, Placement<'a>> = HashMap::new();
            for (li, layer) in bottom_up.iter().enumerate() {
                let Some(frame) = covering_frame(layer, f) else {
                    continue;
                };
                for (ei, element) in frame.elements.iter().enumerate() {
                    self.place_element(
                        element,
                        &Matrix2d::default(),
                        &format!("{li}:{ei}"),
                        &depths,
                        &mut active,
                    )?;
                }
            }
            emit_transition(&previous, &active, &mut tags);
            tags.push(swf::Tag::ShowFrame);
            previous = active;
        }
        let num_frames = u16::try_from(total_frames).ok()?;
        Some((tags, num_frames))
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "placement recursion carries transform, slot key, depths and accumulator"
    )]
    fn place_element(
        &mut self,
        element: &'a flex_xfl::TimelineElement,
        parent: &Matrix2d,
        slot: &str,
        depths: &HashMap<String, u16>,
        active: &mut HashMap<u16, Placement<'a>>,
    ) -> Option<()> {
        if element.raw_attrs.contains_key("blendMode")
            || element.child_names.iter().any(|n| n == "filters")
        {
            return None;
        }
        let depth = *depths.get(slot)?;
        match element.kind {
            ElementKind::Shape => {
                let interior = element.shape.as_deref()?;
                let character = self.shape_char(interior)?;
                active.insert(
                    depth,
                    Placement {
                        character,
                        matrix: swf_matrix(parent),
                        color_transform: None,
                        name: None,
                    },
                );
                Some(())
            }
            ElementKind::SymbolInstance => {
                let reference = element.library_item_ref.as_deref()?;
                let symbol = *self.symbols.get(reference)?;
                let character = self.symbol_sprite(symbol)?;
                let own = element.matrix.unwrap_or_default();
                let color_transform = element.color.as_ref().and_then(cxform);
                active.insert(
                    depth,
                    Placement {
                        character,
                        matrix: swf_matrix(&compose(parent, &own)),
                        color_transform,
                        name: element.name.as_deref(),
                    },
                );
                Some(())
            }
            ElementKind::Group => {
                let composed = compose(parent, &element.matrix.unwrap_or_default());
                for (i, member) in element.members.iter().enumerate() {
                    self.place_element(member, &composed, &format!("{slot}/{i}"), depths, active)?;
                }
                Some(())
            }
            _ => None,
        }
    }
}

fn collect_slot_keys(element: &flex_xfl::TimelineElement, slot: &str, out: &mut Vec<String>) {
    out.push(slot.to_string());
    for (i, member) in element.members.iter().enumerate() {
        collect_slot_keys(member, &format!("{slot}/{i}"), out);
    }
}

fn flatten_layers<'a>(layers: &'a [Layer], out: &mut Vec<&'a Layer>) -> Option<()> {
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

fn covering_frame(layer: &Layer, frame_index: usize) -> Option<&flex_xfl::Frame> {
    layer
        .frames
        .iter()
        .filter(|f| f.index <= frame_index && frame_index < f.index + f.duration as usize)
        .max_by_key(|f| f.index)
}

fn emit_transition<'a>(
    previous: &HashMap<u16, Placement<'a>>,
    active: &HashMap<u16, Placement<'a>>,
    tags: &mut Vec<swf::Tag<'a>>,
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
            )),
            Some(prev) if prev.character != next.character => {
                // Flash omits the matrix on Replace when it is unchanged.
                tags.push(place_tag(
                    swf::PlaceObjectAction::Replace(next.character),
                    depth,
                    next,
                    prev.matrix != next.matrix,
                ));
            }
            Some(prev) if prev != next => {
                tags.push(place_tag(swf::PlaceObjectAction::Modify, depth, next, true));
            }
            Some(_) => {}
        }
    }
}

/// Lower a whole document: definition tags (shapes/sprites in
/// allocation order) followed by main-timeline frame tags.
/// `None` when anything in the static slice gates.
#[must_use]
pub fn lower_document<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
) -> Option<Vec<swf::Tag<'a>>> {
    let mut lowerer = Lowerer::new(symbols);
    let main = document.timelines.first()?;
    let (mut tags, _) = lowerer.timeline_tags(main)?;
    let mut out = std::mem::take(&mut lowerer.defs);
    out.append(&mut tags);
    Some(out)
}
