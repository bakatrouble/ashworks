//! `cubics` attribute decoding: cubic Bezier runs
//! (`!x y (anchor; c1 c2 end [approx entries]) [pt];` —
//! grammar as observed in real exports, Phoenix/JPEXS)
//! converted to quadratic `CurveTo` segments. Conversion
//! splits each cubic at its inflection parameters (roots of
//! cross(B', B''), a quadratic with coefficients from the
//! control-polygon edge crosses), then fits one quadratic per
//! piece, recursively splitting at t=0.5 while the deviation
//! at t=0.25/0.75 exceeds 0.5 twips (the tolerance Flash's own
//! writer targets for its `edges` approximations). The
//! approximation entries after each cubic are parsed and
//! ignored: the true cubic is decoded directly.

use crate::model::EdgeSegment;

/// Morph token `#<hex>[.<hexfraction>]`: the integer part is a
/// 24-bit sign-extended hex value and the fraction adds
/// `hexfraction / 16^digits` (standard fixed point).
pub(crate) fn morph_value(token: &str) -> Option<f64> {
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

/// One number in the edges/cubics DSLs: decimal or `#` hex
/// fixed point, leading spaces skipped.
pub(crate) fn read_edge_number(bytes: &[u8], pos: &mut usize) -> Option<f64> {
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
}

fn skip_spaces(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && bytes[*pos] == b' ' {
        *pos += 1;
    }
}

/// Comma-separated pair (cubic control/end points, anchor).
fn read_pair(bytes: &[u8], pos: &mut usize) -> Option<(f64, f64)> {
    let x = read_edge_number(bytes, pos)?;
    skip_spaces(bytes, pos);
    if bytes.get(*pos) != Some(&b',') {
        return None;
    }
    *pos += 1;
    let y = read_edge_number(bytes, pos)?;
    Some((x, y))
}

/// Space-separated pair (move point, approximation entries).
fn read_space_pair(bytes: &[u8], pos: &mut usize) -> Option<(f64, f64)> {
    let x = read_edge_number(bytes, pos)?;
    let y = read_edge_number(bytes, pos)?;
    Some((x, y))
}

type Pt = (f64, f64);
type Cubic = (Pt, Pt, Pt, Pt);

fn lerp(a: Pt, b: Pt, t: f64) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn split_cubic(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f64) -> (Cubic, Cubic) {
    let ab = lerp(p0, p1, t);
    let bc = lerp(p1, p2, t);
    let cd = lerp(p2, p3, t);
    let left_mid = lerp(ab, bc, t);
    let right_mid = lerp(bc, cd, t);
    let mid = lerp(left_mid, right_mid, t);
    ((p0, ab, left_mid, mid), (mid, right_mid, cd, p3))
}

fn cubic_at(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f64) -> Pt {
    let ab = lerp(p0, p1, t);
    let bc = lerp(p1, p2, t);
    let cd = lerp(p2, p3, t);
    lerp(lerp(ab, bc, t), lerp(bc, cd, t), t)
}

fn quad_at(p0: Pt, c: Pt, p2: Pt, t: f64) -> Pt {
    lerp(lerp(p0, c, t), lerp(c, p2, t), t)
}

/// Inflection parameters: roots in (0,1) of cross(B', B''),
/// whose coefficients in the control-edge crosses
/// a=cross(u,v), b=cross(u,w), c=cross(v,w) (u,v,w successive
/// control-polygon edges) are (a-b+c) t^2 + (b-2a) t + a.
fn inflection_ts(p0: Pt, p1: Pt, p2: Pt, p3: Pt) -> Vec<f64> {
    let cross = |u: Pt, v: Pt| u.0 * v.1 - u.1 * v.0;
    let sub = |a: Pt, b: Pt| (a.0 - b.0, a.1 - b.1);
    let (edge0, edge1, edge2) = (sub(p1, p0), sub(p2, p1), sub(p3, p2));
    let (cuv, cuw, cvw) = (
        cross(edge0, edge1),
        cross(edge0, edge2),
        cross(edge1, edge2),
    );
    let (alpha, beta, gamma) = (cuv - cuw + cvw, cuw - 2.0 * cuv, cuv);
    let mut roots = Vec::new();
    if alpha.abs() > 1e-12 {
        let disc = beta * beta - 4.0 * alpha * gamma;
        if disc >= 0.0 {
            for s in [-1.0f64, 1.0] {
                let t = (-beta + s * disc.sqrt()) / (2.0 * alpha);
                if t > 1e-9 && t < 1.0 - 1e-9 {
                    roots.push(t);
                }
            }
        }
    } else if beta.abs() > 1e-12 {
        let t = -gamma / beta;
        if t > 1e-9 && t < 1.0 - 1e-9 {
            roots.push(t);
        }
    }
    roots.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    roots.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    roots
}

const MAX_FIT_DEPTH: u32 = 24;
const FIT_TOLERANCE_TWIPS: f64 = 0.5;

fn fit_quad(p0: Pt, p1: Pt, p2: Pt, p3: Pt, depth: u32, out: &mut Vec<EdgeSegment>) -> Option<()> {
    // Midpoint-matching quadratic control.
    let ctrl = (
        (3.0 * p1.0 + 3.0 * p2.0 - p0.0 - p3.0) / 4.0,
        (3.0 * p1.1 + 3.0 * p2.1 - p0.1 - p3.1) / 4.0,
    );
    let dev = |t: f64| {
        let a = cubic_at(p0, p1, p2, p3, t);
        let b = quad_at(p0, ctrl, p3, t);
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
    };
    if dev(0.25) <= FIT_TOLERANCE_TWIPS && dev(0.75) <= FIT_TOLERANCE_TWIPS {
        out.push(EdgeSegment::CurveTo(ctrl.0, ctrl.1, p3.0, p3.1));
        return Some(());
    }
    if depth == 0 {
        return None;
    }
    let (l, r) = split_cubic(p0, p1, p2, p3, 0.5);
    fit_quad(l.0, l.1, l.2, l.3, depth - 1, out)?;
    fit_quad(r.0, r.1, r.2, r.3, depth - 1, out)
}

/// Convert one cubic Bezier to quadratic CurveTo segments.
pub(crate) fn cubic_to_quads(
    p0: Pt,
    p1: Pt,
    p2: Pt,
    p3: Pt,
    out: &mut Vec<EdgeSegment>,
) -> Option<()> {
    if [p0, p1, p2, p3]
        .iter()
        .any(|p| !p.0.is_finite() || !p.1.is_finite())
    {
        return None;
    }
    // Pieces carry global parameter ranges so each inflection
    // root splits its containing piece at the local parameter.
    let mut pieces: Vec<(f64, f64, Cubic)> = vec![(0.0, 1.0, (p0, p1, p2, p3))];
    for t in inflection_ts(p0, p1, p2, p3) {
        let idx = pieces.iter().position(|(a, b, _)| t > *a && t < *b)?;
        let (a, b, (q0, q1, q2, q3)) = pieces[idx];
        let (l, r) = split_cubic(q0, q1, q2, q3, (t - a) / (b - a));
        pieces[idx] = (a, t, l);
        pieces.insert(idx + 1, (t, b, r));
    }
    for (_, _, (q0, q1, q2, q3)) in pieces {
        if q0 == q1 && q1 == q2 && q2 == q3 {
            continue;
        }
        fit_quad(q0, q1, q2, q3, MAX_FIT_DEPTH, out)?;
    }
    Some(())
}

/// Decode a `cubics` string into absolute quad segments
/// (moves + CurveTo), or `None` when malformed/degenerate.
pub(crate) fn decode_cubics(raw: &str) -> Option<Vec<EdgeSegment>> {
    let bytes = raw.as_bytes();
    let mut pos = 0usize;
    let mut segments: Vec<EdgeSegment> = Vec::new();
    let mut pen: Option<Pt> = None;
    while pos < bytes.len() {
        skip_spaces(bytes, &mut pos);
        let b = *bytes.get(pos)?;
        match b {
            b'!' => {
                pos += 1;
                let p = read_space_pair(bytes, &mut pos)?;
                if pen != Some(p) {
                    segments.push(EdgeSegment::MoveTo(p.0, p.1));
                }
                pen = Some(p);
            }
            b'(' => {
                pos += 1;
                decode_run(bytes, &mut pos, &mut pen, &mut segments)?;
            }
            b';' => pos += 1,
            b'|' | b'/' => {
                pos += 1;
                let p = read_space_pair(bytes, &mut pos)?;
                segments.push(EdgeSegment::LineTo(p.0, p.1));
                pen = Some(p);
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

/// One `(...)` cubic run after the opening paren: optional
/// anchor, one cubic triple, approximation entries, close,
/// optional boundary point. Updates pen/segments in place.
fn decode_run(
    bytes: &[u8],
    pos: &mut usize,
    pen: &mut Option<Pt>,
    segments: &mut Vec<EdgeSegment>,
) -> Option<()> {
    skip_spaces(bytes, pos);
    // Optional anchor `x,y;` before the first cubic.
    if bytes.get(*pos) != Some(&b';') {
        let save = *pos;
        if let Some(anchor) = read_pair(bytes, pos) {
            skip_spaces(bytes, pos);
            if bytes.get(*pos) == Some(&b';') {
                *pos += 1;
                if *pen != Some(anchor) {
                    segments.push(EdgeSegment::MoveTo(anchor.0, anchor.1));
                    *pen = Some(anchor);
                }
            } else {
                *pos = save;
            }
        } else {
            *pos = save;
        }
    }
    skip_spaces(bytes, pos);
    if bytes.get(*pos) == Some(&b';') {
        *pos += 1;
    }
    let start = (*pen)?;
    let c1 = read_pair(bytes, pos)?;
    let c2 = read_pair(bytes, pos)?;
    let end = read_pair(bytes, pos)?;
    cubic_to_quads(start, c1, c2, end, segments)?;
    *pen = Some(end);
    skip_approximations(bytes, pos)?;
    // Optional boundary point then ';'.
    skip_spaces(bytes, pos);
    if bytes.get(*pos) == Some(&b';') {
        *pos += 1;
    } else if read_pair(bytes, pos).is_some() {
        skip_spaces(bytes, pos);
        if bytes.get(*pos) != Some(&b';') {
            return None;
        }
        *pos += 1;
    } else {
        return None;
    }
    Some(())
}

/// Approximation entries after a cubic triple, up to and
/// including ')': each entry is an optional Q/q/P/p letter
/// plus a space-separated point. Parsed and ignored.
fn skip_approximations(bytes: &[u8], pos: &mut usize) -> Option<()> {
    loop {
        skip_spaces(bytes, pos);
        match bytes.get(*pos) {
            Some(b')') => {
                *pos += 1;
                return Some(());
            }
            Some(b'Q' | b'q' | b'P' | b'p') => {
                *pos += 1;
                read_space_pair(bytes, pos)?;
            }
            Some(_) => {
                read_space_pair(bytes, pos)?;
            }
            None => return None,
        }
    }
}
