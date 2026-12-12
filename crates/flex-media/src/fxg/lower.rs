#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Java ShapeBuilder/ShapeHelper twip conversions: rint/trunc casts are contractual; coordinates are canvas-bounded"
)]
use super::emit::Transform;
use super::path::Seg;

const MAX_DELTA: i32 = 65535;

/// Which Java record builder a leaf's geometry goes through:
/// `Ellipse` → `ShapeBuilder` (delta `rint`, subdivision, rounding
/// correction); `Path` → `ShapeHelper` (trunc-absolute deltas) with
/// styles restated on every move (`setPathStyles`); everything else
/// → `ShapeHelper` with styles on the first record only (`setStyles`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LowerMode {
    Ellipse,
    Path,
    Helper,
}

fn rint(v: f64) -> i32 {
    v.round_ties_even() as i32
}

fn trunc(v: f64) -> i32 {
    v as i32
}

type Px = (f64, f64);

fn lerp(a: Px, b: Px, ratio: f64) -> Px {
    (a.0 + (b.0 - a.0) * ratio, a.1 + (b.1 - a.1) * ratio)
}

fn mid(a: Px, b: Px) -> Px {
    (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1))
}

/// Java's fixed 4-quadratic cubic approximation
/// (`ShapeBuilder.approximateCubicBezier` / `ShapeHelper.cubicToQuadratic`):
/// returns the four (control, anchor) pairs.
fn cubic_to_quads(p0: Px, c1: Px, c2: Px, p3: Px) -> [(Px, Px); 4] {
    let pa = lerp(p0, c1, 3.0 / 4.0);
    let pb = lerp(p3, c2, 3.0 / 4.0);
    let (dx, dy) = ((p3.0 - p0.0) / 16.0, (p3.1 - p0.1) / 16.0);
    let c1q = lerp(p0, c1, 3.0 / 8.0);
    let mut c2q = lerp(pa, pb, 3.0 / 8.0);
    c2q = (c2q.0 - dx, c2q.1 - dy);
    let mut c3q = lerp(pb, pa, 3.0 / 8.0);
    c3q = (c3q.0 + dx, c3q.1 + dy);
    let c4q = lerp(p3, c2, 3.0 / 8.0);
    let a1 = mid(c1q, c2q);
    let a2 = mid(pa, pb);
    let a3 = mid(c3q, c4q);
    [(c1q, a1), (c2q, a2), (c3q, a3), (c4q, p3)]
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "ShapeBuilder state fields mirror the Java builder (fill0/line selection, first-styled, closed)"
)]
struct Lower {
    transform: Transform,
    mode: LowerMode,
    fill0: bool,
    line: bool,
    styled_first: bool,
    records: Vec<swf::ShapeRecord>,
    // ShapeBuilder-mode state (pixel space, doubles like Java).
    pen: Px,
    origin: Px,
    last_move: Px,
    dx_sum: i32,
    dy_sum: i32,
    closed: bool,
    contour_start: Option<Px>,
}

impl Lower {
    fn px(&self, x: f32, y: f32) -> Px {
        let (px, py) = self.transform.apply(x, y);
        (f64::from(px), f64::from(py))
    }

    fn straight_rec(&mut self, dx: i32, dy: i32) {
        self.records.push(swf::ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::new(dx), swf::Twips::new(dy)),
        });
    }

    fn curved_rec(&mut self, cdx: i32, cdy: i32, adx: i32, ady: i32) {
        self.records.push(swf::ShapeRecord::CurvedEdge {
            control_delta: swf::PointDelta::new(swf::Twips::new(cdx), swf::Twips::new(cdy)),
            anchor_delta: swf::PointDelta::new(swf::Twips::new(adx), swf::Twips::new(ady)),
        });
    }

    /// `ShapeBuilder.addLineSubdivideAware`: recursive floor/ceil halves.
    fn sb_line(&mut self, x: i32, y: i32) {
        if x.abs() > MAX_DELTA || y.abs() > MAX_DELTA {
            let left = (
                (f64::from(x) / 2.0).floor() as i32,
                (f64::from(y) / 2.0).floor() as i32,
            );
            let right = (
                (f64::from(x) / 2.0).ceil() as i32,
                (f64::from(y) / 2.0).ceil() as i32,
            );
            self.sb_line(left.0, left.1);
            self.sb_line(right.0, right.1);
        } else {
            self.straight_rec(x, y);
        }
    }

    /// `ShapeHelper.straightEdge`: dominant-axis segment split.
    fn sh_line(&mut self, from: Px, to: Px) {
        let dx = trunc(to.0 * 20.0) - trunc(from.0 * 20.0);
        let dy = trunc(to.1 * 20.0) - trunc(from.1 * 20.0);
        let (adx, ady) = (dx.abs(), dy.abs());
        let segments = if adx > MAX_DELTA && adx > ady {
            adx / MAX_DELTA + 1
        } else if ady > MAX_DELTA && ady > adx {
            ady / MAX_DELTA + 1
        } else {
            self.straight_rec(dx, dy);
            return;
        };
        let (x_seg, y_seg) = (dx / segments, dy / segments);
        for i in 0..segments {
            if i == segments - 1 {
                self.straight_rec(dx - x_seg * (segments - 1), dy - y_seg * (segments - 1));
            } else {
                self.straight_rec(x_seg, y_seg);
            }
        }
    }

    fn curve_deltas(p0: Px, c: Px, a: Px) -> (i32, i32, i32, i32) {
        (
            rint((c.0 - p0.0) * 20.0),
            rint((c.1 - p0.1) * 20.0),
            rint((a.0 - c.0) * 20.0),
            rint((a.1 - c.1) * 20.0),
        )
    }

    /// `ShapeBuilder.addCurveSubdivideAware`; returns the full deltas.
    fn sb_curve(&mut self, p0: Px, c: Px, a: Px) -> (i32, i32, i32, i32) {
        let d = Self::curve_deltas(p0, c, a);
        if d.0.abs() > MAX_DELTA
            || d.1.abs() > MAX_DELTA
            || d.2.abs() > MAX_DELTA
            || d.3.abs() > MAX_DELTA
        {
            let left_ctrl = mid(p0, c);
            let right_ctrl = mid(c, a);
            let join = mid(left_ctrl, right_ctrl);
            self.sb_curve(p0, left_ctrl, join);
            self.sb_curve(join, right_ctrl, a);
        } else {
            self.curved_rec(d.0, d.1, d.2, d.3);
        }
        d
    }

    fn sb_quad(&mut self, ctrl: Px, anchor: Px) {
        let d = self.sb_curve(self.pen, ctrl, anchor);
        self.dx_sum += d.2 + d.0;
        self.dy_sum += d.3 + d.1;
        self.pen = anchor;
    }

    fn sh_quad(&mut self, ctrl: Px, anchor: Px) {
        let start = self.pen;
        let dcx = trunc(ctrl.0 * 20.0) - trunc(start.0 * 20.0);
        let dcy = trunc(ctrl.1 * 20.0) - trunc(start.1 * 20.0);
        let dax = trunc(anchor.0 * 20.0) - trunc(ctrl.0 * 20.0);
        let day = trunc(anchor.1 * 20.0) - trunc(ctrl.1 * 20.0);
        self.curved_rec(dcx, dcy, dax, day);
        self.pen = anchor;
    }

    fn quad(&mut self, ctrl: Px, anchor: Px) {
        if self.mode == LowerMode::Ellipse {
            self.sb_quad(ctrl, anchor);
        } else {
            self.sh_quad(ctrl, anchor);
        }
    }

    fn cubic(&mut self, c1: Px, c2: Px, end: Px) {
        for (ctrl, anchor) in cubic_to_quads(self.pen, c1, c2, end) {
            self.quad(ctrl, anchor);
        }
    }

    fn straight(&mut self, to: Px) {
        if self.mode == LowerMode::Ellipse {
            let (dx, dy) = ((to.0 - self.pen.0) * 20.0, (to.1 - self.pen.1) * 20.0);
            if dx != 0.0 || dy != 0.0 {
                let (idx, idy) = (rint(dx), rint(dy));
                self.sb_line(idx, idy);
                self.dx_sum += idx;
                self.dy_sum += idy;
            }
        } else {
            self.sh_line(self.pen, to);
        }
        self.pen = to;
    }

    fn correct_rounding(&mut self) {
        if self.closed && (self.dx_sum != 0 || self.dy_sum != 0) {
            let (dx, dy) = (-self.dx_sum, -self.dy_sum);
            self.sb_line(dx, dy);
            self.dx_sum = 0;
            self.dy_sum = 0;
        }
    }

    fn move_to(&mut self, to: Px) {
        if self.mode == LowerMode::Ellipse {
            self.correct_rounding();
        }
        let move_to = if self.mode == LowerMode::Ellipse {
            (
                rint((to.0 - self.origin.0) * 20.0),
                rint((to.1 - self.origin.1) * 20.0),
            )
        } else {
            (trunc(to.0 * 20.0), trunc(to.1 * 20.0))
        };
        // Java `setStyles` (first record) vs `setPathStyles` (Path:
        // every move restates fill0/line).
        let styled = self.mode == LowerMode::Path || !self.styled_first;
        self.styled_first = true;
        self.records.push(swf::ShapeRecord::StyleChange(Box::new(
            swf::StyleChangeData {
                move_to: Some(swf::Point::new(
                    swf::Twips::new(move_to.0),
                    swf::Twips::new(move_to.1),
                )),
                fill_style_0: (styled && self.fill0).then_some(1),
                fill_style_1: None,
                line_style: (styled && self.line).then_some(1),
                new_styles: None,
            },
        )));
        if self.mode == LowerMode::Ellipse {
            self.dx_sum = 0;
            self.dy_sum = 0;
            self.closed = false;
            self.last_move = to;
        }
        self.pen = to;
        self.contour_start = Some(to);
    }

    fn close(&mut self) {
        if self.mode == LowerMode::Ellipse {
            self.closed = true;
            let (dx, dy) = (
                (self.last_move.0 - self.pen.0) * 20.0,
                (self.last_move.1 - self.pen.1) * 20.0,
            );
            self.pen = self.last_move;
            if dx != 0.0 || dy != 0.0 {
                let (idx, idy) = (rint(dx), rint(dy));
                self.sb_line(idx, idy);
                self.dx_sum += idx;
                self.dy_sum += idy;
            }
        } else if let Some(start) = self.contour_start {
            self.sh_line(self.pen, start);
            self.pen = start;
        }
        self.contour_start = None;
    }

    fn seg(&mut self, seg: &Seg) {
        match *seg {
            Seg::Move(x, y) => self.move_to(self.px(x, y)),
            Seg::Line(x, y) => self.straight(self.px(x, y)),
            Seg::Quad(cx, cy, x, y) => {
                let (ctrl, anchor) = (self.px(cx, cy), self.px(x, y));
                self.quad(ctrl, anchor);
            }
            Seg::Cubic(c1x, c1y, c2x, c2y, x, y) => {
                let (c1, c2, end) = (self.px(c1x, c1y), self.px(c2x, c2y), self.px(x, y));
                self.cubic(c1, c2, end);
            }
            Seg::Close => self.close(),
        }
    }
}

/// Lower a leaf's segment stream to SWF shape records (no style
/// declarations — `fill0`/`line` only select style 1 on move records).
pub(crate) fn lower_records(
    segs: &[Seg],
    t: &Transform,
    mode: LowerMode,
    fill0: bool,
    line: bool,
) -> Vec<swf::ShapeRecord> {
    let origin = {
        let (ox, oy) = t.apply(0.0, 0.0);
        (f64::from(ox), f64::from(oy))
    };
    let mut lower = Lower {
        transform: *t,
        mode,
        fill0,
        line,
        styled_first: false,
        records: Vec::new(),
        pen: origin,
        origin,
        last_move: origin,
        dx_sum: 0,
        dy_sum: 0,
        closed: false,
        contour_start: None,
    };
    for seg in segs {
        lower.seg(seg);
    }
    if mode == LowerMode::Ellipse {
        lower.correct_rounding();
    }
    lower.records
}
