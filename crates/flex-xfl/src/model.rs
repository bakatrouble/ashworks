//! XFL document model: modeled fields for lowering; every node
//! also keeps its raw attribute map (nothing unmodeled is dropped).

use crate::filters::FilterEntry;
use std::collections::BTreeMap;

/// Raw attribute map (local names) kept on every modeled node.
pub type RawAttrs = BTreeMap<String, String>;

/// Maximum nesting depth for recursive parse walks.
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

/// Stage properties with Animate defaults (550x400, 24fps).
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
    /// Bitmap compression (`compressionType`, else `originalCompressionType`).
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
    /// `DOMComponentItem` entries; lowering gates whole-symbol (no publish owner for class binding/instance params).
    Component,
    Unknown(String),
}

impl SymbolType {
    #[must_use]
    pub fn from_attr(value: Option<&str>) -> Self {
        match value {
            Some("graphic") => Self::Graphic,
            Some("button") => Self::Button,
            Some("component") => Self::Component,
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
    /// `linkage*` attributes kept raw (`linkageClassName`, `linkageExportForAS`, …).
    pub linkage_attrs: RawAttrs,
    /// 9-slice corners (left, right, top, bottom) in px when all four `scaleGrid*` attrs parse.
    pub scale_grid_corners: Option<(f64, f64, f64, f64)>,
    pub component_params: Vec<crate::component_payload::ComponentParam>, // typed (f78)
    pub parameters_xml: Option<String>,
    pub class_properties_xml: Option<String>, // raw CDATA text (f88)
    pub custom_icon: Option<RawAttrs>,        // inner CustomIcon attrs (f88)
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
    /// Frame ActionScript from `<Actionscript><script><![CDATA[…]]>`.
    pub script: Option<String>,
    /// `<SoundEnvelope>` points when present; empty when absent.
    pub sound_envelope: Vec<crate::sound::SoundEnvelopePoint>,
    /// `<morphHintsList>` present on this frame.
    pub has_morph_hints: bool,
    /// Parsed `<MorphHint>` records (points in twips).
    pub morph_hints: Vec<MorphHint>,
    /// Stored `<MorphShape>` computed tween, when present.
    pub stored_morph: Option<crate::stored_morph::StoredMorph>,
    /// Parsed `<motionObjectXML>` AnimationCore, when present.
    pub motion_object: Option<crate::motion_object::MotionObject>,
    pub elements: Vec<TimelineElement>,
    /// All frame attributes raw (sound attrs included).
    pub raw_attrs: RawAttrs,
}

/// One `<MorphHint>`: start/end outline points in twips.
#[derive(Debug, Clone, PartialEq)]
pub struct MorphHint {
    pub start_point: Option<(f64, f64)>,
    pub end_point: Option<(f64, f64)>,
    /// Authored `key` attribute (letter order is file order).
    pub key: String,
    pub raw_attrs: RawAttrs,
}

/// Element kind inside a frame (unknowns preserved by name).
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

/// Instance color transform as authored (mult default 1, off 0).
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

/// One text run: characters + consumed `DOMTextAttrs` fields.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextRun {
    pub characters: String,
    pub face: Option<String>,
    pub size: Option<f64>, // points; bitmap_size (twips) when absent
    pub bitmap_size: Option<f64>,
    pub fill_color: Option<String>,
    pub alignment: Option<String>,
    pub line_spacing: Option<f64>,
    pub paragraph_start: bool, // TLF paragraph-opening run
    pub raw_attrs: RawAttrs,
}

/// Text payload (`DOMStaticText` / `DOMDynamicText` / `DOMInputText`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextData {
    pub dynamic: bool,
    pub input: bool, // editable input form (DOMInputText / TLF readWrite)
    pub width: f64,  // element `width` attr (px, 0 when absent)
    pub height: f64,
    pub runs: Vec<TextRun>,
    pub raw_attrs: RawAttrs,
}

/// One frame element (inventory-depth: kind + refs + matrix + raw).
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineElement {
    pub kind: ElementKind,
    /// `libraryItemRef` (newer) or `libraryItemName` (older) for symbol instances.
    pub library_item_ref: Option<String>,
    pub name: Option<String>,         // placement name at publish
    pub color: Option<InstanceColor>, // instance <color> transform
    /// `bitmapItemRef` for bitmap instances.
    pub bitmap_item_ref: Option<String>,
    pub matrix: Option<Matrix2d>, // <matrix><Matrix> when present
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
