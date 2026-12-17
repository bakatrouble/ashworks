// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHLINESTYLE2`.

use crate::flash::types::rgba::Rgba;

use super::morph_fill_style::MorphFillStyle;

/// Morph line style 2 (Java `MORPHLINESTYLE2`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java fields are individual flag booleans"
)]
#[derive(Debug, Clone, Default)]
pub struct MorphLineStyle2 {
    /// Start width (Java `startWidth`).
    pub start_width: i32,
    /// End width (Java `endWidth`).
    pub end_width: i32,
    /// Start cap style (Java `startCapStyle`).
    pub start_cap_style: i32,
    /// Join style (Java `joinStyle`).
    pub join_style: i32,
    /// Has fill flag (Java `hasFillFlag`).
    pub has_fill_flag: bool,
    /// No-horizontal-scale flag (Java `noHScaleFlag`).
    pub no_h_scale_flag: bool,
    /// No-vertical-scale flag (Java `noVScaleFlag`).
    pub no_v_scale_flag: bool,
    /// Pixel hinting flag (Java `pixelHintingFlag`).
    pub pixel_hinting_flag: bool,
    /// Reserved UB[5] (Java `reserved`).
    pub reserved: i32,
    /// No-close flag (Java `noClose`).
    pub no_close: bool,
    /// End cap style (Java `endCapStyle`).
    pub end_cap_style: i32,
    /// Miter limit factor (Java `miterLimitFactor`).
    pub miter_limit_factor: f32,
    /// Start color (Java `startColor`).
    pub start_color: Option<Rgba>,
    /// End color (Java `endColor`).
    pub end_color: Option<Rgba>,
    /// Fill type (Java `fillType`).
    pub fill_type: Option<Box<MorphFillStyle>>,
}

impl MorphLineStyle2 {
    /// Round cap (Java `ROUND_CAP`).
    pub const ROUND_CAP: i32 = 0;
    /// No cap (Java `NO_CAP`).
    pub const NO_CAP: i32 = 1;
    /// Square cap (Java `SQUARE_CAP`).
    pub const SQUARE_CAP: i32 = 2;
    /// Round join (Java `ROUND_JOIN`).
    pub const ROUND_JOIN: i32 = 0;
    /// Bevel join (Java `BEVEL_JOIN`).
    pub const BEVEL_JOIN: i32 = 1;
    /// Miter join (Java `MITER_JOIN`).
    pub const MITER_JOIN: i32 = 2;
}
