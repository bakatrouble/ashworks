// SPDX-License-Identifier: LGPL-3.0-or-later
//! XFL export (Java `flash/xfl` entry points
//! adapted onto the shared `flex-xfl`
//! model/writers).
//!
//! Documented deviations (see `converter`
//! module docs and the port map XFL rows):
//! shape conversion uses direct records (no
//! `ShapeFixer`/`ShapePaints` normalization),
//! tween detection and morph-symbol
//! extraction are future work, frame ActionScript text
//! comes from sibling
//! integration points (`converter::script`),
//! and several Java XML children with no
//! flex-xfl model field (`transformationPoint`,
//! `MatteColor`, button instance scripts) are
//! omitted at those documented gaps.

pub mod as2_component_converter;
pub mod as2_registration;
pub mod bin_data_output_stream;
pub mod character_library_names;
pub mod classic_tween_apply;
pub mod classic_tween_detector;
pub mod classic_tween_fit;
pub mod component_collection;
pub mod component_converter;
pub mod component_definition;
pub mod component_icons;
pub mod component_library;
pub mod converter;
pub mod easing_detector;
pub mod export;
pub mod export_settings;
pub mod filter_tween_detector;
pub mod filter_tween_identity;
pub mod filter_tween_read;
pub mod filter_tween_values;
pub mod fla_version;
pub mod initializer_analysis;
pub mod morph_contour;
pub mod morph_shape_endings;
pub mod morph_shape_raw;
pub mod morph_shape_symbols;
pub mod morph_shape_tween;
pub mod morph_shape_tween_apply;
pub mod motion_tween_alpha;
pub mod motion_tween_build;
pub mod motion_tween_build_props;
pub mod motion_tween_detector;
pub mod motion_tween_detector_component;
pub mod motion_tween_filter_write;
pub mod motion_tween_fit;
pub mod motion_tween_fit_inputs;
pub mod motion_tween_native;
pub mod motion_tween_segments;
pub mod motion_tween_write;
pub mod native_time_map;
pub mod preset_easing;
pub mod progress;
pub mod shape_paints;
pub mod shapefixer;
pub mod smart_clip_runtime;
pub mod tween_detection_budget;

pub use bin_data_output_stream::BinDataOutputStream;
pub use component_definition::ComponentDefinition;
pub use export::{
    ExportError, export_document, export_package, export_package_with, export_package_with_progress,
};
pub use export_settings::XflExportSettings;
pub use fla_version::{CfbFlaVersion, FlaVersion};
pub use progress::{NoopProgressSink, XflPhase, XflProgressSink};
pub use shape_paints::{ShapePaints, ShapePaintsError};
