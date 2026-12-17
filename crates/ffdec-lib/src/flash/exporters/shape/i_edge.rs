// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `IEdge.java`, `StraightEdge.java` and
//! `CurvedEdge.java`
//! (`flash/exporters/shape/{IEdge,StraightEdge,CurvedEdge}.java`)
//! as one enum (Java `CurvedEdge extends StraightEdge`).

/// One shape edge (Java `IEdge` implementors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IEdge {
    /// Straight segment (Java `StraightEdge`).
    Straight {
        /// Start X in twips (Java `fromX`).
        from_x: i32,
        /// Start Y in twips (Java `fromY`).
        from_y: i32,
        /// End X in twips (Java `toX`).
        to_x: i32,
        /// End Y in twips (Java `toY`).
        to_y: i32,
        /// Line style index (Java `lineStyleIdx`).
        line_style_idx: i32,
        /// Fill style index (Java `fillStyleIdx`).
        fill_style_idx: i32,
    },
    /// Quadratic segment (Java `CurvedEdge`).
    Curved {
        /// Start X in twips (Java `fromX`).
        from_x: i32,
        /// Start Y in twips (Java `fromY`).
        from_y: i32,
        /// Control X in twips (Java `controlX`).
        control_x: i32,
        /// Control Y in twips (Java `controlY`).
        control_y: i32,
        /// End X in twips (Java `toX`).
        to_x: i32,
        /// End Y in twips (Java `toY`).
        to_y: i32,
        /// Line style index (Java `lineStyleIdx`).
        line_style_idx: i32,
        /// Fill style index (Java `fillStyleIdx`).
        fill_style_idx: i32,
    },
}

impl IEdge {
    /// Start X (Java `getFromX()`).
    #[must_use]
    pub const fn from_x(&self) -> i32 {
        match self {
            Self::Straight { from_x, .. } | Self::Curved { from_x, .. } => *from_x,
        }
    }

    /// Start Y (Java `getFromY()`).
    #[must_use]
    pub const fn from_y(&self) -> i32 {
        match self {
            Self::Straight { from_y, .. } | Self::Curved { from_y, .. } => *from_y,
        }
    }

    /// End X (Java `getToX()`).
    #[must_use]
    pub const fn to_x(&self) -> i32 {
        match self {
            Self::Straight { to_x, .. } | Self::Curved { to_x, .. } => *to_x,
        }
    }

    /// End Y (Java `getToY()`).
    #[must_use]
    pub const fn to_y(&self) -> i32 {
        match self {
            Self::Straight { to_y, .. } | Self::Curved { to_y, .. } => *to_y,
        }
    }

    /// Line style index (Java `getLineStyleIdx()`).
    #[must_use]
    pub const fn line_style_idx(&self) -> i32 {
        match self {
            Self::Straight { line_style_idx, .. } | Self::Curved { line_style_idx, .. } => {
                *line_style_idx
            }
        }
    }

    /// Fill style index (Java `getFillStyleIdx()`).
    #[must_use]
    pub const fn fill_style_idx(&self) -> i32 {
        match self {
            Self::Straight { fill_style_idx, .. } | Self::Curved { fill_style_idx, .. } => {
                *fill_style_idx
            }
        }
    }

    /// Control point X for curved edges (Java
    /// `CurvedEdge.getControlX()`); the start point for
    /// straight edges.
    #[must_use]
    pub const fn control_x(&self) -> i32 {
        match self {
            Self::Straight { from_x, .. } => *from_x,
            Self::Curved { control_x, .. } => *control_x,
        }
    }

    /// Control point Y for curved edges (Java
    /// `CurvedEdge.getControlY()`); the start point for
    /// straight edges.
    #[must_use]
    pub const fn control_y(&self) -> i32 {
        match self {
            Self::Straight { from_y, .. } => *from_y,
            Self::Curved { control_y, .. } => *control_y,
        }
    }

    /// Reversed edge with a new fill style (Java
    /// `reverseWithNewFillStyle`).
    #[must_use]
    pub const fn reverse_with_new_fill_style(&self, new_fill_style_idx: i32) -> Self {
        match self {
            Self::Straight {
                from_x,
                from_y,
                to_x,
                to_y,
                line_style_idx,
                ..
            } => Self::Straight {
                from_x: *to_x,
                from_y: *to_y,
                to_x: *from_x,
                to_y: *from_y,
                line_style_idx: *line_style_idx,
                fill_style_idx: new_fill_style_idx,
            },
            Self::Curved {
                from_x,
                from_y,
                control_x,
                control_y,
                to_x,
                to_y,
                line_style_idx,
                ..
            } => Self::Curved {
                from_x: *to_x,
                from_y: *to_y,
                control_x: *control_x,
                control_y: *control_y,
                to_x: *from_x,
                to_y: *from_y,
                line_style_idx: *line_style_idx,
                fill_style_idx: new_fill_style_idx,
            },
        }
    }

    /// Reversed edge (Java `reverse()`).
    #[must_use]
    pub const fn reverse(&self) -> Self {
        self.reverse_with_new_fill_style(self.fill_style_idx())
    }

    /// Same edge with a new fill style (Java
    /// `sameWithNewFillStyle`).
    #[must_use]
    pub const fn same_with_new_fill_style(&self, new_fill_style_idx: i32) -> Self {
        match self {
            Self::Straight {
                from_x,
                from_y,
                to_x,
                to_y,
                line_style_idx,
                ..
            } => Self::Straight {
                from_x: *from_x,
                from_y: *from_y,
                to_x: *to_x,
                to_y: *to_y,
                line_style_idx: *line_style_idx,
                fill_style_idx: new_fill_style_idx,
            },
            Self::Curved {
                from_x,
                from_y,
                control_x,
                control_y,
                to_x,
                to_y,
                line_style_idx,
                ..
            } => Self::Curved {
                from_x: *from_x,
                from_y: *from_y,
                control_x: *control_x,
                control_y: *control_y,
                to_x: *to_x,
                to_y: *to_y,
                line_style_idx: *line_style_idx,
                fill_style_idx: new_fill_style_idx,
            },
        }
    }
}

/// Java `float` toString (integral values print `1.0`).
fn java_f32(v: f32) -> String {
    if v.fract() == 0.0 && v.abs() < 1.0e7 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "Java toString divides twips by 20f in float arithmetic"
)]
impl std::fmt::Display for IEdge {
    /// Java `toString` forms (`StraightEdge.java:105`,
    /// `CurvedEdge.java:70`): `straight[x,y -> x,y]` with
    /// /20 float division.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Straight {
                from_x,
                from_y,
                to_x,
                to_y,
                ..
            } => write!(
                f,
                "straight[{},{} -> {},{}]",
                java_f32(*from_x as f32 / 20.0),
                java_f32(*from_y as f32 / 20.0),
                java_f32(*to_x as f32 / 20.0),
                java_f32(*to_y as f32 / 20.0)
            ),
            Self::Curved {
                from_x,
                from_y,
                control_x,
                control_y,
                to_x,
                to_y,
                ..
            } => write!(
                f,
                "curved[{},{} -> {},{} control:{},{}]",
                java_f32(*from_x as f32 / 20.0),
                java_f32(*from_y as f32 / 20.0),
                java_f32(*to_x as f32 / 20.0),
                java_f32(*to_y as f32 / 20.0),
                java_f32(*control_x as f32 / 20.0),
                java_f32(*control_y as f32 / 20.0)
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::IEdge;

    #[test]
    fn reverse_swaps_endpoints() {
        let e = IEdge::Curved {
            from_x: 0,
            from_y: 0,
            control_x: 20,
            control_y: 40,
            to_x: 60,
            to_y: 80,
            line_style_idx: 2,
            fill_style_idx: 3,
        };
        let r = e.reverse_with_new_fill_style(9);
        assert_eq!(r.from_x(), 60);
        assert_eq!(r.to_x(), 0);
        assert_eq!(r.control_x(), 20);
        assert_eq!(r.fill_style_idx(), 9);
        assert_eq!(r.reverse().fill_style_idx(), 9);
        let s = e.same_with_new_fill_style(7);
        assert_eq!(s.from_x(), 0);
        assert_eq!(s.fill_style_idx(), 7);
    }
}
