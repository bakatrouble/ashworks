//! XFL document model (phase-0 spike: parse + inventory only).
//!
//! Modeled fields cover the schema surface phase 1 (static content
//! lowering) needs first; every element also keeps its raw attribute
//! map so unmodeled schema surface is preserved, never dropped.

use crate::filters::FilterEntry;
use std::collections::BTreeMap;

/// Raw attribute map (local names) kept on every modeled node.
pub type RawAttrs = BTreeMap<String, String>;

/// Maximum nesting depth for the recursive parse walks (folder
/// layers, `DOMGroup` members, library folders). Real exports
/// nest a handful of levels; beyond this the parse fails with
/// [`crate::XflError::Parse`] instead of overflowing the stack
/// (measured pre-fix: `parse_element` overflowed at depth 1000).
pub(crate) const MAX_PARSE_NESTING_DEPTH: usize = 128;

/// 2x3 affine from an XFL `<Matrix>` (`a b c d tx ty`, identity defaults).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix2d {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for Matrix2d {
    fn default() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        }
    }
}

/// Stage/document properties with Animate defaults applied
/// (width 550, height 400, background `#FFFFFF`, frame rate 24).
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    pub width: f64,
    pub height: f64,
    pub background_color: String,
    pub frame_rate: f64,
    pub raw_attrs: RawAttrs,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            width: 550.0,
            height: 400.0,
            background_color: "#FFFFFF".to_string(),
            frame_rate: 24.0,
            raw_attrs: RawAttrs::new(),
        }
    }
}

/// One `<DOMFolder>` in the library folder tree.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryFolder {
    pub name: Option<String>,
    pub children: Vec<LibraryFolder>,
    pub raw_attrs: RawAttrs,
}

/// Media item kind (`DOMBitmapItem` / `DOMSoundItem` / other).
#[derive(Debug, Clone, PartialEq)]
pub enum MediaKind {
    Bitmap,
    Sound,
    Unknown(String),
}

/// One `<media>` entry: inventory only (no binary decode).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaItem {
    pub kind: MediaKind,
    pub name: Option<String>,
    /// `href` as authored (relative to the package root area).
    pub href: Option<String>,
    /// Bitmap compression (`compressionType`, else
    /// `originalCompressionType`; corpus: all `lossless`).
    pub compression_type: Option<String>,
    /// Bitmap `quality` attr as authored, when present.
    pub quality: Option<f64>,
    pub raw_attrs: RawAttrs,
}

/// One `<fonts><DOMFontItem>` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct FontItem {
    pub name: Option<String>,
    pub raw_attrs: RawAttrs,
}

/// Symbol kind from `symbolType`; absent means movie clip.
#[derive(Debug, Clone, PartialEq)]
pub enum SymbolType {
    Graphic,
    Button,
    MovieClip,
    /// `DOMComponentItem` library entries (component definitions).
    Component,
    Unknown(String),
}

impl SymbolType {
    #[must_use]
    pub fn from_attr(value: Option<&str>) -> Self {
        match value {
            Some("graphic") => Self::Graphic,
            Some("button") => Self::Button,
            Some("movie clip") | None => Self::MovieClip,
            Some(other) => Self::Unknown(other.to_string()),
        }
    }
}

/// One parsed `DOMDocument.xml`.
#[derive(Debug, Clone, PartialEq)]
pub struct DomDocument {
    pub stage: Stage,
    /// Raw `DOMDocument` attributes (`currentTimeline`, versions, …).
    pub raw_attrs: RawAttrs,
    pub folders: Vec<LibraryFolder>,
    pub media: Vec<MediaItem>,
    pub fonts: Vec<FontItem>,
    /// `href`s from `<symbols><Include>` in authored order.
    pub symbol_includes: Vec<String>,
    pub timelines: Vec<Timeline>,
}

/// One `LIBRARY/<path>.xml` symbol (`DOMSymbolItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolItem {
    pub name: Option<String>,
    pub symbol_type: SymbolType,
    /// `linkage*` attributes kept raw (`linkageClassName`,
    /// `linkageExportForAS`, …).
    pub linkage_attrs: RawAttrs,
    /// `scaleGrid` attribute when present (raw "x1 y1 x2 y2" form).
    pub scale_grid: Option<String>,
    pub timeline: Option<Timeline>,
    pub raw_attrs: RawAttrs,
}

/// One timeline (`DOMTimeline` in a document or symbol).
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub name: Option<String>,
    pub layers: Vec<Layer>,
    pub raw_attrs: RawAttrs,
}

/// Layer kind from `layerType`; absent means normal.
#[derive(Debug, Clone, PartialEq)]
pub enum LayerType {
    Normal,
    Mask,
    Masked,
    Guide,
    Folder,
    Unknown(String),
}

impl LayerType {
    #[must_use]
    pub fn from_attr(value: Option<&str>) -> Self {
        match value {
            Some("mask") => Self::Mask,
            Some("masked") => Self::Masked,
            Some("guide") => Self::Guide,
            Some("folder") => Self::Folder,
            Some(other) => Self::Unknown(other.to_string()),
            None => Self::Normal,
        }
    }
}

/// One timeline layer; folder layers nest child layers.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: Option<String>,
    pub layer_type: LayerType,
    /// `parentLayerIndex` (mask/masked/guide relationships).
    pub parent_layer_index: Option<i32>,
    pub frames: Vec<Frame>,
    /// Nested layers when this layer is a folder.
    pub children: Vec<Layer>,
    pub raw_attrs: RawAttrs,
}

/// One `DOMFrame` span.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// `index` attribute, or the ordinal position when absent.
    pub index: usize,
    /// `duration` attribute (default 1).
    pub duration: u32,
    /// `tweenType` (`motion`/`classic`/`shape`/`none` in authored form).
    pub tween_type: Option<String>,
    /// Frame label (`label` attribute, falling back to `name`).
    pub label: Option<String>,
    /// Frame ActionScript from `<Actionscript><script><![CDATA[…]]>`
    /// when present (exact CDATA text, concatenated if several).
    pub script: Option<String>,
    pub elements: Vec<TimelineElement>,
    /// All frame attributes raw (sound attrs included).
    pub raw_attrs: RawAttrs,
}

/// Element inventory kind inside a frame. Unknown elements are
/// preserved with their authored kind name, never dropped.
#[derive(Debug, Clone, PartialEq)]
pub enum ElementKind {
    Shape,
    Group,
    SymbolInstance,
    BitmapInstance,
    /// `DOMText` / `DOMDynamicText` / `DOMStaticText`.
    Text,
    /// Object-drawing primitives (`DOMRectangleObject`, `DOMOvalObject`).
    Primitive,
    Unknown(String),
}

/// One gradient stop (`GradientEntry`).
#[derive(Debug, Clone, PartialEq)]
pub struct GradientEntry {
    /// `#RRGGBB` as authored.
    pub color: Option<String>,
    pub ratio: Option<f64>,
    pub alpha: Option<f64>,
    pub raw_attrs: RawAttrs,
}

/// Paint kind for a fill/stroke entry. Gradient internals beyond the
/// stops/matrix are kept raw (`raw_attrs` on the entry).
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

/// One `<Edge>`: style refs + decoded segments when the compact
/// `edges` string DSL decodes cleanly. Cubic (`cubics` attr) and
/// morph-token (`#…`) edges keep raw strings with `decodable=false`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeEdge {
    pub fill_style_0: u16,
    pub fill_style_1: u16,
    pub stroke_style: u16,
    pub segments: Vec<EdgeSegment>,
    pub edges_raw: Option<String>,
    pub cubics_raw: Option<String>,
    pub decodable: bool,
    /// `cubics` edge in a shape that also carries an `edges`
    /// edge: the alternate (morph-end) outline representation,
    /// not part of the published shape (measured corpus-wide:
    /// every cubics-bearing shape has an edges edge).
    pub alternate: bool,
    pub raw_attrs: RawAttrs,
}

/// Typed `DOMShape` interior (`fills`/`strokes`/`edges`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShapeInterior {
    /// Shape-level `<matrix>` transform (baked at publish).
    pub matrix: Option<Matrix2d>,
    pub fills: Vec<FillStyleEntry>,
    pub strokes: Vec<StrokeStyleEntry>,
    pub edges: Vec<ShapeEdge>,
}

/// Instance color transform (`<color><Color …/></color>`): multipliers
/// and offsets as authored (multipliers default 1.0, offsets 0).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InstanceColor {
    pub red_multiplier: Option<f64>,
    pub green_multiplier: Option<f64>,
    pub blue_multiplier: Option<f64>,
    pub alpha_multiplier: Option<f64>,
    pub red_offset: Option<f64>,
    pub green_offset: Option<f64>,
    pub blue_offset: Option<f64>,
    pub alpha_offset: Option<f64>,
    pub raw_attrs: RawAttrs,
}

/// One text run (`DOMTextRun`): characters + `DOMTextAttrs` fields
/// that lowering consumes; everything else stays in `raw_attrs`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextRun {
    pub characters: String,
    pub face: Option<String>,
    /// `size` attribute (points).
    pub size: Option<f64>,
    /// `bitmapSize` attribute (twips) when `size` is absent.
    pub bitmap_size: Option<f64>,
    pub fill_color: Option<String>,
    pub alignment: Option<String>,
    pub line_spacing: Option<f64>,
    pub raw_attrs: RawAttrs,
}

/// Text element payload (`DOMStaticText` / `DOMDynamicText`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextData {
    pub dynamic: bool,
    /// Element `width`/`height` attributes (px, 0 when absent).
    pub width: f64,
    pub height: f64,
    pub runs: Vec<TextRun>,
    pub raw_attrs: RawAttrs,
}

/// One frame element (inventory-depth: kind + refs + matrix + raw).
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineElement {
    pub kind: ElementKind,
    /// `libraryItemRef` (newer exports) or `libraryItemName`
    /// (measured in corpus exports) for symbol instances.
    pub library_item_ref: Option<String>,
    /// Instance `name` attribute (placement name at publish).
    pub name: Option<String>,
    /// Instance `<color>` transform when present.
    pub color: Option<InstanceColor>,
    /// `bitmapItemRef` for bitmap instances.
    pub bitmap_item_ref: Option<String>,
    /// `<matrix><Matrix>` when present.
    pub matrix: Option<Matrix2d>,
    /// Child element local names (e.g. shape `edges`/`fills`).
    pub child_names: Vec<String>,
    /// Direct character data for text elements.
    pub text_content: Option<String>,
    /// Parsed text payload for text elements.
    pub text: Option<TextData>,
    /// Typed interior for `DOMShape` elements.
    pub shape: Option<Box<ShapeInterior>>,
    /// `<filters>` entries when present (placement filters).
    pub filters: Vec<FilterEntry>,
    /// Nested elements for `DOMGroup` (`<members>` children, recursive).
    pub members: Vec<TimelineElement>,
    pub raw_attrs: RawAttrs,
}
