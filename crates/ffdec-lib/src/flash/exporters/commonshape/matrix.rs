// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.exporters.commonshape.Matrix`
//! (Matrix.java:29-509): double-precision affine
//! (`a b c d tx ty` in Java field order scaleX,
//! rotateSkew0, rotateSkew1, scaleY, translateX,
//! translateY). Documented deferrals: the
//! `AffineTransform` constructor/`toTransform()`
//! and `java.awt.Point`/`Point2D`/`Rectangle2D`
//! overloads (no AWT in the port).

use std::fmt;

use crate::flash::types::matrix::Matrix as SwfMatrix;

use super::super::shape::svg_helpers::java_double;
use super::export_rectangle::ExportRectangle;
use super::point::Point;

/// Double affine transform (Java commonshape `Matrix`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    /// Scale X (Java `scaleX`, default 1).
    pub scale_x: f64,
    /// Scale Y (Java `scaleY`, default 1).
    pub scale_y: f64,
    /// Rotate/skew 0 (Java `rotateSkew0`).
    pub rotate_skew0: f64,
    /// Rotate/skew 1 (Java `rotateSkew1`).
    pub rotate_skew1: f64,
    /// Translate X (Java `translateX`).
    pub translate_x: f64,
    /// Translate Y (Java `translateY`).
    pub translate_y: f64,
}

impl Default for Matrix {
    fn default() -> Self {
        Self::new()
    }
}

impl Matrix {
    /// Identity (Java no-arg constructor :91-94).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            scale_x: 1.0,
            scale_y: 1.0,
            rotate_skew0: 0.0,
            rotate_skew1: 0.0,
            translate_x: 0.0,
            translate_y: 0.0,
        }
    }

    /// Six-component constructor (Java :96-103).
    #[must_use]
    pub const fn from_components(
        scale_x: f64,
        scale_y: f64,
        rotate_skew0: f64,
        rotate_skew1: f64,
        translate_x: f64,
        translate_y: f64,
    ) -> Self {
        Self {
            scale_x,
            scale_y,
            rotate_skew0,
            rotate_skew1,
            translate_x,
            translate_y,
        }
    }

    /// From an SWF MATRIX (Java `(MATRIX)` :105-122;
    /// null ports as identity like the Java
    /// `new MATRIX()` fallback).
    #[must_use]
    pub fn from_swf_matrix(matrix: Option<&SwfMatrix>) -> Self {
        let Some(matrix) = matrix else {
            return Self::new();
        };
        let (scale_x, scale_y) = if matrix.has_scale {
            (
                f64::from(matrix.get_scale_x_float()),
                f64::from(matrix.get_scale_y_float()),
            )
        } else {
            (1.0, 1.0)
        };
        let (rotate_skew0, rotate_skew1) = if matrix.has_rotate {
            (
                f64::from(matrix.get_rotate_skew0_float()),
                f64::from(matrix.get_rotate_skew1_float()),
            )
        } else {
            (0.0, 0.0)
        };
        Self {
            scale_x,
            scale_y,
            rotate_skew0,
            rotate_skew1,
            translate_x: f64::from(matrix.translate_x),
            translate_y: f64::from(matrix.translate_y),
        }
    }

    /// Uniform scale instance (Java `getScaleInstance` :43-47).
    #[must_use]
    pub fn get_scale_instance(scale: f64) -> Self {
        let mut mat = Self::new();
        mat.scale(scale);
        mat
    }

    /// Axis scale instance (Java `getScaleInstance` :49-53).
    #[must_use]
    pub fn get_scale_instance_xy(scale_x: f64, scale_y: f64) -> Self {
        let mut mat = Self::new();
        mat.scale_xy(scale_x, scale_y);
        mat
    }

    /// Rotate instance (Java `getRotateInstance` :55-69).
    #[must_use]
    pub fn get_rotate_instance(rotate_angle: f64, tx: f64, ty: f64) -> Self {
        let angle_rad = -rotate_angle * std::f64::consts::PI / 180.0;
        let mut mat = Self::new();
        mat.rotate_skew0 = -angle_rad.sin();
        mat.rotate_skew1 = angle_rad.sin();
        mat.scale_x = angle_rad.cos();
        mat.scale_y = angle_rad.cos();
        mat.pre_concatenate(&Self::get_translate_instance(tx, ty))
            .concatenate(&Self::get_translate_instance(-tx, -ty))
    }

    /// Skew X instance (Java `getSkewXInstance` :71-76).
    #[must_use]
    pub fn get_skew_x_instance(skew_angle: f64) -> Self {
        let mut mat = Self::new();
        mat.rotate_skew1 = (skew_angle * std::f64::consts::PI / 180.0).tan();
        mat
    }

    /// Skew Y instance (Java `getSkewYInstance` :78-83).
    #[must_use]
    pub fn get_skew_y_instance(skew_angle: f64) -> Self {
        let mut mat = Self::new();
        mat.rotate_skew0 = (skew_angle * std::f64::consts::PI / 180.0).tan();
        mat
    }

    /// Translate instance (Java `getTranslateInstance` :85-89).
    #[must_use]
    pub fn get_translate_instance(x: f64, y: f64) -> Self {
        let mut mat = Self::new();
        mat.translate(x, y);
        mat
    }

    /// Delta transform (Java `deltaTransform` :146-151).
    #[must_use]
    pub fn delta_transform_xy(&self, x: f64, y: f64) -> Point {
        Point::new(
            self.scale_x * x + self.rotate_skew1 * y,
            self.rotate_skew0 * x + self.scale_y * y,
        )
    }

    /// Delta transform (Java `deltaTransform(Point)` :153-155).
    #[must_use]
    pub fn delta_transform(&self, point: &Point) -> Point {
        self.delta_transform_xy(point.x, point.y)
    }

    /// Full transform (Java `transform` :162-167).
    #[must_use]
    pub fn transform_xy(&self, x: f64, y: f64) -> Point {
        let delta = self.delta_transform_xy(x, y);
        Point::new(delta.x + self.translate_x, delta.y + self.translate_y)
    }

    /// Full transform (Java `transform(Point)` :169-171).
    #[must_use]
    pub fn transform_point(&self, point: &Point) -> Point {
        self.transform_xy(point.x, point.y)
    }

    /// Transformed rectangle (Java
    /// `transform(ExportRectangle)` :188-248: corner
    /// min/max envelope).
    #[must_use]
    pub fn transform_export_rectangle(&self, rect: &ExportRectangle) -> ExportRectangle {
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for (x, y) in [
            (rect.x_min, rect.y_min),
            (rect.x_max, rect.y_min),
            (rect.x_min, rect.y_max),
            (rect.x_max, rect.y_max),
        ] {
            let point = self.transform_xy(x, y);
            min_x = min_x.min(point.x);
            max_x = max_x.max(point.x);
            min_y = min_y.min(point.y);
            max_y = max_y.max(point.y);
        }
        ExportRectangle::new(min_x, min_y, max_x, max_y)
    }

    /// Translates in place (Java `translate` :249-252).
    pub fn translate(&mut self, x: f64, y: f64) {
        self.translate_x += self.scale_x * x + self.rotate_skew1 * y;
        self.translate_y += self.rotate_skew0 * x + self.scale_y * y;
    }

    /// Uniform scale in place (Java `scale` :254-259).
    pub fn scale(&mut self, factor: f64) {
        self.scale_x *= factor;
        self.scale_y *= factor;
        self.rotate_skew0 *= factor;
        self.rotate_skew1 *= factor;
    }

    /// Axis scale in place (Java `scale` :261-266).
    pub fn scale_xy(&mut self, factor_x: f64, factor_y: f64) {
        self.scale_x *= factor_x;
        self.scale_y *= factor_y;
        self.rotate_skew0 *= factor_x;
        self.rotate_skew1 *= factor_y;
    }

    /// Concatenation `this * m` (Java `concatenate` :268-278).
    #[must_use]
    pub fn concatenate(&self, m: &Self) -> Self {
        Self {
            scale_x: self.scale_x * m.scale_x + self.rotate_skew1 * m.rotate_skew0,
            rotate_skew0: self.rotate_skew0 * m.scale_x + self.scale_y * m.rotate_skew0,
            rotate_skew1: self.scale_x * m.rotate_skew1 + self.rotate_skew1 * m.scale_y,
            scale_y: self.rotate_skew0 * m.rotate_skew1 + self.scale_y * m.scale_y,
            translate_x: self.scale_x * m.translate_x
                + self.rotate_skew1 * m.translate_y
                + self.translate_x,
            translate_y: self.rotate_skew0 * m.translate_x
                + self.scale_y * m.translate_y
                + self.translate_y,
        }
    }

    /// Concatenation `m * this` (Java `preConcatenate` :279-289).
    #[must_use]
    pub fn pre_concatenate(&self, m: &Self) -> Self {
        Self {
            scale_x: m.scale_x * self.scale_x + m.rotate_skew1 * self.rotate_skew0,
            rotate_skew0: m.rotate_skew0 * self.scale_x + m.scale_y * self.rotate_skew0,
            rotate_skew1: m.scale_x * self.rotate_skew1 + m.rotate_skew1 * self.scale_y,
            scale_y: m.rotate_skew0 * self.rotate_skew1 + m.scale_y * self.scale_y,
            translate_x: m.scale_x * self.translate_x
                + m.rotate_skew1 * self.translate_y
                + m.translate_x,
            translate_y: m.rotate_skew0 * self.translate_x
                + m.scale_y * self.translate_y
                + m.translate_y,
        }
    }

    /// SVG transform string (Java
    /// `getSvgTransformationString` :297-306).
    #[must_use]
    pub fn get_svg_transformation_string(
        &self,
        translate_divisor: f64,
        unit_divisor: f64,
    ) -> String {
        format!(
            "matrix({}, {}, {}, {}, {}, {})",
            java_double(round_pixels400(self.scale_x / unit_divisor)),
            java_double(round_pixels400(self.rotate_skew0 / unit_divisor)),
            java_double(round_pixels400(self.rotate_skew1 / unit_divisor)),
            java_double(round_pixels400(self.scale_y / unit_divisor)),
            java_double(round_pixels400(self.translate_x / translate_divisor)),
            java_double(round_pixels400(self.translate_y / translate_divisor))
        )
    }

    /// XAML transform string (Java
    /// `getXamlTransformationString` :308-317).
    #[must_use]
    pub fn get_xaml_transformation_string(
        &self,
        translate_divisor: f64,
        unit_divisor: f64,
    ) -> String {
        format!(
            "{} {} {} {} {} {}",
            java_double(round_pixels400(self.scale_x / unit_divisor)),
            java_double(round_pixels400(self.rotate_skew0 / unit_divisor)),
            java_double(round_pixels400(self.rotate_skew1 / unit_divisor)),
            java_double(round_pixels400(self.scale_y / unit_divisor)),
            java_double(round_pixels400(self.translate_x / translate_divisor)),
            java_double(round_pixels400(self.translate_y / translate_divisor))
        )
    }

    /// Inverse (Java `inverse` :447-472).
    #[must_use]
    pub fn inverse(&self) -> Self {
        let (a, b, tx) = (self.scale_x, self.rotate_skew1, self.translate_x);
        let (c, d, ty) = (self.rotate_skew0, self.scale_y, self.translate_y);
        let det = a * d - b * c;
        Self {
            scale_x: d / det,
            rotate_skew1: -b / det,
            translate_x: (b * ty - tx * d) / det,
            rotate_skew0: -c / det,
            scale_y: a / det,
            translate_y: (tx * c - a * ty) / det,
        }
    }

    /// Total skew X angle (Java `getTotalSkewAngleX` :474-477).
    #[must_use]
    pub fn get_total_skew_angle_x(&self) -> f64 {
        let px = self.delta_transform_xy(0.0, 1.0);
        (180.0 / std::f64::consts::PI) * px.y.atan2(px.x) - 90.0
    }

    /// Total skew Y angle (Java `getTotalSkewAngleY` :479-482).
    #[must_use]
    pub fn get_total_skew_angle_y(&self) -> f64 {
        let py = self.delta_transform_xy(1.0, 0.0);
        (180.0 / std::f64::consts::PI) * py.y.atan2(py.x)
    }

    /// Total scale X (Java `getTotalScaleX` :484-486).
    #[must_use]
    pub fn get_total_scale_x(&self) -> f64 {
        (self.scale_x * self.scale_x + self.rotate_skew0 * self.rotate_skew0).sqrt()
    }

    /// Total scale Y (Java `getTotalScaleY` :488-490).
    #[must_use]
    pub fn get_total_scale_y(&self) -> f64 {
        (self.rotate_skew1 * self.rotate_skew1 + self.scale_y * self.scale_y).sqrt()
    }

    /// To SWF MATRIX (Java `toMATRIX` :496-508:
    /// truncating translate casts, scale/rotate
    /// always flagged present).
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (int)/(float) casts in toMATRIX truncate like upstream"
    )]
    pub fn to_swf_matrix(&self) -> SwfMatrix {
        SwfMatrix {
            has_rotate: true,
            has_scale: true,
            scale_x: self.scale_x as f32,
            scale_y: self.scale_y as f32,
            rotate_skew0: self.rotate_skew0 as f32,
            rotate_skew1: self.rotate_skew1 as f32,
            translate_x: self.translate_x as i32,
            translate_y: self.translate_y as i32,
            n_translate_bits: 0,
            n_rotate_bits: 0,
            n_scale_bits: 0,
        }
    }
}

impl fmt::Display for Matrix {
    /// Java `toString` (Matrix.java:443-445).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[Matrix scale:{},{} rotate:{},{} translate:{},{}]",
            java_double(self.scale_x),
            java_double(self.scale_y),
            java_double(self.rotate_skew0),
            java_double(self.rotate_skew1),
            java_double(self.translate_x),
            java_double(self.translate_y)
        )
    }
}

/// Java `roundPixels400` (Matrix.java:436-438).
fn round_pixels400(pixels: f64) -> f64 {
    (pixels * 10000.0).round() / 10000.0
}
