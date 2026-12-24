//! XFL symbol-instance lowering: library symbols -> `DefineSprite`s (buttons in
//! `xfl_button`, text in `xfl_text`), spans -> transitions, graphic loops baked
//! (`xfl_graphic`). Gated (`None`): other tweens, scripts, masks.

use crate::xfl::shape_payload;
use crate::xfl_filters::element_filters;
use crate::xfl_mask::{FlatLayer, flatten_indexed};
use crate::xfl_place::{
    FrameShape, MAX_NESTING_DEPTH, Placement, compose, covering_frame, cxform, emit_transition,
    swf_matrix,
};
use ash_xfl::{
    ElementKind, FontItem, Layer, Matrix2d, ShapeInterior, SymbolItem, SymbolType, Timeline,
};
use std::collections::{HashMap, HashSet};

/// Package-relative file resolver for bitmap instances: name → bytes (`None` gates).
pub type FileResolver<'a> = Box<dyn Fn(&str) -> Option<Vec<u8>> + 'a>;

/// Lowerer state: char allocation, dedup caches, defs.
pub struct Lowerer<'a> {
    pub(crate) next_id: u16,
    pub(crate) shape_ids: HashMap<Vec<u8>, u16>,
    pub(crate) font_ids: HashMap<(String, bool, bool), u16>,
    pub(crate) static_fonts:
        HashMap<crate::xfl_static_text::StaticFontKey, crate::xfl_static_text::EmbeddedFont>,
    pub(crate) sprite_ids: HashMap<String, u16>,
    pub(crate) graphic_variants: HashMap<(String, u32), u16>,
    pub(crate) bitmap_ids: HashMap<(u16, u16, Vec<u8>), u16>,
    pub(crate) jpeg_ids: HashMap<(u16, u16, Vec<u8>, Vec<u8>), u16>,
    /// Imported-JPEG passthrough characters by raw bytes.
    pub(crate) imported_jpeg_ids: HashMap<Vec<u8>, u16>,
    /// Per-item bitmap encoding choice by item name/href; absent keys default lossless.
    pub(crate) bitmap_media: HashMap<String, crate::xfl_bitmap_choice::BitmapChoice>,
    /// Media item name → href when an instance references it by name.
    pub(crate) bitmap_hrefs: HashMap<String, String>,
    /// Sound characters by name: (character id, sample rate Hz).
    pub(crate) sound_chars: HashMap<String, (u16, u32)>,
    /// Registered `DOMSoundItem` sources by item name.
    pub(crate) sound_sources: HashMap<String, crate::xfl_sound::SoundSource>,
    /// Document frame rate (fps) for stream slicing; 24 default.
    pub(crate) frame_rate: f64,
    /// Authored publish profile when supplied; see xfl_bitmap.
    pub(crate) publish_settings: Option<ash_xfl::PublishSettings>,
    pub(crate) in_progress: HashSet<String>,
    pub(crate) defs: Vec<swf::Tag<'a>>,
    pub(crate) symbols: HashMap<&'a str, &'a SymbolItem>,
    /// File resolver for bitmap instances; `None` gates.
    pub(crate) file_resolver: Option<FileResolver<'a>>,
    /// Injected timeline-class generator; `None` gates scripted symbols as before.
    pub(crate) timeline_generator: Option<crate::xfl_scripts::TimelineGenerator<'a>>,
    /// Document package name (`<pkg>_fla`); `None` gates scripted documents as before.
    pub(crate) document_package: Option<String>,
    /// Authored `DocumentClass` the driver compiles from
    /// `scripts/*.as` as the root (adapter-owned downstream of
    /// `publish_gate`); `Some` suppresses generated
    /// `MainTimeline` generation for the document.
    pub(crate) authored_document_class: Option<String>,
    /// Linkage bindings recorded at document end: (qualified
    /// class name, character id) for every exported library
    /// linkage char, in force-lower order.
    pub(crate) linkage_bindings: Vec<(String, u16)>,
    /// (simple class name, sprite character id, ABC bytes) generated during lowering.
    pub(crate) generated_classes: Vec<(String, u16, Vec<u8>)>,
    /// Library fonts by name (publish-gate); matching faces embed.
    pub(crate) library_fonts: HashMap<String, &'a FontItem>,
    /// Machine-readable gate reasons for declined scripted timelines.
    pub(crate) registration_gates: Vec<crate::xfl_registration::RegistrationGate>,
    /// Project font bytes by `fontFile` path (exported glyph
    /// outlines resolved through the package file resolver).
    pub(crate) project_fonts: HashMap<String, Vec<u8>>,
    /// First font-resolution gate reason (diagnostic for the
    /// document-level failure), when a gate fired.
    pub(crate) font_gate_reason: Option<String>,
}

pub use crate::xfl_scripts::FrameScript;

impl<'a> Lowerer<'a> {
    /// Definition tags allocated so far, in id order.
    #[must_use]
    pub fn defs(&self) -> &[swf::Tag<'a>] {
        &self.defs
    }

    pub(crate) fn alloc(&mut self) -> Option<u16> {
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1)?;
        Some(id)
    }

    /// Shape lowering with bitmap-fill resolution via this lowerer's chars.
    fn lower_shape_resolved(&mut self, interior: &ShapeInterior, bake: bool) -> Option<swf::Shape> {
        crate::xfl::lower_shape_with(interior, bake, &mut |path: &str| self.bitmap_char(path))
    }

    pub(crate) fn shape_char(&mut self, interior: &ShapeInterior, bake: bool) -> Option<u16> {
        let mut shape = self.lower_shape_resolved(interior, bake)?;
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

    /// Lower (or fetch deduped) the `DefineButton2` for a button symbol.
    /// Button timelines carry one frame per state (0=Up, 1=Over,
    /// 2=Down, 3=HitTest); missing Down/Hit reuse the previous state,
    /// and missing Down+Hit collapse onto Over with combined flags.
    pub(crate) fn timeline_tags(
        &mut self,
        timeline: &'a Timeline,
        nesting: usize,
        allow_scripts: bool,
    ) -> Option<(Vec<swf::Tag<'a>>, u16, Vec<u16>)> {
        let mut flat: Vec<FlatLayer<'a>> = Vec::new();
        let mut doc_counter = 0usize;
        flatten_indexed(&timeline.layers, &mut flat, &mut doc_counter, 0)?;
        let layers: Vec<&Layer> = flat.iter().map(|f| f.layer).collect();
        // Scripts gate unless the seam accepted them.
        for frame in layers.iter().flat_map(|l| &l.frames) {
            if frame.script.is_some() && !allow_scripts {
                return None;
            }
        }
        crate::xfl_tween::validate_tweens(&layers)?;
        let total_frames = layers
            .iter()
            .flat_map(|l| {
                l.frames
                    .iter()
                    .map(|f| f.index.saturating_add(f.duration as usize))
            })
            .max()
            .unwrap_or(0);
        if total_frames == 0 {
            return Some((vec![swf::Tag::ShowFrame], 1, Vec::new()));
        }
        // SWF num_frames is u16 (enforced again at publish below);
        // gate here, before the per-frame loops, so absurd
        // authored index/duration values cannot spin them.
        if total_frames > usize::from(u16::MAX) {
            return None;
        }
        let mut sounds_by_frame = self.prepare_sounds(&timeline.layers, &layers)?;
        let labels = crate::xfl_mask::frame_labels(&layers)?;
        // Depth/clip planning (mask model in
        // `xfl_mask`); slot keys use bottom-up positions.
        let plan = crate::xfl_mask::plan_depths(&flat, total_frames)?;
        let bottom_up = &plan.bottom_up;
        let depths = &plan.depths;
        let mask_clips = &plan.mask_clips;
        let mut tags = Vec::new();
        let mut previous: HashMap<u16, Placement<'a>> = HashMap::new();
        for f in 0..total_frames {
            let mut active: HashMap<u16, Placement<'a>> = HashMap::new();
            let mut frame_shapes: Vec<FrameShape> = Vec::new();
            for (li, &fi) in bottom_up.iter().enumerate() {
                let layer = flat[fi].layer;
                let Some(frame) = covering_frame(layer, f) else {
                    continue;
                };
                let merge_ok = !plan.no_merge.contains(&fi);
                for (ei, element) in frame.elements.iter().enumerate() {
                    let placed = crate::xfl_tween::placed_element(
                        layer,
                        frame,
                        f,
                        ei,
                        element,
                        self.frame_rate,
                    )?;
                    // Loop baking is orthogonal whenever the
                    // placed element clones the authored
                    // instance (loop attrs included): classic
                    // spans and motion-object evaluation clone it.
                    // Shape spans: only self-paired looped (xfl_tween).
                    let loop_bake_ok = matches!(
                        frame.tween_type.as_deref(),
                        None | Some("none" | "motion" | "classic" | "shape" | "motion object")
                    );
                    // Span start: at a tween end keyframe the
                    // covering frame is the span's last frame,
                    // so elapsed counts from the span frame.
                    let span_start = layer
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
                        .map_or(frame.index, |p| p.index);
                    self.place_element(
                        placed,
                        &Matrix2d::default(),
                        &format!("{li}:{ei}"),
                        depths,
                        &mut active,
                        &mut frame_shapes,
                        merge_ok,
                        nesting,
                        span_start,
                        f,
                        loop_bake_ok,
                    )?;
                }
            }
            self.finish_frame_shapes(&mut frame_shapes, &mut active)?;
            for (depth, clip) in mask_clips {
                if let Some(p) = active.get_mut(depth) {
                    p.clip_depth = Some(*clip);
                }
            }
            emit_transition(&previous, &active, &mut tags, labels.get(&f).copied());
            if let Some(sounds) = sounds_by_frame.remove(&f) {
                tags.extend(sounds);
            }
            tags.push(swf::Tag::ShowFrame);
            previous = active;
        }
        let num_frames = u16::try_from(total_frames).ok()?;
        let last_depths = crate::xfl_place::sorted_depth_keys(&previous);
        Some((tags, num_frames, last_depths))
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "placement recursion carries transform, slot key, depths, nesting and accumulator"
    )]
    fn place_element(
        &mut self,
        element: &'a ash_xfl::TimelineElement,
        parent: &Matrix2d,
        slot: &str,
        depths: &HashMap<String, u16>,
        active: &mut HashMap<u16, Placement<'a>>,
        frame_shapes: &mut Vec<FrameShape>,
        merge_ok: bool,
        nesting: usize,
        span_start: usize,
        parent_frame: usize,
        loop_bake_ok: bool,
    ) -> Option<()> {
        if nesting > MAX_NESTING_DEPTH {
            return None;
        }
        // Blend/cache via shared tables (`xfl_blend`) on every placement route below.
        let blend_mode = match crate::xfl_blend::authored_blend_mode(element) {
            crate::xfl_blend::AuthoredBlend::Gated => return None,
            crate::xfl_blend::AuthoredBlend::Absent => None,
            crate::xfl_blend::AuthoredBlend::Blend(mode) => Some(mode),
        };
        // cacheAsBitmap via shared table; unknown spellings gate.
        let is_bitmap_cached = match crate::xfl_blend::authored_cache_as_bitmap(element) {
            crate::xfl_blend::AuthoredCache::Gated => return None,
            crate::xfl_blend::AuthoredCache::Absent => None,
            crate::xfl_blend::AuthoredCache::Cached => Some(true),
        };
        // Group blend/cache gates (no placement field encodes
        // them); unevidenced graphic loop specs gate.
        let graphic_loop = crate::xfl_blend::authored_graphic_loop(element);
        if (element.kind == ElementKind::Group
            && (blend_mode.is_some() || is_bitmap_cached.is_some()))
            || (element.kind == ElementKind::SymbolInstance
                && graphic_loop == crate::xfl_blend::AuthoredGraphicLoop::Gated)
        {
            return None;
        }
        let filters = {
            let list = element_filters(element)?;
            (!list.is_empty()).then_some(list)
        };
        if element.kind == ElementKind::Group {
            // Filters carried by a group itself have no proven placement
            // encoding. The group matrix is dropped at publish: members
            // place at their own matrices composed with the parent only.
            if filters.is_some() {
                return None;
            }
            for (i, member) in element.members.iter().enumerate() {
                self.place_element(
                    member,
                    parent,
                    &format!("{slot}/{i}"),
                    depths,
                    active,
                    frame_shapes,
                    merge_ok,
                    nesting + 1,
                    span_start,
                    parent_frame,
                    loop_bake_ok,
                )?;
            }
            return Some(());
        }
        let depth = *depths.get(slot)?;
        match element.kind {
            // Primitives arrive with a synthesized shape interior
            // (flex-xfl primitive synthesis) and place identically.
            ElementKind::Shape | ElementKind::Primitive => {
                // Held until frame end (merged then); first reserves its char id now.
                let interior = element.shape.as_deref()?;
                let lowered = self.lower_shape_resolved(interior, true)?;
                let payload = shape_payload(&lowered)?;
                let reserved = if frame_shapes.is_empty() && !self.shape_ids.contains_key(&payload)
                {
                    let id = self.alloc()?;
                    let at = self.defs.len();
                    Some((id, at))
                } else {
                    None
                };
                frame_shapes.push(FrameShape {
                    depth,
                    matrix: swf_matrix(parent),
                    filters,
                    blend_mode,
                    is_bitmap_cached,
                    lowered,
                    payload,
                    reserved,
                    no_merge: !merge_ok,
                });
                Some(())
            }
            ElementKind::SymbolInstance => {
                if crate::xfl_scale_grid::instance_scale_grid_gated(element) {
                    return None;
                }
                let reference = element.library_item_ref.as_deref()?;
                let symbol = *self.symbols.get(reference)?;
                // Graphic loop baking needs a graphic symbol
                // in a bakeable span kind (see timeline_tags).
                if graphic_loop.is_bake()
                    && (!loop_bake_ok || symbol.symbol_type != SymbolType::Graphic)
                {
                    return None;
                }
                let sprite_id = self.symbol_sprite_at(symbol, nesting + 1)?;
                let character = if graphic_loop.is_bake() {
                    self.graphic_variant_char(
                        symbol,
                        sprite_id,
                        graphic_loop,
                        span_start,
                        parent_frame,
                    )?
                } else {
                    sprite_id
                };
                let own = element.matrix.unwrap_or_default();
                let color_transform = element.color.as_ref().and_then(cxform);
                active.insert(
                    depth,
                    Placement {
                        character,
                        matrix: swf_matrix(&compose(parent, &own)),
                        color_transform,
                        name: element.name.as_deref(),
                        filters,
                        clip_depth: None,
                        blend_mode,
                        is_bitmap_cached,
                    },
                );
                Some(())
            }
            ElementKind::BitmapInstance => self.place_bitmap_element(
                element,
                parent,
                depth,
                active,
                filters,
                blend_mode,
                is_bitmap_cached,
            ),
            ElementKind::Text => self.place_text_element(
                element,
                parent,
                depth,
                active,
                filters,
                blend_mode,
                is_bitmap_cached,
            ),
            _ => None,
        }
    }
}
