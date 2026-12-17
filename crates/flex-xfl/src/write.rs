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
use std::path::Path;

use crate::error::XflError;
use crate::model::{
    DomDocument, ElementKind, Frame, InstanceColor, Layer, LayerType, Matrix2d, MediaKind,
    RawAttrs, SymbolItem, SymbolType, Timeline, TimelineElement,
};

fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn fmt_num(value: f64) -> String {
    // Rust Display prints integers without a
    // trailing `.0`, matching authored XFL.
    format!("{value}")
}

fn write_attrs(out: &mut String, attrs: &RawAttrs) {
    for (name, value) in attrs {
        let _ = write!(out, " {name}=\"{}\"", escape_attr(value));
    }
}

fn attr_if(out: &mut String, present: bool, render: impl FnOnce(&mut String)) {
    if present {
        render(out);
    }
}

fn matrix_xml(matrix: &Matrix2d) -> String {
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

fn element_xml(element: &TimelineElement, out: &mut String) {
    let tag = match &element.kind {
        ElementKind::Shape => "DOMShape",
        ElementKind::Group => "DOMGroup",
        ElementKind::SymbolInstance => "DOMSymbolInstance",
        ElementKind::BitmapInstance => "DOMBitmapInstance",
        ElementKind::Text => "DOMText",
        ElementKind::Primitive => "DOMRectangleObject",
        ElementKind::Unknown(name) => name.as_str(),
    };
    let _ = write!(out, "<{tag}");
    write_attrs(out, &element.raw_attrs);
    if let Some(reference) = &element.library_item_ref {
        let _ = write!(out, " libraryItemName=\"{}\"", escape_attr(reference));
    }
    if let Some(name) = &element.name {
        let _ = write!(out, " name=\"{}\"", escape_attr(name));
    }
    if let Some(bitmap_ref) = &element.bitmap_item_ref {
        let _ = write!(out, " bitmapItemRef=\"{}\"", escape_attr(bitmap_ref));
    }
    let has_matrix_or_color =
        element.matrix.is_some() || element.color.is_some() || !element.members.is_empty();
    let has_text = element.text_content.as_ref().is_some_and(|t| !t.is_empty());
    if !has_matrix_or_color && !has_text {
        out.push_str("/>");
        return;
    }
    out.push('>');
    if let Some(matrix) = &element.matrix {
        out.push_str(&matrix_xml(matrix));
    }
    if let Some(color) = &element.color {
        out.push_str(&color_xml(color));
    }
    if element.kind == ElementKind::Group {
        out.push_str("<members>");
        for member in &element.members {
            element_xml(member, out);
        }
        out.push_str("</members>");
    }
    if let Some(text) = &element.text_content
        && !text.is_empty()
    {
        out.push_str(&escape_text(text));
    }
    let _ = write!(out, "</{tag}>");
}

fn frame_xml(frame: &Frame, out: &mut String) {
    out.push_str("<DOMFrame");
    write_attrs(out, &frame.raw_attrs);
    let _ = write!(
        out,
        " index=\"{}\" duration=\"{}\"",
        frame.index, frame.duration
    );
    if let Some(label) = &frame.label {
        let _ = write!(out, " label=\"{}\"", escape_attr(label));
    }
    if frame.elements.is_empty() && frame.script.is_none() {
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
    write_attrs(out, &layer.raw_attrs);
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

fn timeline_xml(timeline: &Timeline, out: &mut String) {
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

/// Serializes a document to `DOMDocument.xml`
/// text.
#[must_use]
pub fn document_to_xml(document: &DomDocument) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DOMDocument");
    write_attrs(&mut out, &document.raw_attrs);
    let _ = write!(
        out,
        " width=\"{}\" height=\"{}\" backgroundColor=\"{}\" frameRate=\"{}\"",
        fmt_num(document.stage.width),
        fmt_num(document.stage.height),
        escape_attr(&document.stage.background_color),
        fmt_num(document.stage.frame_rate)
    );
    out.push('>');
    out.push_str("<timelines>");
    for timeline in &document.timelines {
        timeline_xml(timeline, &mut out);
    }
    out.push_str("</timelines>");
    if !document.symbol_includes.is_empty() {
        out.push_str("<symbols>");
        for href in &document.symbol_includes {
            let _ = write!(out, "<Include href=\"{}\"/>", escape_attr(href));
        }
        out.push_str("</symbols>");
    }
    if !document.media.is_empty() {
        out.push_str("<media>");
        for item in &document.media {
            let tag = match &item.kind {
                MediaKind::Bitmap => "DOMBitmapItem",
                MediaKind::Sound => "DOMSoundItem",
                MediaKind::Unknown(name) => name.as_str(),
            };
            let _ = write!(out, "<{tag}");
            write_attrs(&mut out, &item.raw_attrs);
            if let Some(name) = &item.name {
                let _ = write!(out, " name=\"{}\"", escape_attr(name));
            }
            if let Some(href) = &item.href {
                let _ = write!(out, " href=\"{}\"", escape_attr(href));
            }
            if let Some(compression) = &item.compression_type {
                let _ = write!(out, " compressionType=\"{}\"", escape_attr(compression));
            }
            if let Some(quality) = item.quality {
                let _ = write!(out, " quality=\"{}\"", fmt_num(quality));
            }
            out.push_str("/>");
        }
        out.push_str("</media>");
    }
    if !document.fonts.is_empty() {
        out.push_str("<fonts>");
        for font in &document.fonts {
            out.push_str("<DOMFontItem");
            write_attrs(&mut out, &font.raw_attrs);
            if let Some(name) = &font.name {
                let _ = write!(out, " name=\"{}\"", escape_attr(name));
            }
            out.push_str("/>");
        }
        out.push_str("</fonts>");
    }
    out.push_str("</DOMDocument>\n");
    out
}

/// Serializes a symbol to `DOMSymbolItem` XML
/// text.
#[must_use]
pub fn symbol_to_xml(symbol: &SymbolItem) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DOMSymbolItem");
    write_attrs(&mut out, &symbol.raw_attrs);
    if let Some(name) = &symbol.name {
        let _ = write!(out, " name=\"{}\"", escape_attr(name));
    }
    let type_attr = match &symbol.symbol_type {
        SymbolType::Graphic => "graphic",
        SymbolType::Button => "button",
        SymbolType::MovieClip => "movie clip",
        SymbolType::Component => "component",
        SymbolType::Unknown(name) => name.as_str(),
    };
    let _ = write!(out, " symbolType=\"{}\"", escape_attr(type_attr));
    attr_if(&mut out, symbol.timeline.is_some(), |o| o.push('>'));
    if let Some(timeline) = &symbol.timeline {
        timeline_xml(timeline, &mut out);
        out.push_str("</DOMSymbolItem>\n");
    } else {
        out.push_str("/>\n");
    }
    out
}

/// Writes a loose XFL package folder:
/// `DOMDocument.xml` plus `LIBRARY/<href>.xml`
/// per symbol.
pub fn write_package_dir(
    root: &Path,
    document: &DomDocument,
    symbols: &[(String, SymbolItem)],
) -> Result<(), XflError> {
    std::fs::create_dir_all(root)?;
    std::fs::write(root.join("DOMDocument.xml"), document_to_xml(document))?;
    for (href, symbol) in symbols {
        let rel = format!("LIBRARY/{href}.xml");
        let target = root.join(&rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(target, symbol_to_xml(symbol))?;
    }
    Ok(())
}
