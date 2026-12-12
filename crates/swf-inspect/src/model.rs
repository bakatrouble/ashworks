//! Owned SWF model: header facts plus the top-level tag stream with
//! exact raw-stream codes/lengths/offsets (walked over the
//! decompressed tag bytes) joined to parsed key fields and, for
//! `DoABC`/`DoAbc2`, an ABC summary.
//!
//! Parsing goes through `flex-swf`'s compression naming and Ruffle
//! `swf` 0.4 (the same crate `flex-swf` wraps; `flex-swf` itself only
//! exposes the round-trip harness, which has no tag-payload access).
//! The `End` tag is included (the `swf` parser drops it).

use std::fs;
use std::path::Path;

use swf::Tag;

use crate::abc_summary::{AbcSummary, parse_abc};
use crate::detail::{canonical_payload, code_name, tag_detail};
use crate::error::Error;

/// ABC payload attached to a `DoAbc`/`DoAbc2` tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbcRef {
    /// Ordinal of this ABC tag among ABC tags in the file (0-based).
    pub unit: usize,
    /// `DoAbc2` name (`None` for plain `DoAbc`).
    pub name: Option<String>,
    /// `DoAbc2` flags bits (`None` for plain `DoAbc`).
    pub flags: Option<u32>,
    /// ABC payload bytes (the part after flags/name for `DoAbc2`).
    pub data: Vec<u8>,
    /// Summary walked from `data`.
    pub summary: AbcSummary,
}

/// One top-level tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagInfo {
    /// Zero-based index in the top-level tag stream (including `End`).
    pub index: usize,
    /// Numeric SWF tag code.
    pub code: u16,
    /// Tag name (`TagCode` spelling, e.g. `DefineShape4`).
    pub name: String,
    /// Byte offset of the tag header in the decompressed tag stream.
    pub offset: usize,
    /// Payload length in bytes (tag header excluded).
    pub length: usize,
    /// Compact one-line key-field summary (may be empty).
    pub detail: String,
    /// Ordered key/value fields (`value` rendered as text).
    pub fields: Vec<(String, String)>,
    /// Raw payload bytes exactly as in the decompressed stream.
    pub payload: Vec<u8>,
    /// Payload with volatile fields masked (see `detail` module).
    pub canonical_payload: Vec<u8>,
    /// ABC attachment for `DoAbc`/`DoAbc2` tags.
    pub abc: Option<AbcRef>,
}

/// A parsed SWF.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedSwf {
    /// SWF version byte.
    pub version: u8,
    /// Compression name: `none`, `zlib`, or `lzma`.
    pub compression: &'static str,
    /// Input file length in bytes.
    pub file_length: usize,
    /// Declared uncompressed length from the file header (0 if short).
    pub uncompressed_length: u32,
    /// Decompressed length excluding the 8-byte file header and the
    /// movie header (RECT + frame rate + frame count) — i.e. exactly
    /// the tag stream bytes that were walked.
    pub tag_stream_length: usize,
    /// Stage rectangle in twips: `(x_min, y_min, x_max, y_max)`.
    pub stage_size: (i32, i32, i32, i32),
    /// Frame rate (frames per second).
    pub frame_rate: f32,
    /// Declared frame count.
    pub num_frames: u16,
    /// Top-level tags in stream order.
    pub tags: Vec<TagInfo>,
}

impl ParsedSwf {
    /// ABC units `(tag index, ref)` in stream order.
    #[must_use]
    pub fn abc_units(&self) -> Vec<(usize, &AbcRef)> {
        self.tags
            .iter()
            .filter_map(|t| t.abc.as_ref().map(|a| (t.index, a)))
            .collect()
    }
}

impl TagInfo {
    /// Field value lookup (`None` when absent).
    #[must_use]
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Raw tag-stream walk entry.
#[derive(Clone, Debug)]
struct RawTag {
    code: u16,
    offset: usize,
    length: usize,
    payload: Vec<u8>,
}

/// Walk tag headers over decompressed tag-stream bytes.
fn walk_raw(data: &[u8]) -> Result<Vec<RawTag>, Error> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        let offset = pos;
        if pos + 2 > data.len() {
            return Err(Error::Swf(format!(
                "truncated tag header at tag-stream offset {pos}"
            )));
        }
        let header = u16::from_le_bytes([data[pos], data[pos + 1]]);
        pos += 2;
        let code = header >> 6;
        let short_len = usize::from(header & 0x3f);
        let length = if short_len == 0x3f {
            if pos + 4 > data.len() {
                return Err(Error::Swf(format!(
                    "truncated long tag length at tag-stream offset {offset}"
                )));
            }
            let len_u32 =
                u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
            pos += 4;
            usize::try_from(len_u32).map_err(|_| {
                Error::Swf(format!("tag length overflow at tag-stream offset {offset}"))
            })?
        } else {
            short_len
        };
        if pos + length > data.len() {
            return Err(Error::Swf(format!(
                "tag at offset {offset} overruns tag stream (length {length})"
            )));
        }
        out.push(RawTag {
            code,
            offset,
            length,
            payload: data[pos..pos + length].to_vec(),
        });
        pos += length;
    }
    Ok(out)
}

/// Read and parse a SWF file.
pub fn parse_file(path: &Path) -> Result<ParsedSwf, Error> {
    let bytes = fs::read(path)?;
    parse_bytes(&bytes)
}

/// Parse SWF bytes held in memory. Never panics on malformed input.
pub fn parse_bytes(input: &[u8]) -> Result<ParsedSwf, Error> {
    let buf = swf::decompress_swf(input)?;
    let movie = swf::parse_swf(&buf)?;
    let header = movie.header.swf_header().clone();
    let raw_tags = walk_raw(&buf.data);
    let tags = build_tags(&movie.tags, &raw_tags, buf.data.len());
    let uncompressed_length = if input.len() >= 8 {
        u32::from_le_bytes([input[4], input[5], input[6], input[7]])
    } else {
        0
    };
    Ok(ParsedSwf {
        version: header.version,
        compression: flex_swf::roundtrip::compression_name(header.compression),
        file_length: input.len(),
        uncompressed_length,
        tag_stream_length: buf.data.len(),
        stage_size: (
            header.stage_size.x_min.get(),
            header.stage_size.y_min.get(),
            header.stage_size.x_max.get(),
            header.stage_size.y_max.get(),
        ),
        frame_rate: header.frame_rate.to_f32(),
        num_frames: header.num_frames,
        tags,
    })
}

fn build_tags(
    parsed: &[Tag<'_>],
    raw: &Result<Vec<RawTag>, Error>,
    stream_len: usize,
) -> Vec<TagInfo> {
    match raw {
        Ok(raw_tags) if raw_tags.len() == parsed.len() + 1 => zip_tags(parsed, raw_tags),
        Ok(raw_tags) if raw_tags.len() == parsed.len() => zip_tags(parsed, raw_tags),
        _ => fallback_tags(parsed, stream_len),
    }
}

fn zip_tags(parsed: &[Tag<'_>], raw_tags: &[RawTag]) -> Vec<TagInfo> {
    let mut unit = 0usize;
    let mut out = Vec::with_capacity(raw_tags.len());
    for (i, raw) in raw_tags.iter().enumerate() {
        let tag = parsed.get(i);
        let (detail, fields) = tag.map_or_else(|| (String::new(), Vec::new()), |t| tag_detail(t));
        let abc = tag.and_then(|t| abc_ref(t, &mut unit));
        out.push(TagInfo {
            index: i,
            code: raw.code,
            name: code_name(raw.code),
            offset: raw.offset,
            length: raw.length,
            detail,
            fields,
            canonical_payload: canonical_payload(raw.code, &raw.payload),
            payload: raw.payload.clone(),
            abc,
        });
    }
    out
}

/// Parsed-tag fallback when the raw walk cannot be aligned (should
/// not happen for files the parser accepted): lengths come from a
/// re-encode of each tag.
fn fallback_tags(parsed: &[Tag<'_>], _stream_len: usize) -> Vec<TagInfo> {
    let mut unit = 0usize;
    let mut out = Vec::new();
    for (i, tag) in parsed.iter().enumerate() {
        let encoded = encode_tag(tag);
        let (code, payload) = split_encoded(&encoded);
        let (detail, fields) = tag_detail(tag);
        let abc = abc_ref(tag, &mut unit);
        out.push(TagInfo {
            index: i,
            code,
            name: code_name(code),
            offset: 0,
            length: payload.len(),
            detail,
            fields,
            canonical_payload: canonical_payload(code, &payload),
            payload,
            abc,
        });
    }
    out
}

fn encode_tag(tag: &Tag<'_>) -> Vec<u8> {
    let mut buf = Vec::new();
    // Version only picks the PlaceObject/EnableDebugger spelling.
    let _ = swf::write::write_tag(tag, 10, &mut buf);
    buf
}

fn split_encoded(encoded: &[u8]) -> (u16, Vec<u8>) {
    if encoded.len() < 2 {
        return (0, Vec::new());
    }
    let header = u16::from_le_bytes([encoded[0], encoded[1]]);
    let code = header >> 6;
    let skip = if usize::from(header & 0x3f) == 0x3f {
        6
    } else {
        2
    };
    let payload = encoded.get(skip..).unwrap_or(&[]).to_vec();
    (code, payload)
}

fn abc_ref(tag: &Tag<'_>, unit: &mut usize) -> Option<AbcRef> {
    let (name, flags, data) = match tag {
        Tag::DoAbc2(abc) => (
            Some(abc.name.to_string_lossy(swf::UTF_8)),
            Some(abc.flags.bits()),
            abc.data,
        ),
        Tag::DoAbc(data) => (None, None, *data),
        _ => return None,
    };
    let summary = parse_abc(data);
    let reference = AbcRef {
        unit: *unit,
        name,
        flags,
        data: data.to_vec(),
        summary,
    };
    *unit += 1;
    Some(reference)
}
