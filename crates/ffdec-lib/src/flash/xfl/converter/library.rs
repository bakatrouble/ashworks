// SPDX-License-Identifier: LGPL-3.0-or-later
//! Library/media conversion orchestration
//! (Java `convertLibrary` / `convertSymbols` /
//! `convertMedia`, `XFLConverter.java:1952-1960,
//! 1977-2287,2490-2750`).
//!
//! Deviations (documented): iteration order is
//! character-id order (Java HashSet order is
//! JVM-dependent); multi-level clip extraction
//! and generator templates are deferred
//! residuals; stream-sound ranges use the
//! first head's fields per container. Wrapped
//! morphs (Java `MorphShapeSymbols`) convert
//! as movie-clip wrappers with one frame per
//! visible ratio (tag-level wrapper timeline
//! in Java; inline poses per frame here).

use flex_xfl::{Layer, MediaItem, RawAttrs, SymbolItem, SymbolType};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::build_timeline;

use super::context::Converter;
use super::media::{SoundMediaSource, define_sound_source};
use super::timeline::KEY_MODE_SHAPE_LAYERS;

/// Convert all media (Java `convertMedia`).
pub fn convert_media_all(converter: &mut Converter<'_>, timestamp: i64) -> Vec<MediaItem> {
    let mut media = Vec::new();
    for character_id in converter.character_ids() {
        let Some(tag) = converter.swf.get_character(character_id).cloned() else {
            continue;
        };
        if super::character::is_image(&tag) {
            if let Some(item) =
                super::media::convert_bitmap_media(converter, character_id, timestamp)
            {
                media.push(item);
            }
        } else if super::character::is_sound(&tag) {
            if let Some(source) = define_sound_source(&tag) {
                let item = super::media::convert_sound_media(
                    converter,
                    character_id,
                    &source,
                    timestamp,
                    None,
                );
                media.push(item);
            }
        } else if matches!(tag, ResolvedTag::DefineVideoStream(_))
            && let Some(item) =
                super::media::convert_video_media(converter, character_id, timestamp)
        {
            media.push(item);
        }
    }
    // Stream sounds (Java second loop over
    // SoundStreamHeadTypeTag ranges).
    media.extend(convert_stream_sounds(converter, timestamp));
    media
}

fn convert_stream_sounds(converter: &mut Converter<'_>, timestamp: i64) -> Vec<MediaItem> {
    let main_timeline = build_timeline(converter.swf, &converter.swf.tags, 0);
    let mut containers: Vec<i32> = vec![-1];
    for tag in &converter.swf.tags {
        if let ResolvedTag::DefineSprite(sprite) = tag {
            containers.push(sprite.sprite_id);
        }
    }
    let mut items = Vec::new();
    for container_id in containers {
        let Some(ranges) = main_timeline.sound_stream_ranges.get(&container_id) else {
            continue;
        };
        // Head fields from the first head tag in
        // this container's tag list (deviation
        // documented at module level).
        let container_tags: Vec<ResolvedTag> = if container_id == -1 {
            converter.swf.tags.clone()
        } else {
            converter
                .swf
                .get_character(container_id)
                .and_then(|tag| match tag {
                    ResolvedTag::DefineSprite(s) => Some(s.sub_tags.clone()),
                    _ => None,
                })
                .unwrap_or_default()
        };
        let Some(head_fields) = container_tags.iter().find_map(|tag| match tag {
            ResolvedTag::SoundStreamHead(h) => Some((
                h.fields.stream_sound_compression,
                h.fields.stream_sound_rate,
                h.fields.stream_sound_size,
                h.fields.stream_sound_type,
            )),
            ResolvedTag::SoundStreamHead2(h) => Some((
                h.fields.stream_sound_compression,
                h.fields.stream_sound_rate,
                h.fields.stream_sound_size,
                h.fields.stream_sound_type,
            )),
            _ => None,
        }) else {
            continue;
        };
        for range in ranges {
            if range.start_frame == -1 {
                continue;
            }
            let mut data = Vec::new();
            for block in &range.blocks {
                if let ResolvedTag::SoundStreamBlock(b) = &**block {
                    data.extend_from_slice(&b.stream_sound_data.get_range_data());
                }
            }
            let source = SoundMediaSource {
                format: head_fields.0,
                rate_code: head_fields.1,
                size16: head_fields.2,
                stereo: head_fields.3,
                sample_count: 0,
                data,
                is_stream: true,
            };
            let name = format!(
                "sound{}_{}-{}",
                range.head_character_id,
                range.start_frame + 1,
                range.end_frame + 1
            );
            let item = super::media::convert_sound_media(
                converter,
                container_id,
                &source,
                timestamp,
                Some(&name),
            );
            items.push(item);
        }
    }
    items
}

fn scaling_grid_corners(
    converter: &Converter<'_>,
    character_id: i32,
) -> Option<(f64, f64, f64, f64)> {
    converter.swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::DefineScalingGrid(grid) if grid.character_id == character_id => {
            let rect = &grid.splitter;
            Some((
                f64::from(rect.x_min) / 20.0,
                f64::from(rect.x_max) / 20.0,
                f64::from(rect.y_min) / 20.0,
                f64::from(rect.y_max) / 20.0,
            ))
        }
        _ => None,
    })
}

fn symbol_base(
    converter: &mut Converter<'_>,
    character_id: i32,
    kind: &str,
    symbol_type: SymbolType,
    timestamp: i64,
) -> SymbolItem {
    let mut raw_attrs = RawAttrs::new();
    raw_attrs.insert("itemID".to_string(), converter.next_item_id());
    raw_attrs.insert("lastModified".to_string(), timestamp.to_string());
    let linkage_attrs = converter.linkage_attrs(character_id);
    SymbolItem {
        name: Some(converter.symbol_name(character_id, kind)),
        symbol_type,
        linkage_attrs,
        scale_grid_corners: scaling_grid_corners(converter, character_id),
        component_params: Vec::new(),
        parameters_xml: None,
        class_properties_xml: None,
        custom_icon: None,
        timeline: None,
        raw_attrs,
    }
}

/// Convert library symbols (Java
/// `convertSymbols`): graphic shapes, buttons
/// and sprites. Returns (href, symbol) pairs
/// in conversion order.
pub fn convert_symbols(converter: &mut Converter<'_>, timestamp: i64) -> Vec<(String, SymbolItem)> {
    let mut symbols = Vec::new();
    for character_id in converter.character_ids() {
        let Some(tag) = converter.swf.get_character(character_id).cloned() else {
            continue;
        };
        if super::character::is_shape(&tag) {
            if converter.non_library_shapes.contains(&character_id) {
                continue;
            }
            let mut symbol = symbol_base(
                converter,
                character_id,
                "Symbol",
                SymbolType::Graphic,
                timestamp,
            );
            symbol.timeline = Some(graphic_symbol_timeline(converter, character_id, &tag));
            let href = symbol.name.clone().unwrap_or_default();
            symbols.push((href, symbol));
        } else if super::character::is_morph_shape(&tag)
            && converter.morph_symbols.contains(character_id)
        {
            // Wrapped morph (Java MorphShapeSymbols):
            // reused/colored morphs become library
            // movie clips with one frame per ratio.
            let mut symbol = symbol_base(
                converter,
                character_id,
                "Symbol",
                SymbolType::MovieClip,
                timestamp,
            );
            symbol.timeline = Some(super::morph_wrapper::morph_wrapper_timeline(
                converter,
                character_id,
            ));
            let href = symbol.name.clone().unwrap_or_default();
            symbols.push((href, symbol));
        } else if super::character::is_button(&tag) {
            let mut symbol = symbol_base(
                converter,
                character_id,
                "Symbol",
                SymbolType::Button,
                timestamp,
            );
            if let ResolvedTag::DefineButton2(t) = &tag
                && t.track_as_menu
            {
                symbol
                    .raw_attrs
                    .insert("trackAsMenu".to_string(), "true".to_string());
            }
            let name = symbol.name.clone().unwrap_or_default();
            symbol.timeline =
                super::button::convert_button_timeline(converter, character_id, &name);
            let href = symbol.name.clone().unwrap_or_default();
            symbols.push((href, symbol));
        } else if super::character::is_sprite(&tag) {
            let sprite = match &tag {
                ResolvedTag::DefineSprite(s) => s.clone(),
                _ => continue,
            };
            if sprite.sub_tags.is_empty() && !converter.placed_characters.contains(&character_id) {
                continue;
            }
            let mut symbol = symbol_base(
                converter,
                character_id,
                "Symbol",
                SymbolType::MovieClip,
                timestamp,
            );
            super::component_payload::attach_component_payload(
                converter,
                &mut symbol,
                character_id,
            );
            let name = symbol.name.clone().unwrap_or_default();
            // Java convertTimelines restore
            // (XFLConverter.java:4866) before
            // depth-state building.
            let restored_tags = crate::flash::xfl::morph_shape_endings::restore(
                converter.swf,
                &sprite.sub_tags,
                &converter.morph_symbols,
            );
            let timeline = build_timeline(converter.swf, &restored_tags, character_id);
            let mut scenes = super::timeline::convert_timeline_scenes(
                converter,
                &timeline,
                false,
                character_id,
                Some(&name),
            );
            symbol.timeline = scenes.pop();
            let href = symbol.name.clone().unwrap_or_default();
            symbols.push((href, symbol));
        }
    }
    symbols
}

fn graphic_symbol_timeline(
    converter: &mut Converter<'_>,
    character_id: i32,
    tag: &ResolvedTag,
) -> flex_xfl::Timeline {
    let Some((records, fills, strokes)) = super::shape::shape_parts(tag) else {
        return flex_xfl::Timeline {
            name: None,
            layers: Vec::new(),
            raw_attrs: RawAttrs::new(),
        };
    };
    let small = converter.small_shapes.contains(&character_id);
    let mat = super::shape::identity_matrix();
    let planes = super::shape::convert_shape_planes(
        converter,
        &mat,
        super::character::shape_num(tag),
        &records,
        &fills,
        &strokes,
        false,
        small,
    );
    // Layers in reverse document order (Java
    // convertShape useLayers=true).
    let mut layers = Vec::new();
    for (i, plane) in planes.iter().rev().enumerate() {
        let mut element = super::timeline::shape_element_pub(plane.interior.clone());
        let _ = &mut element;
        layers.push(Layer {
            name: Some(format!("Layer {}", i + 1)),
            layer_type: flex_xfl::LayerType::Normal,
            parent_layer_index: None,
            frames: vec![flex_xfl::Frame {
                index: 0,
                duration: 1,
                tween_type: None,
                label: None,
                script: None,
                sound_envelope: Vec::new(),
                has_morph_hints: false,
                morph_hints: Vec::new(),
                stored_morph: None,
                motion_object: None,
                elements: vec![element],
                raw_attrs: RawAttrs::from([
                    ("motionTweenScale".to_string(), "false".to_string()),
                    ("keyMode".to_string(), KEY_MODE_SHAPE_LAYERS.to_string()),
                ]),
            }],
            children: Vec::new(),
            raw_attrs: RawAttrs::new(),
        });
    }
    flex_xfl::Timeline {
        name: Some(converter.symbol_name_full(character_id, "Symbol", false)),
        layers,
        raw_attrs: RawAttrs::from([("currentFrame".to_string(), "0".to_string())]),
    }
}

/// Build the nested folder tree for the
/// document (Java `writeLibraryFolders` flat
/// items, modeled as nested folders).
#[must_use]
pub fn build_folders(
    folders: &indexmap::IndexSet<String>,
    has_import: bool,
) -> Vec<flex_xfl::LibraryFolder> {
    fn insert(root: &mut Vec<flex_xfl::LibraryFolder>, path: &str) {
        let mut parts = path.split('/');
        let Some(first) = parts.next() else { return };
        let rest: Vec<&str> = parts.collect();
        let index = root.iter().position(|f| f.name.as_deref() == Some(first));
        let idx = index.unwrap_or_else(|| {
            root.push(flex_xfl::LibraryFolder {
                name: Some(first.to_string()),
                children: Vec::new(),
                raw_attrs: RawAttrs::new(),
            });
            root.len() - 1
        });
        if !rest.is_empty() {
            let child_path = rest.join("/");
            let children = &mut root[idx].children;
            insert(children, &child_path);
        }
    }
    let mut out = Vec::new();
    if has_import {
        out.push(flex_xfl::LibraryFolder {
            name: Some("imported".to_string()),
            children: Vec::new(),
            raw_attrs: RawAttrs::from([("isExpanded".to_string(), "false".to_string())]),
        });
    }
    for folder in folders {
        insert(&mut out, folder);
    }
    out
}
