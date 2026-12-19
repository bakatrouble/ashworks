//! Source-text decoding (`InputBuffer.createBuffer` mirror);
//! split from `source` for the layout cap.

/// Decode raw source bytes the way ASC's `InputBuffer.createBuffer`
/// does (`macromedia.asc.parser.InputBuffer`): a UTF-16 BOM selects
/// UTF-16 decoding, everything else is UTF-8. Undecodable bytes become
/// `U+FFFD` (lossy). The UTF-16 branch skips the two-byte BOM and
/// decodes by the mark (`FF FE` = LE, `FE FF` = BE), one odd trailing
/// byte becoming `U+FFFD` — deliberately fixing the measured reference
/// bug (skip three, always BE: UTF-16LE `hello` -> `ello` + replacement).
#[must_use]
pub fn decode_source_text(bytes: &[u8]) -> String {
    let little_endian = match bytes.get(..2) {
        Some([0xFF, 0xFE]) => Some(true),
        Some([0xFE, 0xFF]) => Some(false),
        _ => None,
    };
    if let Some(le) = little_endian {
        let rest = bytes.get(2..).unwrap_or_default();
        let (chunks, tail) = rest.as_chunks::<2>();
        let mut units: Vec<u16> = chunks
            .iter()
            .map(|chunk| {
                if le {
                    u16::from_le_bytes([chunk[0], chunk[1]])
                } else {
                    u16::from_be_bytes([chunk[0], chunk[1]])
                }
            })
            .collect();
        if !tail.is_empty() {
            units.push(0xFFFD);
        }
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}
