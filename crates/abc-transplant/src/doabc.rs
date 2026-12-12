// SPDX-License-Identifier: LGPL-3.0-or-later
//! DoABC payload rebuild for the transplant: splitting and joining
//! `DoABC2` payloads, parsing ABC bytes, and lazy ABC entries over a
//! fresh (mxmlc-produced) SWF.
//!
//! All container framing — decompression, the borrowed tag stream,
//! short/long header forms, assembly — lives in the Apache
//! `flex_swf::raw` API, and structured ABC decode/encode in the
//! Apache `abc::structured` API; this module keeps only the part
//! that knows about ABC payloads (split/join + the conversion
//! step into the `swf` working model).
use flex_swf::raw::RawSwf;
use std::ops::Range;
use swf::avm2::types::AbcFile;

/// Failure splitting/joining a DoABC2 payload or parsing an ABC.
#[derive(Debug)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for Error {}

fn err(text: &str) -> Error {
    Error(text.to_owned())
}

/// Tag code of a plain `DoABC` tag (no flags/name prefix).
pub const TAG_DO_ABC: u16 = 72;
/// Tag code of a `DoABC2` tag (u32 flags + NUL-terminated name + ABC).
pub const TAG_DO_ABC2: u16 = 82;

/// Split a DoABC2 payload into `(flags, name, abc_range)` where
/// `abc_range` indexes the payload bytes after the name terminator.
pub fn split_doabc2(payload: &[u8]) -> Result<(u32, Vec<u8>, Range<usize>), Error> {
    let flags_bytes = payload
        .get(..4)
        .ok_or_else(|| err("DoABC2 payload too short"))?;
    let flags = u32::from_le_bytes(
        flags_bytes
            .try_into()
            .map_err(|_| err("DoABC2 flags truncated"))?,
    );
    let rest = &payload[4..];
    let Some(nul) = rest.iter().position(|&b| b == 0) else {
        return Err(err("DoABC2 name unterminated"));
    };
    Ok((flags, rest[..nul].to_vec(), 5 + nul..payload.len()))
}

/// Inverse of [`split_doabc2`]: flags (LE u32) + name + NUL + ABC.
#[must_use]
pub fn join_doabc2(flags: u32, name: &[u8], abc: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + name.len() + 1 + abc.len());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(name);
    out.push(0);
    out.extend_from_slice(abc);
    out
}

/// Parse ABC bytes via the Apache `abc::structured` decode,
/// converted into the `swf` working model the FFDec transplant
/// logic operates on. (Opcode-level FFDec tolerance — unknown
/// opcodes, truncated tails — lives in `codec`, untouched here:
/// structured decode treats code bodies as opaque bytes.)
pub fn parse_abc(bytes: &[u8]) -> Result<AbcFile, Error> {
    let structured =
        abc::structured::decode_abc(bytes).map_err(|e| Error(format!("ABC parse: {e}")))?;
    structured
        .to_swf_abc()
        .map_err(|e| Error(format!("ABC convert: {e}")))
}

/// Encode a working-model ABC back to bytes via the Apache
/// structured model (`from_swf_abc` + `encode_abc`).
pub fn encode_abc(abc: &AbcFile) -> Result<Vec<u8>, Error> {
    let structured =
        abc::structured::Abc::from_swf_abc(abc).map_err(|e| Error(format!("ABC convert: {e}")))?;
    abc::structured::encode_abc(&structured).map_err(|e| Error(format!("ABC encode: {e}")))
}

/// One DoABC/DoABC2 entry of a fresh SWF: ABC byte range into the
/// owner's decompressed buffer plus a parse-once cache. Untouched
/// entries stay as bytes.
pub struct FreshEntry {
    pub tag_code: u16,
    pub flags: Option<u32>,
    pub name: Option<Vec<u8>>,
    range: Range<usize>,
    cached: Option<AbcFile>,
}

/// A fresh (mxmlc-produced) SWF: borrowed raw container plus lazy
/// ABC entries. The container index parses up front (via
/// `flex_swf::raw`); each ABC parses on first [`FreshFile::abc`]
/// need and is cached.
pub struct FreshFile {
    swf: RawSwf,
    entries: Vec<FreshEntry>,
}

impl FreshFile {
    /// Index the container only; ABCs parse on first need. Errors
    /// when the file contains no DoABC/DoABC2 tag.
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        let swf = RawSwf::parse(data).map_err(|e| Error(e.to_string()))?;
        let mut entries = Vec::new();
        for loc in &swf.tags {
            if loc.code == TAG_DO_ABC2 {
                let payload = &swf.data[loc.payload_range.clone()];
                let (flags, name, rel) = split_doabc2(payload)?;
                let start = loc.payload_range.start + rel.start;
                entries.push(FreshEntry {
                    tag_code: loc.code,
                    flags: Some(flags),
                    name: Some(name),
                    range: start..start + rel.len(),
                    cached: None,
                });
            } else if loc.code == TAG_DO_ABC {
                entries.push(FreshEntry {
                    tag_code: loc.code,
                    flags: None,
                    name: None,
                    range: loc.payload_range.clone(),
                    cached: None,
                });
            }
        }
        if entries.is_empty() {
            return Err(err("fresh SWF contains no DoABC"));
        }
        Ok(Self { swf, entries })
    }

    /// Number of DoABC entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the file holds no DoABC entries (only true
    /// pre-validation; [`FreshFile::parse`] rejects empty files).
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
    pub fn abc(&mut self, index: usize) -> Result<&AbcFile, Error> {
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
            .ok_or_else(|| err("internal: ABC cache empty"))
    }

    /// Already-parsed ABCs (after [`FreshFile::abc`] calls).
    #[must_use]
    pub fn cached(&self, index: usize) -> Option<&AbcFile> {
        self.entries[index].cached.as_ref()
    }
}
