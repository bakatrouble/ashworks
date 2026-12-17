// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF save path (Java `SWF` save methods:
//! `checkInvalidSprites` SWF.java:1786,
//! `saveTo`/`saveToByteArray` :1865/:2014,
//! `compress` :2907, `getHeaderBytes` shared
//! with `decompress`, `encrypt` dispatch
//! :3020). Split of the `SWF` port.
//!
//! Documented deviations:
//! - Charset is always UTF-8 (Java `checkCharset`
//!   sets UTF-8 for version > 5; the port input
//!   side is UTF-8-only, see `SwfInputStream`).
//! - `includeImported` is a dead parameter
//!   upstream (`saveToByteArray` never reads it);
//!   kept for signature parity, ignored.
//! - LZMA encoding uses the `lzma-rust2`
//!   encoder (Java uses the bundled 7-Zip
//!   encoder; streams are interchangeable LZMA1
//!   with end marker, properties from the parsed
//!   SWF or the upstream sample default
//!   `[93,0,0,32,0]`).
//! - Imported export/class mappings seed empty
//!   (import resolution is a sibling slice);
//!   assignment walks top-level tags like Java.

use std::collections::{HashMap, HashSet};
use std::io::Write as _;

use sha2::{Digest, Sha256};

use crate::flash::app_resources;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_output_stream::{SwfOutputException, SwfOutputResult, SwfOutputStream};
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::tags::tag::Tag;
use crate::flash::tags::tag_stub::TagStub;

use super::Swf;
use super::decompress::{decompress, get_header_bytes};

/// Default SHA-256 hex (64 zeros; Java field
/// initializer, SWF.java:708).
pub const DEFAULT_HASH_SHA256: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// Lowercase hex SHA-256 of the uncompressed
/// data (Java `Helper.byteArrayToHex` over the
/// SHA-256 digest, SWF.java:1882).
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

impl Swf {
    /// Stored SHA-256 of the saved uncompressed
    /// data (Java `getHashSha256`, SWF.java:711).
    #[must_use]
    pub fn get_hash_sha256(&self) -> &str {
        &self.hash_sha256
    }

    /// Marks recursive sprites invalid (Java
    /// `checkInvalidSprites`, SWF.java:1786):
    /// top-level sprites failing `isSpriteValid`
    /// become `TagStub("InvalidSprite")`.
    pub fn check_invalid_sprites(&mut self) {
        check_invalid_sprites_in(&mut self.tags);
    }

    /// Assigns export names from ExportAssets
    /// tags (Java `assignExportNamesToSymbols`,
    /// SWF.java:2817; imported mapping seeds
    /// empty — see module doc).
    pub fn assign_export_names_to_symbols(&mut self) {
        self.export_name_to_character.clear();
        let mut export_names: HashMap<i32, String> = HashMap::new();
        for tag in &self.tags {
            if let ResolvedTag::ExportAssets(assets) = tag {
                for (name, tag_id) in assets.names.iter().zip(&assets.tags) {
                    if !export_names.contains_key(tag_id)
                        && !export_names.values().any(|value| value == name)
                    {
                        export_names.insert(*tag_id, name.clone());
                        self.export_name_to_character.insert(name.clone(), *tag_id);
                    }
                }
            }
        }
        for tag in &mut self.tags {
            if let Some((character_id, export_name, _)) = character_slots_mut(tag)
                && character_id != -1
            {
                *export_name = Some(export_names.get(&character_id).cloned().unwrap_or_default());
            }
        }
    }

    /// Assigns class names from SymbolClass tags
    /// (Java `assignClassesToSymbols`,
    /// SWF.java:2852; imported mapping seeds
    /// empty — see module doc).
    pub fn assign_classes_to_symbols(&mut self) {
        // character id -> class names (insertion ordered, deduped)
        let mut classes: HashMap<i32, Vec<String>> = HashMap::new();
        let mut unique_classes: HashSet<String> = HashSet::new();
        for tag in &self.tags {
            if let ResolvedTag::SymbolClass(symbol) = tag {
                for (name, tag_id) in symbol.names.iter().zip(&symbol.tags) {
                    classes.entry(*tag_id).or_default();
                    if unique_classes.contains(name) {
                        continue;
                    }
                    unique_classes.insert(name.clone());
                    if let Some(list) = classes.get_mut(tag_id)
                        && !list.contains(name)
                    {
                        list.push(name.clone());
                    }
                }
            }
        }
        for tag in &mut self.tags {
            if let Some((character_id, _, class_names)) = character_slots_mut(tag)
                && character_id != -1
            {
                let assigned = classes.get(&character_id).cloned().unwrap_or_default();
                set_class_names(class_names, assigned);
            }
        }
        self.class_to_character_id.clear();
        for (character_id, names) in &classes {
            for name in names {
                self.class_to_character_id
                    .insert(name.clone(), *character_id);
            }
        }
    }

    /// Export name for a character (Java
    /// `getExportName`, SWF.java:1387): `None`
    /// when the character or its storage is
    /// absent (Java `null`), else the assigned
    /// name (possibly empty).
    #[must_use]
    pub fn get_export_name(&self, character_id: i32) -> Option<String> {
        let tag = self.get_character(character_id)?;
        character_slots(tag).map(|(_, export_name, _)| export_name.clone())?
    }

    /// Character id by class name (Java
    /// `classToCharacterId` lookup populated by
    /// `assignClassesToSymbols`, SWF.java:2852).
    #[must_use]
    pub fn get_character_id_by_class(&self, class_name: &str) -> Option<i32> {
        self.class_to_character_id.get(class_name).copied()
    }

    /// Serializes to uncompressed SWF bytes
    /// (Java `saveToByteArray`, SWF.java:2014):
    /// header placeholder length patched after
    /// the tag walk.
    pub fn save_to_byte_array(&self, gfx: bool) -> SwfOutputResult<Vec<u8>> {
        let mut sos = SwfOutputStream::with_absolute_offset(self.version, "UTF-8", 0);
        sos.write_bytes(&get_header_bytes(SwfCompression::None, gfx, false));
        sos.write_ui8(self.version)?;
        sos.write_ui32(0)?;
        sos.write_rect(&self.display_rect)?;
        sos.write_ufixed8(self.frame_rate)?;
        sos.write_ui16(self.frame_count)?;
        crate::flash::tags::write::write_tags(&self.tags, &mut sos)?;
        if self.has_end_tag {
            sos.write_ui16(0)?;
        }
        let mut data = sos.finish();
        let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
        data[4..8].copy_from_slice(&length.to_le_bytes());
        Ok(data)
    }

    /// Saves with this movie's gfx flag (Java
    /// `saveTo(OutputStream)`, SWF.java:1865).
    pub fn save_to(&mut self) -> SwfOutputResult<Vec<u8>> {
        self.save_to_with(self.gfx, false)
    }

    /// Saves with explicit gfx flag (Java
    /// `saveTo(OutputStream, boolean, boolean)`,
    /// SWF.java:1877): SHA-256 bookkeeping,
    /// compression, Harman encryption dispatch.
    /// `include_imported` is dead upstream.
    pub fn save_to_with(&mut self, gfx: bool, _include_imported: bool) -> SwfOutputResult<Vec<u8>> {
        let uncompressed = self.save_to_byte_array(gfx)?;
        self.hash_sha256 = sha256_hex(&uncompressed);
        let compressed = compress(
            &uncompressed,
            self.compression,
            self.lzma_properties.as_deref(),
        )?;
        if self.encrypted {
            crate::flash::harman::harman_swf_encrypt::encrypt(&compressed).ok_or_else(|| {
                SwfOutputException::Message(app_resources::translate("error.swf.decryptionProblem"))
            })
        } else {
            Ok(compressed)
        }
    }
}

fn set_class_names(slot: &mut Vec<String>, names: Vec<String>) {
    // Java CharacterTag.setClassNames copy/dedup
    // semantics live in the trait default; the
    // slot borrow here ports the same dedup.
    let mut deduped: Vec<String> = Vec::new();
    for name in names {
        if !deduped.contains(&name) {
            deduped.push(name);
        }
    }
    *slot = deduped;
}

/// Character storage slots (character id,
/// export name, class names) for variants with
/// `CharacterTag` storage; `None` otherwise
/// (image/video-stream tags lack storage in the
/// port — pre-existing gap, see module doc).
fn character_slots(tag: &ResolvedTag) -> Option<(i32, &Option<String>, &Vec<String>)> {
    use crate::flash::types::has_character_id::HasCharacterId;
    match tag {
        ResolvedTag::DefineBinaryData(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineButton(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineButton2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineEditText(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineFont(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineFont2(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineFont3(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineFont4(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineMorphShape(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineMorphShape2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineShape(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineShape2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineShape3(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineShape4(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineSound(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineSprite(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineText(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineText2(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineExternalSound(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        _ => None,
    }
}

fn character_slots_mut(
    tag: &mut ResolvedTag,
) -> Option<(i32, &mut Option<String>, &mut Vec<String>)> {
    use crate::flash::types::has_character_id::HasCharacterId;
    match tag {
        ResolvedTag::DefineBinaryData(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineButton(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineButton2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineEditText(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont3(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont4(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineMorphShape(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineMorphShape2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape3(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape4(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineSound(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineSprite(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineText(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineText2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineExternalSound(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        _ => None,
    }
}

/// Java `checkInvalidSprites` (SWF.java:1786)
/// over a tag list.
pub(crate) fn check_invalid_sprites_in(tags: &mut [ResolvedTag]) {
    for slot in tags.iter_mut() {
        let invalid = match slot {
            ResolvedTag::DefineSprite(sprite) => !is_sprite_valid(sprite, &mut Vec::new()),
            _ => false,
        };
        if invalid {
            let ResolvedTag::DefineSprite(sprite) = slot else {
                continue;
            };
            let base = sprite.tag.clone();
            let data_offset = usize::try_from(base.get_data_pos().max(0)).unwrap_or(0);
            let data_length = usize::try_from(base.get_original_data_length().max(0)).unwrap_or(0);
            *slot = ResolvedTag::Error(TagStub::new(
                Tag::new(base.id, "InvalidSprite", base.original_range.clone()),
                data_offset,
                data_length,
            ));
        }
    }
}

/// Java `isSpriteValid` (SWF.java:1803): a sprite
/// is invalid when its id recurs on the path.
fn is_sprite_valid(
    sprite: &crate::flash::tags::define_sprite_tag::DefineSpriteTag,
    path: &mut Vec<i32>,
) -> bool {
    if path.contains(&sprite.sprite_id) {
        return false;
    }
    path.push(sprite.sprite_id);
    for sub in &sprite.sub_tags {
        if let ResolvedTag::DefineSprite(inner) = sub
            && !is_sprite_valid(inner, path)
        {
            return false;
        }
    }
    path.pop();
    true
}

/// Compresses an uncompressed SWF image (Java
/// static `compress`, SWF.java:2907): compressed
/// input is decompressed first (recursion);
/// LZMA/LZMA_ABC encode with end marker and
/// coder properties; ZLIB at the Java default
/// level; NONE copies the body.
pub fn compress(
    data: &[u8],
    compression: SwfCompression,
    lzma_properties: Option<&[u8]>,
) -> SwfOutputResult<Vec<u8>> {
    if data.len() < 8 {
        return Err(SwfOutputException::Message(app_resources::translate(
            "error.swf.headerTooShort",
        )));
    }
    let uncompressed = data[0] == b'F' || data[0] == b'G';
    if !uncompressed {
        let (_header, plain) =
            decompress(data, false).map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
        return compress(&plain, compression, lzma_properties);
    }
    let gfx = data[1] == b'F' && data[2] == b'X';
    let file_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&get_header_bytes(compression, gfx, false));
    out.push(data[3]);
    out.extend_from_slice(&file_size.to_le_bytes());
    let body = &data[8..];
    match compression {
        SwfCompression::Lzma | SwfCompression::LzmaAbc => {
            let props: [u8; 5] = match lzma_properties {
                Some(properties) if properties.len() >= 5 => [
                    properties[0],
                    properties[1],
                    properties[2],
                    properties[3],
                    properties[4],
                ],
                // Java sample default (SWF.java:2946).
                _ => [93, 0, 0, 32, 0],
            };
            let first = i32::from(props[0]);
            let lc = u32::try_from(first % 9).unwrap_or(0);
            let remainder = first / 9;
            let lp = u32::try_from(remainder % 5).unwrap_or(0);
            let pb = u32::try_from(remainder / 5).unwrap_or(0);
            let dict_size = u32::from_le_bytes([props[1], props[2], props[3], props[4]]);
            let options = lzma_rust2::LzmaOptions {
                lc,
                lp,
                pb,
                dict_size,
                ..lzma_rust2::LzmaOptions::default()
            };
            let mut writer =
                lzma_rust2::LzmaWriter::new_no_header(Vec::<u8>::new(), &options, true)
                    .map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
            let props_byte = writer.props();
            writer
                .write_all(body)
                .map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
            let encoded = writer
                .finish()
                .map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
            let coder_properties = [
                props_byte,
                (dict_size & 0xff) as u8,
                ((dict_size >> 8) & 0xff) as u8,
                ((dict_size >> 16) & 0xff) as u8,
                ((dict_size >> 24) & 0xff) as u8,
            ];
            if compression == SwfCompression::Lzma {
                out.extend_from_slice(
                    &u32::try_from(encoded.len())
                        .unwrap_or(u32::MAX)
                        .to_le_bytes(),
                );
            }
            out.extend_from_slice(&coder_properties);
            if compression == SwfCompression::LzmaAbc {
                let uncompressed_length = u64::from(file_size).saturating_sub(8);
                out.extend_from_slice(&uncompressed_length.to_le_bytes());
            }
            out.extend_from_slice(&encoded);
        }
        SwfCompression::Zlib => {
            let mut encoder =
                flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            encoder
                .write_all(body)
                .map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
            let deflated = encoder
                .finish()
                .map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
            out.extend_from_slice(&deflated);
        }
        SwfCompression::None => {
            out.extend_from_slice(body);
        }
    }
    Ok(out)
}
