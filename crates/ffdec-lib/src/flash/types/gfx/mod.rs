// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.types.gfx`
//! (GFx font/texture data types; parse side —
//! `write` halves deferred with GFx
//! serialization).

pub mod contour_type;
pub mod edge_type;
pub mod font_info;
pub mod font_type;
pub mod gfx_input_stream;
pub mod glyph_idx;
pub mod glyph_info_type;
pub mod glyph_type;
pub mod kerning_pair_type;
pub mod tex_glyph;

pub use contour_type::ContourType;
pub use edge_type::EdgeType;
pub use font_info::FontInfo;
pub use font_type::FontType;
pub use gfx_input_stream::GFxInputStream;
pub use glyph_idx::GlyphIdx;
pub use glyph_info_type::GlyphInfoType;
pub use glyph_type::GlyphType;
pub use kerning_pair_type::KerningPairType;
pub use tex_glyph::TexGlyph;
