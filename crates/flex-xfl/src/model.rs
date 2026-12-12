//! XFL document model (phase-0 spike: parse + inventory only).
//!
//! Modeled fields cover the schema surface phase 1 (static content
//! lowering) needs first; every element also keeps its raw attribute
//! map so unmodeled schema surface is preserved, never dropped.

use std::collections::BTreeMap;

/// Raw attribute map (local names) kept on every modeled node.
pub type RawAttrs = BTreeMap<String, String>;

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

/// One frame element (inventory-depth: kind + refs + matrix + raw).
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineElement {
    pub kind: ElementKind,
    /// `libraryItemRef` for symbol instances.
    pub library_item_ref: Option<String>,
    /// `bitmapItemRef` for bitmap instances.
    pub bitmap_item_ref: Option<String>,
    /// `<matrix><Matrix>` when present.
    pub matrix: Option<Matrix2d>,
    /// Child element local names (e.g. shape `edges`/`fills`).
    pub child_names: Vec<String>,
    /// Direct character data for text elements.
    pub text_content: Option<String>,
    pub raw_attrs: RawAttrs,
}
