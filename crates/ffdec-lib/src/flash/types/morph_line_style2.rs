// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHLINESTYLE2`.

use crate::flash::types::rgba::Rgba;

use super::line_style2::LineStyle2;
use super::morph_fill_style::MorphFillStyle;
use super::morph_gradient::MorphGradient;

/// Morph line style 2 (Java `MORPHLINESTYLE2`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each accessed separately; packing into bits would only add accessors"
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

    /// Shared flag copies (Java field assignments
    /// in `getLineStyle2At`/`getStartLineStyle2`/
    /// `getEndLineStyle2`, MORPHLINESTYLE2.java:163-227).
    fn base_at(&self, width: i32) -> LineStyle2 {
        LineStyle2 {
            width,
            start_cap_style: self.start_cap_style,
            join_style: self.join_style,
            has_fill_flag: self.has_fill_flag,
            no_h_scale_flag: self.no_h_scale_flag,
            no_v_scale_flag: self.no_v_scale_flag,
            pixel_hinting_flag: self.pixel_hinting_flag,
            reserved: 0,
            no_close: self.no_close,
            end_cap_style: self.end_cap_style,
            miter_limit_factor: self.miter_limit_factor,
            color: None,
            fill_type: None,
        }
    }

    /// Line style 2 at a ratio (Java
    /// `getLineStyle2At`, MORPHLINESTYLE2.java:163-181;
    /// fill XOR color, width lerp in Java int math).
    #[must_use]
    pub fn get_line_style2_at(&self, ratio: i32) -> LineStyle2 {
        let width = self.start_width + (self.end_width - self.start_width) * ratio / 65535;
        let mut ret = self.base_at(width);
        if self.has_fill_flag {
            ret.fill_type = self
                .fill_type
                .as_deref()
                .map(|fill| Box::new(fill.get_fill_style_at(ratio)));
        } else if let (Some(start_color), Some(end_color)) = (&self.start_color, &self.end_color) {
            ret.color = Some(MorphGradient::morph_color(start_color, end_color, ratio));
        }
        ret
    }

    /// Start line style 2 (Java `getStartLineStyle2`,
    /// MORPHLINESTYLE2.java:187-204; upstream sets
    /// `color` unconditionally before the fill branch —
    /// preserved).
    #[must_use]
    pub fn get_start_line_style2(&self) -> LineStyle2 {
        let mut ret = self.base_at(self.start_width);
        ret.color = self.start_color;
        if self.has_fill_flag {
            ret.fill_type = self
                .fill_type
                .as_deref()
                .map(|fill| Box::new(fill.get_start_fill_style()));
        }
        ret
    }

    /// End line style 2 (Java `getEndLineStyle2`,
    /// MORPHLINESTYLE2.java:210-227; same unconditional
    /// color assignment as the start variant).
    #[must_use]
    pub fn get_end_line_style2(&self) -> LineStyle2 {
        let mut ret = self.base_at(self.end_width);
        ret.color = self.end_color;
        if self.has_fill_flag {
            ret.fill_type = self
                .fill_type
                .as_deref()
                .map(|fill| Box::new(fill.get_end_fill_style()));
        }
        ret
    }
}
