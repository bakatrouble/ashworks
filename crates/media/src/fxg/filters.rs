#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "SWF filter records: quality/alpha/angle conversions are range-checked or clamped before the casts"
)]

//! FXG `<filters>` lowering to SWF filter records (Java
//! `FXG2SWFTranscoder.createFilters` + `create*Filter`,
//! `FXG2SWFTranscoder.java:1223-1414`, over the `dom/filters` node
//! defaults). Unknown filter elements and malformed values gate
//! the whole list loudly (the compile path's validator rejects
//! them first with Java's messages; this covers direct API use).

use super::classify::{FxgGate, parse_fxg_color};
use super::tree::FxgNode;
use std::f64::consts::PI;

fn num(node: &FxgNode, attr: &str, default: f64) -> f64 {
    node.attr(attr)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(default)
}

fn boolean(node: &FxgNode, attr: &str, default: bool) -> bool {
    match node.attr(attr) {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    }
}

/// Java `quality` (`DOMParserHelper.parseInt` bounded 1..=3,
/// `AbstractFilterNode.java:30-31`): out-of-range values throw in
/// Java's DOM parse; here they gate the filter list.
fn quality(node: &FxgNode, gates: &mut Vec<FxgGate>, element: &'static str) -> Option<u8> {
    // Java node default quality is 1 (`BlurFilterNode.java:44` etc.).
    let Some(raw) = node.attr("quality") else {
        return Some(1);
    };
    let reject = |gates: &mut Vec<FxgGate>| {
        gates.push(FxgGate {
            element,
            reason: "filter quality out of range 1..=3; no filters are emitted for this leaf",
        });
        None
    };
    let Ok(q) = raw.parse::<i32>() else {
        return reject(gates);
    };
    u8::try_from(q)
        .ok()
        .filter(|q8| (1..=3).contains(q8))
        .or_else(|| reject(gates))
}

fn argb(
    node: &FxgNode,
    default_rgb: (u8, u8, u8),
    alpha_attr: &str,
    default_alpha: f64,
) -> swf::Color {
    let (r, g, b) = node
        .attr("color")
        .and_then(parse_fxg_color)
        .unwrap_or(default_rgb);
    let a = (num(node, alpha_attr, default_alpha).clamp(0.0, 1.0) * 255.0).round() as u8;
    swf::Color { r, g, b, a }
}

fn fixed(v: f64) -> swf::Fixed16 {
    swf::Fixed16::from_f64(v)
}

fn fixed8(v: f64) -> swf::Fixed8 {
    swf::Fixed8::from_f64(v)
}

fn angle_fixed(degrees: f64) -> swf::Fixed16 {
    fixed(degrees * PI / 180.0)
}

/// Java `createGradRecords` (`FXG2SWFTranscoder.java:1430-1492`):
/// omitted ratios interpolate between the previous and next
/// specified ratios (first 0, last 1); at most 15 entries
/// (`GradientGlowFilterNode.addChild` drops extras).
fn gradient_entries(node: &FxgNode) -> Vec<swf::GradientRecord> {
    let entries: Vec<&FxgNode> = node
        .children
        .iter()
        .filter(|c| c.name == "GradientEntry")
        .take(15)
        .collect();
    let specified = |e: &FxgNode| e.attr("ratio").and_then(|v| v.parse::<f64>().ok());
    let mut previous = 0.0f64;
    let mut out = Vec::with_capacity(entries.len());
    for (i, entry) in entries.iter().enumerate() {
        let ratio = match specified(entry) {
            Some(r) => r,
            None if i == 0 => 0.0,
            None if i + 1 == entries.len() => 1.0,
            None => {
                let (next_ratio, next_index) = (i..entries.len())
                    .find_map(|j| specified(entries[j]).map(|r| (r, j)))
                    .unwrap_or((1.0, entries.len() - 1));
                let gap = i32::try_from(next_index).unwrap_or(i32::MAX)
                    - i32::try_from(i).unwrap_or(i32::MAX)
                    + 1;
                if gap > 0 {
                    previous + (next_ratio - previous) / f64::from(gap)
                } else {
                    previous
                }
            }
        };
        previous = ratio;
        out.push(swf::GradientRecord {
            ratio: (ratio * 255.0).round().clamp(0.0, 255.0) as u8,
            color: argb(entry, (0, 0, 0), "alpha", 1.0),
        });
    }
    out
}

fn blur(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<swf::Filter> {
    Some(swf::Filter::BlurFilter(Box::new(swf::BlurFilter {
        blur_x: fixed(num(node, "blurX", 4.0)),
        blur_y: fixed(num(node, "blurY", 4.0)),
        // Java `passes = quality << 3` (`:1303`).
        flags: swf::BlurFilterFlags::from_passes(quality(node, gates, "BlurFilter")?),
    })))
}

fn drop_shadow(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<swf::Filter> {
    let mut flags =
        swf::DropShadowFilterFlags::from_passes(quality(node, gates, "DropShadowFilter")?);
    flags.set(
        swf::DropShadowFilterFlags::COMPOSITE_SOURCE,
        !boolean(node, "hideObject", false),
    );
    flags.set(
        swf::DropShadowFilterFlags::KNOCKOUT,
        boolean(node, "knockout", false),
    );
    flags.set(
        swf::DropShadowFilterFlags::INNER_SHADOW,
        boolean(node, "inner", false),
    );
    Some(swf::Filter::DropShadowFilter(Box::new(
        swf::DropShadowFilter {
            color: argb(node, (0, 0, 0), "alpha", 1.0),
            blur_x: fixed(num(node, "blurX", 4.0)),
            blur_y: fixed(num(node, "blurY", 4.0)),
            angle: angle_fixed(num(node, "angle", 45.0)),
            distance: fixed(num(node, "distance", 4.0)),
            strength: fixed8(num(node, "strength", 1.0)),
            flags,
        },
    )))
}

fn glow(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<swf::Filter> {
    let mut flags = swf::GlowFilterFlags::from_passes(quality(node, gates, "GlowFilter")?);
    flags.set(swf::GlowFilterFlags::COMPOSITE_SOURCE, true);
    flags.set(
        swf::GlowFilterFlags::KNOCKOUT,
        boolean(node, "knockout", false),
    );
    flags.set(
        swf::GlowFilterFlags::INNER_GLOW,
        boolean(node, "inner", false),
    );
    Some(swf::Filter::GlowFilter(Box::new(swf::GlowFilter {
        color: argb(node, (255, 0, 0), "alpha", 1.0),
        blur_x: fixed(num(node, "blurX", 4.0)),
        blur_y: fixed(num(node, "blurY", 4.0)),
        strength: fixed8(num(node, "strength", 1.0)),
        flags,
    })))
}

fn bevel_type_full(node: &FxgNode) -> bool {
    node.attr("type") == Some("full")
}

fn bevel(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<swf::Filter> {
    let mut flags = swf::BevelFilterFlags::from_passes(quality(node, gates, "BevelFilter")?);
    flags.set(swf::BevelFilterFlags::ON_TOP, bevel_type_full(node));
    flags.set(swf::BevelFilterFlags::COMPOSITE_SOURCE, true);
    flags.set(
        swf::BevelFilterFlags::KNOCKOUT,
        boolean(node, "knockout", false),
    );
    // Java: INNER type sets the inner-shadow bit (`:1293-1294`);
    // the node default type is INNER (`BevelFilterNode.java:82`).
    flags.set(swf::BevelFilterFlags::INNER_SHADOW, !bevel_type_full(node));
    Some(swf::Filter::BevelFilter(Box::new(swf::BevelFilter {
        shadow_color: {
            let (r, g, b) = node
                .attr("shadowColor")
                .and_then(parse_fxg_color)
                .unwrap_or((0, 0, 0));
            let a = (num(node, "shadowAlpha", 1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
            swf::Color { r, g, b, a }
        },
        highlight_color: {
            let (r, g, b) = node
                .attr("highlightColor")
                .and_then(parse_fxg_color)
                .unwrap_or((255, 255, 255));
            let a = (num(node, "highlightAlpha", 1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
            swf::Color { r, g, b, a }
        },
        blur_x: fixed(num(node, "blurX", 4.0)),
        blur_y: fixed(num(node, "blurY", 4.0)),
        angle: angle_fixed(num(node, "angle", 45.0)),
        distance: fixed(num(node, "distance", 4.0)),
        strength: fixed8(num(node, "strength", 1.0)),
        flags,
    })))
}

fn gradient_glow(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<swf::Filter> {
    let mut flags =
        swf::GradientFilterFlags::from_passes(quality(node, gates, "GradientGlowFilter")?);
    flags.set(swf::GradientFilterFlags::COMPOSITE_SOURCE, true);
    flags.set(
        swf::GradientFilterFlags::KNOCKOUT,
        boolean(node, "knockout", false),
    );
    flags.set(
        swf::GradientFilterFlags::INNER_SHADOW,
        boolean(node, "inner", false),
    );
    Some(swf::Filter::GradientGlowFilter(Box::new(
        swf::GradientFilter {
            colors: gradient_entries(node),
            blur_x: fixed(num(node, "blurX", 4.0)),
            blur_y: fixed(num(node, "blurY", 4.0)),
            angle: angle_fixed(num(node, "angle", 45.0)),
            distance: fixed(num(node, "distance", 4.0)),
            strength: fixed8(num(node, "strength", 1.0)),
            flags,
        },
    )))
}

fn gradient_bevel(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<swf::Filter> {
    let mut flags =
        swf::GradientFilterFlags::from_passes(quality(node, gates, "GradientBevelFilter")?);
    flags.set(swf::GradientFilterFlags::ON_TOP, bevel_type_full(node));
    flags.set(swf::GradientFilterFlags::COMPOSITE_SOURCE, true);
    flags.set(
        swf::GradientFilterFlags::KNOCKOUT,
        boolean(node, "knockout", false),
    );
    flags.set(
        swf::GradientFilterFlags::INNER_SHADOW,
        !bevel_type_full(node),
    );
    Some(swf::Filter::GradientBevelFilter(Box::new(
        swf::GradientFilter {
            colors: gradient_entries(node),
            blur_x: fixed(num(node, "blurX", 4.0)),
            blur_y: fixed(num(node, "blurY", 4.0)),
            angle: angle_fixed(num(node, "angle", 45.0)),
            distance: fixed(num(node, "distance", 4.0)),
            strength: fixed8(num(node, "strength", 1.0)),
            flags,
        },
    )))
}

fn color_matrix(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<swf::Filter> {
    // Java default identity (`ColorMatrixFilterNode.java:42-45`);
    // an explicit `matrix` attribute zero-fills past its tokens
    // (`get4x5FloatMatrix`, `:100-118`).
    let mut matrix = [0.0f32; 20];
    match node.attr("matrix") {
        None => {
            for i in [0, 6, 12, 18] {
                matrix[i] = 1.0;
            }
        }
        Some(raw) => {
            for (i, token) in raw.split(',').take(20).enumerate() {
                let Ok(v) = token.trim().parse::<f32>() else {
                    gates.push(FxgGate {
                        element: "ColorMatrixFilter",
                        reason: "invalid ColorMatrixFilter matrix value; no filters are emitted for this leaf",
                    });
                    return None;
                };
                matrix[i] = v;
            }
        }
    }
    Some(swf::Filter::ColorMatrixFilter(Box::new(
        swf::ColorMatrixFilter { matrix },
    )))
}

/// Lower a leaf's `<filters>` children to SWF filter records in
/// document order (Java `createFilters`, `:1223-1275`). `None`
/// when the leaf carries no filters (or the list gated — see
/// `gates`); an empty `<filters/>` emits nothing, like Java's
/// null list.
pub(crate) fn leaf_filters(node: &FxgNode, gates: &mut Vec<FxgGate>) -> Option<Vec<swf::Filter>> {
    let mut out: Vec<swf::Filter> = Vec::new();
    for child in &node.children {
        if child.name != "filters" {
            continue;
        }
        for f in &child.children {
            let lower = match f.name.as_str() {
                "BlurFilter" => blur(f, gates),
                "DropShadowFilter" => drop_shadow(f, gates),
                "GlowFilter" => glow(f, gates),
                "BevelFilter" => bevel(f, gates),
                "GradientGlowFilter" => gradient_glow(f, gates),
                "GradientBevelFilter" => gradient_bevel(f, gates),
                "ColorMatrixFilter" => color_matrix(f, gates),
                _other => {
                    gates.push(FxgGate {
                        element: "filters",
                        reason: "unsupported FXG filter element; no filters are emitted for this leaf",
                    });
                    return None;
                }
            };
            out.push(lower?);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Whether the node carries any `<filters>` element children
/// (definition-instance filters gate at the use site).
pub(crate) fn has_filters(node: &FxgNode) -> bool {
    node.children
        .iter()
        .any(|c| c.name == "filters" && !c.children.is_empty())
}
