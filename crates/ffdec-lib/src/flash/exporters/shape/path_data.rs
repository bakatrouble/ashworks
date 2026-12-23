// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `DefaultSVGShapeExporter.java` path accumulation
//! (`flash/exporters/shape/DefaultSVGShapeExporter.java:140-196`):
//! `M`/`L`/`Q` command coalescing with `zoom / unitDivisor`
//! scaling and `roundPixels20` rounding.

use crate::numconv::java_double::java_double;

use super::svg_formatting::{UNIT_DIVISOR, round_pixels20};

/// Accumulates one SVG path `d` attribute.
#[derive(Debug)]
pub struct PathDataBuilder {
    zoom: f64,
    data: String,
    current_draw_command: &'static str,
}

impl PathDataBuilder {
    /// New builder.
    #[must_use]
    pub fn new(zoom: f64) -> Self {
        Self {
            zoom,
            data: String::new(),
            current_draw_command: "",
        }
    }

    /// True when nothing accumulated (Java
    /// `pathData.length() > 0` guard).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Append close-path `Z` (Java `endLines`).
    pub fn push_z(&mut self) {
        self.data.push('Z');
    }

    /// Finish: trimmed data, builder reset (Java
    /// `finalizePath` clears the buffer).
    pub fn finish(&mut self) -> String {
        let out = self.data.trim().to_string();
        self.data = String::new();
        self.current_draw_command = "";
        out
    }

    /// Move (Java `moveTo`, lines 148-154).
    pub fn move_to(&mut self, x: f64, y: f64) {
        self.current_draw_command = "";
        self.data.push('M');
        self.data
            .push_str(&java_double(round_pixels20(x * self.zoom / UNIT_DIVISOR)));
        self.data.push(' ');
        self.data
            .push_str(&java_double(round_pixels20(y * self.zoom / UNIT_DIVISOR)));
        self.data.push(' ');
    }

    /// Line (Java `lineTo`, lines 157-166).
    pub fn line_to(&mut self, x: f64, y: f64) {
        if self.current_draw_command != "L" {
            self.current_draw_command = "L";
            self.data.push('L');
        }
        self.data
            .push_str(&java_double(round_pixels20(x * self.zoom / UNIT_DIVISOR)));
        self.data.push(' ');
        self.data
            .push_str(&java_double(round_pixels20(y * self.zoom / UNIT_DIVISOR)));
        self.data.push(' ');
    }

    /// Quadratic curve (Java `curveTo`, lines 169-180).
    pub fn curve_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        if self.current_draw_command != "Q" {
            self.current_draw_command = "Q";
            self.data.push('Q');
        }
        for v in [cx, cy, x, y] {
            self.data
                .push_str(&java_double(round_pixels20(v * self.zoom / UNIT_DIVISOR)));
            self.data.push(' ');
        }
    }
}
