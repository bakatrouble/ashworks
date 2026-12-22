// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.LINESTYLE2`.

use crate::flash::types::rgba::Rgba;

use super::fill_style::FillStyle;

/// Line style 2 (Java `LINESTYLE2`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "LineStyle2 flags word bits (hasFill/noHScale/noVScale/pixelHinting/noClose) are independent spec fields"
)]
#[derive(Debug, Clone, Default)]
pub struct LineStyle2 {
    /// Width in twips (Java `width`).
    pub width: i32,
    /// Start cap style (Java `startCapStyle`).
    pub start_cap_style: i32,
    /// Join style (Java `joinStyle`).
    pub join_style: i32,
    /// Has fill flag (Java `hasFillFlag`).
    pub has_fill_flag: bool,
    /// No-horizontal-scale flag (Java
    /// `noHScaleFlag`).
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
    /// Miter limit factor (Java `miterLimitFactor`;
    /// present for miter joins).
    pub miter_limit_factor: f32,
    /// Solid color (Java `color`; when not
    /// hasFillFlag).
    pub color: Option<Rgba>,
    /// Fill type (Java `fillType`; when hasFillFlag).
    pub fill_type: Option<Box<FillStyle>>,
}

impl LineStyle2 {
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

impl PartialEq for LineStyle2 {
    fn eq(&self, other: &Self) -> bool {
        // Java LINESTYLE2.equals field list (miter factor
        // compared via float bits).
        self.width == other.width
            && self.start_cap_style == other.start_cap_style
            && self.join_style == other.join_style
            && self.has_fill_flag == other.has_fill_flag
            && self.no_h_scale_flag == other.no_h_scale_flag
            && self.no_v_scale_flag == other.no_v_scale_flag
            && self.pixel_hinting_flag == other.pixel_hinting_flag
            && self.reserved == other.reserved
            && self.no_close == other.no_close
            && self.end_cap_style == other.end_cap_style
            && self.miter_limit_factor.to_bits() == other.miter_limit_factor.to_bits()
            && self.color == other.color
            && self.fill_type == other.fill_type
    }
}
