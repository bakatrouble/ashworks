//! `DOMRectangleObject`/`DOMOvalObject` synthesis: authored
//! box geometry (pixels, `x`/`y` = top-left per JPEXS schema
//! observation) becomes an ordinary shape interior in twips
//! (x20), with `<fill>`/`<stroke>` children as single-entry
//! style tables and the element matrix as the shape matrix.
//! Rectangle corners are quadratic arcs (negative radius =
//! square corner, per Phoenix observation); adjacent radii
//! overflowing an edge gate. Ovals: angles in degrees
//! clockwise from three o'clock, equal start/end = the
//! whole oval (Adobe JSFL range 0..=360); `innerRadius` is
//! a percentage of the oval size, 0..=99 (same source).
//! Arcs split at quadrant boundaries into kappa cubics
//! converted through the cubics converter. A partial oval
//! with `closePath` (default selected, Adobe manual) closes
//! through the center (pie slice); with an inner radius it
//! closes as a ring segment. An open partial path draws
//! only the stroke (no fill, same manual). A full donut is
//! the outer loop plus the counter-clockwise inner loop.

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

/// Ellipse center + radii in twips.
#[derive(Clone, Copy)]
struct Ellipse {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
}

impl Ellipse {
    /// Point on the ellipse at `deg` (clockwise from east,
    /// y-down); quadrant angles snap to exact extremes so
    /// full-oval quadrant points stay exact.
    fn pt(self, deg: f64) -> Pt {
        match deg.rem_euclid(360.0) {
            0.0 => (self.cx + self.rx, self.cy),
            90.0 => (self.cx, self.cy + self.ry),
            180.0 => (self.cx - self.rx, self.cy),
            270.0 => (self.cx, self.cy - self.ry),
            _ => {
                let (sin, cos) = deg.to_radians().sin_cos();
                (self.cx + self.rx * cos, self.cy + self.ry * sin)
            }
        }
    }

    /// One signed arc segment of at most a quadrant as a
    /// kappa cubic (unit-circle cubic under the ellipse
    /// affine map; `k = 4/3 * tan(delta/4)`, the canonical
    /// 0.55228... at 90 degrees) through the cubics
    /// converter.
    fn segment(self, a1: f64, a2: f64, pen: &mut Pt, seg: &mut Vec<EdgeSegment>) -> Option<()> {
        let k = 4.0 / 3.0 * ((a2 - a1).to_radians() / 4.0).tan();
        let (s1, c1) = a1.to_radians().sin_cos();
        let cp1 = (pen.0 - self.rx * k * s1, pen.1 + self.ry * k * c1);
        let end = self.pt(a2);
        let (s2, c2) = a2.to_radians().sin_cos();
        let cp2 = (end.0 + self.rx * k * s2, end.1 - self.ry * k * c2);
        crate::cubics::cubic_to_quads(*pen, cp1, cp2, end, seg)?;
        *pen = end;
        Some(())
    }

    /// Arc from `start_deg` with signed `sweep_deg`, split
    /// at quadrant boundaries; optionally opens a new
    /// subpath at the arc start (else continues it).
    fn arc_into(
        self,
        start_deg: f64,
        sweep_deg: f64,
        move_first: bool,
        seg: &mut Vec<EdgeSegment>,
    ) -> Option<Pt> {
        let mut pen = self.pt(start_deg);
        if move_first {
            seg.push(EdgeSegment::MoveTo(pen.0, pen.1));
        }
        let end_deg = start_deg + sweep_deg;
        let mut points = vec![start_deg];
        if sweep_deg >= 0.0 {
            let mut boundary = ((start_deg / 90.0).floor() + 1.0) * 90.0;
            while boundary < end_deg {
                points.push(boundary);
                boundary += 90.0;
            }
        } else {
            let mut boundary = ((start_deg / 90.0).ceil() - 1.0) * 90.0;
            while boundary > end_deg {
                points.push(boundary);
                boundary -= 90.0;
            }
        }
        points.push(end_deg);
        for window in points.windows(2) {
            self.segment(window[0], window[1], &mut pen, seg)?;
        }
        Some(pen)
    }
}

/// Oval outline segments plus whether the path carries
/// its fill (open partial paths suppress it; see module
/// docs). Equal angles draw the whole oval.
fn oval_outline(
    outer: Ellipse,
    start_deg: f64,
    end_deg: f64,
    inner_pct: f64,
    close_path: bool,
) -> Option<(Vec<EdgeSegment>, bool)> {
    let swept = (end_deg - start_deg).rem_euclid(360.0);
    let full = swept == 0.0;
    let sweep = if full { 360.0 } else { swept };
    let mut seg = Vec::new();
    if inner_pct == 0.0 {
        outer.arc_into(start_deg, sweep, true, &mut seg)?;
        if full {
            return Some((seg, true));
        }
        if close_path {
            let start_pt = outer.pt(start_deg);
            seg.push(EdgeSegment::LineTo(outer.cx, outer.cy));
            seg.push(EdgeSegment::LineTo(start_pt.0, start_pt.1));
            return Some((seg, true));
        }
        return Some((seg, false));
    }
    let inner = Ellipse {
        cx: outer.cx,
        cy: outer.cy,
        rx: outer.rx * inner_pct / 100.0,
        ry: outer.ry * inner_pct / 100.0,
    };
    if !(inner.rx > 0.0 && inner.ry > 0.0) {
        return None;
    }
    outer.arc_into(start_deg, sweep, true, &mut seg)?;
    if full {
        // Counter-clockwise inner loop: the hole.
        inner.arc_into(start_deg, -360.0, true, &mut seg)?;
        return Some((seg, true));
    }
    if close_path {
        let inner_end = inner.pt(start_deg + sweep);
        seg.push(EdgeSegment::LineTo(inner_end.0, inner_end.1));
        inner.arc_into(start_deg + sweep, -sweep, false, &mut seg)?;
        let start_pt = outer.pt(start_deg);
        seg.push(EdgeSegment::LineTo(start_pt.0, start_pt.1));
        return Some((seg, true));
    }
    inner.arc_into(start_deg, sweep, true, &mut seg)?;
    Some((seg, false))
}

/// `closePath` attr: absent defaults selected (Adobe
/// manual); unparseable spellings gate.
fn close_path_of(node: Node) -> Option<bool> {
    match attr(node, "closePath") {
        None => Some(true),
        Some(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        },
    }
}

/// Synthesize a shape interior for one primitive element node,
/// or `None` when the authored form gates (bad box, out-of-
/// range oval angles/inner radius, overflowing radii,
/// unparseable numerics).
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
    let (segments, filled) = if kind_name == "DOMOvalObject" {
        let start = opt_num(node, "startAngle", 0.0)?;
        let end = opt_num(node, "endAngle", 0.0)?;
        let inner = opt_num(node, "innerRadius", 0.0)?;
        // JSFL acceptable ranges: angles 0..=360, inner
        // radius percentage 0..=99; outside gates.
        if !(0.0..=360.0).contains(&start)
            || !(0.0..=360.0).contains(&end)
            || !(0.0..=99.0).contains(&inner)
        {
            return None;
        }
        oval_outline(
            Ellipse {
                cx: tx + tw / 2.0,
                cy: ty + th / 2.0,
                rx: tw / 2.0,
                ry: th / 2.0,
            },
            start,
            end,
            inner,
            close_path_of(node)?,
        )?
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
        (rect_segments(tx, ty, tw, th, radii)?, true)
    };
    if fills.is_empty() && strokes.is_empty() {
        return None;
    }
    let edge = ShapeEdge {
        fill_style_0: 0,
        fill_style_1: u16::from(filled && !fills.is_empty()),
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
