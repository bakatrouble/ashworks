// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.MATRIX`.
//! Documented deferral: `toString` float rendering
//! uses Rust `Display` (Java `Float.toString`
//! differs for integral values, e.g. `1.0`).

use std::fmt;

use super::rect::Rect;

/// 2x3 transformation matrix (Java `MATRIX`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java MATRIX has the hasScale/hasRotate flag fields"
)]
#[derive(Debug, Clone, Default)]
pub struct Matrix {
    /// Has scale values (Java `hasScale`).
    pub has_scale: bool,
    /// X scale value (Java `scaleX`).
    pub scale_x: f32,
    /// Y scale value (Java `scaleY`).
    pub scale_y: f32,
    /// Has rotate/skew values (Java `hasRotate`).
    pub has_rotate: bool,
    /// First rotate/skew value (Java
    /// `rotateSkew0`).
    pub rotate_skew0: f32,
    /// Second rotate/skew value (Java
    /// `rotateSkew1`).
    pub rotate_skew1: f32,
    /// X translate in twips (Java `translateX`).
    pub translate_x: i32,
    /// Y translate in twips (Java `translateY`).
    pub translate_y: i32,
    /// Translate bit count (Java `nTranslateBits`,
    /// calculated).
    pub n_translate_bits: i32,
    /// Rotate bit count (Java `nRotateBits`,
    /// calculated).
    pub n_rotate_bits: i32,
    /// Scale bit count (Java `nScaleBits`,
    /// calculated).
    pub n_scale_bits: i32,
}

impl Matrix {
    /// From another matrix (Java `MATRIX(MATRIX)`
    /// copy constructor; a missing source yields
    /// a fresh zero matrix upstream — here the
    /// source is required).
    #[must_use]
    pub fn copy_from(m: &Self) -> Self {
        Self {
            has_scale: m.has_scale,
            has_rotate: m.has_rotate,
            scale_x: m.scale_x,
            scale_y: m.scale_y,
            rotate_skew0: m.rotate_skew0,
            rotate_skew1: m.rotate_skew1,
            translate_x: m.translate_x,
            translate_y: m.translate_y,
            n_translate_bits: 0,
            n_rotate_bits: 0,
            n_scale_bits: 0,
        }
    }

    /// Fixed-point integer to float (Java static
    /// `toFloat`).
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "Java converts the int to float the same way"
    )]
    pub fn to_float(i: i32) -> f32 {
        (i as f32) / 65536.0
    }

    /// Float to fixed-point integer (Java private
    /// `fromFloat`: `(int) (f * (1 << 16))` in
    /// double arithmetic).
    fn from_float(f: f64) -> i32 {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the scaled double; truncates like Java"
        )]
        {
            (f * 65536.0) as i32
        }
    }

    /// Applies the matrix to a point (Java
    /// `apply(Point)` over `(x, y)` tuples —
    /// `java.awt.Point` adaptation).
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "Java float arithmetic then (int) cast truncates like Java"
    )]
    pub fn apply_point(&self, p: (i32, i32)) -> (i32, i32) {
        let (px, py) = (p.0 as f32, p.1 as f32);
        let sx = if self.has_scale { self.scale_x } else { 1.0 };
        let r1 = if self.has_rotate {
            self.rotate_skew1
        } else {
            0.0
        };
        let r0 = if self.has_rotate {
            self.rotate_skew0
        } else {
            0.0
        };
        let sy = if self.has_scale { self.scale_y } else { 1.0 };
        (
            (px * sx + py * r1 + self.translate_x as f32) as i32,
            (px * r0 + py * sy + self.translate_y as f32) as i32,
        )
    }

    /// Applies the matrix to a rectangle (Java
    /// `apply(RECT)`; the port's `Rect` bit count
    /// is recomputed as 0 — documented deviation,
    /// Java `RECT` ctor derives it).
    #[must_use]
    pub fn apply_rect(&self, r: &Rect) -> Rect {
        let top_left = self.apply_point(r.get_top_left());
        let bottom_right = self.apply_point(r.get_bottom_right());
        Rect {
            x_min: top_left.0.min(bottom_right.0),
            x_max: top_left.0.max(bottom_right.0),
            y_min: top_left.1.min(bottom_right.1),
            y_max: top_left.1.max(bottom_right.1),
            ..Rect::default()
        }
    }

    /// RotateSkew0 as integer (Java
    /// `getRotateSkew0Integer`).
    #[must_use]
    pub fn get_rotate_skew0_integer(&self) -> i32 {
        if self.has_rotate {
            Self::from_float(f64::from(self.rotate_skew0))
        } else {
            0
        }
    }

    /// RotateSkew1 as integer (Java
    /// `getRotateSkew1Integer`).
    #[must_use]
    pub fn get_rotate_skew1_integer(&self) -> i32 {
        if self.has_rotate {
            Self::from_float(f64::from(self.rotate_skew1))
        } else {
            0
        }
    }

    /// RotateSkew0 as float (Java
    /// `getRotateSkew0Float`).
    #[must_use]
    pub const fn get_rotate_skew0_float(&self) -> f32 {
        if self.has_rotate {
            self.rotate_skew0
        } else {
            0.0
        }
    }

    /// RotateSkew1 as float (Java
    /// `getRotateSkew1Float`).
    #[must_use]
    pub const fn get_rotate_skew1_float(&self) -> f32 {
        if self.has_rotate {
            self.rotate_skew1
        } else {
            0.0
        }
    }

    /// Scale X as float (Java `getScaleXFloat`).
    #[must_use]
    pub const fn get_scale_x_float(&self) -> f32 {
        if self.has_scale { self.scale_x } else { 1.0 }
    }

    /// Scale Y as float (Java `getScaleYFloat`).
    #[must_use]
    pub const fn get_scale_y_float(&self) -> f32 {
        if self.has_scale { self.scale_y } else { 1.0 }
    }

    /// Scale X as integer (Java
    /// `getScaleXInteger`).
    #[must_use]
    pub fn get_scale_x_integer(&self) -> i32 {
        if self.has_scale {
            Self::from_float(f64::from(self.scale_x))
        } else {
            1 << 16
        }
    }

    /// Scale Y as integer (Java
    /// `getScaleYInteger`).
    #[must_use]
    pub fn get_scale_y_integer(&self) -> i32 {
        if self.has_scale {
            Self::from_float(f64::from(self.scale_y))
        } else {
            1 << 16
        }
    }

    /// Whether the matrix is empty (Java
    /// `isEmpty`).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.translate_x == 0 && self.translate_y == 0 && !self.has_rotate && !self.has_scale
    }

    /// Java `hashCode` over the integer getters.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash: i32 = 7;
        hash = 37_i32
            .wrapping_mul(hash)
            .wrapping_add(self.get_scale_x_integer());
        hash = 37_i32
            .wrapping_mul(hash)
            .wrapping_add(self.get_scale_y_integer());
        hash = 37_i32
            .wrapping_mul(hash)
            .wrapping_add(self.get_rotate_skew0_integer());
        hash = 37_i32
            .wrapping_mul(hash)
            .wrapping_add(self.get_rotate_skew1_integer());
        hash = 37_i32.wrapping_mul(hash).wrapping_add(self.translate_x);
        hash = 37_i32.wrapping_mul(hash).wrapping_add(self.translate_y);
        hash
    }
}

impl PartialEq for Matrix {
    fn eq(&self, other: &Self) -> bool {
        self.get_scale_x_integer() == other.get_scale_x_integer()
            && self.get_scale_y_integer() == other.get_scale_y_integer()
            && self.get_rotate_skew0_integer() == other.get_rotate_skew0_integer()
            && self.get_rotate_skew1_integer() == other.get_rotate_skew1_integer()
            && self.translate_x == other.translate_x
            && self.translate_y == other.translate_y
    }
}

impl Eq for Matrix {}

impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[MATRIX scale:{},{} rotate:{},{} translate:{},{}]",
            java_float_to_string(self.get_scale_x_float()),
            java_float_to_string(self.get_scale_y_float()),
            java_float_to_string(self.get_rotate_skew0_float()),
            java_float_to_string(self.get_rotate_skew1_float()),
            self.translate_x,
            self.translate_y
        )
    }
}

/// Java `Float.toString`: shortest round-trip
/// digits, plain notation in `[1e-3, 1e7)` (with
/// a trailing `.0` for integral values), otherwise
/// scientific `d.dddE<exp>`.
pub(crate) fn java_float_to_string(value: f32) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let magnitude = value.abs();
    if (0.001..10_000_000.0).contains(&magnitude) {
        format!("{value:?}")
    } else {
        let scientific = format!("{value:e}");
        match scientific.split_once('e') {
            Some((mantissa, exponent)) => {
                let mantissa = if mantissa.contains('.') {
                    mantissa.to_string()
                } else {
                    format!("{mantissa}.0")
                };
                format!("{mantissa}E{exponent}")
            }
            None => format!("{value:?}"),
        }
    }
}
