//! XFL (Animate `.fla`) package reader and writer.
//!
//! Opens zip packages (`.fla`/`.xfl`) and loose XFL folders, parses
//! `DOMDocument.xml` and `LIBRARY/*.xml` symbols by local element
//! name (Animate namespace URIs vary by version), and inventories
//! timelines, media, and `bin/*.dat` payloads. The [`write`] module
//! serializes the model back to XFL/XML (documents, timelines,
//! layers, frames, effects, motion, sound, publish settings) as
//! printer documents. Lowering XFL documents to SWF is a separate
//! concern owned by `flex-xfl-compile`.
//!
//! Schema surface (Adobe XFL): stage attributes with Animate
//! defaults (550×400, `#FFFFFF`, 24fps), library folders, media and
//! font items, symbol includes, timelines (layers/frames/elements).
//! Every node keeps its raw attribute map; unknown elements are
//! preserved as `ElementKind::Unknown`, never dropped.

mod component_payload;
mod cubics;
mod error;
mod filters;
mod interior;
mod model;
mod motion_object;
mod package;
mod package_walk;
mod paint;
mod par_pool;
mod parse;
mod primitive;
mod publish;
mod sound;
mod stored_morph;
mod timeline;
mod tlf_format;
mod tlf_text;
pub mod write;
mod write_document;
mod write_filters;
mod write_interior;
mod write_motion;
mod write_sound;
mod write_tokens;

pub use component_payload::ComponentParam;
pub use error::XflError;
pub use filters::{
    AdjustColorData, BevelData, BlurData, DropShadowData, FilterEntry, FilterKind, GlowData,
    GradientEntryData, GradientFilterData,
};
pub use model::{
    DomDocument, EdgeSegment, ElementKind, FillKind, FillStyleEntry, FontItem, Frame,
    GradientEntry, InstanceColor, Layer, LayerType, LibraryFolder, Matrix2d, MediaItem, MediaKind,
    MorphHint, RawAttrs, ShapeEdge, ShapeInterior, Stage, StrokeStyleEntry, SymbolItem, SymbolType,
    TextData, TextRun, Timeline, TimelineElement,
};
pub use motion_object::{MotionKeyframe, MotionObject, MotionProperty, MotionSettings, TimeMap};
pub use package::{PackageEntry, XflPackage};
pub use parse::{parse_document, parse_symbol};
pub use publish::{
    PublishFlashProps, PublishFormatProps, PublishHtmlProps, PublishProfile, PublishSettings,
    publish_settings_to_xml,
};
pub use sound::SoundEnvelopePoint;
pub use stored_morph::{StoredMorph, StoredMorphCurve, StoredMorphSegment};
