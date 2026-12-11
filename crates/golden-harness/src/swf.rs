//! SWF masked-payload helper: `<dc:date>` masking plus blessed volatile
//! windows.

/// Replace the SDK-emitted `<dc:date>...</dc:date>` element with a fixed
/// `<dc:date/>` marker so downstream volatile-window offsets stay stable
/// even when the date text width changes (e.g. `Dec 1` vs `Dec 10`).
/// Then zero every `[off, off+len)` window from the blessed spec.
#[must_use]
pub fn mask_swf(payload: &[u8], volatile_windows: &[(usize, usize)]) -> Vec<u8> {
    let mut out = payload.to_vec();
    // Mask <dc:date>...</dc:date> -> <dc:date/> (length changes: rebuild).
    let open = b"<dc:date>";
    let close = b"</dc:date>";
    let mut masked = Vec::with_capacity(out.len());
    let mut i = 0;
    while i < out.len() {
        if out[i..].starts_with(open) {
            if let Some(rel) = find_subslice(&out[i + open.len()..], close) {
                masked.extend_from_slice(b"<dc:date/>");
                i += open.len() + rel + close.len();
                continue;
            }
        }
        masked.push(out[i]);
        i += 1;
    }
    out = masked;
    // Zero blessed volatile windows (clamped; out-of-range = mismatch later).
    for (off, len) in volatile_windows {
        for k in *off..(*off + *len).min(out.len()) {
            out[k] = 0;
        }
    }
    out
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}
