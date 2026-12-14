//! SWF masked-payload helpers: `<dc:date>` masking plus volatile
//! windows, and length-preserving zeroing of the Java-dictated
//! `_embed_css_` mangled-name hash segment (see
//! [`mask_embed_css_hash_digits`]).

/// Replace the SDK-emitted `<dc:date>...</dc:date>` element with a fixed
/// `<dc:date/>` marker so downstream volatile-window offsets stay stable
/// even when the date text width changes (e.g. `Dec 1` vs `Dec 10`).
/// Then zero every `[off, off+len)` window from the spec.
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
    out = masked;
    // Zero volatile windows (clamped; out-of-range = mismatch later).
    for (off, len) in volatile_windows {
        for k in *off..(*off + *len).min(out.len()) {
            out[k] = 0;
        }
    }
    out
}

/// Zero (length-preserving) the trailing `_<digits{6,}>` segment of
/// every `_embed_css_` carrier name in a decompressed SWF payload.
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
    const MARKER: &[u8] = b"_embed_css_";
    let is_token = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'$';
    let mut out = payload.to_vec();
    let mut i = 0;
    while i + MARKER.len() <= out.len() {
        if out[i..].starts_with(MARKER) {
            let mut end = i + MARKER.len();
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
