#![expect(
    clippy::cast_possible_truncation,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Button-symbol lowering for the XFL `Lowerer` (`DefineButton2`).

use crate::xfl_place::{MAX_NESTING_DEPTH, compose, cxform, flatten_layers, swf_matrix};
use crate::xfl_sprite::Lowerer;
use ash_xfl::{ElementKind, Layer, Matrix2d, SymbolItem, Timeline};

/// (character, matrix, color transform, authored blendMode,
/// authored filters). Blend and filters travel per record:
/// the record is the unit (`ButtonRecord.blend_mode` /
/// `ButtonRecord.filters` carry them).
type ButtonRecords = Vec<(
    u16,
    swf::Matrix,
    Option<swf::ColorTransform>,
    Option<swf::BlendMode>,
    Vec<swf::Filter>,
)>;

impl<'a> Lowerer<'a> {
    pub(crate) fn button_char_at(
        &mut self,
        symbol: &'a SymbolItem,
        nesting: usize,
        scale_grid: Option<swf::Rectangle<swf::Twips>>,
    ) -> Option<u16> {
        if nesting > MAX_NESTING_DEPTH {
            return None;
        }
        let name = symbol.name.as_deref()?;
        if let Some(id) = self.sprite_ids.get(name) {
            return Some(*id);
        }
        if !self.in_progress.insert(name.to_string()) {
            return None;
        }
        let timeline = symbol.timeline.as_ref()?;
        let records = self.button_records(timeline, nesting)?;
        let mut sounds = self.button_sounds(timeline)?;
        self.in_progress.remove(name);
        let id = self.alloc()?;
        self.sprite_ids.insert(name.to_string(), id);
        self.defs
            .push(swf::Tag::DefineButton2(Box::new(swf::Button {
                id,
                is_track_as_menu: false,
                records,
                actions: Vec::new(),
            })));
        self.emit_symbol_scale_grid(scale_grid, id);
        // DefineButtonSound follows its DefineButton2 (the tag
        // references the button character just defined).
        let has_sounds = sounds.over_to_up_sound.is_some()
            || sounds.up_to_over_sound.is_some()
            || sounds.over_to_down_sound.is_some()
            || sounds.down_to_over_sound.is_some();
        if has_sounds {
            sounds.id = id;
            self.defs
                .push(swf::Tag::DefineButtonSound(Box::new(sounds)));
        }
        Some(id)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "button state-span walk kept sequential (FFDec button lowering)"
    )]
    fn button_records(
        &mut self,
        timeline: &'a Timeline,
        nesting: usize,
    ) -> Option<Vec<swf::ButtonRecord>> {
        let mut layers: Vec<&Layer> = Vec::new();
        flatten_layers(&timeline.layers, &mut layers, 0)?;
        // Button-frame sounds are collected separately
        // (`button_sounds` -> DefineButtonSound); records here
        // stay sound-free.
        for layer in &layers {
            for frame in &layer.frames {
                if frame.tween_type.is_some() || frame.script.is_some() {
                    return None;
                }
            }
        }
        let bottom_up: Vec<&Layer> = layers.iter().rev().copied().collect();
        // FFDec exports button record frames 1-based (state `frame`
        // from 1..=4, Java `XFLConverter.java:2101-2170`) while
        // authored XFL uses 0-based indices. Detect the convention
        // across record-bearing layers: any index 0 means 0-based,
        // otherwise FFDec's 1-based shape. A frame's `duration`
        // spans consecutive states.
        let mut any_record = false;
        let mut has_zero_index = false;
        for layer in &layers {
            for frame in &layer.frames {
                if !frame.elements.is_empty() {
                    any_record = true;
                    has_zero_index |= frame.index == 0;
                }
            }
        }
        let one_based = any_record && !has_zero_index;
        let state_span = |frame: &ash_xfl::Frame| -> std::ops::Range<usize> {
            let start = if one_based {
                frame.index.saturating_sub(1)
            } else {
                frame.index
            };
            let duration = usize::try_from(frame.duration).unwrap_or(usize::MAX);
            let end = start.saturating_add(duration.max(1));
            start..end
        };
        let mut by_state: [Option<ButtonRecords>; 4] = [None, None, None, None];
        for (state, slot) in by_state.iter_mut().enumerate() {
            let mut records = Vec::new();
            for layer in &bottom_up {
                let Some(frame) = layer.frames.iter().find(|f| state_span(f).contains(&state))
                else {
                    continue;
                };
                for element in &frame.elements {
                    self.button_element_records(
                        element,
                        &Matrix2d::default(),
                        &mut records,
                        nesting,
                    )?;
                }
            }
            if !records.is_empty() {
                *slot = Some(records);
            }
        }
        let up = by_state[0].take()?;
        let over = by_state[1].take();
        let down = by_state[2].take();
        let hit = by_state[3].take();
        let mut out: Vec<swf::ButtonRecord> = Vec::new();
        let mut push = |src: &ButtonRecords, states: swf::ButtonState| {
            for (i, (character, matrix, cxform, blend, filters)) in src.iter().enumerate() {
                out.push(swf::ButtonRecord {
                    states,
                    id: *character,
                    depth: (i + 1) as u16,
                    matrix: *matrix,
                    color_transform: cxform.unwrap_or(swf::ColorTransform::IDENTITY),
                    filters: filters.clone(),
                    // Absent/authored-normal writes no blend byte
                    // (the swf writer sets HasBlendMode only for
                    // non-Normal); authored values emit per record,
                    // including across state-reuse pushes above.
                    blend_mode: blend.unwrap_or(swf::BlendMode::Normal),
                });
            }
        };
        push(&up, swf::ButtonState::UP);
        match (over, down, hit) {
            (Some(o), None, None) => {
                push(
                    &o,
                    swf::ButtonState::OVER | swf::ButtonState::DOWN | swf::ButtonState::HIT_TEST,
                );
            }
            (Some(o), Some(d), None) => {
                push(&o, swf::ButtonState::OVER);
                push(&d, swf::ButtonState::DOWN | swf::ButtonState::HIT_TEST);
            }
            (Some(o), None, Some(h)) => {
                push(&o, swf::ButtonState::OVER);
                push(&o, swf::ButtonState::DOWN);
                push(&h, swf::ButtonState::HIT_TEST);
            }
            (Some(o), Some(d), Some(h)) => {
                push(&o, swf::ButtonState::OVER);
                push(&d, swf::ButtonState::DOWN);
                push(&h, swf::ButtonState::HIT_TEST);
            }
            (None, None, None) => {
                push(
                    &up,
                    swf::ButtonState::OVER | swf::ButtonState::DOWN | swf::ButtonState::HIT_TEST,
                );
            }
            (None, d, h) => {
                push(&up, swf::ButtonState::OVER);
                let down_src = d.as_ref().unwrap_or(&up);
                push(down_src, swf::ButtonState::DOWN);
                let hit_src = h.as_ref().unwrap_or(down_src);
                push(hit_src, swf::ButtonState::HIT_TEST);
            }
        }
        Some(out)
    }

    fn button_element_records(
        &mut self,
        element: &'a ash_xfl::TimelineElement,
        parent: &Matrix2d,
        out: &mut ButtonRecords,
        nesting: usize,
    ) -> Option<()> {
        if nesting > MAX_NESTING_DEPTH {
            return None;
        }
        // Filters and blend use the shared lowering helpers
        // placements use (`element_filters`, `xfl_blend`):
        // gated kinds/values gate the button exactly as they
        // gate placements; group-level filters/blend gate
        // (group has no record of its own, mirroring the
        // sprite route); member values thread per record below.
        let filters = {
            let list = crate::xfl_filters::element_filters(element)?;
            (!list.is_empty()).then_some(list)
        };
        let blend_mode = match crate::xfl_blend::authored_blend_mode(element) {
            crate::xfl_blend::AuthoredBlend::Gated => return None,
            crate::xfl_blend::AuthoredBlend::Absent => None,
            crate::xfl_blend::AuthoredBlend::Blend(mode) => Some(mode),
        };
        // cacheAsBitmap: ButtonRecord has no cache field, so
        // authored "true" (and unknown spellings) gate the
        // button; "false"/absent are the default and lower.
        // Graphic loop attrs gate too (see place_element).
        if !matches!(
            crate::xfl_blend::authored_cache_as_bitmap(element),
            crate::xfl_blend::AuthoredCache::Absent
        ) {
            return None;
        }
        if element.kind == ElementKind::SymbolInstance
            && crate::xfl_blend::graphic_loop_gated(element)
        {
            return None;
        }
        if element.kind == ElementKind::Group && (blend_mode.is_some() || filters.is_some()) {
            return None;
        }
        let filters = filters.unwrap_or_default();
        match element.kind {
            // Primitives arrive with a synthesized shape
            // interior and place identically to shapes.
            ElementKind::Shape | ElementKind::Primitive => {
                let interior = element.shape.as_deref()?;
                let character = self.shape_char(interior, false)?;
                let own = element.matrix.unwrap_or_default();
                out.push((
                    character,
                    swf_matrix(&compose(parent, &own)),
                    None,
                    blend_mode,
                    filters,
                ));
                Some(())
            }
            ElementKind::SymbolInstance => {
                if crate::xfl_scale_grid::instance_scale_grid_gated(element) {
                    return None;
                }
                let reference = element.library_item_ref.as_deref()?;
                let symbol = *self.symbols.get(reference)?;
                let character = self.symbol_sprite_at(symbol, nesting + 1)?;
                let own = element.matrix.unwrap_or_default();
                out.push((
                    character,
                    swf_matrix(&compose(parent, &own)),
                    element.color.as_ref().and_then(cxform),
                    blend_mode,
                    filters,
                ));
                Some(())
            }
            ElementKind::BitmapInstance => {
                let reference = element
                    .bitmap_item_ref
                    .as_deref()
                    .or(element.library_item_ref.as_deref())?;
                let character = self.bitmap_char(reference)?;
                let own = element.matrix.unwrap_or_default();
                out.push((
                    character,
                    swf_matrix(&compose(parent, &own)),
                    element.color.as_ref().and_then(cxform),
                    blend_mode,
                    filters,
                ));
                Some(())
            }
            ElementKind::Text => {
                // `TextChar::Drop`: unembeddable library-face
                // static text drops the record, not the button.
                let character = match self.text_char(element)? {
                    crate::xfl_static_text::TextChar::Char(id) => id,
                    crate::xfl_static_text::TextChar::Drop => return Some(()),
                };
                let own = element.matrix.unwrap_or_default();
                out.push((
                    character,
                    swf_matrix(&compose(parent, &own)),
                    element.color.as_ref().and_then(cxform),
                    blend_mode,
                    filters,
                ));
                Some(())
            }
            ElementKind::Group => {
                // Group matrix dropped at publish; members compose
                // with the parent only.
                for member in &element.members {
                    self.button_element_records(member, parent, out, nesting + 1)?;
                }
                Some(())
            }
            ElementKind::Unknown(_) => None,
        }
    }
}
