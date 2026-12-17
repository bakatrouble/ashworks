// SPDX-License-Identifier: LGPL-3.0-or-later
//! XFL export (Java `flash/xfl` entry points
//! adapted onto the shared `flex-xfl`
//! model/writers).
//!
//! Documented deviations:
//! - Only the main (and sprite) timelines'
//!   structure is exported: layers per depth,
//!   one duration-1 frame per SWF frame,
//!   symbol-instance elements for placements.
//!   Shape/text/image/button interior
//!   conversion (FFDec `exporters/shape` etc.)
//!   and tween detection are deferred.
//! - Frame ActionScript is not emitted
//!   (AS1/2 action model and AS3 frame-script
//!   recovery are follow-up slices).
//! - Placed non-sprite characters reference
//!   `char_<id>` library names resolved where
//!   a symbol is emitted (sprites); other
//!   characters are placeholder references.

pub mod bin_data_output_stream;
pub mod character_library_names;
pub mod component_definition;
pub mod export;
pub mod export_settings;
pub mod fla_version;
pub mod tween_detection_budget;

pub use bin_data_output_stream::BinDataOutputStream;
pub use export::{export_document, export_package};
pub use export_settings::XflExportSettings;
pub use fla_version::{CfbFlaVersion, FlaVersion};
