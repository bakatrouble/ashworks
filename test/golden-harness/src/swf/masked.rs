//! Masked SWF payloads + digest (`SWC-MASKED-BODY`): per-tag
//! volatile masking and the canonical masked-content SHA-256.

use super::mask_swf;

/// Masked per-tag payloads of a decompressed SWF body: split on the
/// RAW body first (whole-body `mask_swf` replacement would shift every
/// later offset), then apply the `<dc:date>` mask per payload, zero
/// the volatile windows (absolute offsets in the masked body) that
/// fall inside each tag, and zero the non-behavioral EnableDebugger2
/// (64) reserved `u16` (`TagEncoder.java:1950` writes a fixed constant;
/// the field has no interoperability effect, so any value is accepted).
/// Returns `(code, masked payload)` in tag order.
#[must_use]
pub fn masked_tag_payloads(body: &[u8], windows: &[(usize, usize)]) -> Option<Vec<(u16, Vec<u8>)>> {
    if body.is_empty() {
        return None;
    }
    let nbits = usize::from(body[0] >> 3);
    let mut pos = (5 + 4 * nbits).div_ceil(8) + 4;
    let mut masked_pos = pos;
    let mut out = Vec::new();
    while pos + 2 <= body.len() {
        let hdr = u16::from_le_bytes([body[pos], body[pos + 1]]);
        pos += 2;
        let code = hdr >> 6;
        let mut len = usize::from(hdr & 0x3f);
        let mut hdr_len = 2usize;
        if len == 0x3f {
            if pos + 4 > body.len() {
                return None;
            }
            len = u32::from_le_bytes([body[pos], body[pos + 1], body[pos + 2], body[pos + 3]])
                as usize;
            pos += 4;
            hdr_len = 6;
        }
        let raw = body.get(pos..pos + len)?;
        let mut masked = mask_swf(raw, &[]);
        let start = masked_pos + hdr_len;
        for &(off, wlen) in windows {
            let lo = off.max(start);
            let hi = (off + wlen).min(start + masked.len());
            if lo < hi {
                masked[lo - start..hi - start].fill(0);
            }
        }
        if code == 64 && masked.len() >= 2 {
            masked[..2].fill(0);
        }
        masked_pos = start + masked.len();
        out.push((code, masked));
        pos += len;
        if code == 0 {
            break;
        }
    }
    Some(out)
}

/// Sort `SymbolClass` (76) payload entries
/// (`character id u16le || name cstr`) lexicographically; entry
/// order is not observable (ids bind by name) while the entry
/// multiset stays exact. Malformed payloads pass through unchanged.
fn sort_symbol_class_entries(payload: &[u8]) -> Vec<u8> {
    let mut entries: Vec<&[u8]> = Vec::new();
    let mut pos = 0usize;
    while pos < payload.len() {
        if pos + 2 > payload.len() {
            return payload.to_vec();
        }
        let Some(nul) = payload[pos + 2..].iter().position(|&b| b == 0) else {
            return payload.to_vec();
        };
        let end = pos + 2 + nul + 1;
        entries.push(&payload[pos..end]);
        pos = end;
    }
    entries.sort_unstable();
    entries.concat()
}

/// Masked decompressed-content digest of one SWF (`SWC-MASKED-BODY`):
/// SHA-256 over, per tag in order, `u16le code || u32le len ||
/// normalized payload`, where normalization is tag-aware and narrow:
/// DoABC (82) → its canonical ABC hash (pool-order-insensitive and
/// debug-path masked, `ABC-DEBUG-PATH`); ProductInfo (41) → last 8
/// bytes (compilation-date `u64`, fork `read_product_info` layout:
/// u32,u32,u8,u8,u64,u64) zeroed; EnableDebugger2 (64) → first 2 bytes
/// (reserved `u16`, `TagEncoder.java:1950`; non-behavioral, any value
/// accepted, zeroed here) zeroed; SymbolClass (76) → entries sorted
/// (entry order is not observable, §5.2); every other payload gets the
/// `<dc:date>` mask only. Consecutive DoABC entries within one frame
/// segment (a maximal run not separated by a non-DoABC tag, in
/// particular `ShowFrame`) are sorted by canonical hash before
/// hashing: SWC library script order inside a frame is producer
/// declaration order, not observable (scripts bind by name), while a
/// DoABC moved across a `ShowFrame` boundary stays divergent. `None`
/// when the SWF does not decompress/parse or a DoABC fails the
/// canonical parse. The Python bless recorder in
/// `tests/fabricated/link-swc/gen/common.py` mirrors this byte-for-byte.
#[must_use]
pub fn masked_swf_digest(swf: &[u8]) -> Option<String> {
    fn emit(buf: &mut Vec<u8>, code: u16, norm: &[u8]) -> Option<()> {
        buf.extend(code.to_le_bytes());
        buf.extend(u32::try_from(norm.len()).ok()?.to_le_bytes());
        buf.extend(norm);
        Some(())
    }
    let body: Vec<u8> = if swf.starts_with(b"FWS") {
        swf.get(8..)?.to_vec()
    } else if swf.starts_with(b"CWS") {
        crate::inflate::swf_uncompressed(swf)?
    } else {
        return None;
    };
    let tags = masked_tag_payloads(&body, &[])?;
    let mut buf = Vec::new();
    let mut pending: Vec<Vec<u8>> = Vec::new();
    for (code, masked) in &tags {
        if *code == 82 {
            pending.push(crate::abc_canon::doabc_sha256(masked).ok()?.into_bytes());
            continue;
        }
        pending.sort();
        for norm in pending.drain(..) {
            emit(&mut buf, 82, &norm)?;
        }
        let norm: Vec<u8> = match code {
            41 => {
                let mut payload = masked.clone();
                if payload.len() >= 8 {
                    let at = payload.len() - 8;
                    payload[at..].fill(0);
                }
                payload
            }
            64 => {
                let mut payload = masked.clone();
                if payload.len() >= 2 {
                    payload[..2].fill(0);
                }
                payload
            }
            76 => sort_symbol_class_entries(masked),
            _ => masked.clone(),
        };
        emit(&mut buf, *code, &norm)?;
    }
    pending.sort();
    for norm in pending {
        emit(&mut buf, 82, &norm)?;
    }
    Some(crate::sha256::sha256_hex(&buf))
}
