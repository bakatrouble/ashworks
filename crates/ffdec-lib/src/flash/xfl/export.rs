// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF -> XFL document export over the
//! ported `Timeline` + shared `flex-xfl`
//! model (see `super` module doc).

use std::collections::HashSet;
use std::path::Path;

use flex_xfl::XflError;
use flex_xfl::write::write_package_dir;
use flex_xfl::{
    DomDocument, ElementKind, Frame as XflFrame, Layer, LayerType, Matrix2d, RawAttrs, Stage,
    SymbolItem, SymbolType, Timeline as XflTimeline, TimelineElement,
};

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::{DepthState, Timeline, build_timeline};
use crate::flash::types::matrix::Matrix;

const UNIT_DIVISOR: f64 = 20.0;

fn to_matrix2d(matrix: &Matrix) -> Matrix2d {
    Matrix2d {
        a: f64::from(if matrix.has_scale {
            matrix.scale_x
        } else {
            1.0
        }),
        b: f64::from(matrix.rotate_skew0),
        c: f64::from(matrix.rotate_skew1),
        d: f64::from(if matrix.has_scale {
            matrix.scale_y
        } else {
            1.0
        }),
        tx: f64::from(matrix.translate_x) / UNIT_DIVISOR,
        ty: f64::from(matrix.translate_y) / UNIT_DIVISOR,
    }
}

fn instance_element(state: &DepthState) -> Option<TimelineElement> {
    if state.character_id == -1 && state.class_name.is_none() {
        return None;
    }
    Some(TimelineElement {
        kind: ElementKind::SymbolInstance,
        library_item_ref: Some(match &state.class_name {
            Some(class) => class.clone(),
            None => format!("char_{}", state.character_id),
        }),
        name: state.instance_name.clone(),
        color: None,
        bitmap_item_ref: None,
        matrix: state.matrix.as_ref().map(to_matrix2d),
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: None,
        filters: Vec::new(),
        members: Vec::new(),
        raw_attrs: RawAttrs::new(),
    })
}

fn timeline_to_xfl(timeline: &Timeline) -> XflTimeline {
    let mut depths: Vec<i32> = Vec::new();
    for frame in &timeline.frames {
        for depth in frame.layers.keys() {
            if !depths.contains(depth) {
                depths.push(*depth);
            }
        }
    }
    depths.sort_unstable();
    let mut layers: Vec<Layer> = Vec::new();
    for depth in depths {
        let mut frames: Vec<XflFrame> = Vec::new();
        for (index, frame) in timeline.frames.iter().enumerate() {
            let elements = frame
                .layer(depth)
                .and_then(instance_element)
                .into_iter()
                .collect();
            frames.push(XflFrame {
                index,
                duration: 1,
                tween_type: None,
                label: frame.labels.first().cloned(),
                script: None,
                sound_envelope: Vec::new(),
                has_morph_hints: false,
                morph_hints: Vec::new(),
                stored_morph: None,
                motion_object: None,
                elements,
                raw_attrs: RawAttrs::new(),
            });
        }
        layers.push(Layer {
            name: Some(format!("Layer {depth}")),
            layer_type: LayerType::Normal,
            parent_layer_index: None,
            frames,
            children: Vec::new(),
            raw_attrs: RawAttrs::new(),
        });
    }
    XflTimeline {
        name: None,
        layers,
        raw_attrs: RawAttrs::new(),
    }
}

fn sprite_symbols(swf: &Swf, seen: &mut HashSet<i32>, out: &mut Vec<(String, SymbolItem)>) {
    for id in swf.character_ids() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(ResolvedTag::DefineSprite(sprite)) = swf.get_character(id) {
            let sub_timeline = build_timeline(swf, &sprite.sub_tags, id);
            let href = format!("char_{id}");
            let mut linkage_attrs = RawAttrs::new();
            if let Some(class) = sprite.class_names.first() {
                linkage_attrs.insert("linkageClassName".to_string(), class.clone());
                linkage_attrs.insert("linkageExportForAS".to_string(), "true".to_string());
            }
            out.push((
                href,
                SymbolItem {
                    name: Some(format!("char_{id}")),
                    symbol_type: SymbolType::MovieClip,
                    linkage_attrs,
                    scale_grid_corners: None,
                    component_params: Vec::new(),
                    parameters_xml: None,
                    class_properties_xml: None,
                    custom_icon: None,
                    timeline: Some(timeline_to_xfl(&sub_timeline)),
                    raw_attrs: RawAttrs::new(),
                },
            ));
        }
    }
}

/// Exports a SWF to an XFL document model
/// plus library symbols (Java
/// `XFLConverter.convert` core; see `super`
/// module doc).
#[must_use]
pub fn export_document(swf: &Swf) -> (DomDocument, Vec<(String, SymbolItem)>) {
    let timeline = build_timeline(swf, &swf.tags, 0);
    let rect = &swf.display_rect;
    let width = f64::from(rect.x_max - rect.x_min) / UNIT_DIVISOR;
    let height = f64::from(rect.y_max - rect.y_min) / UNIT_DIVISOR;
    let background = timeline.frames.first().map_or_else(
        || "#FFFFFF".to_string(),
        |frame| {
            let c = &frame.background_color;
            format!("#{:02X}{:02X}{:02X}", c.red, c.green, c.blue)
        },
    );
    let mut symbols: Vec<(String, SymbolItem)> = Vec::new();
    sprite_symbols(swf, &mut HashSet::new(), &mut symbols);
    let includes: Vec<String> = symbols.iter().map(|(href, _)| href.clone()).collect();
    let document = DomDocument {
        stage: Stage {
            width,
            height,
            background_color: background,
            frame_rate: f64::from(swf.frame_rate),
            raw_attrs: RawAttrs::new(),
        },
        raw_attrs: RawAttrs::new(),
        folders: Vec::new(),
        media: Vec::new(),
        fonts: Vec::new(),
        symbol_includes: includes,
        timelines: vec![timeline_to_xfl(&timeline)],
    };
    (document, symbols)
}

/// Exports a SWF to a loose XFL package
/// folder.
pub fn export_package(swf: &Swf, dir: &Path) -> Result<(), XflError> {
    let (document, symbols) = export_document(swf);
    write_package_dir(dir, &document, &symbols)
}
