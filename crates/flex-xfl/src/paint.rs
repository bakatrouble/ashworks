// SPDX-License-Identifier: LGPL-3.0-or-later
//! Paint/shape interior model types
//! (`GradientEntry`, `FillKind`, `ShapeEdge`,
//! `ShapeInterior`); re-exported through
//! `model` for the established import paths.
//! (Split from `model.rs` for the 400-line
//! layout gate; types identical to master's
//! inline definitions plus lane=xfl's
//! additive `FillKind::Bitmap` variant.)

use crate::model::{Matrix2d, RawAttrs};

/// One gradient stop (`GradientEntry`).
#[derive(Debug, Clone, PartialEq)]
pub struct GradientEntry {
    /// `#RRGGBB` as authored.
    pub color: Option<String>,
    pub ratio: Option<f64>,
    pub alpha: Option<f64>,
    pub raw_attrs: RawAttrs,
}

/// Paint kind for a fill/stroke entry (gradient internals raw).
#[derive(Debug, Clone, PartialEq)]
pub enum FillKind {
    Solid {
        /// `#RRGGBB` as authored (`None` = absent, Flash default black).
        color: Option<String>,
        alpha: Option<f64>,
    },
    LinearGradient {
        spread_method: Option<String>,
        interpolation_method: Option<String>,
        matrix: Option<Matrix2d>,
        entries: Vec<GradientEntry>,
    },
    RadialGradient {
        spread_method: Option<String>,
        interpolation_method: Option<String>,
        focal_point_ratio: Option<f64>,
        matrix: Option<Matrix2d>,
        entries: Vec<GradientEntry>,
    },
    /// `<BitmapFill>`: bitmap pattern paint (FFDec
    /// `XFLConverter.convertFillStyle` bitmap-fill
    /// arm writes `bitmapPath`, `bitmapIsClipped`
    /// and a `<matrix>`).
    Bitmap {
        /// `bitmapPath` attribute as authored.
        bitmap_path: Option<String>,
        /// `bitmapIsClipped` attribute (clipped vs
        /// repeating) as authored.
        bitmap_is_clipped: bool,
        /// `<matrix>` transform as authored.
        matrix: Option<Matrix2d>,
    },
    /// Any other paint element, kind name preserved.
    Unknown(String),
}

/// One `<FillStyle>` entry; `index` is the authored 1-based index.
#[derive(Debug, Clone, PartialEq)]
pub struct FillStyleEntry {
    pub index: u16,
    pub fill: FillKind,
    pub raw_attrs: RawAttrs,
}

/// One `<StrokeStyle>` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeStyleEntry {
    pub index: u16,
    /// `weight` attribute of the stroke element (points).
    pub weight: Option<f64>,
    pub paint: FillKind,
    /// Stroke element attrs (`scaleMode`, `caps`, `joints`, …) raw.
    pub stroke_raw_attrs: RawAttrs,
    pub raw_attrs: RawAttrs,
}

/// One decoded edge segment (absolute user units).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EdgeSegment {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    CurveTo(f64, f64, f64, f64),
}

/// One `<Edge>`: style refs + decoded segments (malformed raw).
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeEdge {
    pub fill_style_0: u16,
    pub fill_style_1: u16,
    pub stroke_style: u16,
    pub segments: Vec<EdgeSegment>,
    pub edges_raw: Option<String>,
    pub cubics_raw: Option<String>,
    pub decodable: bool,
    pub alternate: bool, // morph-end outline beside `edges`; skipped
    pub raw_attrs: RawAttrs,
}

/// Typed `DOMShape` interior (`fills`/`strokes`/`edges`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShapeInterior {
    pub matrix: Option<Matrix2d>, // shape-level transform (baked at publish)
    pub fills: Vec<FillStyleEntry>,
    pub strokes: Vec<StrokeStyleEntry>,
    pub edges: Vec<ShapeEdge>,
}
