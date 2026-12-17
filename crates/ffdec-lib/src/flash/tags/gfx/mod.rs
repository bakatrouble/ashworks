// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.tags.gfx`
//! (GFX profile tags, ids 1000-1009; dispatched
//! only for GFX files, mirroring upstream).

pub mod define_compacted_font;
pub mod define_external_gradient;
pub mod define_external_image;
pub mod define_external_image2;
pub mod define_external_sound;
pub mod define_external_stream_sound;
pub mod define_gradient_map;
pub mod define_sub_image;
pub mod exporter_info;
pub mod font_texture_info;
pub mod resolve_gfx_tag;

pub use define_compacted_font::DefineCompactedFont;
pub use define_external_gradient::DefineExternalGradient;
pub use define_external_image::DefineExternalImage;
pub use define_external_image2::DefineExternalImage2;
pub use define_external_sound::DefineExternalSound;
pub use define_external_stream_sound::DefineExternalStreamSound;
pub use define_gradient_map::DefineGradientMap;
pub use define_sub_image::DefineSubImage;
pub use exporter_info::ExporterInfo;
pub use font_texture_info::FontTextureInfo;
pub use resolve_gfx_tag::resolve_gfx_tag;
