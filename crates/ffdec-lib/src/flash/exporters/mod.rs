// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.exporters`
//! (script export support).

/// AMF exporter (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::amf;
/// Binary-data exporter (defined in `ffdec-swf`);
/// re-exported here for the existing path.
pub use ffdec_swf::exporters::binary_data_exporter;
/// Shared shape geometry (defined in `ffdec-swf`);
/// re-exported here for the existing path.
pub use ffdec_swf::exporters::commonshape;
/// Shared exporter plumbing (defined in
/// `ffdec-swf::exporters::exported_file`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::exported_file;
/// Font exporter (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::font_exporter;
/// Font4 exporter (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::font4_exporter;
/// Image exporter (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::image_exporter;
pub mod image_formats;
/// Image pixel decoding (defined in `ffdec-swf`);
/// re-exported here for the existing path.
pub use ffdec_swf::exporters::image_pixel_data;
/// Exporter modes (defined in `ffdec-swf` for the
/// asset exporters and in `ffdec-avm2` for the script
/// exporter); re-exported here.
pub mod modes {
    pub use ffdec_avm2::exporters::modes::script_export_mode;
    pub use ffdec_swf::exporters::modes::*;
}
/// Script exporters (defined in `ffdec-avm2`);
/// re-exported here for the existing path.
pub use ffdec_avm2::exporters::script;
/// Exporter settings (defined in `ffdec-swf` for the
/// asset exporters and in `ffdec-avm2` for the script
/// exporter); re-exported here.
pub mod settings {
    pub use ffdec_avm2::exporters::settings::script_export_settings;
    pub use ffdec_swf::exporters::settings::*;
}
/// Shape exporter (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::shape;
/// Sound exporter (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::sound_exporter;
/// Symbol-class exporter (defined in `ffdec-swf`);
/// re-exported here for the existing path.
pub use ffdec_swf::exporters::symbol_class_exporter;
/// Text exporter (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::text_exporter;
/// Formatted text (defined in `ffdec-swf`); re-exported
/// here for the existing path.
pub use ffdec_swf::exporters::text_formatted;
