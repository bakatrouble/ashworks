// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.Curve`
//! (Java abstract class → enum over the
//! `Order{0,1,2,3}` data structs; identity-
//! sensitive operations take `&Rc<Curve>`).
//! Path/rect crossing statics live in
//! `curve_crossings_path`, ordering in
//! `curve_compare`.

#![allow(
    clippy::float_cmp,
    reason = "Java source compares doubles exactly (==/!=) at these sites"
)]

use std::rc::Rc;

use super::order0::Order0Curve;
use super::order1::Order1Curve;
use super::order2::Order2Curve;
use super::order3::Order3Curve;

/// Y-increasing direction (Java `INCREASING`).
pub const INCREASING: i32 = 1;
/// Y-decreasing direction (Java `DECREASING`).
pub const DECREASING: i32 = -1;
/// Rect-crossing sentinel (Java
/// `RECT_INTERSECTS`).
pub const RECT_INTERSECTS: i32 = i32::MIN;

/// Curve (Java `Curve` hierarchy as one enum).
#[derive(Debug, Clone)]
pub enum Curve {
    /// Order 0 point (Java `Order0`).
    Order0(Order0Curve),
    /// Order 1 line (Java `Order1`).
    Order1(Order1Curve),
    /// Order 2 quadratic (Java `Order2`).
    Order2(Order2Curve),
    /// Order 3 cubic (Java `Order3`).
    Order3(Order3Curve),
}

impl Curve {
    /// Curve order (Java `getOrder`).
    #[must_use]
    pub fn get_order(&self) -> i32 {
        match self {
            Self::Order0(_) => 0,
            Self::Order1(_) => 1,
            Self::Order2(_) => 2,
            Self::Order3(_) => 3,
        }
    }

    /// Travel direction (Java `direction` field;
    /// Order0 is `INCREASING` upstream).
    #[must_use]
    pub fn get_direction(&self) -> i32 {
        match self {
            Self::Order0(_) => INCREASING,
            Self::Order1(c) => c.direction,
            Self::Order2(c) => c.direction,
            Self::Order3(c) => c.direction,
        }
    }

    /// Same curve with `direction`, identity
    /// preserved when already matching (Java
    /// `getWithDirection`).
    #[must_use]
    pub fn with_direction(rc: &Rc<Curve>, direction: i32) -> Rc<Curve> {
        if rc.get_direction() == direction {
            Rc::clone(rc)
        } else {
            Self::reversed(rc)
        }
    }

    /// Reversed curve (Java `getReversedCurve`).
    #[must_use]
    pub fn reversed(rc: &Rc<Curve>) -> Rc<Curve> {
        match &**rc {
            Curve::Order0(_) => Rc::clone(rc),
            Curve::Order1(c) => c.reversed(),
            Curve::Order2(c) => c.reversed(),
            Curve::Order3(c) => c.reversed(),
        }
    }

    /// Sub-curve (Java `getSubCurve`); full-range
    /// requests keep identity via
    /// `with_direction`.
    #[must_use]
    pub fn sub_curve(rc: &Rc<Curve>, ystart: f64, yend: f64, dir: i32) -> Rc<Curve> {
        let (ytop, ybot) = (rc.get_y_top(), rc.get_y_bot());
        if ystart <= ytop && yend >= ybot {
            return Self::with_direction(rc, dir);
        }
        match &**rc {
            Curve::Order0(_) => Rc::clone(rc),
            Curve::Order1(c) => c.sub_curve(ystart, yend, dir),
            Curve::Order2(c) => c.sub_curve(ystart, yend, dir),
            Curve::Order3(c) => c.sub_curve(ystart, yend, dir),
        }
    }

    /// Top X (Java `getXTop`).
    #[must_use]
    pub fn get_x_top(&self) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => c.x0,
            Self::Order2(c) => c.x0,
            Self::Order3(c) => c.x0,
        }
    }

    /// Top Y (Java `getYTop`).
    #[must_use]
    pub fn get_y_top(&self) -> f64 {
        match self {
            Self::Order0(c) => c.y,
            Self::Order1(c) => c.y0,
            Self::Order2(c) => c.y0,
            Self::Order3(c) => c.y0,
        }
    }

    /// Bottom X (Java `getXBot`).
    #[must_use]
    pub fn get_x_bot(&self) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => c.x1,
            Self::Order2(c) => c.x1,
            Self::Order3(c) => c.x1,
        }
    }

    /// Bottom Y (Java `getYBot`).
    #[must_use]
    pub fn get_y_bot(&self) -> f64 {
        match self {
            Self::Order0(c) => c.y,
            Self::Order1(c) => c.y1,
            Self::Order2(c) => c.y1,
            Self::Order3(c) => c.y1,
        }
    }

    /// Min X (Java `getXMin`).
    #[must_use]
    pub fn get_x_min(&self) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => c.xmin,
            Self::Order2(c) => c.xmin,
            Self::Order3(c) => c.xmin,
        }
    }

    /// Max X (Java `getXMax`).
    #[must_use]
    pub fn get_x_max(&self) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => c.xmax,
            Self::Order2(c) => c.xmax,
            Self::Order3(c) => c.xmax,
        }
    }

    /// Start X in travel direction (Java `getX0`).
    #[must_use]
    pub fn get_x0(&self) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => {
                if c.direction == INCREASING {
                    c.x0
                } else {
                    c.x1
                }
            }
            Self::Order2(c) => {
                if c.direction == INCREASING {
                    c.x0
                } else {
                    c.x1
                }
            }
            Self::Order3(c) => {
                if c.direction == INCREASING {
                    c.x0
                } else {
                    c.x1
                }
            }
        }
    }

    /// Start Y in travel direction (Java `getY0`).
    #[must_use]
    pub fn get_y0(&self) -> f64 {
        match self {
            Self::Order0(c) => c.y,
            Self::Order1(c) => {
                if c.direction == INCREASING {
                    c.y0
                } else {
                    c.y1
                }
            }
            Self::Order2(c) => {
                if c.direction == INCREASING {
                    c.y0
                } else {
                    c.y1
                }
            }
            Self::Order3(c) => {
                if c.direction == INCREASING {
                    c.y0
                } else {
                    c.y1
                }
            }
        }
    }

    /// End X in travel direction (Java `getX1`).
    #[must_use]
    pub fn get_x1(&self) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => {
                if c.direction == DECREASING {
                    c.x0
                } else {
                    c.x1
                }
            }
            Self::Order2(c) => {
                if c.direction == DECREASING {
                    c.x0
                } else {
                    c.x1
                }
            }
            Self::Order3(c) => {
                if c.direction == DECREASING {
                    c.x0
                } else {
                    c.x1
                }
            }
        }
    }

    /// End Y in travel direction (Java `getY1`).
    #[must_use]
    pub fn get_y1(&self) -> f64 {
        match self {
            Self::Order0(c) => c.y,
            Self::Order1(c) => {
                if c.direction == DECREASING {
                    c.y0
                } else {
                    c.y1
                }
            }
            Self::Order2(c) => {
                if c.direction == DECREASING {
                    c.y0
                } else {
                    c.y1
                }
            }
            Self::Order3(c) => {
                if c.direction == DECREASING {
                    c.y0
                } else {
                    c.y1
                }
            }
        }
    }

    /// X at `y` (Java `XforY`).
    #[must_use]
    pub fn x_for_y(&self, y: f64) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => c.x_for_y(y),
            Self::Order2(c) => c.x_for_y(y),
            Self::Order3(c) => c.x_for_y(y),
        }
    }

    /// Parameter at `y` (Java `TforY`).
    #[must_use]
    pub fn t_for_y(&self, y: f64) -> f64 {
        match self {
            Self::Order0(_) => 0.0,
            Self::Order1(c) => c.t_for_y(y),
            Self::Order2(c) => c.t_for_y(y),
            Self::Order3(c) => c.t_for_y(y),
        }
    }

    /// X at `t` (Java `XforT`).
    #[must_use]
    pub fn x_for_t(&self, t: f64) -> f64 {
        match self {
            Self::Order0(c) => c.x,
            Self::Order1(c) => c.x_for_t(t),
            Self::Order2(c) => c.x_for_t(t),
            Self::Order3(c) => c.x_for_t(t),
        }
    }

    /// Y at `t` (Java `YforT`).
    #[must_use]
    pub fn y_for_t(&self, t: f64) -> f64 {
        match self {
            Self::Order0(c) => c.y,
            Self::Order1(c) => c.y_for_t(t),
            Self::Order2(c) => c.y_for_t(t),
            Self::Order3(c) => c.y_for_t(t),
        }
    }

    /// X derivative (Java `dXforT`).
    #[must_use]
    pub fn dx_for_t(&self, t: f64, deriv: i32) -> f64 {
        match self {
            Self::Order0(_) => 0.0,
            Self::Order1(c) => c.dx_for_t(t, deriv),
            Self::Order2(c) => c.dx_for_t(t, deriv),
            Self::Order3(c) => c.dx_for_t(t, deriv),
        }
    }

    /// Y derivative (Java `dYforT`).
    #[must_use]
    pub fn dy_for_t(&self, t: f64, deriv: i32) -> f64 {
        match self {
            Self::Order0(_) => 0.0,
            Self::Order1(c) => c.dy_for_t(t, deriv),
            Self::Order2(c) => c.dy_for_t(t, deriv),
            Self::Order3(c) => c.dy_for_t(t, deriv),
        }
    }

    /// Next vertical tangent parameter (Java
    /// `nextVertical`).
    #[must_use]
    pub fn next_vertical(&self, t0: f64, t1: f64) -> f64 {
        match self {
            Self::Order0(_) | Self::Order1(_) => t1,
            Self::Order2(c) => c.next_vertical(t0, t1),
            Self::Order3(c) => c.next_vertical(t0, t1),
        }
    }

    /// Point crossings for a ray (Java default
    /// `crossingsFor`).
    #[must_use]
    pub fn crossings_for(&self, x: f64, y: f64) -> i32 {
        if y >= self.get_y_top()
            && y < self.get_y_bot()
            && x < self.get_x_max()
            && (x < self.get_x_min() || x < self.x_for_y(y))
        {
            return 1;
        }
        0
    }
}
