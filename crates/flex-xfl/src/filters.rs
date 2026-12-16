//! Filter entry model (`<filters>` children on timeline
//! elements); lowering lives in `flex-media`.

use crate::model::RawAttrs;

/// Typed `DropShadowFilter` fields as authored; absent attributes
/// stay `None` (lowering supplies the paired-export defaults).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DropShadowData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    /// `angle` attribute (degrees) when present.
    pub angle: Option<f64>,
    pub distance: Option<f64>,
    pub strength: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
    pub knockout: bool,
    pub inner: bool,
    pub hide_object: bool,
    pub color: Option<String>,
    pub alpha: Option<f64>,
}

/// Typed `GlowFilter` fields as authored; absent attributes
/// stay `None` (lowering supplies the Animate paired-export
/// defaults: blur 5, strength 1, quality 1, red opaque).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlowData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    pub strength: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
    pub inner: bool,
    pub knockout: bool,
    pub color: Option<String>,
    pub alpha: Option<f64>,
}

/// Typed `BlurFilter` fields as authored; absent attributes
/// stay `None` (lowering supplies the paired defaults).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BlurData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
}

/// One `<filters>` entry: typed drop shadow/glow/blur, or the
/// authored kind name preserved raw for kinds lowering does
/// not support.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterKind {
    DropShadow(DropShadowData),
    Glow(GlowData),
    Blur(BlurData),
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterEntry {
    pub kind: FilterKind,
    pub raw_attrs: RawAttrs,
}
