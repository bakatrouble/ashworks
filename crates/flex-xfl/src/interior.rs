//! `DOMShape` interior parsing: fills, strokes, edges.
//!
//! Edges use Flash's compact string DSL in the `edges` attribute:
//! `!x y` segment start (move), `[cx cy x y` quadratic curve,
//! `|x y` / `/x y` line, `S<digits>` style marker (no geometry).
//! Numbers in
//! morph (`[`) segments may be `#` hex fixed-point tokens
//! (24-bit sign-extended integer part plus hex fraction, e.g.
//! `#FFFFE3.95` = -29 + 149/256), decoded here. Edges carrying
//! only a `cubics` attribute stay raw with `decodable=false`,
//! except in shapes that also carry an `edges` edge, where the
//! cubics edges are the alternate outline (`alternate=true`).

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
fn parse_paint(node: Node) -> FillKind {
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
        other => FillKind::Unknown(other.to_string()),
    }
}

fn first_element_child<'a>(node: Node<'a, '_>) -> Option<Node<'a, 'a>> {
    node.children().find(Node::is_element)
}

/// Morph token `#<hex>[.<hexfraction>]`: the integer part is a
/// 24-bit sign-extended hex value and the fraction adds
/// `hexfraction / 16^digits` (standard fixed point).
fn morph_value(token: &str) -> Option<f64> {
    let body = token.strip_prefix('#')?;
    let (int_part, frac_part) = match body.split_once('.') {
        Some((i, f)) => (i, f),
        None => (body, ""),
    };
    if int_part.is_empty() || !int_part.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    if !frac_part.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let raw = i32::from_str_radix(int_part, 16).ok()?;
    let signed = if raw >= (1 << 23) {
        raw - (1 << 24)
    } else {
        raw
    };
    let mut frac = 0.0f64;
    let mut scale = 1.0f64;
    for b in frac_part.bytes() {
        let digit = f64::from((b as char).to_digit(16)?);
        frac = frac * 16.0 + digit;
        scale *= 16.0;
    }
    Some(f64::from(signed) + frac / scale)
}

/// Decode the compact `edges` DSL into absolute segments.
fn decode_edges(raw: &str) -> Option<Vec<EdgeSegment>> {
    let bytes = raw.as_bytes();
    let mut pos = 0usize;
    let mut segments: Vec<EdgeSegment> = Vec::new();
    let mut pen: Option<(f64, f64)> = None;
    let read_number = |bytes: &[u8], pos: &mut usize| -> Option<f64> {
        while *pos < bytes.len() && bytes[*pos] == b' ' {
            *pos += 1;
        }
        if bytes.get(*pos) == Some(&b'#') {
            let start = *pos;
            *pos += 1;
            while *pos < bytes.len() && bytes[*pos].is_ascii_hexdigit() {
                *pos += 1;
            }
            if bytes.get(*pos) == Some(&b'.') {
                *pos += 1;
                while *pos < bytes.len() && bytes[*pos].is_ascii_hexdigit() {
                    *pos += 1;
                }
            }
            return morph_value(std::str::from_utf8(&bytes[start..*pos]).ok()?);
        }
        let start = *pos;
        while *pos < bytes.len() && matches!(bytes[*pos], b'0'..=b'9' | b'.' | b'-') {
            *pos += 1;
        }
        if start == *pos {
            return None;
        }
        std::str::from_utf8(&bytes[start..*pos]).ok()?.parse().ok()
    };
    while pos < bytes.len() {
        match bytes[pos] {
            b' ' => pos += 1,
            b'!' => {
                pos += 1;
                let x = read_number(bytes, &mut pos)?;
                let y = read_number(bytes, &mut pos)?;
                if pen != Some((x, y)) {
                    segments.push(EdgeSegment::MoveTo(x, y));
                }
                pen = Some((x, y));
            }
            b'[' => {
                pos += 1;
                let cx = read_number(bytes, &mut pos)?;
                let cy = read_number(bytes, &mut pos)?;
                let x = read_number(bytes, &mut pos)?;
                let y = read_number(bytes, &mut pos)?;
                segments.push(EdgeSegment::CurveTo(cx, cy, x, y));
                pen = Some((x, y));
            }
            b'|' | b'/' => {
                pos += 1;
                let x = read_number(bytes, &mut pos)?;
                let y = read_number(bytes, &mut pos)?;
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
                let paint = stroke_node.and_then(|s| {
                    if local(s) == "SolidStroke" || local(s).contains("GradientStroke") {
                        child(s, "fill").and_then(first_element_child)
                    } else {
                        None
                    }
                });
                StrokeStyleEntry {
                    index: parse_index(*entry, u16::try_from(i + 1).unwrap_or(u16::MAX)),
                    weight: stroke_node.and_then(|s| parse_f64(attr(s, "weight"))),
                    paint: paint.map_or(FillKind::Unknown(String::new()), parse_paint),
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
