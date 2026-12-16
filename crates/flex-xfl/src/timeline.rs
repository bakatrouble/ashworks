//! Timeline parsing: layers, frame spans, element inventory.
//!
//! Matching is by local name only: XFL namespaces vary by Animate
//! version (`http://ns.adobe.com/xfl/2008/2008` in current exports).
//! Every node keeps its raw attribute map.

use crate::error::XflError;
use crate::filters::{BlurData, DropShadowData, FilterEntry, FilterKind, GlowData};
use crate::model::{
    ElementKind, Frame, InstanceColor, Layer, LayerType, MAX_PARSE_NESTING_DEPTH, Matrix2d,
    RawAttrs, TextData, TextRun, Timeline, TimelineElement,
};
use crate::sound::SoundEnvelopePoint;
use roxmltree::Node;

pub(crate) fn local<'a>(node: Node<'a, '_>) -> &'a str {
    node.tag_name().name()
}

pub(crate) fn raw_attrs(node: Node) -> RawAttrs {
    node.attributes()
        .map(|attr| (attr.name().to_string(), attr.value().to_string()))
        .collect()
}

pub(crate) fn children_named<'a>(node: Node<'a, 'a>, name: &str) -> Vec<Node<'a, 'a>> {
    node.children()
        .filter(|child| child.is_element() && local(*child) == name)
        .collect()
}

pub(crate) fn child<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    children_named(node, name).into_iter().next()
}

pub(crate) fn attr<'a>(node: Node<'a, 'a>, name: &str) -> Option<&'a str> {
    node.attribute(name)
}

fn parse_f64(value: Option<&str>) -> Option<f64> {
    value.and_then(|v| v.trim().parse().ok())
}

/// One morph-hint coordinate in twips: decimal, or `#` hex
/// fixed point (signed 24.8 as in `edges`); both are in units
/// of 256 twips (Animate morph coordinates).
fn hint_number(raw: &str) -> Option<f64> {
    let text = raw.trim();
    let value = match text.strip_prefix('#') {
        Some(hex) => {
            let (whole, frac) = hex.split_once('.').unwrap_or((hex, ""));
            let digits = |d: &str| d.bytes().all(|b| b.is_ascii_hexdigit());
            if !digits(whole) || !digits(frac) || whole.len() > 8 || frac.len() > 2 {
                return None;
            }
            if whole.is_empty() && frac.is_empty() {
                return None;
            }
            let whole_part: u32 = if whole.is_empty() {
                0
            } else {
                u32::from_str_radix(whole, 16).ok()?
            };
            let frac_part: u32 = if frac.is_empty() {
                0
            } else {
                u32::from_str_radix(frac, 16).ok()? << if frac.len() == 1 { 4 } else { 0 }
            };
            f64::from((whole_part.wrapping_shl(8) | frac_part).cast_signed())
        }
        None => text.parse::<f64>().ok()? * 256.0,
    };
    (value.is_finite() && value.abs() <= 1e9).then_some(value)
}

/// `"x, y"` hint point in twips (exactly two coordinates).
pub(crate) fn hint_point(raw: Option<&str>) -> Option<(f64, f64)> {
    let mut parts = raw?.split(',').map(str::trim).filter(|p| !p.is_empty());
    let point = (hint_number(parts.next()?)?, hint_number(parts.next()?)?);
    parts.next().is_none().then_some(point)
}

fn parse_morph_hints(node: Node) -> Vec<crate::model::MorphHint> {
    let Some(list) = child(node, "morphHintsList") else {
        return Vec::new();
    };
    children_named(list, "MorphHint")
        .iter()
        .map(|hint| crate::model::MorphHint {
            start_point: hint_point(attr(*hint, "startPoint")),
            end_point: hint_point(attr(*hint, "endPoint")),
            key: attr(*hint, "key").unwrap_or("").to_string(),
            raw_attrs: raw_attrs(*hint),
        })
        .collect()
}

/// `<matrix><Matrix a b c d tx ty/></matrix>` with identity defaults.
fn parse_matrix(node: Node) -> Option<Matrix2d> {
    let matrix_node = child(node, "matrix")?;
    let inner = child(matrix_node, "Matrix").unwrap_or(matrix_node);
    let get = |name: &str| parse_f64(attr(inner, name));
    Some(Matrix2d {
        a: get("a").unwrap_or(1.0),
        b: get("b").unwrap_or(0.0),
        c: get("c").unwrap_or(0.0),
        d: get("d").unwrap_or(1.0),
        tx: get("tx").unwrap_or(0.0),
        ty: get("ty").unwrap_or(0.0),
    })
}

fn element_kind(name: &str) -> ElementKind {
    match name {
        "DOMShape" => ElementKind::Shape,
        "DOMGroup" => ElementKind::Group,
        "DOMSymbolInstance" => ElementKind::SymbolInstance,
        "DOMBitmapInstance" => ElementKind::BitmapInstance,
        "DOMText" | "DOMDynamicText" | "DOMStaticText" => ElementKind::Text,
        "DOMRectangleObject" | "DOMOvalObject" => ElementKind::Primitive,
        other => ElementKind::Unknown(other.to_string()),
    }
}

fn parse_element(node: Node, depth: usize) -> Result<TimelineElement, XflError> {
    if depth > MAX_PARSE_NESTING_DEPTH {
        return Err(XflError::Parse(format!(
            "element nesting exceeds maximum depth {MAX_PARSE_NESTING_DEPTH}"
        )));
    }
    let kind_name = local(node);
    let kind = element_kind(kind_name);
    let is_shape = kind == ElementKind::Shape;
    let is_primitive = kind == ElementKind::Primitive;
    let is_group = kind == ElementKind::Group;
    let is_text = kind == ElementKind::Text;
    let text_content = (kind == ElementKind::Text).then(|| {
        node.children()
            .filter_map(|c| c.text())
            .collect::<Vec<_>>()
            .join("")
            .trim()
            .to_string()
    });
    let color = child(node, "color")
        .and_then(|c| child(c, "Color"))
        .map(|c| {
            let get = |name: &str| parse_f64(attr(c, name));
            InstanceColor {
                red_multiplier: get("redMultiplier"),
                green_multiplier: get("greenMultiplier"),
                blue_multiplier: get("blueMultiplier"),
                alpha_multiplier: get("alphaMultiplier"),
                red_offset: get("redOffset"),
                green_offset: get("greenOffset"),
                blue_offset: get("blueOffset"),
                alpha_offset: get("alphaOffset"),
                raw_attrs: raw_attrs(c),
            }
        });
    Ok(TimelineElement {
        kind,
        library_item_ref: attr(node, "libraryItemRef")
            .or_else(|| attr(node, "libraryItemName"))
            .map(str::to_string),
        name: attr(node, "name").map(str::to_string),
        color,
        bitmap_item_ref: attr(node, "bitmapItemRef").map(str::to_string),
        matrix: parse_matrix(node),
        child_names: node
            .children()
            .filter(Node::is_element)
            .map(|c| local(c).to_string())
            .collect(),
        text_content,
        text: is_text.then(|| parse_text(node, kind_name == "DOMDynamicText")),
        shape: if is_shape {
            Some(Box::new(crate::interior::parse_interior(node)))
        } else if is_primitive {
            crate::primitive::synthesize(node, kind_name, parse_matrix(node))
        } else {
            None
        },
        filters: parse_filters(node),
        members: if is_group {
            child(node, "members").map_or_else(
                || Ok(Vec::new()),
                |members| {
                    members
                        .children()
                        .filter(Node::is_element)
                        .map(|child| parse_element(child, depth + 1))
                        .collect()
                },
            )?
        } else {
            Vec::new()
        },
        raw_attrs: raw_attrs(node),
    })
}

fn parse_filters(node: Node) -> Vec<FilterEntry> {
    let Some(filters) = child(node, "filters") else {
        return Vec::new();
    };
    filters
        .children()
        .filter(Node::is_element)
        .map(|filter| {
            let flag = |name: &str| attr(filter, name) == Some("true");
            let kind = match local(filter) {
                "DropShadowFilter" => FilterKind::DropShadow(DropShadowData {
                    blur_x: parse_f64(attr(filter, "blurX")),
                    blur_y: parse_f64(attr(filter, "blurY")),
                    angle: parse_f64(attr(filter, "angle")),
                    distance: parse_f64(attr(filter, "distance")),
                    strength: parse_f64(attr(filter, "strength")),
                    quality: parse_f64(attr(filter, "quality")),
                    knockout: flag("knockout"),
                    inner: flag("inner"),
                    hide_object: flag("hideObject"),
                    color: attr(filter, "color").map(str::to_string),
                    alpha: parse_f64(attr(filter, "alpha")),
                }),
                "GlowFilter" => FilterKind::Glow(GlowData {
                    blur_x: parse_f64(attr(filter, "blurX")),
                    blur_y: parse_f64(attr(filter, "blurY")),
                    strength: parse_f64(attr(filter, "strength")),
                    quality: parse_f64(attr(filter, "quality")),
                    inner: flag("inner"),
                    knockout: flag("knockout"),
                    color: attr(filter, "color").map(str::to_string),
                    alpha: parse_f64(attr(filter, "alpha")),
                }),
                "BlurFilter" => FilterKind::Blur(BlurData {
                    blur_x: parse_f64(attr(filter, "blurX")),
                    blur_y: parse_f64(attr(filter, "blurY")),
                    quality: parse_f64(attr(filter, "quality")),
                }),
                other => FilterKind::Unknown(other.to_string()),
            };
            FilterEntry {
                kind,
                raw_attrs: raw_attrs(filter),
            }
        })
        .collect()
}

fn parse_text(node: Node, dynamic: bool) -> TextData {
    let runs = child(node, "textRuns").map_or_default(|runs| {
        children_named(runs, "DOMTextRun")
            .iter()
            .map(|run| {
                let characters = child(*run, "characters")
                    .and_then(|c| c.text())
                    .unwrap_or("")
                    .to_string();
                let attrs_node = child(*run, "textAttrs").and_then(|attrs| {
                    // Attributes live on the nested `DOMTextAttrs`
                    // element in Animate exports.
                    child(attrs, "DOMTextAttrs").or(Some(attrs))
                });
                let get = |name: &str| attrs_node.and_then(|a| attr(a, name));
                TextRun {
                    characters,
                    face: get("face").map(str::to_string),
                    size: parse_f64(get("size")),
                    bitmap_size: parse_f64(get("bitmapSize")),
                    fill_color: get("fillColor").map(str::to_string),
                    alignment: get("alignment").map(str::to_string),
                    line_spacing: parse_f64(get("lineSpacing")),
                    raw_attrs: attrs_node.map_or_default(raw_attrs),
                }
            })
            .collect()
    });
    TextData {
        dynamic,
        width: parse_f64(attr(node, "width")).unwrap_or(0.0),
        height: parse_f64(attr(node, "height")).unwrap_or(0.0),
        runs,
        raw_attrs: raw_attrs(node),
    }
}

fn parse_frame(node: Node, position: usize) -> Result<Frame, XflError> {
    let index = attr(node, "index")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(position);
    let duration = attr(node, "duration")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(1);
    let elements = child(node, "elements").map_or_else(
        || Ok(Vec::new()),
        |els| {
            els.children()
                .filter(Node::is_element)
                .map(|child| parse_element(child, 0))
                .collect()
        },
    )?;
    Ok(Frame {
        index,
        duration,
        tween_type: attr(node, "tweenType").map(str::to_string),
        label: attr(node, "label")
            .or_else(|| attr(node, "name"))
            .map(str::to_string),
        script: child(node, "Actionscript").and_then(|actionscript| {
            let texts: Vec<&str> = children_named(actionscript, "script")
                .iter()
                .filter_map(Node::text)
                .collect();
            if texts.is_empty() {
                None
            } else {
                Some(texts.join(""))
            }
        }),
        sound_envelope: child(node, "SoundEnvelope").map_or_default(|envelope| {
            children_named(envelope, "SoundEnvelopePoint")
                .iter()
                .map(|point| SoundEnvelopePoint {
                    mark44: parse_f64(attr(*point, "mark44")),
                    level0: parse_f64(attr(*point, "level0")),
                    level1: parse_f64(attr(*point, "level1")),
                    raw_attrs: raw_attrs(*point),
                })
                .collect()
        }),
        has_morph_hints: child(node, "morphHintsList").is_some(),
        morph_hints: parse_morph_hints(node),
        stored_morph: crate::stored_morph::parse_stored_morph(node),
        elements,
        raw_attrs: raw_attrs(node),
    })
}

fn parse_layer(node: Node, depth: usize) -> Result<Layer, XflError> {
    if depth > MAX_PARSE_NESTING_DEPTH {
        return Err(XflError::Parse(format!(
            "layer nesting exceeds maximum depth {MAX_PARSE_NESTING_DEPTH}"
        )));
    }
    let children = child(node, "layers").map_or_else(
        || Ok(Vec::new()),
        |layers| {
            children_named(layers, "DOMLayer")
                .iter()
                .map(|child| parse_layer(*child, depth + 1))
                .collect()
        },
    )?;
    let frames = child(node, "frames").map_or_else(
        || Ok(Vec::new()),
        |frames| {
            children_named(frames, "DOMFrame")
                .iter()
                .enumerate()
                .map(|(i, frame)| parse_frame(*frame, i))
                .collect()
        },
    )?;
    Ok(Layer {
        name: attr(node, "name").map(str::to_string),
        layer_type: LayerType::from_attr(attr(node, "layerType")),
        parent_layer_index: attr(node, "parentLayerIndex").and_then(|v| v.trim().parse().ok()),
        frames,
        children,
        raw_attrs: raw_attrs(node),
    })
}

/// Parse one timeline node. Symbol items wrap the timeline as
/// `<timeline><DOMTimeline>…` while documents hold `DOMTimeline`
/// directly under `<timelines>`; both shapes are accepted.
pub(crate) fn parse_timeline(node: Node) -> Result<Timeline, XflError> {
    let node = if local(node) == "timeline" {
        child(node, "DOMTimeline").unwrap_or(node)
    } else {
        node
    };
    let layers = child(node, "layers").map_or_else(
        || Ok(Vec::new()),
        |layers| {
            children_named(layers, "DOMLayer")
                .iter()
                .map(|child| parse_layer(*child, 0))
                .collect()
        },
    )?;
    Ok(Timeline {
        name: attr(node, "name").map(str::to_string),
        layers,
        raw_attrs: raw_attrs(node),
    })
}
