// SPDX-License-Identifier: LGPL-3.0-or-later
//! Document/symbol/package emission: the
//! `DOMDocument.xml`, `LIBRARY/*.xml` and
//! loose-folder writers over the shared model
//! (element/frame emission lives in `write`).

use std::fmt::Write as _;
use std::path::Path;

use crate::error::XflError;
use crate::model::{DomDocument, MediaKind, SymbolItem, SymbolType};
use crate::write::{escape_attr, fmt_num, timeline_xml, write_attrs, write_attrs_excluding};

fn folder_xml(folder: &crate::model::LibraryFolder, out: &mut String) {
    out.push_str("<DOMFolderItem");
    write_attrs_excluding(out, &folder.raw_attrs, &["name"]);
    if let Some(name) = &folder.name {
        let _ = write!(out, " name=\"{}\"", escape_attr(name));
    }
    if folder.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for child in &folder.children {
        folder_xml(child, out);
    }
    out.push_str("</DOMFolderItem>");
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
    if !document.folders.is_empty() {
        out.push_str("<folders>");
        for folder in &document.folders {
            folder_xml(folder, &mut out);
        }
        out.push_str("</folders>");
    }
    if !document.symbol_includes.is_empty() {
        out.push_str("<symbols>");
        for href in &document.symbol_includes {
            let _ = write!(out, "<Include href=\"{}\"/>", escape_attr(href));
        }
        out.push_str("</symbols>");
    }
    media_xml(document, &mut out);
    fonts_xml(document, &mut out);
    out.push_str("</DOMDocument>\n");
    out
}

/// Serializes a symbol to `DOMSymbolItem` XML
/// text.
#[must_use]
pub fn symbol_to_xml(symbol: &SymbolItem) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DOMSymbolItem");
    write_attrs_excluding(
        &mut out,
        &symbol.raw_attrs,
        &[
            "name",
            "symbolType",
            "scaleGridLeft",
            "scaleGridRight",
            "scaleGridTop",
            "scaleGridBottom",
        ],
    );
    for (name, value) in &symbol.linkage_attrs {
        if !symbol.raw_attrs.contains_key(name) {
            let _ = write!(out, " {name}=\"{}\"", escape_attr(value));
        }
    }
    if let Some(name) = &symbol.name {
        let _ = write!(out, " name=\"{}\"", escape_attr(name));
    }
    if let Some((left, right, top, bottom)) = symbol.scale_grid_corners {
        let _ = write!(
            out,
            " scaleGridLeft=\"{}\" scaleGridRight=\"{}\" scaleGridTop=\"{}\" scaleGridBottom=\"{}\"",
            fmt_num(left),
            fmt_num(right),
            fmt_num(top),
            fmt_num(bottom)
        );
    }
    let type_attr = match &symbol.symbol_type {
        SymbolType::Graphic => "graphic",
        SymbolType::Button => "button",
        SymbolType::MovieClip => "movie clip",
        SymbolType::Component => "component",
        SymbolType::Unknown(name) => name.as_str(),
    };
    let _ = write!(out, " symbolType=\"{}\"", escape_attr(type_attr));
    let has_payload = symbol.parameters_xml.is_some()
        || symbol.class_properties_xml.is_some()
        || symbol.custom_icon.is_some()
        || !symbol.component_params.is_empty();
    if symbol.timeline.is_some() || has_payload {
        out.push('>');
    }
    if let Some(timeline) = &symbol.timeline {
        // Symbol timelines nest as
        // `<timeline><DOMTimeline>` (Java
        // XFLConverter.java:2022-2024, Flash XFL).
        out.push_str("<timeline>");
        timeline_xml(timeline, &mut out);
        out.push_str("</timeline>");
    }
    if let Some(parameters_xml) = &symbol.parameters_xml {
        let safe = parameters_xml.replace("]]>", "]]]]><![CDATA[>");
        let _ = write!(out, "<parametersAsXML><![CDATA[{safe}]]></parametersAsXML>");
    }
    if let Some(class_properties_xml) = &symbol.class_properties_xml {
        let safe = class_properties_xml.replace("]]>", "]]]]><![CDATA[>");
        let _ = write!(out, "<classProperties><![CDATA[{safe}]]></classProperties>");
    }
    if let Some(custom_icon) = &symbol.custom_icon {
        out.push_str("<customIcon><CustomIcon");
        write_attrs(&mut out, custom_icon);
        out.push_str("/></customIcon>");
    }
    if symbol.timeline.is_some() || has_payload {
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
    write_package_dir_with_files(root, document, symbols, &[])
}

/// Like [`write_package_dir`], plus extra
/// package-relative binary files (media
/// payloads under `bin/`, sound files, …) as
/// FFDec writes them into the `files` map
/// (`XFLConverter.convertSWF` files/datfiles).
///
/// # Errors
/// I/O failures while creating directories or
/// writing files.
pub fn write_package_dir_with_files(
    root: &Path,
    document: &DomDocument,
    symbols: &[(String, SymbolItem)],
    extra_files: &[(String, Vec<u8>)],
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
    for (rel, bytes) in extra_files {
        let target = root.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(target, bytes)?;
    }
    Ok(())
}

fn media_xml(document: &DomDocument, out: &mut String) {
    if document.media.is_empty() {
        return;
    }
    out.push_str("<media>");
    for item in &document.media {
        let tag = match &item.kind {
            MediaKind::Bitmap => "DOMBitmapItem",
            MediaKind::Sound => "DOMSoundItem",
            MediaKind::Unknown(name) => name.as_str(),
        };
        let _ = write!(out, "<{tag}");
        write_attrs_excluding(
            out,
            &item.raw_attrs,
            &[
                "name",
                "href",
                "compressionType",
                "quality",
                "originalCompressionType",
            ],
        );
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

fn fonts_xml(document: &DomDocument, out: &mut String) {
    if document.fonts.is_empty() {
        return;
    }
    out.push_str("<fonts>");
    for font in &document.fonts {
        out.push_str("<DOMFontItem");
        write_attrs_excluding(out, &font.raw_attrs, &["name"]);
        if let Some(name) = &font.name {
            let _ = write!(out, " name=\"{}\"", escape_attr(name));
        }
        out.push_str("/>");
    }
    out.push_str("</fonts>");
}
