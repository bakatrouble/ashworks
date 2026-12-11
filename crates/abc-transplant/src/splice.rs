// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF container byte-splicing (streaming borrowed tags).
//!
//! Tags pass through as borrowed bytes: the `swf` crate's tag writers
//! canonicalize Shape/Sprite/Text/Font records (playback-identical — proven
//! by Exp C4 FFDec cross-checks — but not byte-identical), so container tags
//! are never re-emitted through them. Only the target DoABC payload is
//! rebuilt (ABC bytes via the crate writer). Final assembly (header + zlib)
//! goes through the crate's `write_swf_raw_tags`. ABC *parsing* also uses
//! the crate.
//!
//! The decompressed tag stream lives once in [`SwfFile::data`];
//! [`SwfReader`] yields [`TagRef`] borrows over it, so a 13 MB app stream
//! is never cloned per tag and no snapshot clone is needed for the
//! untouched-tag identity check (untouched outputs borrow the same buffer).
//! [`TagOut`] carries those borrows into the writer; only rebuilt DoABC2
//! payloads are owned (`Cow::Owned`).
//!
//! Why this stays in the LGPL crate: neither workspace Apache crate can
//! host it today. `flex_swf::roundtrip::encode` takes parsed `Tag`s and
//! canonicalizes them (short/long header form is lost), and
//! `swf_inspect::TagInfo` holds owned payloads with no header form, no
//! `swf::Header`, and no raw writer. A `flex-swf` raw-tag writer API
//! (borrowed tags + header-form preservation) is the missing piece that
//! would let this move there.
use crate::cast;
use std::borrow::Cow;
use std::ops::Range;
use swf::avm2::types::AbcFile;

pub const TAG_DO_ABC: u16 = 72;
pub const TAG_DO_ABC2: u16 = 82;
pub const TAG_END: u16 = 0;

/// One borrowed tag: code + verbatim payload + original header form.
#[derive(Clone, Copy, Debug)]
pub struct TagRef<'a> {
    pub code: u16,
    pub payload: &'a [u8],
    /// Whether the tag used the long (0x3f + u32) header form. FFDec
    /// writes long-form headers unconditionally — even for payloads that
    /// fit the short form — so the form must be preserved verbatim for
    /// byte-exact output.
    pub long: bool,
}

/// Streaming tag iterator over a decompressed tag stream
/// ([`SwfFile::data`]). Yields borrowed [`TagRef`]s without copying; the
/// `End` tag terminates the stream and is not yielded.
pub struct SwfReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SwfReader<'a> {
    /// Iterate the tags in `data` (a decompressed tag stream).
    #[must_use]
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Byte offset of the next tag header (0 at the stream start).
    #[must_use]
    pub fn pos(&self) -> usize {
        self.pos
    }
}

impl<'a> Iterator for SwfReader<'a> {
    type Item = Result<TagRef<'a>, SpliceError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.data.len() {
            return None;
        }
        let rest = &self.data[self.pos..];
        if rest.len() < 2 {
            return Some(Err(SpliceError("tag header: truncated".to_string())));
        }
        let header = u16::from_le_bytes([rest[0], rest[1]]);
        let code = header >> 6;
        let short = usize::from(header & 0x3f);
        let (len, hlen) = if short == 0x3f {
            if rest.len() < 6 {
                return Some(Err(SpliceError("tag header: truncated".to_string())));
            }
            let len = u32::from_le_bytes([rest[2], rest[3], rest[4], rest[5]]);
            (len as usize, 6)
        } else {
            (short, 2)
        };
        let long = hlen == 6;
        let start = self.pos + hlen;
        let end = start.checked_add(len);
        let Some(end) = end else {
            return Some(Err(SpliceError(format!(
                "tag {code} payload: length overflows address space"
            ))));
        };
        if end > self.data.len() {
            return Some(Err(SpliceError(format!(
                "tag {code} payload: truncated (need {len} bytes)"
            ))));
        }
        self.pos = end;
        if code == TAG_END {
            return None;
        }
        Some(Ok(TagRef {
            code,
            payload: &self.data[start..end],
            long,
        }))
    }
}

/// One tag location: code + byte range into [`SwfFile::data`] + header form.
#[derive(Clone, Debug)]
pub struct TagLoc {
    pub code: u16,
    pub range: Range<usize>,
    pub long: bool,
}

/// A parsed SWF: crate header + owned decompressed tag stream + tag index.
/// Tags borrow `data` (see [`SwfFile::tag`]); the buffer is never copied
/// per tag.
pub struct SwfFile {
    pub header: swf::Header,
    pub data: Vec<u8>,
    pub tags: Vec<TagLoc>,
}

impl SwfFile {
    /// Number of tags (excluding `End`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.tags.len()
    }

    /// Whether the file holds no tags.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    /// Borrow one tag's bytes. Panics on an out-of-range index; all
    /// callers use indices from [`SwfFile::len`] or [`TagLoc`] positions.
    #[must_use]
    pub fn tag(&self, index: usize) -> TagRef<'_> {
        let loc = &self.tags[index];
        TagRef {
            code: loc.code,
            payload: &self.data[loc.range.clone()],
            long: loc.long,
        }
    }

    /// Borrow every tag in order.
    pub fn tags(&self) -> impl Iterator<Item = TagRef<'_>> + '_ {
        self.tags.iter().map(|loc| TagRef {
            code: loc.code,
            payload: &self.data[loc.range.clone()],
            long: loc.long,
        })
    }
}

#[derive(Debug)]
pub struct SpliceError(pub String);

impl std::fmt::Display for SpliceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "splice: {}", self.0)
    }
}

impl std::error::Error for SpliceError {}

/// Decompress (CWS/ZWS) and index into header + borrowed raw tags.
/// Bad signatures, truncated streams, and short files are errors.
pub fn parse_swf(data: &[u8]) -> Result<SwfFile, SpliceError> {
    let swf_buf =
        swf::read::decompress_swf(data).map_err(|e| SpliceError(format!("swf decompress: {e}")))?;
    let header = swf_buf.header.swf_header().clone();
    let base = swf_buf.data.as_ptr() as usize;
    let mut tags = Vec::new();
    let reader = SwfReader::new(&swf_buf.data);
    for item in reader {
        let tag = item?;
        let start = tag.payload.as_ptr() as usize - base;
        let end = start + tag.payload.len();
        tags.push(TagLoc {
            code: tag.code,
            range: start..end,
            long: tag.long,
        });
    }
    Ok(SwfFile {
        header,
        data: swf_buf.data,
        tags,
    })
}

/// One output tag: borrowed input bytes for untouched tags, owned rebuilt
/// bytes for modified DoABC2 tags. Only modified tags allocate.
pub struct TagOut<'a> {
    pub code: u16,
    pub payload: Cow<'a, [u8]>,
    pub long: bool,
}

/// Assemble via the crate's `write_swf_raw_tags`: tags stay verbatim
/// (header-form preserving ByteExact framing below); the crate re-encodes
/// the header (RECT/rate/count — functionally identical) and compresses
/// with zlib level 9. Length field = uncompressed total (the Flash quirk
/// Exp C4 tripped over: readers cap input at this value) — handled by the
/// crate. Takes one flat slice.
pub fn write_swf_tags(header: &swf::Header, tags: &[TagOut<'_>]) -> Result<Vec<u8>, SpliceError> {
    let mut flat = Vec::new();
    for tag in tags {
        let len = tag.payload.len();
        if tag.long || len >= 0x3f {
            let header = (tag.code << 6) | 0x3f;
            flat.extend_from_slice(&header.to_le_bytes());
            flat.extend_from_slice(&cast::to_u32(len).to_le_bytes());
        } else {
            let header = (tag.code << 6) | cast::to_u16(len);
            flat.extend_from_slice(&header.to_le_bytes());
        }
        flat.extend_from_slice(&tag.payload);
    }
    // End terminator.
    flat.extend_from_slice(&0u16.to_le_bytes());
    // Output is always CWS (FFDec parity); tags are untouched, so only the
    // container framing normalizes (header re-encode + zlib level 9).
    let mut header = header.clone();
    header.compression = swf::Compression::Zlib;
    let mut out = Vec::new();
    swf::write::write_swf_raw_tags(&header, &flat, &mut out)
        .map_err(|e| SpliceError(format!("swf assembly: {e}")))?;
    Ok(out)
}

/// Write an unmodified container: every tag borrows the input buffer, so
/// nothing is copied before framing.
pub fn write_swf(sw: &SwfFile) -> Result<Vec<u8>, SpliceError> {
    let tags: Vec<TagOut<'_>> = sw
        .tags
        .iter()
        .map(|loc| TagOut {
            code: loc.code,
            payload: Cow::Borrowed(&sw.data[loc.range.clone()]),
            long: loc.long,
        })
        .collect();
    write_swf_tags(&sw.header, &tags)
}

/// Split a DoABC2 (82) payload into flags + name + ABC byte range.
pub fn split_doabc2(payload: &[u8]) -> Result<(u32, Vec<u8>, std::ops::Range<usize>), SpliceError> {
    if payload.len() < 5 {
        return Err(SpliceError("DoABC2 payload too short".into()));
    }
    let flags = u32::from_le_bytes(
        payload[0..4]
            .try_into()
            .map_err(|_| SpliceError("DoABC2 flags truncated".into()))?,
    );
    let nul = payload[4..]
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| SpliceError("DoABC2 name unterminated".to_string()))?;
    Ok((
        flags,
        payload[4..4 + nul].to_vec(),
        4 + nul + 1..payload.len(),
    ))
}

/// Build a DoABC2 (82) payload from parts.
#[must_use]
pub fn join_doabc2(flags: u32, name: &[u8], abc: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + name.len() + 1 + abc.len());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(name);
    out.push(0);
    out.extend_from_slice(abc);
    out
}

/// Parse ABC bytes with the `swf` crate reader (reads are exact; only the
/// crate's *writer* is banned).
pub fn parse_abc(bytes: &[u8]) -> Result<AbcFile, SpliceError> {
    swf::avm2::read::Reader::new(bytes)
        .read()
        .map_err(|e| SpliceError(format!("ABC parse: {e:?}")))
}

/// One DoABC/DoABC2 entry: ABC byte range into the owner's
/// [`FreshFile`] buffer plus a parse-once cache. Entries never touched
/// stay bytes.
pub struct FreshEntry {
    pub tag_code: u16,
    pub flags: Option<u32>,
    pub name: Option<Vec<u8>>,
    range: Range<usize>,
    cached: Option<AbcFile>,
}

/// A fresh (mxmlc-produced) SWF: container plus lazy ABC entries. The
/// container (tag index over the decompressed buffer) parses up front;
/// each ABC parses on first [`FreshFile::abc`] need and is cached.
pub struct FreshFile {
    swf: SwfFile,
    entries: Vec<FreshEntry>,
}

impl FreshFile {
    /// Parse the container only; ABCs parse on first need.
    pub fn parse(data: &[u8]) -> Result<Self, SpliceError> {
        let sw = parse_swf(data)?;
        let base = sw.data.as_ptr() as usize;
        let mut entries = Vec::new();
        for loc in &sw.tags {
            let payload = &sw.data[loc.range.clone()];
            if loc.code == TAG_DO_ABC2 {
                let (flags, name, range) = split_doabc2(payload)?;
                let start = payload.as_ptr() as usize - base + range.start;
                let end = start + range.len();
                entries.push(FreshEntry {
                    tag_code: loc.code,
                    flags: Some(flags),
                    name: Some(name),
                    range: start..end,
                    cached: None,
                });
            } else if loc.code == TAG_DO_ABC {
                entries.push(FreshEntry {
                    tag_code: loc.code,
                    flags: None,
                    name: None,
                    range: loc.range.clone(),
                    cached: None,
                });
            }
        }
        if entries.is_empty() {
            return Err(SpliceError("fresh SWF contains no DoABC".into()));
        }
        Ok(Self { swf: sw, entries })
    }

    /// Number of DoABC entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the file holds no DoABC entries (only true pre-validation;
    /// [`FreshFile::parse`] rejects empty files).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// One entry's metadata (tag code, flags, name) without parsing.
    #[must_use]
    pub fn entry(&self, index: usize) -> &FreshEntry {
        &self.entries[index]
    }

    /// Parsed ABC, parsing on first need and caching the result.
    pub fn abc(&mut self, index: usize) -> Result<&AbcFile, SpliceError> {
        if self.entries[index].cached.is_none() {
            let parsed = {
                let bytes = &self.swf.data[self.entries[index].range.clone()];
                parse_abc(bytes)?
            };
            self.entries[index].cached = Some(parsed);
        }
        self.entries[index]
            .cached
            .as_ref()
            .ok_or_else(|| SpliceError("internal: ABC cache empty".to_string()))
    }

    /// Already-parsed ABCs (after [`FreshFile::abc`] calls).
    #[must_use]
    pub fn cached(&self, index: usize) -> Option<&AbcFile> {
        self.entries[index].cached.as_ref()
    }
}
