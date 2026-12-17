//! `DOMDocument.xml` / `DOMSymbolItem` parsing (schema surface:
//! Adobe XFL as exported by Animate; namespace-agnostic local-name
//! matching, see `timeline` module).

use crate::error::XflError;
use crate::model::{
    DomDocument, FontItem, LibraryFolder, MAX_PARSE_NESTING_DEPTH, MediaItem, MediaKind, RawAttrs,
    Stage, SymbolItem, SymbolType,
};
use crate::timeline::{attr, child, children_named, local, parse_timeline, raw_attrs};
use roxmltree::Node;

fn parse_xml<'a>(text: &'a str, entry: &'a str) -> Result<roxmltree::Document<'a>, XflError> {
    roxmltree::Document::parse(text).map_err(|e| XflError::Xml {
        entry: entry.to_string(),
        message: e.to_string(),
    })
}

/// Typed 9-slice corners (left, right, top, bottom) in
/// px from the four `scaleGrid*` symbol attrs (JPEXS
/// schema `DOMSymbolItemType`); partial or non-numeric
/// authored forms stay `None` here (raw attrs preserved,
/// lowering gates).
fn scale_grid_corners(node: Node) -> Option<(f64, f64, f64, f64)> {
    let get = |name: &str| {
        attr(node, name)?
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    };
    Some((
        get("scaleGridLeft")?,
        get("scaleGridRight")?,
        get("scaleGridTop")?,
        get("scaleGridBottom")?,
    ))
}

fn root_element<'a>(
    doc: &'a roxmltree::Document<'a>,
    expected: &str,
    entry: &str,
) -> Result<Node<'a, 'a>, XflError> {
    let root = doc.root();
    let found = root
        .children()
        .find(Node::is_element)
        .ok_or_else(|| XflError::Parse(format!("{entry}: no root element")))?;
    if local(found) != expected {
        return Err(XflError::Parse(format!(
            "{entry}: expected root <{expected}>, found <{}>",
            local(found)
        )));
    }
    Ok(found)
}

fn parse_f64(value: Option<&str>) -> Option<f64> {
    value.and_then(|v| v.trim().parse().ok())
}

fn parse_stage(node: Node) -> Stage {
    let mut stage = Stage {
        raw_attrs: raw_attrs(node),
        ..Stage::default()
    };
    if let Some(width) = parse_f64(attr(node, "width")) {
        stage.width = width;
    }
    if let Some(height) = parse_f64(attr(node, "height")) {
        stage.height = height;
    }
    if let Some(background) = attr(node, "backgroundColor") {
        stage.background_color = background.to_string();
    }
    if let Some(frame_rate) = parse_f64(attr(node, "frameRate")) {
        stage.frame_rate = frame_rate;
    }
    stage
}

fn parse_folder(node: Node, depth: usize) -> Result<LibraryFolder, XflError> {
    if depth > MAX_PARSE_NESTING_DEPTH {
        return Err(XflError::Parse(format!(
            "folder nesting exceeds maximum depth {MAX_PARSE_NESTING_DEPTH}"
        )));
    }
    // Exports nest folders as `DOMFolderItem` (older files: `DOMFolder`).
    Ok(LibraryFolder {
        name: attr(node, "name").map(str::to_string),
        children: node
            .children()
            .filter(|child| {
                child.is_element() && matches!(local(*child), "DOMFolder" | "DOMFolderItem")
            })
            .map(|child| parse_folder(child, depth + 1))
            .collect::<Result<_, _>>()?,
        raw_attrs: raw_attrs(node),
    })
}

fn parse_media_item(node: Node) -> MediaItem {
    let kind = match local(node) {
        "DOMBitmapItem" => MediaKind::Bitmap,
        "DOMSoundItem" => MediaKind::Sound,
        other => MediaKind::Unknown(other.to_string()),
    };
    MediaItem {
        kind,
        name: attr(node, "name").map(str::to_string),
        href: attr(node, "href").map(str::to_string),
        compression_type: attr(node, "compressionType")
            .or_else(|| attr(node, "originalCompressionType"))
            .map(str::to_string),
        quality: parse_f64(attr(node, "quality")),
        raw_attrs: raw_attrs(node),
    }
}

fn parse_font_item(node: Node) -> FontItem {
    FontItem {
        name: attr(node, "name").map(str::to_string),
        raw_attrs: raw_attrs(node),
    }
}

/// Parse `DOMDocument.xml` text into [`DomDocument`].
///
/// # Errors
/// XML syntax errors, or a root element other than `DOMDocument`.
pub fn parse_document(text: &str, entry: &str) -> Result<DomDocument, XflError> {
    let doc = parse_xml(text, entry)?;
    let root = root_element(&doc, "DOMDocument", entry)?;
    let folders = child(root, "folders").map_or_else(
        || Ok(Vec::new()),
        |node| {
            node.children()
                .filter(|folder| {
                    folder.is_element() && matches!(local(*folder), "DOMFolder" | "DOMFolderItem")
                })
                .map(|folder| parse_folder(folder, 0))
                .collect()
        },
    )?;
    let media = child(root, "media").map_or_default(|node| {
        node.children()
            .filter(Node::is_element)
            .map(parse_media_item)
            .collect()
    });
    let fonts = child(root, "fonts").map_or_default(|node| {
        children_named(node, "DOMFontItem")
            .iter()
            .map(|item| parse_font_item(*item))
            .collect()
    });
    let symbol_includes = child(root, "symbols").map_or_default(|node| {
        children_named(node, "Include")
            .iter()
            .filter_map(|inc| attr(*inc, "href").map(str::to_string))
            .collect()
    });
    let timelines = child(root, "timelines").map_or_else(
        || Ok(Vec::new()),
        |node| {
            children_named(node, "DOMTimeline")
                .iter()
                .map(|timeline| parse_timeline(*timeline))
                .collect()
        },
    )?;
    Ok(DomDocument {
        stage: parse_stage(root),
        raw_attrs: raw_attrs(root),
        folders,
        media,
        fonts,
        symbol_includes,
        timelines,
    })
}

/// Parse one `LIBRARY/<path>.xml` symbol (`DOMSymbolItem`).
///
/// # Errors
/// XML syntax errors, or a root element other than `DOMSymbolItem`.
pub fn parse_symbol(text: &str, entry: &str) -> Result<SymbolItem, XflError> {
    let doc = parse_xml(text, entry)?;
    // Library entries are `DOMSymbolItem`s, or `DOMComponentItem`s
    // for component definitions (same timeline child shape).
    let found = doc
        .root()
        .children()
        .find(Node::is_element)
        .ok_or_else(|| XflError::Parse(format!("{entry}: no root element")))?;
    let is_component = match local(found) {
        "DOMSymbolItem" => false,
        "DOMComponentItem" => true,
        other => {
            return Err(XflError::Parse(format!(
                "{entry}: expected root <DOMSymbolItem>, found <{other}>"
            )));
        }
    };
    let root = found;
    let payload = crate::component_payload::parse_component_payload(root)
        .map_err(|e| XflError::Parse(format!("{entry}: {e}")))?;
    let linkage_attrs: RawAttrs = raw_attrs(root)
        .into_iter()
        .filter(|(name, _)| name.starts_with("linkage"))
        .collect();
    let payload = crate::component_payload::parse_component_payload(root)
        .map_err(|e| XflError::Parse(format!("{entry}: {e}")))?;
    Ok(SymbolItem {
        name: attr(root, "name").map(str::to_string),
        symbol_type: if is_component {
            SymbolType::Component
        } else {
            SymbolType::from_attr(attr(root, "symbolType"))
        },
        linkage_attrs,
        scale_grid_corners: scale_grid_corners(root),
        component_params: payload.params,
        parameters_xml: payload.parameters_xml,
        class_properties_xml: payload.class_properties_xml,
        custom_icon: payload.custom_icon,
        timeline: child(root, "timeline").map(parse_timeline).transpose()?,
        raw_attrs: raw_attrs(root),
    })
}
