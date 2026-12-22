// SPDX-License-Identifier: LGPL-3.0-or-later
//! Font `[Embed(...)]` lines (split of
//! `super` for the layout limit; Java
//! InstanceInfo.java:225-293).

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::exporters::exported_file::make_file_name;
use crate::flash::swf::Swf;
use crate::flash::tags::define_font4_tag::DefineFont4Tag;
use crate::flash::tags::resolved_tag::ResolvedTag;

/// Arguments for [`font_embed_lines`].
pub(super) struct FontEmbedLinesArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub swf: &'a1 Swf,
    pub assets_dir: &'a2 str,
    pub stem: &'a3 str,
    pub font_id: i32,
    pub intag_name: &'a4 str,
    pub bold: bool,
    pub italic: bool,
    pub codes: &'a5 [i32],
}

/// Font (DefineFont/2/3) embed lines (Java
/// InstanceInfo.java:237-281); the `_fontName`
/// stem suffix is appended unconditionally
/// (Java `FontTag.getCharacterExportFileName`,
/// FontTag.java:789), matching the file the
/// font exporter writes.
#[must_use]
pub(super) fn font_embed_lines(args: &FontEmbedLinesArgs<'_, '_, '_, '_, '_>) -> Vec<String> {
    let FontEmbedLinesArgs {
        swf,
        assets_dir,
        stem,
        font_id,
        intag_name,
        bold,
        italic,
        codes,
    } = *args;
    // Java getFontNameIntag truncates at NUL.
    let intag_name = intag_name.split('\0').next().unwrap_or(intag_name);
    let stem = format!("{stem}_{intag_name}");
    let file_name = make_file_name(&format!("{stem}.ttf"));
    // Java FontTag.getFontName (FontTag.java:302-309):
    // DefineFontName companion wins over the in-tag name.
    let family = font_name_tag_name(swf, font_id).unwrap_or_else(|| intag_name.to_string());
    let mut lines = vec![
        format!("[Embed(source=\"{assets_dir}{file_name}\","),
        format!("fontName=\"{}\",", escape_action_script_string(intag_name)),
        format!("fontFamily=\"{}\",", escape_action_script_string(&family)),
        String::from("mimeType=\"application/x-font\","),
        format!("fontWeight=\"{}\",", if bold { "bold" } else { "normal" }),
        format!(
            "fontStyle=\"{}\",",
            if italic { "italic" } else { "normal" }
        ),
    ];
    let range = unicode_range(codes);
    if !range.is_empty() {
        lines.push(format!("unicodeRange=\"{range}\","));
    }
    lines.push(format!(
        "advancedAntiAliasing=\"{}\",",
        if has_align_zones(&swf.tags, font_id) {
            "true"
        } else {
            "false"
        }
    ));
    lines.push(String::from("embedAsCFF=\"false\""));
    lines.push(String::from(")]"));
    lines
}

/// Font4 embed lines (Java InstanceInfo.java:284-293).
/// `DefineFont4Tag` does not override
/// `getCharacterExportFileName`, so no
/// font-name suffix is appended (matching the
/// Font4 exporter file name).
pub(super) fn font4_embed_lines(assets_dir: &str, stem: &str, tag: &DefineFont4Tag) -> Vec<String> {
    let file_name = make_file_name(&format!("{stem}.cff"));
    vec![
        format!("[Embed(source=\"{assets_dir}{file_name}\","),
        format!(
            "fontName=\"{}\",",
            escape_action_script_string(&tag.font_name)
        ),
        String::from("mimeType=\"application/x-font\","),
        format!(
            "fontWeight=\"{}\",",
            if tag.font_flags_bold {
                "bold"
            } else {
                "normal"
            }
        ),
        format!(
            "fontStyle=\"{}\",",
            if tag.font_flags_italic {
                "italic"
            } else {
                "normal"
            }
        ),
        String::from("embedAsCFF=\"true\""),
        String::from(")]"),
    ]
}

/// `unicodeRange` value (Java InstanceInfo.java:243-278):
/// consecutive-codepoint ranges as `U+%04X`.
fn unicode_range(codes: &[i32]) -> String {
    if codes.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    let mut first = codes[0];
    let mut last = codes[0];
    for &code in &codes[1..] {
        if last + 1 != code {
            parts.push(range_part(first, last));
            first = code;
        }
        last = code;
    }
    parts.push(range_part(first, last));
    parts.join(",")
}

fn range_part(first: i32, last: i32) -> String {
    if first == last {
        format!("U+{first:04X}")
    } else {
        format!("U+{first:04X}-{last:04X}")
    }
}

/// DefineFontName companion name by font id
/// (Java FontTag.getFontNameTag, FontTag.java:796-810;
/// top-level tags only).
fn font_name_tag_name(swf: &Swf, font_id: i32) -> Option<String> {
    swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::DefineFontName(name_tag) if name_tag.font_id == font_id => {
            Some(name_tag.font_name.clone())
        }
        _ => None,
    })
}

/// DefineFont v1 companion info (Java
/// DefineFontTag.ensureFontInfo): `(name, bold,
/// italic, codes)` from the matching
/// DefineFontInfo/2 tag, empty when absent.
pub(super) fn font_info_parts(swf: &Swf, font_id: i32) -> (String, bool, bool, Vec<i32>) {
    for tag in &swf.tags {
        match tag {
            ResolvedTag::DefineFontInfo(info) if info.font_id == font_id => {
                return (
                    info.font_name.clone(),
                    info.font_flags_bold,
                    info.font_flags_italic,
                    info.code_table.clone(),
                );
            }
            ResolvedTag::DefineFontInfo2(info) if info.font_id == font_id => {
                return (
                    info.font_name.clone(),
                    info.font_flags_bold,
                    info.font_flags_italic,
                    info.code_table.clone(),
                );
            }
            _ => {}
        }
    }
    (String::new(), false, false, Vec::new())
}

/// Whether a DefineFontAlignZones tag shares the
/// font id (Java InstanceInfo.java:228-235,
/// `getCharacterIdTags` over the whole SWF).
fn has_align_zones(tags: &[ResolvedTag], font_id: i32) -> bool {
    tags.iter().any(|tag| match tag {
        ResolvedTag::DefineFontAlignZones(zones) => zones.font_id == font_id,
        ResolvedTag::DefineSprite(sprite) => has_align_zones(&sprite.sub_tags, font_id),
        _ => false,
    })
}
