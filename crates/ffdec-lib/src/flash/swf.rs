// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.SWF`: header-byte
//! generation, SWF decompression, and the
//! container model (`Swf::from_bytes` mirrors the
//! Java constructor sequence: decompress, header
//! fields, resolved tag list, character index).
//! Documented deferrals: `checkInvalidSprites`,
//! export-name/class assignment to symbols,
//! imported-asset resolution, identifier
//! renaming, SWFDecompilerPlugin hooks, and
//! saving/serialization (later slices).
//!
//! Documented deviations:
//! - Harman-encrypted signatures (`cWS`/`zWS`/`fWS`)
//!   error with the decryption resource message
//!   (`HarmanSwfEncrypt` port pending).
//! - LZMA signatures (`ZWS`, `ABC`) error (the Java
//!   LZMA decoder port is pending).
//! - The old-GFX `allowUncompressed` re-read hack
//!   (Java default branch when the declared size
//!   overruns the stream) is not ported; GFX plain
//!   payloads take the normal copy path.
//! - Java streams header+payload to an output
//!   stream (partial output visible on failure);
//!   the port returns the normalized bytes or an
//!   error, discarding partial output.
//! - ZLib failures surface as `SwfOpenException`
//!   (Java `IOException` from the inflater).

use std::collections::HashMap;
use std::io::Read;
use std::rc::Rc;

use crate::flash::app_resources;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_header::{SwfHeader, decode_header};
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_open_exception::SwfOpenException;
use crate::flash::tags::gfx::resolve_gfx_tag::resolve_gfx_tag;
use crate::flash::tags::resolve_tag::{ResolvedTag, resolve_tag_with_version};
use crate::flash::tags::tag_stub::{TagStub, read_tag_stub};
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::rect::Rect;

/// Java `SWF.getHeaderBytes(compression, gfx,
/// encrypted)`.
#[must_use]
pub fn get_header_bytes(compression: SwfCompression, gfx: bool, encrypted: bool) -> [u8; 3] {
    if compression == SwfCompression::LzmaAbc {
        return *b"ABC";
    }
    let mut ret = [0u8; 3];
    ret[0] = match compression {
        SwfCompression::Lzma => b'Z',
        SwfCompression::Zlib => b'C',
        _ if gfx => b'G',
        _ => b'F',
    };
    if gfx {
        ret[1] = b'F';
        ret[2] = b'X';
    } else {
        ret[1] = b'W';
        ret[2] = b'S';
    }
    if !gfx && encrypted {
        ret[0] += 32; // to lowercase (Java)
    }
    ret
}

/// Java `SWF.decompress(is, os, allowUncompressed)`
/// over a byte slice (private upstream; public here
/// for the port's streaming-free API). Returns the
/// header (with compression recorded) and the
/// normalized uncompressed SWF bytes (rewritten
/// `FWS`-style header + payload).
pub fn decompress(
    data: &[u8],
    allow_uncompressed: bool,
) -> Result<(SwfHeader, Vec<u8>), SwfOpenException> {
    if data.len() < 8 {
        return Err(SwfOpenException::new(&app_resources::translate(
            "error.swf.headerTooShort",
        )));
    }
    let mut header = decode_header(&data[..8])?;
    let file_size = header.file_size;
    let payload_limit = usize::try_from(file_size.saturating_sub(8)).unwrap_or(usize::MAX);
    let payload = &data[8..];

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&get_header_bytes(SwfCompression::None, header.gfx, false));
    out.push(u8::try_from(header.version & 0xff).unwrap_or(0));
    out.extend_from_slice(
        &u32::try_from(file_size.cast_unsigned() & 0xffff_ffff)
            .unwrap_or(0)
            .to_le_bytes(),
    );

    match data[0] {
        b'C' => {
            // CWS / CFX: copyStream(inflater, os, fileSize - 8).
            let mut decoder = flate2::read::ZlibDecoder::new(payload);
            let mut inflated: Vec<u8> = Vec::new();
            decoder
                .read_to_end(&mut inflated)
                .map_err(|_| SwfOpenException::new("Invalid compressed SWF data"))?;
            inflated.truncate(payload_limit);
            out.extend_from_slice(&inflated);
            header.compression = SwfCompression::Zlib;
        }
        b'c' | b'z' | b'f' => {
            // Harman-encrypted: decrypt switch (deferred).
            return Err(SwfOpenException::new(&app_resources::translate(
                "error.swf.decryptionProblem",
            )));
        }
        b'Z' | b'A' => {
            // ZWS / ABC LZMA (decoder port pending).
            return Err(SwfOpenException::new("LZMA decompression not supported"));
        }
        _ => {
            // FWS / GFX default branch.
            if !allow_uncompressed {
                return Err(SwfOpenException::new("SWF is not compressed"));
            }
            let take = payload_limit.min(payload.len());
            out.extend_from_slice(&payload[..take]);
        }
    }
    Ok((header, out))
}

/// Parsed SWF header fields + unresolved tags
/// (Java `SWF` constructor sequence, stub form).
#[derive(Debug, Clone)]
pub struct SwfTagList {
    /// Decoded 8-byte header (Java `decodeHeader`).
    pub header: SwfHeader,
    /// Display rect (Java `displayRect`).
    pub display_rect: Rect,
    /// Frame rate (Java `frameRate`, UFIXED8).
    pub frame_rate: f32,
    /// Frame count (Java `frameCount`).
    pub frame_count: i32,
    /// Tags with any trailing End tag removed
    /// (Java constructor drops it into `hasEndTag`).
    pub tags: Vec<TagStub>,
    /// Whether a trailing End tag was present
    /// (Java `hasEndTag`).
    pub has_end_tag: bool,
}

/// Parses header fields and raw tag stubs from
/// decompressed SWF bytes (Java `SWF` constructor +
/// `readTagList(resolve=false)`): RECT, UFIXED8
/// frame rate, UI16 frame count, then stubs until
/// the stream ends or a read fails at EOF (Java
/// breaks the loop on EOF). End-of-stream during
/// the fixed header fields surfaces as
/// `SwfOpenException` carrying the end-of-stream
/// message (Java `IOException`).
pub fn parse_tag_list(data: &Rc<[u8]>) -> Result<SwfTagList, SwfOpenException> {
    let header = decode_header(data)?;
    let mut stream = SwfInputStream::new(data);
    stream.seek(8);
    let map_end = |end: crate::flash::end_of_stream_exception::EndOfStreamException| {
        SwfOpenException::new(&end.message)
    };
    let display_rect = stream.read_rect().map_err(map_end)?;
    let frame_rate = stream.read_ufixed8().map_err(map_end)?;
    let frame_count = stream.read_ui16().map_err(map_end)?;

    let mut tags: Vec<TagStub> = Vec::new();
    while stream.available() > 0 {
        match read_tag_stub(data, &mut stream) {
            Ok(stub) => tags.push(stub),
            Err(_) => break,
        }
    }
    let has_end_tag = tags.last().is_some_and(|stub| stub.tag.id == 0);
    if has_end_tag {
        tags.pop();
    }
    Ok(SwfTagList {
        header,
        display_rect,
        frame_rate,
        frame_count,
        tags,
        has_end_tag,
    })
}

/// SWF container (Java `SWF` core fields; Java
/// public fields port as `pub` fields).
#[derive(Debug)]
pub struct Swf {
    /// SWF version (Java `version`).
    pub version: i32,
    /// Uncompressed file size (Java `fileSize`).
    pub file_size: i64,
    /// Compression mode (Java `compression`).
    pub compression: SwfCompression,
    /// GFX profile flag (Java `gfx`).
    pub gfx: bool,
    /// Harman encryption flag (Java `encrypted`).
    pub encrypted: bool,
    /// LZMA properties (Java `lzmaProperties`).
    pub lzma_properties: Option<Vec<u8>>,
    /// Display rect (Java `displayRect`).
    pub display_rect: Rect,
    /// Frame rate (Java `frameRate`).
    pub frame_rate: f32,
    /// Frame count (Java `frameCount`).
    pub frame_count: i32,
    /// Resolved tags, trailing End removed (Java
    /// `tags` + `hasEndTag` handling).
    pub tags: Vec<ResolvedTag>,
    /// Whether a trailing End tag was present
    /// (Java `hasEndTag`, default true).
    pub has_end_tag: bool,
    /// Normalized uncompressed bytes (Java
    /// `uncompressedData`).
    pub uncompressed_data: Rc<[u8]>,
    /// Character index: character id -> index path
    /// into `tags`/`sub_tags` (Java `characters`
    /// map; first definition wins, duplicates are
    /// logged and skipped upstream).
    characters: HashMap<i32, Vec<usize>>,
}

impl Swf {
    /// Parses a (possibly compressed) SWF from
    /// bytes (Java `SWF(InputStream, ...)`
    /// constructor sequence with
    /// `allowUncompressed=true`).
    pub fn from_bytes(data: &[u8]) -> Result<Self, SwfOpenException> {
        let (header, bytes) = decompress(data, true)?;
        let rc: Rc<[u8]> = Rc::from(bytes);
        let list = parse_tag_list(&rc)?;
        Ok(Self::build(header, &list, rc))
    }

    /// Parses already-decompressed SWF bytes
    /// (Java constructor tail after `decompress`).
    pub fn from_uncompressed(data: Rc<[u8]>) -> Result<Self, SwfOpenException> {
        let list = parse_tag_list(&data)?;
        let header = list.header.clone();
        Ok(Self::build(header, &list, data))
    }

    fn build(header: SwfHeader, list: &SwfTagList, data: Rc<[u8]>) -> Self {
        let tags: Vec<ResolvedTag> = list
            .tags
            .iter()
            .map(|stub| {
                if header.gfx {
                    resolve_gfx_tag(stub, true)
                } else {
                    resolve_tag_with_version(stub, Some(header.version))
                }
            })
            .collect();
        let mut characters: HashMap<i32, Vec<usize>> = HashMap::new();
        collect_characters(&tags, &mut Vec::new(), &mut characters);
        Self {
            version: header.version,
            file_size: header.file_size,
            compression: header.compression,
            gfx: header.gfx,
            encrypted: header.encrypted,
            lzma_properties: header.lzma_properties,
            display_rect: list.display_rect,
            frame_rate: list.frame_rate,
            frame_count: list.frame_count,
            tags,
            has_end_tag: list.has_end_tag,
            uncompressed_data: data,
            characters,
        }
    }

    /// Character by id (Java `getCharacters().get(id)`;
    /// `None` when absent).
    #[must_use]
    pub fn get_character(&self, character_id: i32) -> Option<&ResolvedTag> {
        let path = self.characters.get(&character_id)?;
        let mut list: &[ResolvedTag] = &self.tags;
        let mut current: Option<&ResolvedTag> = None;
        for (depth, index) in path.iter().enumerate() {
            let tag = list.get(*index)?;
            if depth + 1 == path.len() {
                current = Some(tag);
            } else if let ResolvedTag::DefineSprite(sprite) = tag {
                list = &sprite.sub_tags;
            } else {
                return None;
            }
        }
        current
    }

    /// Sorted character ids present in the index
    /// (Java map keys; sorted here for determinism).
    #[must_use]
    pub fn character_ids(&self) -> Vec<i32> {
        let mut ids: Vec<i32> = self.characters.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// Top-level tags with the given tag id (Java
    /// `getTagData(tagId)` over the tag list).
    #[must_use]
    pub fn tags_by_id(&self, tag_id: i32) -> Vec<&ResolvedTag> {
        self.tags
            .iter()
            .filter(|tag| tag.tag().id == tag_id)
            .collect()
    }
}

/// Character id for `CharacterTag` variants (Java
/// `parseCharacters` `instanceof CharacterTag`
/// branch); `-1` ids are skipped like upstream.
fn character_tag_id(tag: &ResolvedTag) -> Option<i32> {
    let id = match tag {
        ResolvedTag::DefineBinaryData(t) => t.get_character_id(),
        ResolvedTag::DefineBits(t) => t.get_character_id(),
        ResolvedTag::DefineBitsLossless(t) => t.get_character_id(),
        ResolvedTag::DefineBitsJpeg2(t) => t.get_character_id(),
        ResolvedTag::DefineBitsJpeg3(t) => t.get_character_id(),
        ResolvedTag::DefineBitsJpeg4(t) => t.get_character_id(),
        ResolvedTag::DefineButton(t) => t.get_character_id(),
        ResolvedTag::DefineButton2(t) => t.get_character_id(),
        ResolvedTag::DefineEditText(t) => t.get_character_id(),
        ResolvedTag::DefineFont(t) => t.get_character_id(),
        ResolvedTag::DefineFont2(t) => t.get_character_id(),
        ResolvedTag::DefineFont3(t) => t.get_character_id(),
        ResolvedTag::DefineFont4(t) => t.get_character_id(),
        ResolvedTag::DefineMorphShape(t) => t.get_character_id(),
        ResolvedTag::DefineMorphShape2(t) => t.get_character_id(),
        ResolvedTag::DefineShape(t) => t.get_character_id(),
        ResolvedTag::DefineShape2(t) => t.get_character_id(),
        ResolvedTag::DefineShape3(t) => t.get_character_id(),
        ResolvedTag::DefineShape4(t) => t.get_character_id(),
        ResolvedTag::DefineSound(t) => t.get_character_id(),
        ResolvedTag::DefineSprite(t) => t.get_character_id(),
        ResolvedTag::DefineText(t) => t.get_character_id(),
        ResolvedTag::DefineText2(t) => t.get_character_id(),
        ResolvedTag::DefineVideoStream(t) => t.character_id,
        ResolvedTag::DefineExternalImage(t) => t.get_character_id(),
        ResolvedTag::DefineExternalImage2(t) => t.get_character_id(),
        ResolvedTag::DefineExternalSound(t) => t.get_character_id(),
        ResolvedTag::DefineSubImage(t) => t.get_character_id(),
        ResolvedTag::DefineCompactedFont(t) => t.get_character_id(),
        _ => return None,
    };
    if id == -1 { None } else { Some(id) }
}

/// Walks tags (recursing into sprites) collecting
/// the first index path per character id (Java
/// `parseCharacters`: duplicates keep the first
/// entry; the SEVERE log is skipped).
fn collect_characters(
    tags: &[ResolvedTag],
    prefix: &mut Vec<usize>,
    characters: &mut HashMap<i32, Vec<usize>>,
) {
    for (index, tag) in tags.iter().enumerate() {
        if let Some(id) = character_tag_id(tag) {
            characters.entry(id).or_insert_with(|| {
                let mut path = prefix.clone();
                path.push(index);
                path
            });
        }
        if let ResolvedTag::DefineSprite(sprite) = tag {
            prefix.push(index);
            collect_characters(&sprite.sub_tags, prefix, characters);
            prefix.pop();
        }
    }
}
