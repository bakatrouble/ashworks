// SPDX-License-Identifier: LGPL-3.0-or-later
//! `accumulateCrossings` split from
//! `curve.rs` (Java `Curve.accumulateCrossings`
//! default + `Order0`/`Order1` overrides).

use super::crossings::Crossings;
use super::curve::Curve;

impl Curve {
    /// Accumulates crossings against `c` (Java
    /// `accumulateCrossings`; true on a hit).
    pub fn accumulate_crossings(&self, c: &mut Crossings) -> bool {
        match self {
            Self::Order0(curve) => {
                curve.x > c.get_x_lo()
                    && curve.x < c.get_x_hi()
                    && curve.y > c.get_y_lo()
                    && curve.y < c.get_y_hi()
            }
            Self::Order1(curve) => curve_accumulate_line_curve(curve, c),
            _ => self.accumulate_crossings_default(c),
        }
    }

    fn accumulate_crossings_default(&self, c: &mut Crossings) -> bool {
        let xhi = c.get_x_hi();
        if self.get_x_min() >= xhi {
            return false;
        }
        let xlo = c.get_x_lo();
        let ylo = c.get_y_lo();
        let yhi = c.get_y_hi();
        let y0 = self.get_y_top();
        let y1 = self.get_y_bot();
        let (mut tstart, ystart, tend, yend);
        if y0 < ylo {
            if y1 <= ylo {
                return false;
            }
            ystart = ylo;
            tstart = self.t_for_y(ylo);
        } else {
            if y0 >= yhi {
                return false;
            }
            ystart = y0;
            tstart = 0.0;
        }
        if y1 > yhi {
            yend = yhi;
            tend = self.t_for_y(yhi);
        } else {
            yend = y1;
            tend = 1.0;
        }
        let mut hit_lo = false;
        let mut hit_hi = false;
        loop {
            let x = self.x_for_t(tstart);
            if x < xhi {
                if hit_hi || x > xlo {
                    return true;
                }
                hit_lo = true;
            } else {
                if hit_lo {
                    return true;
                }
                hit_hi = true;
            }
            if tstart >= tend {
                break;
            }
            tstart = self.next_vertical(tstart, tend);
        }
        if hit_lo {
            c.record(ystart, yend, self.get_direction());
        }
        false
    }
}

fn curve_accumulate_line_curve(curve: &super::line_curve::Order1Curve, c: &mut Crossings) -> bool {
    let xlo = c.get_x_lo();
    let ylo = c.get_y_lo();
    let xhi = c.get_x_hi();
    let yhi = c.get_y_hi();
    if curve.xmin >= xhi {
        return false;
    }
    let (xstart, ystart, xend, yend);
    if curve.y0 < ylo {
        if curve.y1 <= ylo {
            return false;
        }
        ystart = ylo;
        xstart = curve.x_for_y(ylo);
    } else {
        if curve.y0 >= yhi {
            return false;
        }
        ystart = curve.y0;
        xstart = curve.x0;
    }
    if curve.y1 > yhi {
        yend = yhi;
        xend = curve.x_for_y(yhi);
    } else {
        yend = curve.y1;
        xend = curve.x1;
    }
    if xstart >= xhi && xend >= xhi {
        return false;
    }
    if xstart > xlo || xend > xlo {
        return true;
    }
    c.record(ystart, yend, curve.direction);
    false
}
