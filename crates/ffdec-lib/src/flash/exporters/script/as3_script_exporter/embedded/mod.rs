// SPDX-License-Identifier: LGPL-3.0-or-later
//! Embedded asset export (split of
//! `AS3ScriptExporter.java`:
//! `exportEmbeddedAssets`, :604-762; also hosts
//! the file-name dedup and include-classes scan
//! helpers moved here for the layout gate).
//!
//! Java collects the pack-linked character tags
//! and runs the BinaryData/Image/Sound/Font/
//! Font4 exporters into `<outdir><assetsDir>`.
//! The port delegates binary data, images and
//! sounds to the landed exporters and returns
//! their files under the assets directory prefix
//! (caller owns IO). Documented substitutions:
//! - Font/Font4 exporters use the landed
//!   `font_exporter`/`font4_exporter` ports
//!   (write-fonts writer substituted for
//!   sfntly/fontastic, FLEX-260 decision).
//! - Sprite/non-MP3 sound tags ride in the
//!   synthesized `assets.swf` (:682-761, see
//!   `assets_swf` submodule).
//! - Image and sound file names use
//!   `character_export_file_name` over the
//!   `CharacterTag` state (export name plus a
//!   single class name) assigned at parse time.
//! - Per-tag export failures (image decode,
//!   unsupported sound decoder) skip the tag
//!   instead of opening the Java retry dialog.

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::ScriptPack;
use crate::flash::exporters::binary_data_exporter::export_binary_data;
use crate::flash::exporters::exported_file::{
    ExportedFile, character_export_file_name, make_file_name,
};
use crate::flash::exporters::font_exporter::{FontTagRef, export_font_ttf, font_export_file_name};
use crate::flash::exporters::font4_exporter::{export_font4_cff, font4_export_file_name};
use crate::flash::exporters::image_exporter::{ImageTagRef, export_image};
use crate::flash::exporters::modes::image_export_mode::ImageExportMode;
use crate::flash::exporters::modes::sound_export_mode::SoundExportMode;
use crate::flash::exporters::settings::script_export_settings::ScriptExportSettings;
use crate::flash::exporters::sound_exporter::{export_extension, export_sound};
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::{IGNORE_CLIKE_PACKAGES, is_font_tag, is_image_tag, is_sound_tag};

mod assets_swf;

pub use assets_swf::synthesize_assets_swf;

/// Assets directory prefix for returned file
/// names (Java `outdir + exportSettings.assetsDir`,
/// :613; the outdir itself is caller-owned here).
/// A `None` assets dir uses the Java five-arg
/// constructor default `/_assets/`.
fn assets_prefix(settings: &ScriptExportSettings) -> String {
    let raw = settings.assets_dir.as_deref().unwrap_or("/_assets/");
    let trimmed = raw.trim_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}/")
    }
}

/// Class index of a pack's class by qualified name
/// (Java `pack.abc.findClassByName`, :630).
fn find_class_by_name(pack: &ScriptPack, class_name: &str) -> Option<i32> {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    for (index, instance) in pack.abc.instances.iter().enumerate() {
        let name_idx = i32::try_from(instance.name).unwrap_or(i32::MAX);
        let qualified = pool
            .multiname_get_name_with_namespace(name_idx, &HashSet::new(), true)
            .to_raw_string();
        if qualified == class_name {
            return i32::try_from(index).ok();
        }
    }
    None
}

/// Whether the pack class derives from
/// `flash.display.BitmapData` (Java
/// `AbcIndexing.isInstanceOf(..., "flash.display.BitmapData")`,
/// :631-633; an abc absent from the index reads
/// as not-a-subclass here).
fn is_bitmap_data_subclass(indexing: &AbcIndexing, pack: &ScriptPack, class_index: i32) -> bool {
    let Some(pos) = indexing
        .abcs()
        .iter()
        .position(|abc| std::rc::Rc::ptr_eq(abc, &pack.abc))
    else {
        return false;
    };
    indexing.is_instance_of(
        pos,
        usize::try_from(class_index).unwrap_or(usize::MAX),
        "flash.display.BitmapData",
    )
}

/// Export embedded assets (Java
/// `exportEmbeddedAssets`, AS3ScriptExporter.java:608-681
/// collection + exporter delegation, :682-761
/// assets.swf synthesis).
#[must_use]
pub fn export_embedded_assets(
    swf: &Swf,
    packs: &[ScriptPack],
    settings: &ScriptExportSettings,
    indexing: &AbcIndexing,
) -> Vec<ExportedFile> {
    let prefix = assets_prefix(settings);
    let mut ret: Vec<ExportedFile> = Vec::new();

    let mut binary_tags = Vec::new();
    let mut image_tags: Vec<ImageTagRef<'_>> = Vec::new();
    let mut sound_tags = Vec::new();
    let mut asset_tags: Vec<&ResolvedTag> = Vec::new();
    let mut ttf_fonts: Vec<FontTagRef<'_>> = Vec::new();
    let mut cff_fonts = Vec::new();

    for item in packs {
        if !item.is_simple && IGNORE_CLIKE_PACKAGES {
            continue;
        }
        let class_name = item.class_path_raw();
        let Some(character) = swf.get_character_by_class(&class_name) else {
            continue;
        };
        if let ResolvedTag::DefineBinaryData(tag) = character {
            binary_tags.push(tag);
        }
        if let Some(image_ref) = image_tag_ref(character) {
            let skip = settings.export_embed_fla_mode
                && find_class_by_name(item, &class_name).is_some_and(|class_index| {
                    is_bitmap_data_subclass(indexing, item, class_index)
                });
            if !skip {
                image_tags.push(image_ref);
            }
        }
        if !settings.export_embed_fla_mode {
            // Java :638-647: sprites and non-MP3
            // sounds ride in assets.swf; MP3
            // sounds export as files.
            if let Some(asset) = asset_tag(character) {
                asset_tags.push(asset);
            }
            if is_sound_tag(character)
                && let ResolvedTag::DefineSound(tag) = character
                && tag.sound_format == crate::flash::exporters::sound_exporter::sound_format::MP3
            {
                sound_tags.push(tag);
            }
            // Java :650-652: classic fonts export
            // as TTF files (non-FLA mode only).
            if let Some(font) = font_tag_ref(character) {
                ttf_fonts.push(font);
            }
        }
        // Java :654-656: Font4 collects in all
        // modes.
        if let ResolvedTag::DefineFont4(tag) = character {
            cff_fonts.push(tag);
        }
    }

    for file in export_binary_data(&binary_tags, false) {
        ret.push(ExportedFile {
            file_name: format!("{prefix}{}", file.file_name),
            data: file.data,
        });
    }

    ret.extend(export_image_files(swf, &prefix, &image_tags));

    for tag in &sound_tags {
        if let Ok(data) = export_sound(tag, SoundExportMode::Mp3Wav) {
            let stem = character_export_file_name(
                tag.sound_id,
                tag.export_name.as_deref(),
                &tag.class_names,
            );
            // Java SoundExporter.java:121: the
            // dot is added at the call site
            // (`"." + getExportExtension(...)`).
            let ext = export_extension(tag.sound_format, SoundExportMode::Mp3Wav);
            ret.push(ExportedFile {
                file_name: format!("{prefix}{}", make_file_name(&format!("{stem}.{ext}"))),
                data,
            });
        }
    }

    // Java :668-675: FontExporter (TTF) then
    // Font4Exporter (CFF) delegation.
    ret.extend(export_font_files(swf, &prefix, &ttf_fonts, &cff_fonts));

    if !asset_tags.is_empty()
        && let Some(bytes) = assets_swf::synthesize_assets_swf(swf, &asset_tags)
    {
        ret.push(ExportedFile {
            file_name: format!("{prefix}assets.swf"),
            data: bytes,
        });
    }

    ret
}

/// Classic font reference for a pack character
/// (Java `FontTag` implementors).
fn font_tag_ref(tag: &ResolvedTag) -> Option<FontTagRef<'_>> {
    match tag {
        ResolvedTag::DefineFont(t) => Some(FontTagRef::DefineFont(t)),
        ResolvedTag::DefineFont2(t) => Some(FontTagRef::DefineFont2(t)),
        ResolvedTag::DefineFont3(t) => Some(FontTagRef::DefineFont3(t)),
        _ => None,
    }
}

/// Font files for the collected font tags
/// (Java `FontExporter`/`Font4Exporter`
/// delegation, :668-675): tags whose export
/// yields no bytes (no glyphs / no CFF data)
/// produce no file.
fn export_font_files(
    swf: &Swf,
    prefix: &str,
    ttf_fonts: &[FontTagRef<'_>],
    cff_fonts: &[&crate::flash::tags::define_font4_tag::DefineFont4Tag],
) -> Vec<ExportedFile> {
    let mut ret: Vec<ExportedFile> = Vec::new();
    for font in ttf_fonts {
        if let Some(data) = export_font_ttf(swf, font) {
            ret.push(ExportedFile {
                file_name: format!("{prefix}{}", font_export_file_name(swf, font)),
                data,
            });
        }
    }
    for tag in cff_fonts {
        if let Some(data) = export_font4_cff(tag) {
            ret.push(ExportedFile {
                file_name: format!("{prefix}{}", font4_export_file_name(tag)),
                data,
            });
        }
    }
    ret
}

/// Image files for the collected image tags
/// (Java `ImageExporter` delegation,
/// :659-661): per-tag failures skip the tag
/// (module doc).
fn export_image_files(
    swf: &Swf,
    prefix: &str,
    image_tags: &[ImageTagRef<'_>],
) -> Vec<ExportedFile> {
    let jpeg_tables = swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::JpegTables(tag) => Some(tag.jpeg_data.get_range_data()),
        _ => None,
    });
    let mut ret: Vec<ExportedFile> = Vec::new();
    for image_ref in image_tags {
        if let Ok(files) = export_image(
            image_ref,
            ImageExportMode::PngGifJpeg,
            jpeg_tables.as_deref(),
            image_ref.export_name(),
            image_ref.class_names(),
            false,
        ) {
            for file in files {
                ret.push(ExportedFile {
                    file_name: format!("{prefix}{}", file.file_name),
                    data: file.data,
                });
            }
        }
    }
    ret
}

/// `assets.swf` rider tag for a pack character
/// (Java :638-653): sprites and non-MP3 sounds
/// in non-FLA mode; `None` otherwise.
fn asset_tag(character: &ResolvedTag) -> Option<&ResolvedTag> {
    match character {
        ResolvedTag::DefineSprite(_) => Some(character),
        ResolvedTag::DefineSound(tag)
            if tag.sound_format != crate::flash::exporters::sound_exporter::sound_format::MP3 =>
        {
            Some(character)
        }
        _ => None,
    }
}

/// Image tag reference for the exporter (Java
/// `ImageTag` implementors).
fn image_tag_ref(tag: &ResolvedTag) -> Option<ImageTagRef<'_>> {
    match tag {
        ResolvedTag::DefineBits(t) => Some(ImageTagRef::DefineBits(t)),
        ResolvedTag::DefineBitsJpeg2(t) => Some(ImageTagRef::DefineBitsJpeg2(t)),
        ResolvedTag::DefineBitsJpeg3(t) => Some(ImageTagRef::DefineBitsJpeg3(t)),
        ResolvedTag::DefineBitsJpeg4(t) => Some(ImageTagRef::DefineBitsJpeg4(t)),
        ResolvedTag::DefineBitsLossless(t) => Some(ImageTagRef::DefineBitsLossless(t)),
        ResolvedTag::DefineBitsLossless2(t) => Some(ImageTagRef::DefineBitsLossless2(t)),
        _ => None,
    }
}

/// Duplicate export-file disambiguation (Java
/// :486-497: `name_2.ext`, `name_3.ext`, ... while
/// the lowercase path is taken).
pub(super) fn dedup_file_name(path: &str, files: &HashSet<String>) -> String {
    let (dir_prefix, file_name) = match path.rfind('/') {
        Some(idx) => (&path[..=idx], &path[idx + 1..]),
        None => ("", path),
    };
    let (stem, extension) = match file_name.rfind('.') {
        Some(idx) => (&file_name[..idx], &file_name[idx..]),
        None => (file_name, ""),
    };
    let mut i = 2_i32;
    loop {
        let candidate = format!("{dir_prefix}{stem}_{i}{extension}");
        if files.contains(&candidate.to_lowercase()) {
            i += 1;
        } else {
            return candidate;
        }
    }
}

/// Include-classes scan (Java
/// AS3ScriptExporter.java:418-456): printable
/// import/include lines for pack classes backed
/// by a sound/image/font character. Returns
/// `(imports, include_classes)` with the class
/// header prepended when any class matched.
pub(super) fn scan_include_classes(
    swf: &Swf,
    packs: &[ScriptPack],
    flex_class: Option<&str>,
    ignored_classes: &[String],
) -> (String, String) {
    let mut imports = String::new();
    let mut include_classes = String::new();
    for item in packs {
        if !item.is_simple && IGNORE_CLIKE_PACKAGES {
            continue;
        }
        let raw = item.class_path_raw();
        if ignored_classes.contains(&raw) {
            continue;
        }
        if flex_class == Some(raw.as_str()) {
            continue;
        }
        let character = swf.get_character_by_class(&raw);
        let allowed =
            character.is_some_and(|tag| is_sound_tag(tag) || is_image_tag(tag) || is_font_tag(tag));
        if allowed {
            let printable = item.class_path_printable(&mut HashSet::new(), Some(swf));
            if !item.package_name.is_empty() {
                let _ = write!(imports, "   import {printable};\r\n");
            }
            let _ = write!(include_classes, "      {printable};\r\n");
        }
    }
    if !include_classes.is_empty() {
        let prep = "   /**\r\n    * This class contains references to all decompiled sound/image/font classes.\r\n    * It is needed for compilation otherwise some classes will be missed.\r\n    */\r\n   public class FFDecIncludeClasses\r\n   {\r\n";
        include_classes.insert_str(0, prep);
    }
    (imports, include_classes)
}
