// SPDX-License-Identifier: LGPL-3.0-or-later
//! XFL package writing: serialize the model
//! (`DomDocument`/`SymbolItem`) back to
//! `DOMDocument.xml` / `LIBRARY/*.xml` XML
//! and loose package folders. Counterpart of
//! the phase-0 reader; emitted subset covers
//! documents/timelines/layers/frames and
//! symbol-instance/bitmap/text elements
//! (unknown kinds round-trip by local name).

use std::fmt::Write as _;

use crate::model::{
    ElementKind, Frame, InstanceColor, Layer, LayerType, Matrix2d, RawAttrs, Timeline,
    TimelineElement,
};

/// XML 1.0 valid character (Java
/// `Helper.containsInvalidXMLCharacter` sister
/// check; invalid characters are removed by the
/// escapers like `XFLXmlWriter.escapeAttribute`).
fn is_valid_xml_char(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

pub(crate) fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            _ if is_valid_xml_char(ch) => out.push(ch),
            _ => {}
        }
    }
    out
}

pub(crate) fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ if is_valid_xml_char(ch) => out.push(ch),
            _ => {}
        }
    }
    out
}

pub(crate) fn fmt_num(value: f64) -> String {
    // Rust Display prints integers without a
    // trailing `.0`, matching authored XFL.
    format!("{value}")
}

pub(crate) fn write_attrs(out: &mut String, attrs: &RawAttrs) {
    write_attrs_excluding(out, attrs, &[]);
}

/// Like [`write_attrs`] but skips keys in
/// `exclude` (typed fields written separately,
/// so parsed raw maps do not duplicate them).
pub(crate) fn write_attrs_excluding(out: &mut String, attrs: &RawAttrs, exclude: &[&str]) {
    for (name, value) in attrs {
        if !exclude.contains(&name.as_str()) {
            let _ = write!(out, " {name}=\"{}\"", escape_attr(value));
        }
    }
}

pub(crate) fn matrix_xml(matrix: &Matrix2d) -> String {
    format!(
        "<matrix><Matrix a=\"{}\" b=\"{}\" c=\"{}\" d=\"{}\" tx=\"{}\" ty=\"{}\"/></matrix>",
        fmt_num(matrix.a),
        fmt_num(matrix.b),
        fmt_num(matrix.c),
        fmt_num(matrix.d),
        fmt_num(matrix.tx),
        fmt_num(matrix.ty)
    )
}

fn color_xml(color: &InstanceColor) -> String {
    let mut attrs = String::new();
    let mut push = |name: &str, value: &Option<f64>| {
        if let Some(v) = value {
            let _ = write!(attrs, " {name}=\"{}\"", fmt_num(*v));
        }
    };
    push("redMultiplier", &color.red_multiplier);
    push("greenMultiplier", &color.green_multiplier);
    push("blueMultiplier", &color.blue_multiplier);
    push("alphaMultiplier", &color.alpha_multiplier);
    push("redOffset", &color.red_offset);
    push("greenOffset", &color.green_offset);
    push("blueOffset", &color.blue_offset);
    push("alphaOffset", &color.alpha_offset);
    format!("<color><Color{attrs}/></color>")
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

fn element_open_attrs(element: &TimelineElement, out: &mut String) {
    write_attrs_excluding(
        out,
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
    if let Some(reference) = &element.library_item_ref {
        let _ = write!(out, " libraryItemName=\"{}\"", escape_attr(reference));
    }
    if let Some(name) = &element.name {
        let _ = write!(out, " name=\"{}\"", escape_attr(name));
    }
    if let Some(bitmap_ref) = &element.bitmap_item_ref {
        let _ = write!(out, " bitmapItemRef=\"{}\"", escape_attr(bitmap_ref));
    }
    if let Some(text) = &element.text {
        if text.width != 0.0 && !element.raw_attrs.contains_key("width") {
            let _ = write!(out, " width=\"{}\"", fmt_num(text.width));
        }
        if text.height != 0.0 && !element.raw_attrs.contains_key("height") {
            let _ = write!(out, " height=\"{}\"", fmt_num(text.height));
        }
    }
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

fn element_children_xml(element: &TimelineElement, out: &mut String) {
    if let Some(matrix) = &element.matrix {
        out.push_str(&matrix_xml(matrix));
    }
    if let Some(color) = &element.color {
        out.push_str(&color_xml(color));
    }
    crate::write_filters::filters_xml(&element.filters, out);
    for script in [&element.button_actionscript, &element.clip_actionscript]
        .into_iter()
        .flatten()
    {
        let safe = script.replace("]]>", "]]]]><![CDATA[>");
        let _ = write!(
            out,
            "<Actionscript><script><![CDATA[{safe}]]></script></Actionscript>"
        );
    }
    if let Some(shape) = &element.shape {
        crate::write_interior::shape_interior_xml(shape, out);
    }
    if let Some(text) = &element.text {
        crate::write_interior::text_data_xml(text, out);
    }
    if element.kind == ElementKind::Group {
        out.push_str("<members>");
        for member in &element.members {
            element_xml(member, out);
        }
        out.push_str("</members>");
    }
    if element.text.is_none()
        && let Some(text) = &document_text_content(element)
        && !text.is_empty()
    {
        out.push_str(&escape_text(text));
    }
    if element
        .raw_attrs
        .get("componentInstance")
        .is_some_and(|v| v == "true")
        && let Some(parameters) = element.raw_attrs.get("parametersAsXML")
    {
        let safe = parameters.replace("]]>", "]]]]><![CDATA[>");
        let _ = write!(out, "<parametersAsXML><![CDATA[{safe}]]></parametersAsXML>");
    }
}

fn document_text_content(element: &TimelineElement) -> Option<&String> {
    element.text_content.as_ref()
}

fn element_xml(element: &TimelineElement, out: &mut String) {
    let tag = element_tag(element);
    let _ = write!(out, "<{tag}");
    element_open_attrs(element, out);
    if !element_has_children(element) {
        out.push_str("/>");
        return;
    }
    out.push('>');
    element_children_xml(element, out);
    let _ = write!(out, "</{tag}>");
}

/// Morph hint coordinate pair in signed 24.8
/// hex form (Java `MorphShapeTween.coordinate`:
/// `#%X.%02X` of the twip value).
fn hint_coordinate(x: f64, y: f64) -> String {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "twip coordinates rounded to the signed 24.8 grid"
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

fn frame_xml(frame: &Frame, out: &mut String) {
    out.push_str("<DOMFrame");
    write_attrs_excluding(
        out,
        &frame.raw_attrs,
        &["index", "duration", "label", "name", "tweenType"],
    );
    let _ = write!(
        out,
        " index=\"{}\" duration=\"{}\"",
        frame.index, frame.duration
    );
    if let Some(label) = &frame.label {
        let _ = write!(out, " label=\"{}\"", escape_attr(label));
    }
    if let Some(tween_type) = &frame.tween_type {
        let _ = write!(out, " tweenType=\"{}\"", escape_attr(tween_type));
    }
    if frame.elements.is_empty() && frame.script.is_none() && frame.motion_object.is_none() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    if let Some(script) = &frame.script {
        let safe = script.replace("]]>", "]]]]><![CDATA[>");
        let _ = write!(
            out,
            "<Actionscript><script><![CDATA[{safe}]]></script></Actionscript>"
        );
    }
    if let Some(motion) = &frame.motion_object {
        crate::write_motion::motion_object_xml(motion, out);
    }
    if frame.has_morph_hints {
        out.push_str("<morphHintsList>");
        for hint in &frame.morph_hints {
            out.push_str("<MorphHint");
            if let Some((x, y)) = hint.start_point {
                let _ = write!(
                    out,
                    " startPoint=\"{}\"",
                    escape_attr(&hint_coordinate(x, y))
                );
            }
            if let Some((x, y)) = hint.end_point {
                let _ = write!(out, " endPoint=\"{}\"", escape_attr(&hint_coordinate(x, y)));
            }
            let _ = write!(out, " key=\"{}\"/>", escape_attr(&hint.key));
        }
        out.push_str("</morphHintsList>");
    }
    if !frame.elements.is_empty() {
        out.push_str("<elements>");
        for element in &frame.elements {
            element_xml(element, out);
        }
        out.push_str("</elements>");
    }
    out.push_str("</DOMFrame>");
}

fn layer_xml(layer: &Layer, out: &mut String) {
    out.push_str("<DOMLayer");
    write_attrs_excluding(
        out,
        &layer.raw_attrs,
        &["name", "layerType", "parentLayerIndex"],
    );
    if let Some(name) = &layer.name {
        let _ = write!(out, " name=\"{}\"", escape_attr(name));
    }
    let type_attr = match &layer.layer_type {
        LayerType::Normal => None,
        LayerType::Mask => Some("mask"),
        LayerType::Masked => Some("masked"),
        LayerType::Guide => Some("guide"),
        LayerType::Folder => Some("folder"),
        LayerType::Unknown(name) => Some(name.as_str()),
    };
    if let Some(kind) = type_attr {
        let _ = write!(out, " layerType=\"{}\"", escape_attr(kind));
    }
    if let Some(parent) = layer.parent_layer_index {
        let _ = write!(out, " parentLayerIndex=\"{parent}\"");
    }
    out.push('>');
    if !layer.frames.is_empty() {
        out.push_str("<frames>");
        for frame in &layer.frames {
            frame_xml(frame, out);
        }
        out.push_str("</frames>");
    }
    if !layer.children.is_empty() {
        out.push_str("<layers>");
        for child in &layer.children {
            layer_xml(child, out);
        }
        out.push_str("</layers>");
    }
    out.push_str("</DOMLayer>");
}

pub(crate) fn timeline_xml(timeline: &Timeline, out: &mut String) {
    out.push_str("<DOMTimeline");
    write_attrs(out, &timeline.raw_attrs);
    if let Some(name) = &timeline.name {
        let _ = write!(out, " name=\"{}\"", escape_attr(name));
    }
    out.push('>');
    if !timeline.layers.is_empty() {
        out.push_str("<layers>");
        for layer in &timeline.layers {
            layer_xml(layer, out);
        }
        out.push_str("</layers>");
    }
    out.push_str("</DOMTimeline>");
}

pub use crate::write_document::{
    document_to_xml, symbol_to_xml, write_package_dir, write_package_dir_with_files,
};
