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

use std::io::Write as _;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::flash::app_resources;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_output_stream::{SwfOutputException, SwfOutputResult, SwfOutputStream};
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::tags::tag::Tag;
use crate::flash::tags::tag_stub::TagStub;

use super::Swf;
use super::decompress::{decompress, get_header_bytes};
use crate::flash::harman::harman_swf_encrypt::encrypt;
use crate::flash::tags::define_sprite_tag::DefineSpriteTag;
use crate::flash::tags::write::write_tags;
use crate::numconv::wrap_u8_u32;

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
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 0x0f)] as char);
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
        write_tags(&self.tags, &mut sos)?;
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
            encrypt(&compressed).ok_or_else(|| {
                SwfOutputException::Message(app_resources::translate("error.swf.decryptionProblem"))
            })
        } else {
            Ok(compressed)
        }
    }

    /// Saves nested DefineBinaryData contents
    /// (Java `saveNestedDefineBinaryData`,
    /// SWF.java:1901-1925): modified embedded
    /// SWFs are saved back into their binary-data
    /// level and re-packed. Documented
    /// deviations: SWF-level modified flags are
    /// approximated from tag states (see
    /// `swf_is_modified`); `clearModified` does
    /// not snapshot originals (`createOriginalData`
    /// is not ported); save failures skip the
    /// level write-back like the Java catch.
    pub fn save_nested_define_binary_data(&mut self) {
        for slot in &mut self.tags {
            let ResolvedTag::DefineBinaryData(dbd) = slot else {
                continue;
            };
            let in_sub = dbd.inner_swf_in_sub;
            let mut entered = false;
            let mut saved: Option<Vec<u8>> = None;
            if let Some(inner) = dbd.inner_swf.as_deref_mut()
                && swf_is_modified(inner)
            {
                entered = true;
                inner.save_nested_define_binary_data();
                if let Ok(bytes) = inner.save_to() {
                    saved = Some(bytes);
                }
            }
            if entered {
                if let Some(bytes) = saved {
                    let range = ByteArrayRange::new(Arc::from(bytes));
                    if in_sub {
                        if let Some(sub) = dbd.sub.as_deref_mut() {
                            sub.set_data_bytes(range);
                            sub.set_modified(true);
                        }
                    } else {
                        dbd.set_data_bytes(range);
                    }
                    dbd.pack();
                    if let Some(inner) = dbd.inner_swf.as_deref_mut() {
                        clear_swf_modified(inner);
                    }
                }
                dbd.set_modified(true);
            }
        }
    }
}

/// SWF modified probe (Java `SWF.isModified`,
/// SWF.java:2049-2064, tag branch only: the
/// `isModified` / `headerModified` SWF flags are
/// not modeled in the port).
#[must_use]
pub fn swf_is_modified(swf: &Swf) -> bool {
    swf.tags
        .iter()
        .any(|tag| tag.tag().is_modified() && !tag.tag().is_read_only())
}

/// Clears SWF modified state (Java
/// `clearModified`, SWF.java:2080-2095, tag
/// branch: original-data snapshots via
/// `createOriginalData` are not ported).
pub fn clear_swf_modified(swf: &mut Swf) {
    for tag in &mut swf.tags {
        let base = tag.tag_mut();
        if base.is_modified() {
            base.set_modified(false);
        }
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
fn is_sprite_valid(sprite: &DefineSpriteTag, path: &mut Vec<i32>) -> bool {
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
                wrap_u8_u32(dict_size & 0xff),
                wrap_u8_u32((dict_size >> 8) & 0xff),
                wrap_u8_u32((dict_size >> 16) & 0xff),
                wrap_u8_u32((dict_size >> 24) & 0xff),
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
