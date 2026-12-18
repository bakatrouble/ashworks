// SPDX-License-Identifier: LGPL-3.0-or-later
//! Document/symbol/package emission: the
//! `DOMDocument.xml`, `LIBRARY/*.xml` and
//! loose-folder writers over the shared model
//! (element/frame emission lives in `write`).
//! Emission is genco-xml tokens (see
//! `write_tokens`).

use std::path::Path;

use genco_xml::Tokens;

use crate::error::XflError;
use crate::model::{DomDocument, MediaKind, SymbolItem, SymbolType};
use crate::write::{fmt_num, timeline_xml};
use crate::write_tokens::{
    attrs_excluding, attrs_of, concat, container, element, empty, pair, push_opt, raw, render,
};

const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

fn folder_xml(folder: &crate::model::LibraryFolder) -> Tokens {
    let mut attrs = attrs_excluding(&folder.raw_attrs, &["name"]);
    push_opt(&mut attrs, "name", folder.name.as_deref());
    if folder.children.is_empty() {
        return empty("DOMFolderItem", &attrs);
    }
    let children: Vec<Tokens> = folder.children.iter().map(folder_xml).collect();
    element("DOMFolderItem", &attrs, &concat(&children))
}

fn media_xml(document: &DomDocument) -> Tokens {
    if document.media.is_empty() {
        return Tokens::new();
    }
    let items: Vec<Tokens> = document
        .media
        .iter()
        .map(|item| {
            let tag = match &item.kind {
                MediaKind::Bitmap => "DOMBitmapItem",
                MediaKind::Sound => "DOMSoundItem",
                MediaKind::Unknown(name) => name.as_str(),
            };
            let mut attrs = attrs_excluding(
                &item.raw_attrs,
                &[
                    "name",
                    "href",
                    "compressionType",
                    "quality",
                    "originalCompressionType",
                ],
            );
            push_opt(&mut attrs, "name", item.name.as_deref());
            push_opt(&mut attrs, "href", item.href.as_deref());
            push_opt(
                &mut attrs,
                "compressionType",
                item.compression_type.as_deref(),
            );
            if let Some(quality) = item.quality {
                attrs.push(pair("quality", &fmt_num(quality)));
            }
            empty(tag, &attrs)
        })
        .collect();
    container("media", &[], &items)
}

fn fonts_xml(document: &DomDocument) -> Tokens {
    if document.fonts.is_empty() {
        return Tokens::new();
    }
    let fonts: Vec<Tokens> = document
        .fonts
        .iter()
        .map(|font| {
            let mut attrs = attrs_excluding(&font.raw_attrs, &["name"]);
            push_opt(&mut attrs, "name", font.name.as_deref());
            empty("DOMFontItem", &attrs)
        })
        .collect();
    container("fonts", &[], &fonts)
}

/// Serializes a document to `DOMDocument.xml`
/// text.
#[must_use]
pub fn document_to_xml(document: &DomDocument) -> String {
    let mut attrs = attrs_of(&document.raw_attrs);
    attrs.push(pair("width", &fmt_num(document.stage.width)));
    attrs.push(pair("height", &fmt_num(document.stage.height)));
    attrs.push(pair("backgroundColor", &document.stage.background_color));
    attrs.push(pair("frameRate", &fmt_num(document.stage.frame_rate)));
    let timelines: Vec<Tokens> = document.timelines.iter().map(timeline_xml).collect();
    let mut parts: Vec<Tokens> = vec![container("timelines", &[], &timelines)];
    if !document.folders.is_empty() {
        let folders: Vec<Tokens> = document.folders.iter().map(folder_xml).collect();
        parts.push(container("folders", &[], &folders));
    }
    if !document.symbol_includes.is_empty() {
        let includes: Vec<Tokens> = document
            .symbol_includes
            .iter()
            .map(|href| empty("Include", &[pair("href", href)]))
            .collect();
        parts.push(container("symbols", &[], &includes));
    }
    parts.push(media_xml(document));
    parts.push(fonts_xml(document));
    let mut tokens = raw(XML_DECL.to_string());
    tokens.append(element("DOMDocument", &attrs, &concat(&parts)));
    let mut out = render(&tokens);
    out.push('\n');
    out
}

/// Serializes a symbol to `DOMSymbolItem` XML
/// text.
#[must_use]
pub fn symbol_to_xml(symbol: &SymbolItem) -> String {
    let mut attrs = attrs_excluding(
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
            attrs.push(pair(name, value));
        }
    }
    push_opt(&mut attrs, "name", symbol.name.as_deref());
    if let Some((left, right, top, bottom)) = symbol.scale_grid_corners {
        attrs.push(pair("scaleGridLeft", &fmt_num(left)));
        attrs.push(pair("scaleGridRight", &fmt_num(right)));
        attrs.push(pair("scaleGridTop", &fmt_num(top)));
        attrs.push(pair("scaleGridBottom", &fmt_num(bottom)));
    }
    let type_attr = match &symbol.symbol_type {
        SymbolType::Graphic => "graphic",
        SymbolType::Button => "button",
        SymbolType::MovieClip => "movie clip",
        SymbolType::Component => "component",
        SymbolType::Unknown(name) => name.as_str(),
    };
    attrs.push(pair("symbolType", type_attr));
    let has_payload = symbol.parameters_xml.is_some()
        || symbol.class_properties_xml.is_some()
        || symbol.custom_icon.is_some()
        || !symbol.component_params.is_empty();
    let body_tokens = if symbol.timeline.is_none() && !has_payload {
        empty("DOMSymbolItem", &attrs)
    } else {
        let mut parts: Vec<Tokens> = Vec::new();
        if let Some(timeline) = &symbol.timeline {
            // Symbol timelines nest as
            // `<timeline><DOMTimeline>` (Java
            // XFLConverter.java:2022-2024, Flash XFL).
            parts.push(container("timeline", &[], &[timeline_xml(timeline)]));
        }
        if let Some(parameters_xml) = &symbol.parameters_xml {
            parts.push(crate::write_tokens::cdata_element(
                "parametersAsXML",
                parameters_xml,
            ));
        }
        if let Some(class_properties_xml) = &symbol.class_properties_xml {
            parts.push(crate::write_tokens::cdata_element(
                "classProperties",
                class_properties_xml,
            ));
        }
        if let Some(custom_icon) = &symbol.custom_icon {
            parts.push(container(
                "customIcon",
                &[],
                &[empty("CustomIcon", &attrs_of(custom_icon))],
            ));
        }
        element("DOMSymbolItem", &attrs, &concat(&parts))
    };
    let mut tokens = raw(XML_DECL.to_string());
    tokens.append(body_tokens);
    let mut out = render(&tokens);
    out.push('\n');
    out
}

/// Writes a loose XFL package folder:
/// `DOMDocument.xml` plus `LIBRARY/<href>.xml`
/// per symbol, rendering symbols on a
/// default-sized bounded pool (see
/// [`write_package_dir_with_jobs`]).
///
/// # Errors
/// I/O failures while creating directories or
/// writing files.
pub fn write_package_dir(
    root: &Path,
    document: &DomDocument,
    symbols: &[(String, SymbolItem)],
) -> Result<(), XflError> {
    write_package_dir_with_files_and_jobs(root, document, symbols, &[], 0)
}

/// Like [`write_package_dir`], with a worker
/// cap for symbol rendering: `jobs == 0` uses
/// the default (available parallelism),
/// `jobs == 1` declines parallelism and renders
/// serially (the choice for callers already
/// inside an outer worker pool), and
/// `jobs > 1` caps the pool.
///
/// Rendering runs concurrently in chunks and
/// collects index-ordered; writes then replay
/// serially in symbol order, so the file tree
/// (duplicate hrefs last-wins), the first I/O
/// error in symbol order, and the partial tree
/// left behind on error all match the serial
/// loop exactly at every thread count.
///
/// # Errors
/// I/O failures while creating directories or
/// writing files.
pub fn write_package_dir_with_jobs(
    root: &Path,
    document: &DomDocument,
    symbols: &[(String, SymbolItem)],
    jobs: usize,
) -> Result<(), XflError> {
    write_package_dir_with_files_and_jobs(root, document, symbols, &[], jobs)
}

/// Like [`write_package_dir`], plus extra
/// package-relative binary files (media
/// payloads under `bin/`, sound files, …) as
/// FFDec writes them into the `files` map
/// (`XFLConverter.convertSWF` files/datfiles),
/// rendering symbols on a default-sized
/// bounded pool (see
/// [`write_package_dir_with_files_and_jobs`]).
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
    write_package_dir_with_files_and_jobs(root, document, symbols, extra_files, 0)
}

/// [`write_package_dir_with_files`] with a
/// worker cap for symbol rendering (`jobs`
/// semantics as in [`write_package_dir_with_jobs`]).
/// Extra files are already materialized bytes,
/// so they keep the serial write loop; only the
/// CPU-bound XML rendering parallelizes.
///
/// # Errors
/// I/O failures while creating directories or
/// writing files.
pub fn write_package_dir_with_files_and_jobs(
    root: &Path,
    document: &DomDocument,
    symbols: &[(String, SymbolItem)],
    extra_files: &[(String, Vec<u8>)],
    jobs: usize,
) -> Result<(), XflError> {
    std::fs::create_dir_all(root)?;
    std::fs::write(root.join("DOMDocument.xml"), document_to_xml(document))?;
    // Chunked: render a chunk concurrently
    // (index-ordered), then replay its writes
    // serially. Chunking bounds the rendered
    // strings held at once, and the serial
    // replay preserves duplicate-last-wins,
    // first-error-in-symbol-order, and the
    // partial tree on error — rendering is
    // infallible, so pre-rendering a chunk
    // changes nothing observable.
    for chunk in symbols.chunks(RENDER_CHUNK) {
        let rendered: Vec<String> = match crate::par_pool::pool_for(jobs, chunk.len()) {
            Some(pool) => {
                use rayon::prelude::*;
                pool.install(|| {
                    chunk
                        .par_iter()
                        .map(|(_, symbol)| symbol_to_xml(symbol))
                        .collect()
                })
            }
            // FLEX-253: sequential render on one spawned worker.
            None => crate::par_pool::run_on_worker(|| {
                chunk
                    .iter()
                    .map(|(_, symbol)| symbol_to_xml(symbol))
                    .collect()
            }),
        };
        for ((href, _), xml) in chunk.iter().zip(&rendered) {
            let rel = format!("LIBRARY/{href}.xml");
            let target = root.join(&rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(target, xml)?;
        }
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

/// Symbols rendered per chunk on the write
/// path (bounds held rendered strings; see
/// [`write_package_dir_with_files_and_jobs`]).
const RENDER_CHUNK: usize = 64;
