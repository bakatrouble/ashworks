#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "arc-length tables are small; fractions stay within [0, 1]"
)]
//! Arc-length measurement of closed outlines for hinted morph
//! resampling (Phoenix `Measured`): per-piece length tables,
//! fraction-of-the-way-round lookup, nearest-point search and
//! single-piece subcurves.

use crate::xfl_tween::lerp;
use flex_xfl::{EdgeSegment, ShapeEdge};

type Pt = (f64, f64);

/// Arc-length table steps per piece (Phoenix kSteps).
const STEPS: usize = 16;

/// One outline piece (line when `control` is `None`).
#[derive(Clone, Copy)]
pub(crate) struct Piece {
    pub(crate) start: Pt,
    pub(crate) control: Option<Pt>,
    pub(crate) end: Pt,
}

pub(crate) fn piece_point(piece: &Piece, t: f64) -> Pt {
    match piece.control {
        None => (
            lerp(piece.start.0, piece.end.0, t),
            lerp(piece.start.1, piece.end.1, t),
        ),
        Some(c) => {
            let mt = 1.0 - t;
            (
                mt * mt * piece.start.0 + 2.0 * mt * t * c.0 + t * t * piece.end.0,
                mt * mt * piece.start.1 + 2.0 * mt * t * c.1 + t * t * piece.end.1,
            )
        }
    }
}

/// de Casteljau split of a quadratic at `t`.
pub(crate) fn split_quad(p0: Pt, c: Pt, p2: Pt, t: f64) -> (Piece, Piece) {
    let mid = |a: Pt, b: Pt| (lerp(a.0, b.0, t), lerp(a.1, b.1, t));
    let left_c = mid(p0, c);
    let right_c = mid(c, p2);
    let on = mid(left_c, right_c);
    (
        Piece {
            start: p0,
            control: Some(left_c),
            end: on,
        },
        Piece {
            start: on,
            control: Some(right_c),
            end: p2,
        },
    )
}

/// Subcurve of one piece between parameters `t0..t1`.
fn piece_subcurve(piece: &Piece, t0: f64, t1: f64) -> Piece {
    match piece.control {
        None => Piece {
            start: piece_point(piece, t0),
            control: None,
            end: piece_point(piece, t1),
        },
        Some(c) => {
            if t0 <= 0.0 {
                split_quad(piece.start, c, piece.end, t1).0
            } else if t1 >= 1.0 {
                split_quad(piece.start, c, piece.end, t0).1
            } else {
                let right = split_quad(piece.start, c, piece.end, t0).1;
                let frac = (t1 - t0) / (1.0 - t0);
                match right.control {
                    Some(rc) => split_quad(right.start, rc, right.end, frac).0,
                    None => right,
                }
            }
        }
    }
}

/// Closed outline measured along its length (Phoenix `Measured`).
pub(crate) struct Measured {
    pieces: Vec<Piece>,
    starts: Vec<f64>,
    tables: Vec<Vec<f64>>,
    pub(crate) total: f64,
}

pub(crate) fn wrap01(u: f64) -> f64 {
    u.rem_euclid(1.0)
}

impl Measured {
    pub(crate) fn new(pieces: Vec<Piece>) -> Self {
        let mut starts = Vec::with_capacity(pieces.len());
        let mut tables = Vec::with_capacity(pieces.len());
        let mut total = 0.0;
        for piece in &pieces {
            let mut table = vec![0.0; STEPS + 1];
            let mut previous = piece.start;
            for i in 1..=STEPS {
                let p = piece_point(piece, i as f64 / STEPS as f64);
                table[i] = table[i - 1] + (p.0 - previous.0).hypot(p.1 - previous.1);
                previous = p;
            }
            starts.push(total);
            total += table[STEPS];
            tables.push(table);
        }
        Self {
            pieces,
            starts,
            tables,
            total,
        }
    }

    /// Piece-start fractions of the way round.
    pub(crate) fn anchors(&self) -> Vec<f64> {
        self.starts.iter().map(|s| s / self.total).collect()
    }

    /// Parameter `length` along one piece (table-interpolated).
    fn parameter(&self, piece: usize, length: f64) -> f64 {
        let table = &self.tables[piece];
        if length <= 0.0 || table[STEPS] <= 0.0 {
            return 0.0;
        }
        if length >= table[STEPS] {
            return 1.0;
        }
        let mut i = 0;
        while i + 1 < STEPS && table[i + 1] < length {
            i += 1;
        }
        let span = table[i + 1] - table[i];
        let fraction = if span > 0.0 {
            (length - table[i]) / span
        } else {
            0.0
        };
        (i as f64 + fraction) / STEPS as f64
    }

    fn locate(&self, length: f64) -> (usize, f64) {
        let piece = self.starts.iter().rposition(|s| *s <= length).unwrap_or(0);
        let t = self.parameter(piece, length - self.starts[piece]);
        (piece, t)
    }

    /// Point a fraction `u` of the way round (wraps).
    pub(crate) fn at(&self, u: f64) -> Pt {
        let (piece, t) = self.locate(wrap01(u) * self.total);
        piece_point(&self.pieces[piece], t)
    }

    /// Fraction of the way round nearest `p`, and that distance.
    pub(crate) fn nearest(&self, p: Pt) -> (f64, f64) {
        let dist = |q: Pt| (q.0 - p.0).hypot(q.1 - p.1);
        let mut best_u = 0.0;
        let mut best_d = f64::INFINITY;
        for i in 0..=256u32 {
            let u = f64::from(i) / 256.0;
            let d = dist(self.at(u));
            if d < best_d {
                best_u = u;
                best_d = d;
            }
        }
        let mut step = 1.0 / 256.0;
        for _ in 0..20 {
            step *= 0.5;
            for cand in [best_u - step, best_u + step] {
                let u = wrap01(cand);
                let d = dist(self.at(u));
                if d < best_d {
                    best_u = u;
                    best_d = d;
                }
            }
        }
        (best_u, best_d)
    }

    /// Subcurve between fractions `from..to` (within one piece;
    /// cuts at every anchor make intervals piece-local).
    pub(crate) fn part(&self, from: f64, to: f64) -> Piece {
        let middle = wrap01(f64::midpoint(from, to)) * self.total;
        let half = 0.5 * (to - from) * self.total;
        let (piece, _) = self.locate(middle);
        let begin = self.parameter(piece, middle - half - self.starts[piece]);
        let end = self.parameter(piece, middle + half - self.starts[piece]);
        piece_subcurve(&self.pieces[piece], begin, end)
    }
}

/// Pieces of one closed single-contour edge (`None` gates open
/// or multi-contour edges).
pub(crate) fn outline_pieces(edge: &ShapeEdge) -> Option<Vec<Piece>> {
    if !edge.decodable {
        return None;
    }
    let mut pieces = Vec::new();
    let mut current: Option<Pt> = None;
    for segment in &edge.segments {
        match *segment {
            EdgeSegment::MoveTo(x, y) => {
                if current.is_some() {
                    return None;
                }
                current = Some((x, y));
            }
            EdgeSegment::LineTo(x, y) => {
                let start = current?;
                pieces.push(Piece {
                    start,
                    control: None,
                    end: (x, y),
                });
                current = Some((x, y));
            }
            EdgeSegment::CurveTo(cx, cy, x, y) => {
                let start = current?;
                pieces.push(Piece {
                    start,
                    control: Some((cx, cy)),
                    end: (x, y),
                });
                current = Some((x, y));
            }
        }
    }
    let first = pieces.first()?;
    let last = pieces.last()?;
    if pieces.len() < 2
        || (last.end.0 - first.start.0).abs() > 1e-9
        || (last.end.1 - first.start.1).abs() > 1e-9
    {
        return None;
    }
    Some(pieces)
}
