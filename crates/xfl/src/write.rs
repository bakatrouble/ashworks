// SPDX-License-Identifier: LGPL-3.0-or-later
//! XFL package writing: serialize the model
//! (`DomDocument`/`SymbolItem`) to `DOMDocument.xml` /
//! `LIBRARY/*.xml` and loose folders. Counterpart of the
//! reader; emitted subset covers documents,
//! timelines, layers, frames, and instance elements
//! (unknown kinds round-trip by local name). Emission
//! is printer documents (see `write_tokens`).

use crate::model::{
    ElementKind, Frame, InstanceColor, Layer, LayerType, Matrix2d, Timeline, TimelineElement,
};
use crate::write_tokens::{
    Attr, Tokens, attrs_excluding, attrs_of, cdata_element, concat, container, element, empty,
    indented_parts, pair, push_opt, text,
};

pub(crate) fn fmt_num(value: f64) -> String {
    // Rust Display prints integers without a
    // trailing `.0`, matching authored XFL.
    format!("{value}")
}

pub(crate) fn matrix_xml(matrix: &Matrix2d) -> Tokens {
    container(
        "matrix",
        &[],
        &[empty(
            "Matrix",
            &[
                pair("a", &fmt_num(matrix.a)),
                pair("b", &fmt_num(matrix.b)),
                pair("c", &fmt_num(matrix.c)),
                pair("d", &fmt_num(matrix.d)),
                pair("tx", &fmt_num(matrix.tx)),
                pair("ty", &fmt_num(matrix.ty)),
            ],
        )],
    )
}

fn color_xml(color: &InstanceColor) -> Tokens {
    let mut attrs: Vec<Attr> = Vec::new();
    let push = |attrs: &mut Vec<Attr>, name: &str, value: &Option<f64>| {
        if let Some(v) = value {
            attrs.push(pair(name, &fmt_num(*v)));
        }
    };
    push(&mut attrs, "redMultiplier", &color.red_multiplier);
    push(&mut attrs, "greenMultiplier", &color.green_multiplier);
    push(&mut attrs, "blueMultiplier", &color.blue_multiplier);
    push(&mut attrs, "alphaMultiplier", &color.alpha_multiplier);
    push(&mut attrs, "redOffset", &color.red_offset);
    push(&mut attrs, "greenOffset", &color.green_offset);
    push(&mut attrs, "blueOffset", &color.blue_offset);
    push(&mut attrs, "alphaOffset", &color.alpha_offset);
    container("color", &[], &[empty("Color", &attrs)])
}

fn element_tag(element: &TimelineElement) -> &str {
    match &element.kind {
        ElementKind::Shape => "DOMShape",
        ElementKind::Group => "DOMGroup",
        ElementKind::SymbolInstance => {
            if element
                .raw_attrs
                .get("componentInstance")
                .is_some_and(|v| v == "true")
            {
                "DOMComponentInstance"
            } else {
                "DOMSymbolInstance"
            }
        }
        ElementKind::BitmapInstance => "DOMBitmapInstance",
        ElementKind::Text => match &element.text {
            Some(text) if text.input => "DOMInputText",
            Some(text) if text.dynamic => "DOMDynamicText",
            Some(_) => "DOMStaticText",
            None => "DOMText",
        },
        ElementKind::Primitive => "DOMRectangleObject",
        ElementKind::Unknown(name) => name.as_str(),
    }
}

fn element_open_attrs(element: &TimelineElement) -> Vec<Attr> {
    let mut attrs = attrs_excluding(
        &element.raw_attrs,
        &[
            "libraryItemName",
            "libraryItemRef",
            "name",
            "bitmapItemRef",
            "width",
            "height",
            "componentInstance",
            "parametersAsXML",
        ],
    );
    push_opt(
        &mut attrs,
        "libraryItemName",
        element.library_item_ref.as_deref(),
    );
    push_opt(&mut attrs, "name", element.name.as_deref());
    push_opt(
        &mut attrs,
        "bitmapItemRef",
        element.bitmap_item_ref.as_deref(),
    );
    if let Some(text) = &element.text {
        // Raw width/height (decompiler export and authored
        // reads) win over the model numbers: raw carries
        // formatted values the exclusions above dropped, and
        // a raw "0" (empty static text) must stay 0 even when
        // the model width is nonzero.
        match element.raw_attrs.get("width") {
            Some(width) => attrs.push(pair("width", width)),
            None if text.width != 0.0 => {
                attrs.push(pair("width", &fmt_num(text.width)));
            }
            None => {}
        }
        match element.raw_attrs.get("height") {
            Some(height) => attrs.push(pair("height", height)),
            None if text.height != 0.0 => {
                attrs.push(pair("height", &fmt_num(text.height)));
            }
            None => {}
        }
    }
    attrs
}

fn element_has_children(element: &TimelineElement) -> bool {
    element
        .raw_attrs
        .get("componentInstance")
        .is_some_and(|v| v == "true")
        || element.matrix.is_some()
        || element.color.is_some()
        || !element.members.is_empty()
        || !element.filters.is_empty()
        || element.button_actionscript.is_some()
        || element.clip_actionscript.is_some()
        || element.shape.is_some()
        || element
            .text
            .as_ref()
            .is_some_and(|text| !text.runs.is_empty())
        || element
            .text_content
            .as_ref()
            .is_some_and(|text| !text.is_empty())
}

fn element_children_xml(element: &TimelineElement) -> Tokens {
    let mut parts: Vec<Tokens> = Vec::new();
    if let Some(matrix) = &element.matrix {
        parts.push(matrix_xml(matrix));
    }
    if let Some(color) = &element.color {
        parts.push(color_xml(color));
    }
    parts.push(crate::write_filters::filters_xml(&element.filters));
    for script in [&element.button_actionscript, &element.clip_actionscript]
        .into_iter()
        .flatten()
    {
        parts.push(container(
            "Actionscript",
            &[],
            &[cdata_element("script", script)],
        ));
    }
    if let Some(shape) = &element.shape {
        parts.extend(crate::write_interior::shape_interior_parts(shape));
    }
    if let Some(text) = &element.text {
        parts.push(crate::write_interior::text_data_xml(text));
    }
    if element.kind == ElementKind::Group {
        parts.push(container(
            "members",
            &[],
            &element.members.iter().map(element_xml).collect::<Vec<_>>(),
        ));
    }
    let mut has_bare_text = false;
    if element.text.is_none()
        && let Some(content) = &element.text_content
        && !content.is_empty()
    {
        // Bare text among element parts is mixed
        // content: the whole body stays inline so
        // no layout whitespace joins the text.
        has_bare_text = true;
        parts.push(text(content));
    }
    if element
        .raw_attrs
        .get("componentInstance")
        .is_some_and(|v| v == "true")
        && let Some(parameters) = element.raw_attrs.get("parametersAsXML")
    {
        parts.push(cdata_element("parametersAsXML", parameters));
    }
    if has_bare_text {
        concat(&parts)
    } else {
        indented_parts(&parts)
    }
}

fn element_xml(el: &TimelineElement) -> Tokens {
    let tag = element_tag(el);
    let attrs = element_open_attrs(el);
    if !element_has_children(el) {
        return empty(tag, &attrs);
    }
    element(tag, &attrs, &element_children_xml(el))
}

/// Morph hint coordinate pair in signed 24.8
/// hex form (Java `MorphShapeTween.coordinate`:
/// `#%X.%02X` of the twip value).
fn hint_coordinate(x: f64, y: f64) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "24.8 grid rounding"
    )]
    fn one(value: f64) -> String {
        let v = value.round() as i32;
        format!(
            "#{:X}.{:02X}",
            ((v >> 8) & 0xFF_FFFF) as u32,
            (v & 0xFF) as u32
        )
    }
    format!("{}, {}", one(x), one(y))
}

fn frame_xml(frame: &Frame) -> Tokens {
    let mut attrs = attrs_excluding(
        &frame.raw_attrs,
        &["index", "duration", "label", "name", "tweenType"],
    );
    attrs.push(pair("index", &frame.index.to_string()));
    attrs.push(pair("duration", &frame.duration.to_string()));
    push_opt(&mut attrs, "label", frame.label.as_deref());
    push_opt(&mut attrs, "tweenType", frame.tween_type.as_deref());
    if frame.elements.is_empty()
        && frame.script.is_none()
        && frame.motion_object.is_none()
        && frame.sound_envelope.is_empty()
    {
        return empty("DOMFrame", &attrs);
    }
    let mut parts: Vec<Tokens> = Vec::new();
    if let Some(script) = &frame.script {
        parts.push(container(
            "Actionscript",
            &[],
            &[cdata_element("script", script)],
        ));
    }
    if let Some(motion) = &frame.motion_object {
        parts.push(crate::write_motion::motion_object_xml(motion));
    }
    parts.push(crate::write_sound::sound_envelope_xml(frame));
    if frame.has_morph_hints {
        let hints: Vec<Tokens> = frame
            .morph_hints
            .iter()
            .map(|hint| {
                let mut hint_attrs: Vec<Attr> = Vec::new();
                if let Some((x, y)) = hint.start_point {
                    hint_attrs.push(pair("startPoint", &hint_coordinate(x, y)));
                }
                if let Some((x, y)) = hint.end_point {
                    hint_attrs.push(pair("endPoint", &hint_coordinate(x, y)));
                }
                hint_attrs.push(pair("key", &hint.key));
                empty("MorphHint", &hint_attrs)
            })
            .collect();
        parts.push(container("morphHintsList", &[], &hints));
    }
    if !frame.elements.is_empty() {
        parts.push(container(
            "elements",
            &[],
            &frame.elements.iter().map(element_xml).collect::<Vec<_>>(),
        ));
    }
    container("DOMFrame", &attrs, &parts)
}

fn layer_xml(layer: &Layer) -> Tokens {
    let mut attrs = attrs_excluding(&layer.raw_attrs, &["name", "layerType", "parentLayerIndex"]);
    push_opt(&mut attrs, "name", layer.name.as_deref());
    let type_attr = match &layer.layer_type {
        LayerType::Normal => None,
        LayerType::Mask => Some("mask"),
        LayerType::Masked => Some("masked"),
        LayerType::Guide => Some("guide"),
        LayerType::Folder => Some("folder"),
        LayerType::Unknown(name) => Some(name.as_str()),
    };
    push_opt(&mut attrs, "layerType", type_attr);
    if let Some(parent) = layer.parent_layer_index {
        attrs.push(pair("parentLayerIndex", &parent.to_string()));
    }
    let mut parts: Vec<Tokens> = Vec::new();
    if !layer.frames.is_empty() {
        parts.push(container(
            "frames",
            &[],
            &layer.frames.iter().map(frame_xml).collect::<Vec<_>>(),
        ));
    }
    if !layer.children.is_empty() {
        parts.push(container(
            "layers",
            &[],
            &layer.children.iter().map(layer_xml).collect::<Vec<_>>(),
        ));
    }
    container("DOMLayer", &attrs, &parts)
}

pub(crate) fn timeline_xml(timeline: &Timeline) -> Tokens {
    let mut attrs = attrs_of(&timeline.raw_attrs);
    push_opt(&mut attrs, "name", timeline.name.as_deref());
    let mut parts: Vec<Tokens> = Vec::new();
    if !timeline.layers.is_empty() {
        parts.push(container(
            "layers",
            &[],
            &timeline.layers.iter().map(layer_xml).collect::<Vec<_>>(),
        ));
    }
    container("DOMTimeline", &attrs, &parts)
}

pub use crate::write_document::{
    document_to_xml, symbol_to_xml, write_package_dir, write_package_dir_with_files,
    write_package_dir_with_files_and_jobs, write_package_dir_with_jobs,
};
