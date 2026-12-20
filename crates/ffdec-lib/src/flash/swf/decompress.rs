// SPDX-License-Identifier: LGPL-3.0-or-later
//! `SWF.getHeaderBytes` + `SWF.decompress`
//! (see `super` module doc for the split).
//!
//! Documented deviations: LZMA1 decoding uses
//! the `lzma-rust2` crate (behavioral decode;
//! Java uses the 7-Zip LZMA decoder jar, whose
//! file-by-file port is deferred); the old-GFX
//! re-read hack is not ported. The ZLib path
//! keeps Java's partial-output-on-error
//! semantics (see `inflate_limited`); the LZMA
//! path is bounded the same way (see
//! `decode_lzma_stream`); Harman decryption
//! failures still return `Err`, matching
//! Java's throws there.

use std::io::Read;

use crate::flash::app_resources;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_header::{SwfHeader, decode_header};
use crate::flash::swf_open_exception::SwfOpenException;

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

/// Decodes a raw LZMA1 stream (Java
/// `decodeLZMAStream`, SWF.java:3091-3099):
/// properties byte packs lc/lp/pb (`val % 9`,
/// `val / 9 % 5`, `val / 45`), followed by the LE
/// u32 dictionary size, then `Decoder.Code(is,
/// os, fileSize - 8)`.
///
/// The Java decoder loop runs while the output
/// position is below `outSize` (`Decoder.java:213`
/// in the 7-Zip LZMA jar) and returns success on
/// the end marker (`rep0 == -1` break,
/// `Decoder.java:286-310`) as well as on reaching
/// `outSize`; it never requires the stream to
/// terminate within the declared size. Some SWF
/// writers encode trailing bytes past the
/// declared `fileSize - 8` and/or an end marker
/// after them, so a known-size reader that
/// demands stream termination at the declared
/// size rejects valid streams Java accepts. Hence
/// the bounded loop below: an unknown-size reader
/// (end marker allowed), 4096-byte reads (the
/// `Helper.copyStream` chunk size, SWF.java:3189
/// for the CWS branch) stopping at `limit` bytes
/// out or at the reader's clean end; a decode
/// error before either still fails (Java returns
/// false on an invalid distance,
/// `Decoder.java:297-301`), as does a truncated
/// stream that ends neither way. Output is
/// truncated at the declared payload size, as in
/// `inflate_limited`.
fn decode_lzma_stream(
    input: &[u8],
    properties: [u8; 5],
    limit: u64,
) -> Result<Vec<u8>, SwfOpenException> {
    let val = u32::from(properties[0]);
    let lc = val % 9;
    let remainder = val / 9;
    let lp = remainder % 5;
    let pb = remainder / 5;
    let dict_size =
        u32::from_le_bytes([properties[1], properties[2], properties[3], properties[4]]);
    let mut reader = lzma_rust2::LzmaReader::new(input, u64::MAX, lc, lp, pb, dict_size, None)
        .map_err(|_| SwfOpenException::new("LZMA:Incorrect stream properties"))?;
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let mut out: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    while out.len() < limit {
        let want = buf.len().min(limit - out.len());
        match reader.read(&mut buf[..want]) {
            Ok(0) => break,
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(_) => {
                return Err(SwfOpenException::new("LZMA:Error in data stream"));
            }
        }
    }
    Ok(out)
}

/// ZWS payload layout (Java `case 'Z'`): UI32
/// compressed-size field (read and discarded),
/// 5 property bytes, then the LZMA1 stream.
/// Returns the decoded bytes and the properties.
fn decode_zws_payload(
    input: &[u8],
    uncomp_size: u64,
) -> Result<(Vec<u8>, [u8; 5]), SwfOpenException> {
    if input.len() < 9 {
        return Err(SwfOpenException::new("LZMA:input .lzma file is too short"));
    }
    let properties: [u8; 5] = input[4..9].try_into().unwrap_or_default();
    let decoded = decode_lzma_stream(&input[9..], properties, uncomp_size)?;
    Ok((decoded, properties))
}

/// ZLib-inflates `payload`, truncating to `limit`
/// bytes (Java `copyStream(inflater, os, limit)`,
/// SWF.java:3189 for CWS; the Harman branch
/// re-enters the same switch with the decrypted
/// bytes). Java's `Helper.copyStream` reads in
/// 4096-byte chunks and swallows `IOException`
/// (Helper.java:896-916: loop bounded by
/// `maxLength`, `catch (IOException ex) { //
/// ignore }`), so a truncated stream, a corrupt
/// tail, or an Adler/trailer error never fails
/// decompression: reading stops and the bytes
/// from successful reads are kept (the failing
/// read's chunk is discarded, as upstream). The
/// loop also stops once `limit` bytes are out,
/// never reading the trailer or any corruption
/// beyond the declared `fileSize - 8`.
fn inflate_limited(payload: &[u8], limit: usize) -> Vec<u8> {
    let mut decoder = flate2::read::ZlibDecoder::new(payload);
    let mut inflated: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    while inflated.len() < limit {
        let want = buf.len().min(limit - inflated.len());
        match decoder.read(&mut buf[..want]) {
            Ok(0) | Err(_) => break,
            Ok(n) => inflated.extend_from_slice(&buf[..n]),
        }
    }
    inflated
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
            let inflated = inflate_limited(payload, payload_limit);
            out.extend_from_slice(&inflated);
            header.compression = SwfCompression::Zlib;
        }
        b'c' | b'z' | b'f' => {
            // Harman-encrypted (Java first switch): decrypt, then
            // dispatch on the uppercased signature byte.
            header.encrypted = true;
            let mut hdr: [u8; 8] = data[..8].try_into().unwrap_or_default();
            let decrypted =
                crate::flash::harman::harman_swf_encrypt::decrypt_payload(&mut hdr, payload)
                    .ok_or_else(|| {
                        SwfOpenException::new(&app_resources::translate(
                            "error.swf.decryptionProblem",
                        ))
                    })?;
            match hdr[0] {
                b'C' => {
                    let inflated = inflate_limited(&decrypted, payload_limit);
                    out.extend_from_slice(&inflated);
                    header.compression = SwfCompression::Zlib;
                }
                b'Z' => {
                    let uncomp_size = u64::try_from(payload_limit).unwrap_or(u64::MAX);
                    let (decoded, properties) = decode_zws_payload(&decrypted, uncomp_size)?;
                    out.extend_from_slice(&decoded);
                    header.compression = SwfCompression::Lzma;
                    header.lzma_properties = Some(properties.to_vec());
                }
                _ => {
                    if !allow_uncompressed {
                        return Err(SwfOpenException::new("SWF is not compressed"));
                    }
                    let take = payload_limit.min(decrypted.len());
                    out.extend_from_slice(&decrypted[..take]);
                }
            }
        }
        b'Z' => {
            // ZWS: UI32 size + 5 property bytes + LZMA1 stream.
            let uncomp_size = u64::try_from(payload_limit).unwrap_or(u64::MAX);
            let (decoded, properties) = decode_zws_payload(payload, uncomp_size)?;
            out.extend_from_slice(&decoded);
            header.compression = SwfCompression::Lzma;
            header.lzma_properties = Some(properties.to_vec());
        }
        b'A' => {
            // ABC: 5 property bytes + UI64 uncompressed length
            // (read and discarded upstream) + LZMA1 stream.
            if payload.len() < 13 {
                return Err(SwfOpenException::new("LZMA:Incorrect stream properties"));
            }
            let properties: [u8; 5] = payload[..5].try_into().unwrap_or_default();
            let uncomp_size = u64::try_from(payload_limit).unwrap_or(u64::MAX);
            let decoded = decode_lzma_stream(&payload[13..], properties, uncomp_size)?;
            out.extend_from_slice(&decoded);
            header.compression = SwfCompression::LzmaAbc;
            header.lzma_properties = Some(properties.to_vec());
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
