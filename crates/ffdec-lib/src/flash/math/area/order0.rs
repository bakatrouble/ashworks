// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.Order0`
//! (moveto curve variant of `Curve`).

/// Order-0 (point) curve data.
#[derive(Debug, Clone, Copy)]
pub struct Order0Curve {
    /// Point X (Java `x`).
    pub x: f64,
    /// Point Y (Java `y`).
    pub y: f64,
}

impl Order0Curve {
    /// New point curve (Java `Order0(x,y)`).
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}
