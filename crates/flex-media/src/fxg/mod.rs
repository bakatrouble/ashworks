//! FXG → SWF-shape port (`FlexFXG2SWFTranscoder` subset).
//!
//! Java map (`modules/fxgutils/.../FXG2SWFTranscoder.java` + compiler
//! `flex2/compiler/fxg/FlexFXG2SWFTranscoder.java`, 1268 + 1540 LOC):
//!
//! - FXG DOM (`Graphic` → `Group`/`Path`/`Rect`/`Ellipse`/`Line`/
//!   `BitmapImage` leaves, `Library`/`Definition` shared art) is parsed here
//!   with `quick-xml` 0.42 (the workspace XML crate) into a small node tree.
//! - Leaves lower to `DefineShape` bodies + `PlaceObject` placements
//!   wrapped in one `DefineSprite(framecount = 1)` per graphic/definition,
//!   mirroring `defineShape`/`placeObject` in the Java builder. Cubics
//!   become four quadratic records via Java's fixed
//!   `approximateCubicBezier` (Ellipse through `ShapeBuilder` delta
//!   rounding, Path/Rect through `ShapeHelper` trunc-absolute deltas).
//! - `SolidColor` / `LinearGradient` / `RadialGradient` fills and
//!   `SolidColorStroke` (+ gradient strokes, which SWF `LineStyle` fill
//!   supports) map onto SWF fills; gradient matrices follow Java
//!   `TypeHelper.linear/radialGradientMatrix` over the edge bounds
//!   (fills) or stroke-expanded shape bounds (strokes).
//! - `Definition` references (elements named after a `Library/Definition`,
//!   e.g. `<Drag_Cursors_Elements_Cursor/>`) inline the definition's art at
//!   the use transform (cycle → gate).
//! - Text (`RichText`/`TextGraphic`/ATE), filters, masks/`maskType`,
//!   `BitmapFill`, and external `BitmapImage` sources are **gated**: the
//!   reference generates ActionScript wrapper classes for these
//!   (`FlexFXG2SWFTranscoder.transcode` returns an `FXGSymbolClass` with
//!   generated sources next to the sprite; masks/filters need raster
//!   fallbacks). Gated subtrees still record a [`FxgGate`] with the Java
//!   rationale; sibling vector content around them still emits.
//!
//! Validated structurally against the SDK `assets/*.fxg` fixtures (31
//! files): every file parses, shape/fill census matches the source, and
//! `BusyCursor.fxg` lowers to the same 4-shape art the reference compiled
//! into `Assets.swf` (fill models + bounds, placements aside —
//! tessellation differs, so no byte claim).
mod attrs;
mod bounds;
mod classify;
mod emit;
mod gradient;
mod joint;
mod lower;
mod paint;
mod parse;
mod path;
mod scan;
mod tree;
mod validate;
mod vocab;

pub use classify::{
    FxgFill, FxgGate, FxgMapping, FxgShape, FxgSprite, FxgStroke, parse_fxg_color, transcode_fxg,
};
pub use emit::{
    FxgBitmap, FxgGroup, FxgPiece, FxgPlacement, FxgSwf, FxgSwfSprite, FxgTarget, fxg_to_swf,
    fxg_to_swf_with_images,
};
pub use validate::{FxgError, FxgValidation, FxgWarning, validate_fxg};
