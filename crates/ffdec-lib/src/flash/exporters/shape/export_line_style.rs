// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `commonshape/LineStyle.java`
//! (`flash/exporters/commonshape/LineStyle.java`): the
//! normalized v1/v2 line-style adapter the shape exporters
//! consume (Java `commonshape/FillStyle.java` is a pure
//! field copy of `FILLSTYLE`, so the Rust port reuses
//! `flash::types::FillStyle` directly).

use crate::flash::types::fill_style::FillStyle;
use crate::flash::types::line_style::LineStyle as V1LineStyle;
use crate::flash::types::line_style2::LineStyle2 as V2LineStyle;
use crate::flash::types::rgba::Rgba;

/// Normalized line style (Java
/// `commonshape/LineStyle.java:24-74`): v1 fields zeroed,
/// v2 fields carried when present.
#[derive(Debug, Clone)]
pub struct ExportLineStyle {
    /// Stroke width in twips (Java `width`).
    pub width: i32,
    /// Solid color (Java `color`).
    pub color: Option<Rgba>,
    /// Start cap style (Java `startCapStyle`).
    pub start_cap_style: i32,
    /// End cap style (Java `endCapStyle`).
    pub end_cap_style: i32,
    /// Join style (Java `joinStyle`).
    pub join_style: i32,
    /// Miter limit factor (Java `miterLimitFactor`).
    pub miter_limit_factor: f32,
    /// Fill type (Java `fillType`).
    pub fill_type: Option<Box<FillStyle>>,
    /// Flag bits: line-style2 / no-h-scale /
    /// no-v-scale / pixel-hinting / no-close /
    /// has-fill (see the `*_FLAG` consts in the
    /// impl below).
    flags: u32,
}

impl ExportLineStyle {
    pub const IS_LINE_STYLE2_FLAG: u32 = 1 << 0;
    pub const NO_H_SCALE_FLAG: u32 = 1 << 1;
    pub const NO_V_SCALE_FLAG: u32 = 1 << 2;
    pub const PIXEL_HINTING_FLAG: u32 = 1 << 3;
    pub const NO_CLOSE_FLAG: u32 = 1 << 4;
    pub const HAS_FILL_FLAG: u32 = 1 << 5;

    /// Builds one flag bit from a parsed condition.
    #[must_use]
    pub const fn bit(on: bool, flag: u32) -> u32 {
        if on { flag } else { 0 }
    }

    /// LineStyle2 flag (Java `isLineStyle2`).
    #[must_use]
    pub const fn is_line_style2(&self) -> bool {
        self.flags & Self::IS_LINE_STYLE2_FLAG != 0
    }

    /// Sets the line-style2 flag.
    pub fn set_is_line_style2(&mut self, on: bool) {
        if on {
            self.flags |= Self::IS_LINE_STYLE2_FLAG;
        } else {
            self.flags &= !Self::IS_LINE_STYLE2_FLAG;
        }
    }

    /// No-horizontal-scale flag (Java `noHScaleFlag`).
    #[must_use]
    pub const fn no_h_scale_flag(&self) -> bool {
        self.flags & Self::NO_H_SCALE_FLAG != 0
    }

    /// Sets the no-horizontal-scale flag.
    pub fn set_no_h_scale_flag(&mut self, on: bool) {
        if on {
            self.flags |= Self::NO_H_SCALE_FLAG;
        } else {
            self.flags &= !Self::NO_H_SCALE_FLAG;
        }
    }

    /// No-vertical-scale flag (Java `noVScaleFlag`).
    #[must_use]
    pub const fn no_v_scale_flag(&self) -> bool {
        self.flags & Self::NO_V_SCALE_FLAG != 0
    }

    /// Sets the no-vertical-scale flag.
    pub fn set_no_v_scale_flag(&mut self, on: bool) {
        if on {
            self.flags |= Self::NO_V_SCALE_FLAG;
        } else {
            self.flags &= !Self::NO_V_SCALE_FLAG;
        }
    }

    /// Pixel hinting flag (Java `pixelHintingFlag`).
    #[must_use]
    pub const fn pixel_hinting_flag(&self) -> bool {
        self.flags & Self::PIXEL_HINTING_FLAG != 0
    }

    /// Sets the pixel-hinting flag.
    pub fn set_pixel_hinting_flag(&mut self, on: bool) {
        if on {
            self.flags |= Self::PIXEL_HINTING_FLAG;
        } else {
            self.flags &= !Self::PIXEL_HINTING_FLAG;
        }
    }

    /// No-close flag (Java `noClose`).
    #[must_use]
    pub const fn no_close(&self) -> bool {
        self.flags & Self::NO_CLOSE_FLAG != 0
    }

    /// Sets the no-close flag.
    pub fn set_no_close(&mut self, on: bool) {
        if on {
            self.flags |= Self::NO_CLOSE_FLAG;
        } else {
            self.flags &= !Self::NO_CLOSE_FLAG;
        }
    }

    /// Has fill flag (Java `hasFillFlag`).
    #[must_use]
    pub const fn has_fill_flag(&self) -> bool {
        self.flags & Self::HAS_FILL_FLAG != 0
    }

    /// Sets the has-fill flag.
    pub fn set_has_fill_flag(&mut self, on: bool) {
        if on {
            self.flags |= Self::HAS_FILL_FLAG;
        } else {
            self.flags &= !Self::HAS_FILL_FLAG;
        }
    }
}

impl From<&V1LineStyle> for ExportLineStyle {
    fn from(s: &V1LineStyle) -> Self {
        Self {
            width: s.width,
            color: s.color,
            start_cap_style: 0,
            end_cap_style: 0,
            join_style: 0,
            miter_limit_factor: 0.0,
            fill_type: None,
            flags: 0,
        }
    }
}

impl From<&V2LineStyle> for ExportLineStyle {
    fn from(s: &V2LineStyle) -> Self {
        Self {
            width: s.width,
            color: s.color,
            start_cap_style: s.start_cap_style,
            end_cap_style: s.end_cap_style,
            join_style: s.join_style,
            miter_limit_factor: s.miter_limit_factor,
            fill_type: s.fill_type.clone(),
            flags: Self::IS_LINE_STYLE2_FLAG
                | Self::bit(s.no_h_scale_flag, Self::NO_H_SCALE_FLAG)
                | Self::bit(s.no_v_scale_flag, Self::NO_V_SCALE_FLAG)
                | Self::bit(s.pixel_hinting_flag, Self::PIXEL_HINTING_FLAG)
                | Self::bit(s.no_close, Self::NO_CLOSE_FLAG)
                | Self::bit(s.has_fill_flag, Self::HAS_FILL_FLAG),
        }
    }
}
