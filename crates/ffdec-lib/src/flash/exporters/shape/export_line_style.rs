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
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each accessed separately; packing into bits would only add accessors"
)]
#[derive(Debug, Clone)]
pub struct ExportLineStyle {
    /// Stroke width in twips (Java `width`).
    pub width: i32,
    /// Solid color (Java `color`).
    pub color: Option<Rgba>,
    /// LineStyle2 flag (Java `isLineStyle2`).
    pub is_line_style2: bool,
    /// No-horizontal-scale flag (Java `noHScaleFlag`).
    pub no_h_scale_flag: bool,
    /// No-vertical-scale flag (Java `noVScaleFlag`).
    pub no_v_scale_flag: bool,
    /// Pixel hinting flag (Java `pixelHintingFlag`).
    pub pixel_hinting_flag: bool,
    /// Start cap style (Java `startCapStyle`).
    pub start_cap_style: i32,
    /// End cap style (Java `endCapStyle`).
    pub end_cap_style: i32,
    /// Join style (Java `joinStyle`).
    pub join_style: i32,
    /// No-close flag (Java `noClose`).
    pub no_close: bool,
    /// Miter limit factor (Java `miterLimitFactor`).
    pub miter_limit_factor: f32,
    /// Has fill flag (Java `hasFillFlag`).
    pub has_fill_flag: bool,
    /// Fill type (Java `fillType`).
    pub fill_type: Option<Box<FillStyle>>,
}

impl From<&V1LineStyle> for ExportLineStyle {
    fn from(s: &V1LineStyle) -> Self {
        Self {
            width: s.width,
            color: s.color,
            is_line_style2: false,
            no_h_scale_flag: false,
            no_v_scale_flag: false,
            pixel_hinting_flag: false,
            start_cap_style: 0,
            end_cap_style: 0,
            join_style: 0,
            no_close: false,
            miter_limit_factor: 0.0,
            has_fill_flag: false,
            fill_type: None,
        }
    }
}

impl From<&V2LineStyle> for ExportLineStyle {
    fn from(s: &V2LineStyle) -> Self {
        Self {
            width: s.width,
            color: s.color,
            is_line_style2: true,
            no_h_scale_flag: s.no_h_scale_flag,
            no_v_scale_flag: s.no_v_scale_flag,
            pixel_hinting_flag: s.pixel_hinting_flag,
            start_cap_style: s.start_cap_style,
            end_cap_style: s.end_cap_style,
            join_style: s.join_style,
            no_close: s.no_close,
            miter_limit_factor: s.miter_limit_factor,
            has_fill_flag: s.has_fill_flag,
            fill_type: s.fill_type.clone(),
        }
    }
}
