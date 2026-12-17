//! SWF masked-payload helpers: `<dc:date>` masking, `rdf:Alt` li-order
//! canonicalization, volatile windows, and length-preserving zeroing
//! of the Java-dictated `_embed_css_` mangled-name hash segment (see
//! [`mask_embed_css_hash_digits`]).

/// Replace the SDK-emitted `<dc:date>...</dc:date>` element with a fixed
/// `<dc:date/>` marker so downstream volatile-window offsets stay stable
/// even when the date text width changes (e.g. `Dec 1` vs `Dec 10`).
/// Then canonicalize `<rdf:Alt>` children order (RDF-ALT-ORDER), then
/// zero every `[off, off+len)` window from the spec.
#[must_use]
pub fn mask_swf(payload: &[u8], volatile_windows: &[(usize, usize)]) -> Vec<u8> {
    let mut out = payload.to_vec();
    // Mask <dc:date>...</dc:date> -> <dc:date/> (length changes: rebuild).
    let open = b"<dc:date>";
    let close = b"</dc:date>";
    let mut masked = Vec::with_capacity(out.len());
    let mut i = 0;
    while i < out.len() {
        if out[i..].starts_with(open)
            && let Some(rel) = find_subslice(&out[i + open.len()..], close)
        {
            masked.extend_from_slice(b"<dc:date/>");
            i += open.len() + rel + close.len();
            continue;
        }
        masked.push(out[i]);
        i += 1;
    }
    out = mask_rdf_alt_li_order(masked);
    // Zero volatile windows (clamped; out-of-range = mismatch later).
    for (off, len) in volatile_windows {
        for k in *off..(*off + *len).min(out.len()) {
            out[k] = 0;
        }
    }
    out
}

/// Sort `<rdf:li ...>...</rdf:li>` children inside each
/// `<rdf:Alt>...</rdf:Alt>` block (length-preserving byte reorder).
///
/// Java's `MetadataConfiguration.toString()` iterates `HashMap`
/// entry sets for `localizedTitles`/`localizedDescriptions`
/// (`MetadataConfiguration.java:72-77`, `:88-94`; the maps are
/// `HashMap<String,String>`), so `rdf:li` emission order is not
/// deterministic across JVM runs/machines. XMP/RDF `Alt` is a
/// language-alternative container selected by `xml:lang`, not by
/// position, so ordering is not semantically meaningful. Canonical
/// sort makes the comparison order-independent without touching
/// element content or any non-`rdf:Alt` bytes.
fn mask_rdf_alt_li_order(mut buf: Vec<u8>) -> Vec<u8> {
    const ALT_OPEN: &[u8] = b"<rdf:Alt>";
    const ALT_CLOSE: &[u8] = b"</rdf:Alt>";
    const LI_OPEN: &[u8] = b"<rdf:li ";
    const LI_CLOSE: &[u8] = b"</rdf:li>";
    let mut search = 0usize;
    while search < buf.len() {
        let Some(rel_open) = find_subslice(&buf[search..], ALT_OPEN) else {
            break;
        };
        let alt_start = search + rel_open + ALT_OPEN.len();
        let Some(rel_close) = find_subslice(&buf[alt_start..], ALT_CLOSE) else {
            break;
        };
        let alt_end = alt_start + rel_close;
        // Collect <rdf:li ...</rdf:li> children in this block.
        let mut items: Vec<Vec<u8>> = Vec::new();
        let mut j = alt_start;
        let mut malformed = false;
        while j < alt_end {
            if !buf[j..alt_end].starts_with(LI_OPEN) {
                malformed = true;
                break;
            }
            let Some(li_rel) = find_subslice(&buf[j..alt_end], LI_CLOSE) else {
                malformed = true;
                break;
            };
            let li_end = j + li_rel + LI_CLOSE.len();
            items.push(buf[j..li_end].to_vec());
            j = li_end;
        }
        if !malformed && j == alt_end && items.len() > 1 {
            items.sort();
            let mut out: Vec<u8> = Vec::with_capacity(buf.len());
            out.extend_from_slice(&buf[..alt_start]);
            for item in &items {
                out.extend_from_slice(item);
            }
            out.extend_from_slice(&buf[alt_end..]);
            buf = out;
        }
        search = alt_end + ALT_CLOSE.len();
    }
    buf
}

/// Zero (length-preserving) the trailing `_<digits{6,}>` segment of
/// every `AtEmbed` carrier name (`_embed_css_…`, `_embed_mxml_…`) in a
/// decompressed SWF payload.
///
/// The segment is the `Math.abs(hash)` suffix
/// `AtEmbed.createMangledName` appends (`AtEmbed.java:395`) over
/// `attrs.hashCode()` xor the resolved file `hashCode()`
/// (`AtEmbed.java:358`, `AtEmbed.java:369`) — absolute resolved
/// paths, bless-machine-specific by construction (the textual twin
/// is `EMBED-MANGLED-HASH` in [`crate::normalize::ALLOWED_DIFFS`]).
/// Digit bytes become `0`, so payload length and every offset stay
/// put; only same-width segments compare equal afterwards, and a
/// digit-count difference remains a hard mismatch here. Applied to
/// both sides of the reference compare, never to the stored
/// masked-payload hash basis ([`mask_swf`] is unchanged).
#[must_use]
pub fn mask_embed_css_hash_digits(payload: &[u8]) -> Vec<u8> {
    const MARKERS: &[&[u8]] = &[b"_embed_css_", b"_embed_mxml_"];
    let is_token = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'$';
    let mut out = payload.to_vec();
    let mut i = 0;
    while i < out.len() {
        let matched = MARKERS.iter().find(|m| out[i..].starts_with(m));
        if let Some(marker) = matched {
            let mut end = i + marker.len();
            while end < out.len() && is_token(&out[end]) {
                end += 1;
            }
            if let Some(underscore) = out[i..end].iter().rposition(|b| *b == b'_') {
                let digits_start = i + underscore + 1;
                let digits = &out[digits_start..end];
                if digits.len() >= 6 && digits.iter().all(u8::is_ascii_digit) {
                    out[digits_start..end].fill(b'0');
                }
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Tag-stream payloads of a decompressed SWF body, in order.
#[must_use]
pub fn tag_payloads(body: &[u8]) -> Option<Vec<(u16, Vec<u8>)>> {
    if body.is_empty() {
        return None;
    }
    let nbits = usize::from(body[0] >> 3);
    let mut pos = (5 + 4 * nbits).div_ceil(8) + 4;
    let mut out = Vec::new();
    while pos + 2 <= body.len() {
        let hdr = u16::from_le_bytes([body[pos], body[pos + 1]]);
        pos += 2;
        let code = hdr >> 6;
        let mut len = usize::from(hdr & 0x3f);
        if len == 0x3f {
            if pos + 4 > body.len() {
                return None;
            }
            len = u32::from_le_bytes([body[pos], body[pos + 1], body[pos + 2], body[pos + 3]])
                as usize;
            pos += 4;
        }
        out.push((code, body.get(pos..pos + len)?.to_vec()));
        pos += len;
        if code == 0 {
            break;
        }
    }
    Some(out)
}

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

/// Masked decompressed-content digest of one SWF (`SWC-MASKED-BODY`):
/// SHA-256 over, per tag in order, `u16le code || u32le len ||
/// normalized payload`, where normalization is tag-aware and narrow:
/// DoABC (82) → its canonical ABC hash (pool-order-insensitive and
/// debug-path masked, `ABC-DEBUG-PATH`); ProductInfo (41) → last 8
/// bytes (compilation-date `u64`, fork `read_product_info` layout:
/// u32,u32,u8,u8,u64,u64) zeroed; EnableDebugger2 (64) → first 2 bytes
/// (reserved `u16`, `TagEncoder.java:1950`; non-behavioral, any value
/// accepted, zeroed here) zeroed; every other payload gets the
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

/// All `(code, payload)` pairs of a (possibly zlib-compressed) SWF
/// in raw stream order.
#[must_use]
pub fn swf_tag_payloads(swf: &[u8]) -> Option<Vec<(u16, Vec<u8>)>> {
    let body: Vec<u8> = if swf.starts_with(b"FWS") {
        swf.get(8..)?.to_vec()
    } else if swf.starts_with(b"CWS") {
        crate::inflate::swf_uncompressed(swf)?
    } else {
        return None;
    };
    tag_payloads(&body)
}

/// `METADATA-DATE-SIZE` guard for the fabricated tag-size compare:
/// a live `Metadata` (tag 77) payload whose RDF/XML holds exactly
/// one `<dc:date>` in MEDIUM-US form (`Jan 1, 1970` / `Dec 17, 2026`)
/// excuses a stored blessed size equal to the live size with the
/// date text re-rendered at the other MEDIUM width (11 or 12
/// chars). The reference stamps the bless-day wall clock
/// (`MetadataConfiguration.java:121` `DateFormat.getDateInstance()
/// .format(new Date())`, emitted at `:124`); the port stamps the
/// reproducible epoch (`flex_linker::movie::metadata_xml` /
/// `current_metadata_date`, FLEX-8), whose day width need not match
/// the bless day's. Fingerprints store no blessed Metadata bytes,
/// so — like `SVG-SHAPE-SCALE` — acceptance is live-structure plus
/// stored-size arithmetic only; any other delta, a non-MEDIUM date,
/// or a payload without exactly one date stays byte-exact.
#[must_use]
pub fn metadata_date_size_excused(payload: &[u8], want_size: u64, got_size: u64) -> bool {
    if u64::try_from(payload.len()).ok() != Some(got_size) {
        return false;
    }
    let text_bytes = payload.strip_suffix(&[0]).unwrap_or(payload);
    let Ok(text) = std::str::from_utf8(text_bytes) else {
        return false;
    };
    if !text.starts_with("<rdf:RDF") || !text.ends_with("</rdf:RDF>") {
        return false;
    }
    if text.matches("<dc:date>").count() != 1 || text.matches("</dc:date>").count() != 1 {
        return false;
    }
    let Some(start) = text.find("<dc:date>") else {
        return false;
    };
    let date_start = start + "<dc:date>".len();
    let Some(rel) = text[date_start..].find("</dc:date>") else {
        return false;
    };
    let date = &text[date_start..date_start + rel];
    if !is_medium_us_date(date) {
        return false;
    }
    let alt_len = i128::try_from(date.len())
        .ok()
        .map(|live_len| live_len + i128::from(want_size) - i128::from(got_size));
    [11, 12].contains(&alt_len.unwrap_or(-1))
}

/// MEDIUM-US date shape (`Dec 17, 2026`): 3-letter month, space,
/// 1-2 digit day without a leading zero, `, `, 4-digit year.
fn is_medium_us_date(date: &str) -> bool {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let Some(rest) = MONTHS
        .iter()
        .find_map(|m| date.strip_prefix(m).and_then(|r| r.strip_prefix(' ')))
    else {
        return false;
    };
    let Some((day, year)) = rest.split_once(", ") else {
        return false;
    };
    let day_ok = (1..=2).contains(&day.len())
        && day.bytes().all(|b| b.is_ascii_digit())
        && !day.starts_with('0');
    let year_ok = year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit());
    day_ok && year_ok
}

/// Payload of tag `index` in a (possibly zlib-compressed) SWF,
/// matching the fabricated runner's tag indexing.
#[must_use]
pub fn swf_tag_payload_at(swf: &[u8], index: usize) -> Option<Vec<u8>> {
    swf_tag_payloads(swf)?
        .into_iter()
        .nth(index)
        .map(|(_, p)| p)
}
