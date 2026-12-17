// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.types.gfx`
//! (GFx font/texture data types; the GFxInputStream
//! font-format parser types land separately).

pub mod font_info;
pub mod glyph_idx;
pub mod tex_glyph;

pub use font_info::FontInfo;
pub use glyph_idx::GlyphIdx;
pub use tex_glyph::TexGlyph;
