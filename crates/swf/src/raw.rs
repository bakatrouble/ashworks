//! Borrowed raw-tag SWF passthrough: decompress once, walk the tag
//! stream as (code, header form, payload) borrows over the one
//! decompressed buffer, and reassemble a stream from raw tag bytes
//! with each tag's original short/long header form preserved.
//!
//! This is the byte-exact counterpart of [`crate::roundtrip`]: the
//! `swf` crate's `Tag` writers canonicalize records (shapes,
//! sprites, text, fonts), which is playback-identical but not
//! byte-identical. Callers that must keep untouched tags verbatim —
//! and only rebuild selected payloads — use this module instead and
//! never re-emit untouched tags through `Tag` writers.
//!
//! Header forms: a payload under 0x3f bytes normally uses the short
//! (2-byte) header; producers such as FFDec write the long
//! (0x3f + u32 length, 6-byte) header unconditionally. Both forms
//! read back and write back as found; the one exception is a
//! short-form tag whose payload grew to 0x3f bytes or more, which
//! cannot be encoded short and is promoted to long form on write.
//!
//! Decompression is bounded by [`crate::limits::decompress_swf_checked`].

use std::borrow::Cow;
use std::ops::Range;

use swf::{Compression, Header, SwfBuf};

/// Failure of a raw-tag read, header lookup, or assembly.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Short/truncated stream or an unencodable tag.
    #[error("{0}")]
    Message(String),
    /// Underlying `swf` crate failure (decompress/assemble).
    #[error("swf: {0}")]
    Swf(#[from] swf::error::Error),
}

fn message(text: impl Into<String>) -> Error {
    Error::Message(text.into())
}

/// Wire form of a tag header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderForm {
    /// 2-byte header: 6-bit code + 6-bit length (< 0x3f).
    Short,
    /// 6-byte header: 6-bit code + 0x3f escape + u32 length.
    Long,
}

impl HeaderForm {
    /// Header byte length on the wire.
    #[must_use]
    pub const fn header_len(self) -> usize {
        match self {
            Self::Short => 2,
            Self::Long => 6,
        }
    }

    /// Whether this is the long (`0x3f` + u32) form.
    #[must_use]
    pub const fn is_long(self) -> bool {
        matches!(self, Self::Long)
    }
}

/// Tag code of the stream-terminating `End` tag.
pub const TAG_END: u16 = 0;

/// Tag code of a plain `DoABC` tag (no flags/name prefix).
pub const TAG_DO_ABC: u16 = 72;

/// Tag code of a `DoABC2` tag (u32 flags + NUL-terminated name + ABC).
pub const TAG_DO_ABC2: u16 = 82;

/// Tag code of the `DebugID` tag (`TagValues.java:120`); its presence
/// selects Java's BestSpeed deflate level (see [`crate::write`]).
pub const TAG_DEBUG_ID: u16 = 63;

/// Tag codes Java's `TagEncoder.isLongHeader` always writes with a long
/// header, whatever the payload length: `stagDefineBits` 6,
/// `stagDefineBitsLossless` 20, `stagDefineBitsJPEG2` 21,
/// `stagDefineBitsJPEG3` 35 and `stagDefineBitsLossless2` 36
/// (`flash/swf/TagEncoder.java:284-292`, codes at
/// `flash/swf/TagValues.java:34,54,55,76,77`), plus `stagSoundStreamBlock`
/// 19 (`TagEncoder.java:294-297`, `TagValues.java:51`). This is the Java
/// writer's byte rule; raw passthrough applies it when re-emitting tags.
const JAVA_ALWAYS_LONG_TAGS: [u16; 6] = [6, 20, 21, 35, 36, 19];

/// One borrowed tag in a decompressed tag stream.
#[derive(Clone, Copy, Debug)]
pub struct TagRef<'a> {
    /// Numeric tag code (`header >> 6`).
    pub code: u16,
    /// Short or long header form as found in the stream.
    pub form: HeaderForm,
    /// Verbatim payload bytes (header excluded).
    pub payload: &'a [u8],
    /// Byte offset of this tag's header in the decompressed stream.
    pub offset: usize,
}

impl TagRef<'_> {
    /// Byte range of the payload within the stream.
    #[must_use]
    pub fn payload_range(&self) -> Range<usize> {
        let start = self.offset + self.form.header_len();
        start..start + self.payload.len()
    }
}

/// Streaming reader over one decompressed tag stream. Yields
/// borrowed [`TagRef`]s; the `End` tag terminates iteration and is
/// not yielded. Malformed framing is an `Err` item, never a panic.
pub struct TagReader<'a> {
    stream: &'a [u8],
    cursor: usize,
}

impl<'a> TagReader<'a> {
    /// Iterate the tags of `stream` (decompressed SWF data after the
    /// movie header, i.e. exactly the tag bytes).
    #[must_use]
    pub fn new(stream: &'a [u8]) -> Self {
        Self { stream, cursor: 0 }
    }

    /// Byte offset of the next tag header (stream length when done).
    #[must_use]
    pub fn offset(&self) -> usize {
        self.cursor
    }
}

impl<'a> Iterator for TagReader<'a> {
    type Item = Result<TagRef<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.cursor >= self.stream.len() {
            return None;
        }
        let at = self.cursor;
        let Some(head) = self.stream.get(at..at + 2) else {
            return Some(Err(message(format!(
                "tag header at offset {at}: truncated"
            ))));
        };
        let word = u16::from_le_bytes([head[0], head[1]]);
        let code = word >> 6;
        let short_len = usize::from(word & 0x3f);
        let (form, payload_len, header_len) = if short_len == 0x3f {
            let Some(len_bytes) = self.stream.get(at + 2..at + 6) else {
                return Some(Err(message(format!(
                    "tag {code} header at offset {at}: truncated long length"
                ))));
            };
            let len = u32::from_le_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]]);
            (
                HeaderForm::Long,
                usize::try_from(len).unwrap_or(usize::MAX),
                6usize,
            )
        } else {
            (HeaderForm::Short, short_len, 2usize)
        };
        let start = at + header_len;
        let Some(end) = start.checked_add(payload_len) else {
            self.cursor = self.stream.len();
            return Some(Err(message(format!(
                "tag {code} at offset {at}: length overflow"
            ))));
        };
        let Some(payload) = self.stream.get(start..end) else {
            self.cursor = self.stream.len();
            return Some(Err(message(format!(
                "tag {code} at offset {at}: payload truncated (need {payload_len} bytes)"
            ))));
        };
        self.cursor = start + payload.len();
        if code == TAG_END {
            return None;
        }
        Some(Ok(TagRef {
            code,
            form,
            payload,
            offset: at,
        }))
    }
}

/// Location of one tag inside a [`RawSwf`] decompressed buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagLoc {
    /// Numeric tag code.
    pub code: u16,
    /// Header form as found.
    pub form: HeaderForm,
    /// Byte offset of the tag header in the decompressed stream.
    pub offset: usize,
    /// Byte range of the payload in the decompressed stream.
    pub payload_range: Range<usize>,
}

/// A decompressed SWF held once in memory: `swf` header, the owned
/// decompressed tag stream, and an index of its tags. Tag payloads
/// borrow [`RawSwf::data`]; nothing is cloned per tag.
#[derive(Clone, Debug)]
pub struct RawSwf {
    /// Movie header (compression as in the source file).
    pub header: Header,
    /// Decompressed tag stream (after the movie header).
    pub data: Vec<u8>,
    /// Tag index in stream order (`End` excluded).
    pub tags: Vec<TagLoc>,
}

impl RawSwf {
    /// Checked-decompress `data` and index its tag stream.
    /// Bad signatures, oversized declared lengths, and truncated
    /// tag framing are errors.
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        let buf = decompress_checked(data)?;
        let header = buf.header.swf_header().clone();
        let mut tags = Vec::new();
        for item in TagReader::new(&buf.data) {
            let tag = item?;
            tags.push(TagLoc {
                code: tag.code,
                form: tag.form,
                offset: tag.offset,
                payload_range: tag.payload_range(),
            });
        }
        Ok(Self {
            header,
            data: buf.data,
            tags,
        })
    }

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

    /// Borrow one tag. Panics on an out-of-range index; callers use
    /// indices from [`RawSwf::len`] / [`RawSwf::tags`] positions.
    #[must_use]
    pub fn tag(&self, index: usize) -> TagRef<'_> {
        let loc = &self.tags[index];
        TagRef {
            code: loc.code,
            form: loc.form,
            payload: &self.data[loc.payload_range.clone()],
            offset: loc.offset,
        }
    }

    /// Borrow every tag in stream order.
    pub fn tags(&self) -> impl Iterator<Item = TagRef<'_>> + '_ {
        self.tags.iter().map(|loc| TagRef {
            code: loc.code,
            form: loc.form,
            payload: &self.data[loc.payload_range.clone()],
            offset: loc.offset,
        })
    }

    /// Reassemble this file unchanged: every tag borrowed from
    /// [`RawSwf::data`], header forms preserved. The `swf` crate
    /// re-encodes the header line and compresses per
    /// [`RawSwf::header`]'s compression; the decompressed tag
    /// stream is byte-identical to the source.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        let tags: Vec<TagOut<'_>> = self
            .tags
            .iter()
            .map(|loc| TagOut {
                code: loc.code,
                form: loc.form,
                payload: Cow::Borrowed(&self.data[loc.payload_range.clone()]),
            })
            .collect();
        assemble(&self.header, &tags)
    }
}

/// Checked decompression (bounded by [`crate::limits::MAX_FILE_LENGTH`]).
pub fn decompress_checked(data: &[u8]) -> Result<SwfBuf, Error> {
    Ok(crate::limits::decompress_swf_checked(data)?)
}

/// Header of a compressed or uncompressed SWF, via checked
/// decompression (the body is decompressed, then discarded).
pub fn header_of(data: &[u8]) -> Result<Header, Error> {
    let buf = decompress_checked(data)?;
    Ok(buf.header.swf_header().clone())
}

/// One tag to assemble: borrowed bytes for passthrough tags, owned
/// bytes for rebuilt ones.
pub struct TagOut<'a> {
    /// Numeric tag code (must fit the 10-bit code field).
    pub code: u16,
    /// Header form to write. `Short` with a payload of 0x3f bytes
    /// or more is promoted to `Long` (unrepresentable short); the Java
    /// `isLongHeader` codes ([`JAVA_ALWAYS_LONG_TAGS`]) are always long.
    pub form: HeaderForm,
    /// Verbatim payload bytes.
    pub payload: Cow<'a, [u8]>,
}

impl<'a> TagOut<'a> {
    /// Borrowed passthrough tag.
    #[must_use]
    pub fn borrowed(code: u16, form: HeaderForm, payload: &'a [u8]) -> Self {
        Self {
            code,
            form,
            payload: Cow::Borrowed(payload),
        }
    }

    /// Owned rebuilt tag.
    #[must_use]
    pub fn owned(code: u16, form: HeaderForm, payload: Vec<u8>) -> Self {
        Self {
            code,
            form,
            payload: Cow::Owned(payload),
        }
    }
}

/// Assemble a complete SWF from `header` and raw `tags`: each
/// tag's header form is written as given (subject to the short→long
/// promotion and the Java `isLongHeader` rule documented on [`TagOut`]),
/// the `End` terminator is
/// appended, and the `swf` crate writes the header line and
/// compresses per `header.compression`. Payloads are emitted
/// verbatim.
pub fn assemble(header: &Header, tags: &[TagOut<'_>]) -> Result<Vec<u8>, Error> {
    let mut stream: Vec<u8> = Vec::new();
    for tag in tags {
        if tag.code > 0x3ff {
            return Err(message(format!(
                "tag code {} exceeds the 10-bit field",
                tag.code
            )));
        }
        let len = u32::try_from(tag.payload.len())
            .map_err(|_| message("tag payload exceeds u32 length"))?;
        // Java `TagEncoder.encodeTagHeader`: long when `isLongHeader(tag)`
        // or length >= 63 (`TagEncoder.java:270,317-328`).
        let forced_long = JAVA_ALWAYS_LONG_TAGS.contains(&tag.code);
        if forced_long || tag.form.is_long() || tag.payload.len() >= 0x3f {
            let word = (tag.code << 6) | 0x3f;
            stream.extend_from_slice(&word.to_le_bytes());
            stream.extend_from_slice(&len.to_le_bytes());
        } else {
            let short = u16::try_from(tag.payload.len())
                .map_err(|_| message("tag payload exceeds u16 length"))?;
            let word = (tag.code << 6) | short;
            stream.extend_from_slice(&word.to_le_bytes());
        }
        stream.extend_from_slice(&tag.payload);
    }
    stream.extend_from_slice(&TAG_END.to_le_bytes());
    let mut plain_header = header.clone();
    plain_header.compression = Compression::None;
    let mut plain = Vec::new();
    swf::write::write_swf_raw_tags(&plain_header, &stream, &mut plain)?;
    let debug = tags.iter().any(|tag| tag.code == TAG_DEBUG_ID);
    let mut out = Vec::new();
    crate::write::compress_swf_java(header, debug, &plain, &mut out)?;
    Ok(out)
}

/// Convenience form of [`assemble`] forcing CWS/zlib output (the
/// container normalization downstream patchers historically apply;
/// tags themselves stay verbatim).
pub fn assemble_zlib(header: &Header, tags: &[TagOut<'_>]) -> Result<Vec<u8>, Error> {
    let mut header = header.clone();
    header.compression = Compression::Zlib;
    assemble(&header, tags)
}
