// SPDX-License-Identifier: LGPL-3.0-or-later
//! Synthesized `[Embed(...)]` class-header lines
//! (Java `InstanceInfo.getClassHeaderStr`,
//! InstanceInfo.java:173-296, gated by
//! `TraitClass.toString`, TraitClass.java:225-257).
//! The lines are NOT trait metadata: Java derives
//! them from the character tag bound to the class
//! (`abc.getSwf().getCharacterByClass`, :175-176).
//! The port ABC carries no SWF back-ref, so the
//! exporter precomputes this map into
//! `ConvertData.embed_lines` (see there).
//!
//! Documented deviations:
//! - `Configuration.as3ExportNamesUseClassNamesOnly`
//!   (InstanceInfo.java:179-182) is not ported;
//!   stems use `character_export_file_name` (the
//!   shipped-default branch, as in
//!   `binary_data_exporter`).
//! - Binary-data extension uses the payload SWF
//!   signature (Java tests the loaded `innerSwf`,
//!   :187; the port never auto-loads embedded
//!   SWFs, and `binary_data_exporter` applies the
//!   same substitution so source and file agree).
//! - Image extensions use the routed export
//!   format (`ImageTag.getImageFormat`, Java
//!   InstanceInfo.java:192), so JPEG3/4 with a
//!   separate alpha channel names `.png` files,
//!   matching the embedded exporter.
//! - Font unicode ranges use the raw code table
//!   (Java maps codes through the font charset in
//!   `getCharacters`, DefineFont2Tag.java:670-677).

use crate::flash::abc::types::traits::trait_convert::class_trait::embed::font::FontEmbedLinesInputs;
use std::collections::{HashMap, HashSet};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::swf::Swf;
use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::numconv::{round_to_i32, sat_i32};
use ffdec_swf::exporters::exported_file::{character_export_file_name, make_file_name};
use ffdec_swf::types::image_format::sniff_jpeg;
use ffdec_swf::types::sound_format;

/// Synthesized `[SWF(width=...,height=...,...)]`
/// document-class line (Java
/// `TraitClass.appendDocumentClassSwfMetadata`,
/// TraitClass.java:711-744): keyed by the SWF
/// document-class raw name; empty map when the SWF
/// has no document class. Width/height are twips
/// `/ 20` rounded (`SWF.unitDivisor`); background
/// color from the first `SetBackgroundColor` tag;
/// frame rate formatted as Java `Float.toString`
/// (integer-valued rates print as integers;
/// Rust `f32` Display is the shortest f32 form,
/// matching for sane frame rates).
#[must_use]
pub fn swf_metadata_line_by_class(swf: &Swf) -> HashMap<String, String> {
    let mut result: HashMap<String, String> = HashMap::new();
    let Some(document_class) = swf.get_document_class() else {
        return result;
    };
    let width = (f64::from(swf.display_rect.x_max - swf.display_rect.x_min) / 20.0).round();
    let height = (f64::from(swf.display_rect.y_max - swf.display_rect.y_min) / 20.0).round();
    let (width, height) = (sat_i32(width), sat_i32(height));
    let mut line = format!("[SWF(width=\"{width}\",height=\"{height}\"");
    for tag in &swf.tags {
        if let ResolvedTag::SetBackgroundColor(tag) = tag {
            use std::fmt::Write as _;
            let _ = write!(
                line,
                ",backgroundColor=\"{}\"",
                tag.background_color.to_hex_rgb()
            );
            break;
        }
    }
    let frame_rate = swf.frame_rate;
    let frame_rate_text = if (frame_rate - frame_rate.round()).abs() < 0.001 {
        format!("{}", round_to_i32(f64::from(frame_rate)))
    } else {
        format!("{frame_rate}")
    };
    {
        use std::fmt::Write as _;
        let _ = write!(line, ",frameRate=\"{frame_rate_text}\")]");
    }
    result.insert(document_class, line);
    result
}

/// `[Embed(...)]` lines by raw class name for
/// every SWF class bound to a character tag
/// (Java TraitClass.java:225-257 allowEmbed gate
/// + InstanceInfo.java:208-293 line printing).
#[must_use]
pub fn embed_lines_by_class(
    swf: &Swf,
    indexing: &AbcIndexing,
    assets_dir: &str,
    export_embed_fla_mode: bool,
) -> HashMap<String, Vec<String>> {
    let mut result: HashMap<String, Vec<String>> = HashMap::new();
    for (abc_pos, abc) in indexing.abcs().iter().enumerate() {
        let pool = Avm2ConstantPool::new(abc.clone());
        for (class_index, instance) in abc.instances.iter().enumerate() {
            let name_index = i32::try_from(instance.name).unwrap_or(0);
            // Java InstanceInfo.java:175: raw name with namespace.
            let class_name = pool
                .multiname_get_name_with_namespace(name_index, &HashSet::new(), false)
                .to_raw_string();
            let Some(character) = swf.get_character_by_class(&class_name) else {
                continue;
            };
            if !allow_embed(
                character,
                indexing,
                abc_pos,
                class_index,
                export_embed_fla_mode,
            ) {
                continue;
            }
            if let Some(lines) = embed_lines_for_character(character, swf, assets_dir) {
                result.insert(class_name, lines);
            }
        }
    }
    result
}

/// FLA-mode gate (Java TraitClass.java:225-254):
/// default allow; under `exportEmbedFlaMode`
/// only binary-data, non-BitmapData images,
/// Font4, or multi-class characters allow.
fn allow_embed(
    character: &ResolvedTag,
    indexing: &AbcIndexing,
    abc_pos: usize,
    class_index: usize,
    export_embed_fla_mode: bool,
) -> bool {
    if !export_embed_fla_mode {
        return true;
    }
    let mut allow = false;
    match character {
        ResolvedTag::DefineBinaryData(_) | ResolvedTag::DefineFont4(_) => allow = true,
        tag if image_embed_extension(tag).is_some() => {
            allow = !indexing.is_instance_of(abc_pos, class_index, "flash.display.BitmapData");
        }
        _ => {}
    }
    if class_names_count(character) > 1 {
        allow = true;
    }
    allow
}

/// Embedded-image file extension (Java routed
/// `getImageFormat` under PNG_GIF_JPEG: separate-alpha
/// JPEG3/4 name `.png`, lossless `.png`, JPEG1 `.jpg`,
/// JPEG2/3/4 sniffed from payload magic).
fn image_embed_extension(tag: &ResolvedTag) -> Option<&'static str> {
    let ext = match tag {
        ResolvedTag::DefineBitsLossless(_) | ResolvedTag::DefineBitsLossless2(_) => ".png",
        ResolvedTag::DefineBits(_) => ".jpg",
        ResolvedTag::DefineBitsJpeg2(t) => sniff_jpeg(&t.image_data.get_range_data()).extension(),
        ResolvedTag::DefineBitsJpeg3(t) => {
            if t.bitmap_alpha_data.get_range_data().is_empty() {
                sniff_jpeg(&t.image_data.get_range_data()).extension()
            } else {
                ".png"
            }
        }
        ResolvedTag::DefineBitsJpeg4(t) => {
            if t.bitmap_alpha_data.get_range_data().is_empty() {
                sniff_jpeg(&t.image_data.get_range_data()).extension()
            } else {
                ".png"
            }
        }
        _ => return None,
    };
    Some(ext)
}

/// Bound class names of a character (Java
/// `CharacterTag.getClassNames`).
fn class_names_count(character: &ResolvedTag) -> usize {
    match character {
        ResolvedTag::DefineSprite(t) => t.class_names.len(),
        ResolvedTag::DefineBinaryData(t) => t.class_names.len(),
        ResolvedTag::DefineSound(t) => t.class_names.len(),
        ResolvedTag::DefineFont(t) => t.class_names.len(),
        ResolvedTag::DefineFont2(t) => t.class_names.len(),
        ResolvedTag::DefineFont3(t) => t.class_names.len(),
        ResolvedTag::DefineFont4(t) => t.class_names.len(),
        ResolvedTag::DefineBits(t) => t.class_names.len(),
        ResolvedTag::DefineBitsJpeg2(t) => t.class_names.len(),
        ResolvedTag::DefineBitsJpeg3(t) => t.class_names.len(),
        ResolvedTag::DefineBitsJpeg4(t) => t.class_names.len(),
        ResolvedTag::DefineBitsLossless(t) => t.class_names.len(),
        ResolvedTag::DefineBitsLossless2(t) => t.class_names.len(),
        _ => 0,
    }
}

/// Character export stem parts (Java
/// `CharacterTag.getCharacterExportFileName`,
/// CharacterTag.java:139-150).
fn stem_parts(character: &ResolvedTag) -> (i32, Option<&str>, &[String]) {
    match character {
        ResolvedTag::DefineSprite(t) => (t.sprite_id, t.export_name.as_deref(), &t.class_names),
        ResolvedTag::DefineBinaryData(t) => {
            (t.character_id, t.export_name.as_deref(), &t.class_names)
        }
        ResolvedTag::DefineSound(t) => (t.sound_id, t.export_name.as_deref(), &t.class_names),
        ResolvedTag::DefineFont(t) => (t.font_id, t.export_name.as_deref(), &t.class_names),
        ResolvedTag::DefineFont2(t) => (t.font_id, t.export_name.as_deref(), &t.class_names),
        ResolvedTag::DefineFont3(t) => (t.font_id, t.export_name.as_deref(), &t.class_names),
        ResolvedTag::DefineFont4(t) => (t.font_id, t.export_name.as_deref(), &t.class_names),
        ResolvedTag::DefineBits(t) => (t.character_id, t.export_name.as_deref(), &t.class_names),
        ResolvedTag::DefineBitsJpeg2(t) => {
            (t.character_id, t.export_name.as_deref(), &t.class_names)
        }
        ResolvedTag::DefineBitsJpeg3(t) => {
            (t.character_id, t.export_name.as_deref(), &t.class_names)
        }
        ResolvedTag::DefineBitsJpeg4(t) => {
            (t.character_id, t.export_name.as_deref(), &t.class_names)
        }
        ResolvedTag::DefineBitsLossless(t) => {
            (t.character_id, t.export_name.as_deref(), &t.class_names)
        }
        ResolvedTag::DefineBitsLossless2(t) => {
            (t.character_id, t.export_name.as_deref(), &t.class_names)
        }
        _ => (0, None, &[]),
    }
}

/// Embed lines for one character (Java
/// InstanceInfo.java:208-293); `None` for
/// character kinds Java prints nothing for.
fn embed_lines_for_character(
    character: &ResolvedTag,
    swf: &Swf,
    assets_dir: &str,
) -> Option<Vec<String>> {
    let (character_id, export_name, class_names) = stem_parts(character);
    let stem = character_export_file_name(character_id, export_name, class_names);
    match character {
        ResolvedTag::DefineBinaryData(tag) => {
            let file_name = make_file_name(&format!("{}{}", stem, binary_extension(tag)));
            Some(vec![format!(
                "[Embed(source=\"{assets_dir}{file_name}\", mimeType=\"application/octet-stream\")]"
            )])
        }
        ResolvedTag::DefineSprite(tag) => Some(vec![format!(
            "[Embed(source=\"{assets_dir}assets.swf\", symbol=\"symbol{}\")]",
            tag.sprite_id
        )]),
        ResolvedTag::DefineSound(tag) => {
            if tag.sound_format == sound_format::MP3 {
                // Java InstanceInfo.java:219-220.
                let file_name = make_file_name(&format!("{stem}.mp3"));
                Some(vec![format!("[Embed(source=\"{assets_dir}{file_name}\")]")])
            } else {
                Some(vec![format!(
                    "[Embed(source=\"{assets_dir}assets.swf\", symbol=\"symbol{}\")]",
                    tag.sound_id
                )])
            }
        }
        ResolvedTag::DefineFont2(tag) => Some(font_embed_lines(&FontEmbedLinesInputs {
            swf,
            assets_dir,
            stem: &stem,
            font_id: tag.font_id,
            intag_name: &tag.font_name,
            bold: tag.font_flags_bold,
            italic: tag.font_flags_italic,
            codes: &tag.code_table,
        })),
        ResolvedTag::DefineFont3(tag) => Some(font_embed_lines(&FontEmbedLinesInputs {
            swf,
            assets_dir,
            stem: &stem,
            font_id: tag.font_id,
            intag_name: &tag.font_name,
            bold: tag.font_flags_bold,
            italic: tag.font_flags_italic,
            codes: &tag.code_table,
        })),
        ResolvedTag::DefineFont(tag) => {
            // Java DefineFontTag takes name/flags/codes
            // from its DefineFontInfo companion tag.
            let info = font_info_parts(swf, tag.font_id);
            Some(font_embed_lines(&FontEmbedLinesInputs {
                swf,
                assets_dir,
                stem: &stem,
                font_id: tag.font_id,
                intag_name: &info.0,
                bold: info.1,
                italic: info.2,
                codes: &info.3,
            }))
        }
        ResolvedTag::DefineFont4(tag) => Some(font4_embed_lines(assets_dir, &stem, tag)),
        tag => image_embed_extension(tag).map(|ext| {
            // Java InstanceInfo.java:192 uses
            // `getImageFormat()` (the routed
            // export format), not the original.
            let file_name = make_file_name(&format!("{stem}{ext}"));
            vec![format!("[Embed(source=\"{assets_dir}{file_name}\")]")]
        }),
    }
}

/// Payload extension (Java InstanceInfo.java:185-188;
/// signature substitution per module doc, mirroring
/// `binary_data_exporter::has_swf_signature`).
fn binary_extension(tag: &DefineBinaryDataTag) -> &'static str {
    let data = tag.binary_data.get_range_data();
    if data.len() >= 3 && matches!(&data[..3], b"FWS" | b"CWS" | b"ZWS") {
        ".swf"
    } else {
        ".bin"
    }
}

mod font;

use font::{font_embed_lines, font_info_parts, font4_embed_lines};
