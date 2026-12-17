// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (start) of
//! `com.jpexs.decompiler.flash.SWF`: header-byte
//! generation and SWF decompression. The container
//! model (tags, saving, exports) lands in later
//! slices.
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

use std::io::Read;
use std::rc::Rc;

use crate::flash::app_resources;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_header::{SwfHeader, decode_header};
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_open_exception::SwfOpenException;
use crate::flash::tags::tag_stub::{TagStub, read_tag_stub};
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
