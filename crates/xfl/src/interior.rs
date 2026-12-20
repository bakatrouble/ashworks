//! `DOMShape` interior parsing: fills, strokes, edges.
//!
//! Edges use Flash's compact string DSL in the `edges` attribute:
//! `!x y` segment start (move), `[cx cy x y` quadratic curve,
//! `|x y` / `/x y` line, `S<digits>` style marker (no geometry).
//! Numbers in
//! morph (`[`) segments may be `#` hex fixed-point tokens
//! (24-bit sign-extended integer part plus hex fraction, e.g.
//! `#FFFFE3.95` = -29 + 149/256), decoded here. Edges carrying
//! only a `cubics` attribute decode via cubic-to-quadratic
//! conversion (`cubics` module), except in shapes that also
//! carry an `edges` edge, where cubics edges are the alternate
//! outline (`alternate=true`, not published segments).

use crate::cubics::read_edge_number;
use crate::model::{
    EdgeSegment, FillKind, FillStyleEntry, GradientEntry, Matrix2d, ShapeEdge, ShapeInterior,
    StrokeStyleEntry,
};
use crate::timeline::{attr, child, children_named, local, raw_attrs};
use roxmltree::Node;

fn parse_f64(value: Option<&str>) -> Option<f64> {
    value.and_then(|v| v.trim().parse().ok())
}

fn parse_index(node: Node, position: u16) -> u16 {
    attr(node, "index")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(position)
}

fn parse_matrix_child(node: Node) -> Option<Matrix2d> {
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

fn gradient_entries(node: Node) -> Vec<GradientEntry> {
    children_named(node, "GradientEntry")
        .iter()
        .map(|entry| GradientEntry {
            color: attr(*entry, "color").map(str::to_string),
            ratio: parse_f64(attr(*entry, "ratio")),
            alpha: parse_f64(attr(*entry, "alpha")),
            raw_attrs: raw_attrs(*entry),
        })
        .collect()
}

/// Paint element (`SolidColor` / gradients / other) → typed kind.
pub(crate) fn parse_paint(node: Node) -> FillKind {
    match local(node) {
        "SolidColor" => FillKind::Solid {
            color: attr(node, "color").map(str::to_string),
            alpha: parse_f64(attr(node, "alpha")),
        },
        "LinearGradient" => FillKind::LinearGradient {
            spread_method: attr(node, "spreadMethod").map(str::to_string),
            interpolation_method: attr(node, "interpolationMethod").map(str::to_string),
            matrix: parse_matrix_child(node),
            entries: gradient_entries(node),
        },
        "RadialGradient" => FillKind::RadialGradient {
            spread_method: attr(node, "spreadMethod").map(str::to_string),
            interpolation_method: attr(node, "interpolationMethod").map(str::to_string),
            focal_point_ratio: parse_f64(attr(node, "focalPointRatio")),
            matrix: parse_matrix_child(node),
            entries: gradient_entries(node),
        },
        "BitmapFill" => FillKind::Bitmap {
            bitmap_path: attr(node, "bitmapPath").map(str::to_string),
            bitmap_is_clipped: attr(node, "bitmapIsClipped") == Some("true"),
            matrix: parse_matrix_child(node),
        },
        other => FillKind::Unknown(other.to_string()),
    }
}

pub(crate) fn first_element_child<'a>(node: Node<'a, '_>) -> Option<Node<'a, 'a>> {
    node.children().find(Node::is_element)
}

/// Decode the compact `edges` DSL into absolute segments.
fn decode_edges(raw: &str) -> Option<Vec<EdgeSegment>> {
    let bytes = raw.as_bytes();
    let mut pos = 0usize;
    let mut segments: Vec<EdgeSegment> = Vec::new();
    let mut pen: Option<(f64, f64)> = None;
    while pos < bytes.len() {
        match bytes[pos] {
            b' ' => pos += 1,
            b'!' => {
                pos += 1;
                let x = read_edge_number(bytes, &mut pos)?;
                let y = read_edge_number(bytes, &mut pos)?;
                if pen != Some((x, y)) {
                    segments.push(EdgeSegment::MoveTo(x, y));
                }
                pen = Some((x, y));
            }
            b'[' => {
                pos += 1;
                let cx = read_edge_number(bytes, &mut pos)?;
                let cy = read_edge_number(bytes, &mut pos)?;
                let x = read_edge_number(bytes, &mut pos)?;
                let y = read_edge_number(bytes, &mut pos)?;
                segments.push(EdgeSegment::CurveTo(cx, cy, x, y));
                pen = Some((x, y));
            }
            b'|' | b'/' => {
                pos += 1;
                let x = read_edge_number(bytes, &mut pos)?;
                let y = read_edge_number(bytes, &mut pos)?;
                segments.push(EdgeSegment::LineTo(x, y));
                pen = Some((x, y));
            }
            b'S' => {
                pos += 1;
                while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                    pos += 1;
                }
            }
            _ => return None,
        }
    }
    if segments.is_empty() {
        None
    } else {
        Some(segments)
    }
}

fn parse_edge(node: Node) -> ShapeEdge {
    let attr_u16 = |name: &str| {
        attr(node, name)
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0)
    };
    let edges_raw = attr(node, "edges").map(str::to_string);
    let cubics_raw = attr(node, "cubics").map(str::to_string);
    let segments = match (&edges_raw, &cubics_raw) {
        (Some(raw), None) => decode_edges(raw),
        (None, Some(raw)) => crate::cubics::decode_cubics(raw),
        _ => None,
    };
    ShapeEdge {
        fill_style_0: attr_u16("fillStyle0"),
        fill_style_1: attr_u16("fillStyle1"),
        stroke_style: attr_u16("strokeStyle"),
        decodable: segments.is_some(),
        segments: segments.unwrap_or_default(),
        edges_raw,
        cubics_raw,
        alternate: false,
        raw_attrs: raw_attrs(node),
    }
}

/// (weight, paint) for one stroke element node: solid and
/// gradient strokes carry their paint under `<fill>`; other
/// stroke kinds stay unmodeled (lowering gates them).
pub(crate) fn stroke_parts(stroke_node: Option<Node>) -> (Option<f64>, FillKind) {
    let paint = stroke_node.and_then(|s| {
        if local(s) == "SolidStroke" || local(s).contains("GradientStroke") {
            child(s, "fill").and_then(first_element_child)
        } else {
            None
        }
    });
    let weight = stroke_node.and_then(|s| parse_f64(attr(s, "weight")));
    (
        weight,
        paint.map_or(FillKind::Unknown(String::new()), parse_paint),
    )
}

/// Parse one `DOMShape` node's typed interior.
pub(crate) fn parse_interior(node: Node) -> ShapeInterior {
    let fills = child(node, "fills").map_or_default(|fills| {
        children_named(fills, "FillStyle")
            .iter()
            .enumerate()
            .map(|(i, entry)| FillStyleEntry {
                index: parse_index(*entry, u16::try_from(i + 1).unwrap_or(u16::MAX)),
                fill: first_element_child(*entry)
                    .map_or(FillKind::Unknown(String::new()), parse_paint),
                raw_attrs: raw_attrs(*entry),
            })
            .collect()
    });
    let strokes = child(node, "strokes").map_or_default(|strokes| {
        children_named(strokes, "StrokeStyle")
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let stroke_node = first_element_child(*entry);
                let (weight, paint) = stroke_parts(stroke_node);
                StrokeStyleEntry {
                    index: parse_index(*entry, u16::try_from(i + 1).unwrap_or(u16::MAX)),
                    weight,
                    paint,
                    stroke_raw_attrs: stroke_node.map_or_default(raw_attrs),
                    raw_attrs: raw_attrs(*entry),
                }
            })
            .collect()
    });
    let mut edges: Vec<ShapeEdge> = child(node, "edges").map_or_default(|edges| {
        edges
            .children()
            .filter(|c| c.is_element() && local(*c) == "Edge")
            .map(parse_edge)
            .collect()
    });
    // Cubics edges beside an `edges` edge are the alternate
    // outline representation, not published segments.
    if edges.iter().any(|e| e.edges_raw.is_some()) {
        for edge in &mut edges {
            if edge.cubics_raw.is_some() && edge.edges_raw.is_none() {
                edge.alternate = true;
            }
        }
    }
    ShapeInterior {
        matrix: parse_matrix_child(node),
        fills,
        strokes,
        edges,
    }
}
