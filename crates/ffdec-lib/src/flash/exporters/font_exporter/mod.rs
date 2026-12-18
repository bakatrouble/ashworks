// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `FontExporter.java`
//! (`flash/exporters/FontExporter.java:169-322`,
//! TTF mode) with the fontations `write-fonts`
//! writer substituted for sfntly/fontastic per
//! the FLEX-260 decision (semantic equivalence:
//! valid TTF a font reader can parse, glyph
//! count/advances/outlines matching the source
//! tag; no byte fidelity to fontastic output).
//!
//! Java mapping notes:
//! - Glyph order stays the SWF order (Java adds
//!   glyphs reversed via fontastic; cmap is
//!   built from the same code mapping either
//!   way, so readers see identical text).
//! - Coordinate transform mirrors the Java
//!   `PathExporter` subclass: `ceil(x/divider)`,
//!   `-ceil(y/divider)` (FontExporter.java:224).
//! - Duplicate/surrogate codes remap to the
//!   Private Use Area (`FontTag.java:901`,
//!   `getCharactersPuaMap`).
//! - Code tables are read raw (no Shift-JIS /
//!   ANSI charset conversion), matching the
//!   `embed` module deviation; `DefineFont` v1
//!   name/flags/codes come from its
//!   `DefineFontInfo[/2]` companion (Java
//!   `DefineFontTag.ensureFontInfo`).
//! - WOFF mode is out of scope (decision).

use font_types::{FWord, Fixed, UfWord, Version16Dot16};
use read_fonts::tables::head::MacStyle;
use write_fonts::FontBuilder;
use write_fonts::tables::head::Head;
use write_fonts::tables::hhea::Hhea;
use write_fonts::tables::hmtx::Hmtx;
use write_fonts::tables::loca::LocaFormat;
use write_fonts::tables::maxp::Maxp;
use write_fonts::tables::post::Post;

use crate::flash::exporters::exported_file::{character_export_file_name, make_file_name};
use crate::flash::swf::Swf;
use crate::flash::tags::define_font_tag::DefineFontTag;
use crate::flash::tags::define_font2_tag::DefineFont2Tag;
use crate::flash::tags::define_font3_tag::DefineFont3Tag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::shape::Shape;

mod glyphs;
mod outlines;
mod tables;

use glyphs::{BuiltGlyphs, build_glyphs};
use outlines::{clamp_i16, java_round_div};
use tables::{name_table, os2_table};

/// Units per em of the synthesized font (Java
/// fontastic default; also the `DefineFont2`
/// native unit).
const UNITS_PER_EM: u16 = 1024;
/// Hhea ascender when the tag carries none
/// (Java leaves the fontastic default; `800`
/// is fontastic's default at 1024 upem).
const DEFAULT_ASCENDER: i16 = 800;
/// Hhea descender when the tag carries none.
const DEFAULT_DESCENDER: i16 = -200;

/// An exportable classic font tag (Java
/// `FontTag` subclasses).
#[derive(Debug, Clone, Copy)]
pub enum FontTagRef<'a> {
    /// `DefineFont` (v1; layout via companion).
    DefineFont(&'a DefineFontTag),
    /// `DefineFont2`.
    DefineFont2(&'a DefineFont2Tag),
    /// `DefineFont3`.
    DefineFont3(&'a DefineFont3Tag),
}

/// Companion `DefineFontInfo[/2]` data for a
/// v1 font (Java `FontInfoTag`).
struct FontInfoData {
    name: String,
    bold: bool,
    italic: bool,
    codes: Vec<i32>,
}

/// Font-info companion by font id, depth-first
/// over the tag tree (Java `ensureFontInfo`
/// over `getCharacterIdTags(fontId)`, whose
/// walk is the `parseCharacters` order).
fn font_info_data(swf: &Swf, font_id: i32) -> Option<FontInfoData> {
    fn search(tags: &[ResolvedTag], font_id: i32) -> Option<FontInfoData> {
        for tag in tags {
            match tag {
                ResolvedTag::DefineFontInfo(info) if info.font_id == font_id => {
                    return Some(FontInfoData {
                        name: info.font_name.clone(),
                        bold: info.font_flags_bold,
                        italic: info.font_flags_italic,
                        codes: info.code_table.clone(),
                    });
                }
                ResolvedTag::DefineFontInfo2(info) if info.font_id == font_id => {
                    return Some(FontInfoData {
                        name: info.font_name.clone(),
                        bold: info.font_flags_bold,
                        italic: info.font_flags_italic,
                        codes: info.code_table.clone(),
                    });
                }
                ResolvedTag::DefineSprite(sprite) => {
                    if let Some(found) = search(&sprite.sub_tags, font_id) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }
    search(&swf.tags, font_id)
}

/// In-tag font name truncated at the first NUL
/// (Java `getFontNameIntag` implementations).
fn intag_name(raw: &str) -> String {
    match raw.find('\0') {
        Some(idx) => raw[..idx].to_string(),
        None => raw.to_string(),
    }
}

impl FontTagRef<'_> {
    /// Character id.
    #[must_use]
    pub fn font_id(&self) -> i32 {
        match self {
            Self::DefineFont(t) => t.font_id,
            Self::DefineFont2(t) => t.font_id,
            Self::DefineFont3(t) => t.font_id,
        }
    }

    /// Export parts for the shared stem rule
    /// (Java `CharacterTag.getCharacterExportFileName`).
    fn stem_parts(&self) -> (i32, Option<&str>, &[String]) {
        match self {
            Self::DefineFont(t) => (t.font_id, t.export_name.as_deref(), &t.class_names),
            Self::DefineFont2(t) => (t.font_id, t.export_name.as_deref(), &t.class_names),
            Self::DefineFont3(t) => (t.font_id, t.export_name.as_deref(), &t.class_names),
        }
    }

    /// Glyph shapes in SWF order.
    fn glyph_shapes(&self) -> &[Shape] {
        match self {
            Self::DefineFont(t) => &t.glyph_shape_table,
            Self::DefineFont2(t) => &t.glyph_shape_table,
            Self::DefineFont3(t) => &t.glyph_shape_table,
        }
    }

    /// Coordinate divisor (Java `getDivider`:
    /// v1/v2 `1`, v3 `20`).
    fn divider(&self) -> f64 {
        match self {
            Self::DefineFont3(_) => 20.0,
            _ => 1.0,
        }
    }

    /// Whether layout tables are present
    /// (Java `fontFlagsHasLayout`; v1 never).
    fn has_layout(&self) -> bool {
        match self {
            Self::DefineFont(_) => false,
            Self::DefineFont2(t) => t.font_flags_has_layout,
            Self::DefineFont3(t) => t.font_flags_has_layout,
        }
    }

    /// Advance table when layout is present.
    fn advance_table(&self) -> Option<&[i32]> {
        match self {
            Self::DefineFont(_) => None,
            Self::DefineFont2(t) => Some(&t.font_advance_table),
            Self::DefineFont3(t) => Some(&t.font_advance_table),
        }
    }

    /// Ascent in tag units, `-1` when absent
    /// (Java `getAscent`).
    fn ascent(&self) -> i32 {
        match self {
            Self::DefineFont2(t) if t.font_flags_has_layout => t.font_ascent,
            Self::DefineFont3(t) if t.font_flags_has_layout => t.font_ascent,
            _ => -1,
        }
    }

    /// Descent in tag units, `-1` when absent
    /// (Java `getDescent`).
    fn descent(&self) -> i32 {
        match self {
            Self::DefineFont2(t) if t.font_flags_has_layout => t.font_descent,
            Self::DefineFont3(t) if t.font_flags_has_layout => t.font_descent,
            _ => -1,
        }
    }

    /// Bold flag (v1 via companion).
    fn is_bold(&self, swf: &Swf) -> bool {
        match self {
            Self::DefineFont(_) => {
                font_info_data(swf, self.font_id()).is_some_and(|info| info.bold)
            }
            Self::DefineFont2(t) => t.font_flags_bold,
            Self::DefineFont3(t) => t.font_flags_bold,
        }
    }

    /// Italic flag (v1 via companion).
    fn is_italic(&self, swf: &Swf) -> bool {
        match self {
            Self::DefineFont(_) => {
                font_info_data(swf, self.font_id()).is_some_and(|info| info.italic)
            }
            Self::DefineFont2(t) => t.font_flags_italic,
            Self::DefineFont3(t) => t.font_flags_italic,
        }
    }

    /// In-tag font name (v1 via companion;
    /// empty when absent).
    fn font_name_intag(&self, swf: &Swf) -> String {
        match self {
            Self::DefineFont(_) => font_info_data(swf, self.font_id())
                .map_or_else(String::new, |info| intag_name(&info.name)),
            Self::DefineFont2(t) => intag_name(&t.font_name),
            Self::DefineFont3(t) => intag_name(&t.font_name),
        }
    }

    /// Code table in glyph order (v1 via
    /// companion; Java `glyphToChar` source).
    fn code_table(&self, swf: &Swf) -> Vec<i32> {
        match self {
            Self::DefineFont(_) => {
                font_info_data(swf, self.font_id()).map_or_else(Vec::new, |info| info.codes)
            }
            Self::DefineFont2(t) => t.code_table.clone(),
            Self::DefineFont3(t) => t.code_table.clone(),
        }
    }
}

/// Export file name for a font tag (Java
/// `FontExporter.java:111` +
/// `FontTag.getCharacterExportFileName`,
/// FontTag.java:789, which always appends
/// `_` + the in-tag name).
#[must_use]
pub fn font_export_file_name(swf: &Swf, tag: &FontTagRef<'_>) -> String {
    let (font_id, export_name, class_names) = tag.stem_parts();
    let stem = character_export_file_name(font_id, export_name, class_names);
    let intag = tag.font_name_intag(swf);
    make_file_name(&format!("{stem}_{intag}.ttf"))
}

/// Export one classic font tag as TTF bytes
/// (Java `FontExporter.exportFont` TTF mode).
/// `None` when the tag has no glyphs (Java
/// returns without writing) or assembly fails.
#[must_use]
pub fn export_font_ttf(swf: &Swf, tag: &FontTagRef<'_>) -> Option<Vec<u8>> {
    let built = build_glyphs(swf, tag)?;
    assemble_font(swf, tag, &built)
}

/// Table assembly + serialization (Java
/// `f.buildFont()`, FontExporter.java:290).
fn assemble_font(swf: &Swf, tag: &FontTagRef<'_>, built: &BuiltGlyphs) -> Option<Vec<u8>> {
    let divider = tag.divider();
    let ascender = metric_value(tag.ascent(), divider, DEFAULT_ASCENDER);
    let descender = metric_value(tag.descent(), divider, DEFAULT_DESCENDER);
    let bold = tag.is_bold(swf);
    let italic = tag.is_italic(swf);
    let overall = built.overall;

    let mut mac_style = MacStyle::empty();
    if bold {
        mac_style |= MacStyle::BOLD;
    }
    if italic {
        mac_style |= MacStyle::ITALIC;
    }
    let head = Head {
        units_per_em: UNITS_PER_EM,
        x_min: overall.x_min,
        y_min: overall.y_min,
        x_max: overall.x_max,
        y_max: overall.y_max,
        mac_style,
        index_to_loc_format: match built.loca_format {
            LocaFormat::Short => 0,
            LocaFormat::Long => 1,
        },
        ..Default::default()
    };
    let hhea = Hhea {
        ascender: FWord::new(ascender),
        descender: FWord::new(descender),
        line_gap: FWord::new(0),
        advance_width_max: UfWord::new(built.advance_max),
        min_left_side_bearing: FWord::new(built.min_lsb),
        min_right_side_bearing: FWord::new(clamp_i16(built.min_rsb)),
        x_max_extent: FWord::new(overall.x_max),
        caret_slope_rise: 1,
        caret_slope_run: 0,
        caret_offset: 0,
        number_of_h_metrics: built.num_glyphs,
    };
    let maxp = Maxp {
        num_glyphs: built.num_glyphs,
        max_points: Some(built.max_points),
        max_contours: Some(built.max_contours),
        max_composite_points: Some(0),
        max_composite_contours: Some(0),
        max_zones: Some(1),
        max_twilight_points: Some(0),
        max_storage: Some(0),
        max_function_defs: Some(0),
        max_instruction_defs: Some(0),
        max_stack_elements: Some(0),
        max_size_of_instructions: Some(0),
        max_component_elements: Some(0),
        max_component_depth: Some(0),
    };
    let hmtx = Hmtx::new(built.metrics.clone(), Vec::new());
    let name = name_table(tag, swf);
    let os2 = os2_table(tag, swf, ascender, descender, &built.codes);
    let post = Post {
        version: Version16Dot16::VERSION_3_0,
        italic_angle: Fixed::from_i32(0),
        underline_position: FWord::new(-100),
        underline_thickness: FWord::new(50),
        ..Default::default()
    };

    let mut builder = FontBuilder::new();
    builder
        .add_table(&head)
        .ok()?
        .add_table(&hhea)
        .ok()?
        .add_table(&maxp)
        .ok()?
        .add_table(&hmtx)
        .ok()?
        .add_table(&built.cmap)
        .ok()?
        .add_table(&name)
        .ok()?
        .add_table(&os2)
        .ok()?
        .add_table(&post)
        .ok()?
        .add_table(&built.glyf)
        .ok()?
        .add_table(&built.loca)
        .ok()?;
    Some(builder.build())
}

/// Ascent/descent font units (Java:
/// `min(round(v/divider), 1024)`, skipped
/// when `-1`).
fn metric_value(value: i32, divider: f64, fallback: i16) -> i16 {
    if value == -1 {
        return fallback;
    }
    java_round_div(value, divider).min(1024)
}
