// SPDX-License-Identifier: LGPL-3.0-or-later
//! `enlarge`/`getSegment`/debug rendering split
//! from `curve.rs` (Java `Curve`).
#![expect(
    clippy::similar_names,
    reason = "Java source preserved verbatim in this port"
)]
#![expect(
    clippy::float_cmp,
    reason = "Java source compares doubles exactly (==/!=) at these sites"
)]

use super::curve::{Curve, DECREASING, INCREASING};
use crate::flash::math::point2d::Rect2d;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

impl Curve {
    /// Grows `rect` to include this curve (Java
    /// `enlarge`; `Rectangle2D.add` semantics).
    #[expect(
        clippy::cast_sign_loss,
        reason = "root index is non-negative by construction"
    )]
    pub fn enlarge(&self, rect: &mut Rect2d) {
        match self {
            Self::Order0(c) => rect_add(rect, c.x, c.y),
            Self::Order1(c) => {
                rect_add(rect, c.x0, c.y0);
                rect_add(rect, c.x1, c.y1);
            }
            Self::Order2(c) => {
                rect_add(rect, c.x0, c.y0);
                let t = {
                    // -xcoeff1/(2*xcoeff2) via dx derivative root:
                    // reuse next_vertical math through stored coeffs.
                    let d = c.dx_for_t(0.0, 2);
                    if d == 0.0 {
                        f64::NAN
                    } else {
                        -c.dx_for_t(0.0, 1) / d
                    }
                };
                if t > 0.0 && t < 1.0 {
                    let (px, py) = (c.x_for_t(t), c.y_for_t(t));
                    rect_add(rect, px, py);
                }
                rect_add(rect, c.x1, c.y1);
            }
            Self::Order3(c) => {
                rect_add(rect, c.x0, c.y0);
                // Java eqn is {xcoeff1, 2*xcoeff2, 3*xcoeff3};
                // dXforT(0,3) is 6*xcoeff3, hence the halving.
                let mut eqn = [
                    c.dx_for_t(0.0, 1),
                    c.dx_for_t(0.0, 2),
                    c.dx_for_t(0.0, 3) / 2.0,
                ];
                let mut res = [0.0_f64; 3];
                let numroots =
                    super::quadratic_equation::QuadraticEquation::solve(&mut eqn, &mut res);
                if numroots > 0 {
                    for i in 0..numroots {
                        let t = res[i as usize];
                        if t > 0.0 && t < 1.0 {
                            let (px, py) = (c.x_for_t(t), c.y_for_t(t));
                            rect_add(rect, px, py);
                        }
                    }
                }
                rect_add(rect, c.x1, c.y1);
            }
        }
    }

    /// Path segment for this curve (Java
    /// `getSegment`).
    #[must_use]
    pub fn get_segment(&self) -> PathSegment {
        match self {
            Self::Order0(c) => {
                PathSegment::MoveTo(crate::flash::math::point2d::Point2d::new(c.x, c.y))
            }
            Self::Order1(c) => PathSegment::LineTo(if c.direction == INCREASING {
                crate::flash::math::point2d::Point2d::new(c.x1, c.y1)
            } else {
                crate::flash::math::point2d::Point2d::new(c.x0, c.y0)
            }),
            Self::Order2(c) => PathSegment::QuadTo(
                crate::flash::math::point2d::Point2d::new(c.cx0, c.cy0),
                if c.direction == INCREASING {
                    crate::flash::math::point2d::Point2d::new(c.x1, c.y1)
                } else {
                    crate::flash::math::point2d::Point2d::new(c.x0, c.y0)
                },
            ),
            Self::Order3(c) => {
                if c.direction == INCREASING {
                    PathSegment::CubicTo(
                        crate::flash::math::point2d::Point2d::new(c.cx0, c.cy0),
                        crate::flash::math::point2d::Point2d::new(c.cx1, c.cy1),
                        crate::flash::math::point2d::Point2d::new(c.x1, c.y1),
                    )
                } else {
                    PathSegment::CubicTo(
                        crate::flash::math::point2d::Point2d::new(c.cx1, c.cy1),
                        crate::flash::math::point2d::Point2d::new(c.cx0, c.cy0),
                        crate::flash::math::point2d::Point2d::new(c.x0, c.y0),
                    )
                }
            }
        }
    }

    /// Debug rendering (Java `toString` /
    /// `controlPointString`; `round` is identity
    /// upstream).
    #[must_use]
    pub fn to_debug_string(&self) -> String {
        let dir = if self.get_direction() == INCREASING {
            "D"
        } else {
            "U"
        };
        format!(
            "Curve[{}, ({}, {}), {}({}, {}), {}]",
            self.get_order(),
            java_num(self.get_x0()),
            java_num(self.get_y0()),
            self.control_point_string(),
            java_num(self.get_x1()),
            java_num(self.get_y1()),
            dir
        )
    }

    /// Control point rendering (Java
    /// `controlPointString`).
    #[must_use]
    pub fn control_point_string(&self) -> String {
        match self {
            Self::Order0(_) | Self::Order1(_) => String::new(),
            Self::Order2(c) => format!("({}, {}), ", java_num(c.cx0), java_num(c.cy0)),
            Self::Order3(c) => {
                let (cx0v, cy0v, cx1v, cy1v) = (
                    if c.direction == INCREASING {
                        c.cx0
                    } else {
                        c.cx1
                    },
                    if c.direction == INCREASING {
                        c.cy0
                    } else {
                        c.cy1
                    },
                    if c.direction == DECREASING {
                        c.cx0
                    } else {
                        c.cx1
                    },
                    if c.direction == DECREASING {
                        c.cy0
                    } else {
                        c.cy1
                    },
                );
                format!(
                    "({}, {}), ({}, {}), ",
                    java_num(cx0v),
                    java_num(cy0v),
                    java_num(cx1v),
                    java_num(cy1v)
                )
            }
        }
    }
}

/// Java `Rectangle2D.add(x, y)` grow semantics.
pub fn rect_add(rect: &mut Rect2d, x: f64, y: f64) {
    if rect.width < 0.0 || rect.height < 0.0 {
        *rect = Rect2d::new(x, y, 0.0, 0.0);
        return;
    }
    let x1 = rect.x + rect.width;
    let y1 = rect.y + rect.height;
    if x < rect.x {
        rect.width += rect.x - x;
        rect.x = x;
    } else if x > x1 {
        rect.width += x - x1;
    }
    if y < rect.y {
        rect.height += rect.y - y;
        rect.y = y;
    } else if y > y1 {
        rect.height += y - y1;
    }
}

fn java_num(v: f64) -> String {
    if v.is_finite() && v == v.trunc() && v.abs() < 1e7 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}
