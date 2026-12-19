#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "arc subdivision counts are tiny (quarter-circle runs); segment-index ratios stay exact in f32"
)]
use super::path::Seg;

// ---------------------------------------------------------------------------
// Path-data parsing: SVG command stream → segment runs
// ---------------------------------------------------------------------------

/// One flattened cubic segment (control1, control2, endpoint).
type CubicSegment = (f32, f32, f32, f32, f32, f32);

#[derive(Debug, Clone, Copy)]
enum Tok {
    Cmd(char),
    Num(f32),
}

/// Split raw path data into command/number tokens (whitespace, commas and
/// other separators dropped; `-` starts a new number unless an exponent).
fn tokenize_path_data(data: &str) -> Result<Vec<Tok>, String> {
    let mut toks: Vec<Tok> = Vec::new();
    let mut chars = data.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_alphabetic() {
            toks.push(Tok::Cmd(c));
            chars.next();
        } else if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
            let mut num = String::new();
            // A '-' starts a new number unless it is an exponent sign.
            let mut first = true;
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' || (!first && (d == 'e' || d == 'E')) {
                    num.push(d);
                    chars.next();
                    first = false;
                } else if (d == '-' || d == '+') && !first && !num.is_empty() {
                    let last = num.chars().last().unwrap_or(' ');
                    if last == 'e' || last == 'E' {
                        num.push(d);
                        chars.next();
                        first = false;
                    } else {
                        break;
                    }
                } else if (d == '-' || d == '+') && first {
                    num.push(d);
                    chars.next();
                    first = false;
                } else {
                    break;
                }
            }
            if num == "-" || num == "+" || num == "." || num.is_empty() {
                return Err(format!("bad number in path data near {num:?}"));
            }
            toks.push(Tok::Num(
                num.parse::<f32>()
                    .map_err(|_| format!("bad number in path data: {num:?}"))?,
            ));
        } else {
            // Commas, whitespace, and any other separators.
            chars.next();
        }
    }
    Ok(toks)
}

/// Command-stream cursor: pen, subpath start, and the reflection anchors
/// for smooth (`S`/`T`) commands.
struct PathParser {
    toks: Vec<Tok>,
    pos: usize,
    cmd: char,
    pen: (f32, f32),
    start: (f32, f32),
    last_cubic: (f32, f32),
    last_quad: (f32, f32),
    last_cmd: char,
    segs: Vec<Seg>,
}

impl PathParser {
    fn take(&mut self, n: usize) -> Result<Vec<f32>, String> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            match self.toks.get(self.pos) {
                Some(Tok::Num(v)) => {
                    out.push(*v);
                    self.pos += 1;
                }
                other => return Err(format!("path data: expected number, saw {other:?}")),
            }
        }
        Ok(out)
    }

    /// Absolute point, or pen-relative for lowercase commands.
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        if self.cmd.is_ascii_lowercase() {
            (self.pen.0 + x, self.pen.1 + y)
        } else {
            (x, y)
        }
    }

    fn move_to(&mut self) -> Result<(), String> {
        let v = self.take(2)?;
        let p = self.point(v[0], v[1]);
        self.segs.push(Seg::Move(p.0, p.1));
        self.pen = p;
        self.start = p;
        self.last_cubic = p;
        self.last_quad = p;
        Ok(())
    }

    fn line_to(&mut self) -> Result<(), String> {
        let v = self.take(2)?;
        let p = self.point(v[0], v[1]);
        self.segs.push(Seg::Line(p.0, p.1));
        self.pen = p;
        self.last_cubic = p;
        self.last_quad = p;
        Ok(())
    }

    fn h_line_to(&mut self) -> Result<(), String> {
        let v = self.take(1)?;
        let p = if self.cmd.is_ascii_lowercase() {
            (self.pen.0 + v[0], self.pen.1)
        } else {
            (v[0], self.pen.1)
        };
        self.segs.push(Seg::Line(p.0, p.1));
        self.pen = p;
        self.last_cubic = p;
        self.last_quad = p;
        Ok(())
    }

    fn v_line_to(&mut self) -> Result<(), String> {
        let v = self.take(1)?;
        let p = if self.cmd.is_ascii_lowercase() {
            (self.pen.0, self.pen.1 + v[0])
        } else {
            (self.pen.0, v[0])
        };
        self.segs.push(Seg::Line(p.0, p.1));
        self.pen = p;
        self.last_cubic = p;
        self.last_quad = p;
        Ok(())
    }

    fn cubic_to(&mut self) -> Result<(), String> {
        let v = self.take(6)?;
        let c1 = self.point(v[0], v[1]);
        let c2 = self.point(v[2], v[3]);
        let p = self.point(v[4], v[5]);
        self.segs.push(Seg::Cubic(c1.0, c1.1, c2.0, c2.1, p.0, p.1));
        self.last_cubic = c2;
        self.last_quad = p;
        self.pen = p;
        Ok(())
    }

    fn smooth_cubic_to(&mut self) -> Result<(), String> {
        let v = self.take(4)?;
        let c1 = if self.last_cmd == 'C' || self.last_cmd == 'S' {
            (
                2.0 * self.pen.0 - self.last_cubic.0,
                2.0 * self.pen.1 - self.last_cubic.1,
            )
        } else {
            self.pen
        };
        let c2 = self.point(v[0], v[1]);
        let p = self.point(v[2], v[3]);
        self.segs.push(Seg::Cubic(c1.0, c1.1, c2.0, c2.1, p.0, p.1));
        self.last_cubic = c2;
        self.last_quad = p;
        self.pen = p;
        Ok(())
    }

    fn quad_to(&mut self) -> Result<(), String> {
        let v = self.take(4)?;
        let c = self.point(v[0], v[1]);
        let p = self.point(v[2], v[3]);
        self.segs.push(Seg::Quad(c.0, c.1, p.0, p.1));
        self.last_quad = c;
        self.last_cubic = p;
        self.pen = p;
        Ok(())
    }

    fn smooth_quad_to(&mut self) -> Result<(), String> {
        let v = self.take(2)?;
        let c = if self.last_cmd == 'Q' || self.last_cmd == 'T' {
            (
                2.0 * self.pen.0 - self.last_quad.0,
                2.0 * self.pen.1 - self.last_quad.1,
            )
        } else {
            self.pen
        };
        let p = self.point(v[0], v[1]);
        self.segs.push(Seg::Quad(c.0, c.1, p.0, p.1));
        self.last_quad = c;
        self.last_cubic = p;
        self.pen = p;
        Ok(())
    }

    fn arc_to(&mut self) -> Result<(), String> {
        let v = self.take(7)?;
        let p = self.point(v[5], v[6]);
        for cubic in arc_to_cubics(self.pen, v[0], v[1], v[2], v[3] != 0.0, v[4] != 0.0, p) {
            self.segs.push(Seg::Cubic(
                cubic.0, cubic.1, cubic.2, cubic.3, cubic.4, cubic.5,
            ));
        }
        self.last_cubic = p;
        self.last_quad = p;
        self.pen = p;
        Ok(())
    }

    fn run(&mut self) -> Result<Vec<Seg>, String> {
        while self.pos < self.toks.len() {
            match self.toks[self.pos] {
                Tok::Cmd(c) => {
                    self.cmd = c;
                    self.pos += 1;
                    if c == 'Z' || c == 'z' {
                        self.segs.push(Seg::Close);
                        self.pen = self.start;
                        self.last_cmd = ' ';
                        continue;
                    }
                }
                Tok::Num(_) => {
                    // Implicit repeat of the previous command (M becomes L, a
                    // bare number after Z starts a new subpath).
                    if self.cmd == 'M' {
                        self.cmd = 'L';
                    } else if self.cmd == 'm' {
                        self.cmd = 'l';
                    } else if self.cmd == 'Z' || self.cmd == 'z' {
                        self.cmd = 'M';
                    }
                }
            }
            let upper = self.cmd.to_ascii_uppercase();
            match upper {
                'M' => self.move_to()?,
                'L' => self.line_to()?,
                'H' => self.h_line_to()?,
                'V' => self.v_line_to()?,
                'C' => self.cubic_to()?,
                'S' => self.smooth_cubic_to()?,
                'Q' => self.quad_to()?,
                'T' => self.smooth_quad_to()?,
                'A' => self.arc_to()?,
                other => return Err(format!("unsupported path command {other}")),
            }
            self.last_cmd = upper;
        }
        Ok(std::mem::take(&mut self.segs))
    }
}

/// Full SVG-style path-data parser (FXG embeds SVG path syntax):
/// M/L/H/V/C/S/Q/T/A/Z, absolute + relative, implicit repeats.
pub(crate) fn parse_path_data(data: &str) -> Result<Vec<Seg>, String> {
    let toks = tokenize_path_data(data)?;
    PathParser {
        toks,
        pos: 0,
        cmd: 'M',
        pen: (0.0, 0.0),
        start: (0.0, 0.0),
        last_cubic: (0.0, 0.0),
        last_quad: (0.0, 0.0),
        last_cmd: ' ',
        segs: Vec::new(),
    }
    .run()
}

/// SVG endpoint-parameterized arc → cubic Bézier runs (spec F.6.5), with the
/// FXG/SVG correction for out-of-range radii.
fn arc_to_cubics(
    from: (f32, f32),
    rx: f32,
    ry: f32,
    x_rot_deg: f32,
    large_arc: bool,
    sweep: bool,
    to: (f32, f32),
) -> Vec<CubicSegment> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        return Vec::new();
    }
    let phi = x_rot_deg.to_radians();
    let (cos_phi, sin_phi) = (phi.cos(), phi.sin());
    let dx = (from.0 - to.0) / 2.0;
    let dy = (from.1 - to.1) / 2.0;
    let (x1p, y1p) = (cos_phi * dx + sin_phi * dy, -sin_phi * dx + cos_phi * dy);
    let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let factor = if den == 0.0 { 0.0 } else { (num / den).sqrt() };
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let (cxp, cyp) = (
        sign * factor * rx * y1p / ry,
        -sign * factor * ry * x1p / rx,
    );
    let (cx, cy) = (
        cos_phi * cxp - sin_phi * cyp + f32::midpoint(from.0, to.0),
        sin_phi * cxp + cos_phi * cyp + f32::midpoint(from.1, to.1),
    );
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let dot = ux * vx + uy * vy;
        let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
        let mut a = if len == 0.0 {
            0.0
        } else {
            (dot / len).clamp(-1.0, 1.0).acos()
        };
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && delta > 0.0 {
        delta -= 2.0 * std::f32::consts::PI;
    } else if sweep && delta < 0.0 {
        delta += 2.0 * std::f32::consts::PI;
    }
    let segments = ((delta.abs() / (std::f32::consts::PI / 2.0)).ceil() as usize).max(1);
    let mut out = Vec::with_capacity(segments);
    for i in 0..segments {
        let t1 = theta1 + delta * i as f32 / segments as f32;
        let t2 = theta1 + delta * (i + 1) as f32 / segments as f32;
        let alpha = 4.0 / 3.0 * ((t2 - t1) / 4.0).tan();
        let p1 = (t1.cos(), t1.sin());
        let p2 = (t2.cos(), t2.sin());
        // Unit-circle cubic in rotated/scaled frame, then unrotated.
        let map = |(ux, uy): (f32, f32)| {
            let (x, y) = (rx * ux, ry * uy);
            (
                cos_phi * x - sin_phi * y + cx,
                sin_phi * x + cos_phi * y + cy,
            )
        };
        let c1 = map((p1.0 - alpha * p1.1, p1.1 + alpha * p1.0));
        let c2 = map((p2.0 + alpha * p2.1, p2.1 - alpha * p2.0));
        let e2 = map(p2);
        out.push((c1.0, c1.1, c2.0, c2.1, e2.0, e2.1));
    }
    out
}
