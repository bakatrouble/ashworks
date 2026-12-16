//! `DOMRectangleObject`/`DOMOvalObject` synthesis: authored
//! box geometry (pixels, `x`/`y` = top-left per JPEXS schema
//! observation) becomes an ordinary shape interior in twips
//! (x20), with `<fill>`/`<stroke>` children as single-entry
//! style tables and the element matrix as the shape matrix.
//! Rectangle corners are quadratic arcs (negative radius =
//! square corner, per Phoenix observation); adjacent radii
//! overflowing an edge gate. Ovals are the canonical four
//! kappa-cubics of the ellipse converted through the cubics
//! converter; partial arcs and inner-radius donuts gate (no
//! authored-source evidence for their publish shape here).

use crate::interior::{first_element_child, parse_paint, stroke_parts};
use crate::model::{
    EdgeSegment, FillStyleEntry, Matrix2d, ShapeEdge, ShapeInterior, StrokeStyleEntry,
};
use crate::timeline::{attr, child, raw_attrs};
use roxmltree::Node;

type Pt = (f64, f64);

/// Required finite numeric attr (absent/unparseable gates).
fn req_num(node: Node, name: &str) -> Option<f64> {
    attr(node, name)?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

/// Optional numeric attr with default (unparseable gates).
fn opt_num(node: Node, name: &str, default: f64) -> Option<f64> {
    match attr(node, name) {
        None => Some(default),
        Some(raw) => raw.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
    }
}

fn rect_segments(x: f64, y: f64, w: f64, h: f64, radii: [f64; 4]) -> Option<Vec<EdgeSegment>> {
    let [rtl, rtr, rbr, rbl] = radii;
    if rtl + rtr > w || rbr + rbl > w || rtl + rbl > h || rtr + rbr > h {
        return None;
    }
    // Clockwise (y-down) from top-left: interior on the right,
    // matching DOMShape edge convention (fillStyle1 interior).
    let mut seg = vec![EdgeSegment::MoveTo(x + rtl, y)];
    seg.push(EdgeSegment::LineTo(x + w - rtr, y));
    if rtr > 0.0 {
        seg.push(EdgeSegment::CurveTo(x + w, y, x + w, y + rtr));
    }
    seg.push(EdgeSegment::LineTo(x + w, y + h - rbr));
    if rbr > 0.0 {
        seg.push(EdgeSegment::CurveTo(x + w, y + h, x + w - rbr, y + h));
    }
    seg.push(EdgeSegment::LineTo(x + rbl, y + h));
    if rbl > 0.0 {
        seg.push(EdgeSegment::CurveTo(x, y + h, x, y + h - rbl));
    }
    seg.push(EdgeSegment::LineTo(x, y + rtl));
    if rtl > 0.0 {
        seg.push(EdgeSegment::CurveTo(x, y, x + rtl, y));
    }
    // Pen is back at the start point either way (curve end, or
    // the left-edge line end when rtl == 0): path is closed.
    Some(seg)
}

const KAPPA: f64 = 0.552_284_749_830_793_6;

fn oval_segments(cx: f64, cy: f64, rx: f64, ry: f64) -> Option<Vec<EdgeSegment>> {
    let start: Pt = (cx + rx, cy);
    let cubics: [((Pt, Pt), Pt); 4] = [
        (
            ((cx + rx, cy + KAPPA * ry), (cx + KAPPA * rx, cy + ry)),
            (cx, cy + ry),
        ),
        (
            ((cx - KAPPA * rx, cy + ry), (cx - rx, cy + KAPPA * ry)),
            (cx - rx, cy),
        ),
        (
            ((cx - rx, cy - KAPPA * ry), (cx - KAPPA * rx, cy - ry)),
            (cx, cy - ry),
        ),
        (
            ((cx + KAPPA * rx, cy - ry), (cx + rx, cy - KAPPA * ry)),
            (cx + rx, cy),
        ),
    ];
    let mut seg = vec![EdgeSegment::MoveTo(start.0, start.1)];
    let mut pen = start;
    for ((c1, c2), end) in cubics {
        crate::cubics::cubic_to_quads(pen, c1, c2, end, &mut seg)?;
        pen = end;
    }
    Some(seg)
}

/// Synthesize a shape interior for one primitive element node,
/// or `None` when the authored form gates (bad box, partial/
/// donut oval, overflowing radii, unparseable numerics).
pub(crate) fn synthesize(
    node: Node,
    kind_name: &str,
    matrix: Option<Matrix2d>,
) -> Option<Box<ShapeInterior>> {
    let w = req_num(node, "objectWidth")?;
    let h = req_num(node, "objectHeight")?;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let x = opt_num(node, "x", 0.0)?;
    let y = opt_num(node, "y", 0.0)?;
    // Authored pixels -> interior twips.
    let (tx, ty, tw, th) = (x * 20.0, y * 20.0, w * 20.0, h * 20.0);
    if ![tx, ty, tw, th].iter().all(|v| v.is_finite()) {
        return None;
    }
    let mut fills = Vec::new();
    if let Some(fill_el) = child(node, "fill").and_then(first_element_child) {
        fills.push(FillStyleEntry {
            index: 1,
            fill: parse_paint(fill_el),
            raw_attrs: raw_attrs(fill_el),
        });
    }
    let mut strokes = Vec::new();
    if let Some(stroke_el) = child(node, "stroke") {
        let stroke_node = first_element_child(stroke_el);
        let (weight, paint) = stroke_parts(stroke_node);
        strokes.push(StrokeStyleEntry {
            index: 1,
            weight,
            paint,
            stroke_raw_attrs: stroke_node.map_or_default(raw_attrs),
            raw_attrs: raw_attrs(stroke_el),
        });
    }
    let segments = if kind_name == "DOMOvalObject" {
        let start = opt_num(node, "startAngle", 0.0)?;
        let end = opt_num(node, "endAngle", 0.0)?;
        let inner = opt_num(node, "innerRadius", 0.0)?;
        if inner != 0.0 || (end - start).rem_euclid(360.0) != 0.0 {
            return None;
        }
        oval_segments(tx + tw / 2.0, ty + th / 2.0, tw / 2.0, th / 2.0)?
    } else {
        let mut radii = [0.0; 4];
        for (slot, attr_name) in radii.iter_mut().zip([
            "topLeftRadius",
            "topRightRadius",
            "bottomRightRadius",
            "bottomLeftRadius",
        ]) {
            *slot = opt_num(node, attr_name, 0.0)?.max(0.0) * 20.0;
        }
        if attr(node, "lockFlag") == Some("true") {
            radii = [radii[0]; 4];
        }
        rect_segments(tx, ty, tw, th, radii)?
    };
    if fills.is_empty() && strokes.is_empty() {
        return None;
    }
    let edge = ShapeEdge {
        fill_style_0: 0,
        fill_style_1: u16::from(!fills.is_empty()),
        stroke_style: u16::from(!strokes.is_empty()),
        segments,
        edges_raw: None,
        cubics_raw: None,
        decodable: true,
        alternate: false,
        raw_attrs: raw_attrs(node),
    };
    Some(Box::new(ShapeInterior {
        matrix,
        fills,
        strokes,
        edges: vec![edge],
    }))
}
