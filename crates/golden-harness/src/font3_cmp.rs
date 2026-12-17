//! DefineFont3 `DEFINEFONT3-ENCODING` guard: a live DefineFont3
//! (tag 75) payload re-encoded at Java widths must land exactly
//! on the stored blessed length. The three spelling differences
//! against the stock writer are: the font name carries a NUL
//! terminator inside its length byte (`SwfEncoder.java:278-288`
//! `writeLengthString` writes `b.length + 1`), glyph shape
//! headers use `minBits(1, 0) = 2` fill bits (`TagEncoder.java:846-850`
//! with caller counts `(1, 0)` at `:1196`; `SwfEncoder.minBits`
//! loop at `SwfEncoder.java:331-345`), and layout bounds RECTs
//! floor their field width at 1 bit (`Rect.nbits() =
//! minBits(maxCoord, 1)`, `Rect.java:66-70`). Edge/move widths are
//! likewise recomputed Java-style (`minBits(maxAbsDelta, 1)`,
//! floored at 2 for edges). See `normalize::ALLOWED_DIFFS` for the
//! rule statement.

use crate::shape_cmp::Bits;

/// Java `SwfEncoder.minBits(number, floor)` loop verbatim
/// (`SwfEncoder.java:331-345`): starting from `val = 1`, each pass
/// folds the next bit into `val` and increments `bits` while
/// `val <= number`. The signed-width callers pass absolute values,
/// so the returned width covers the sign bit for every magnitude
/// except the `2^k - 1` boundaries, which the loop rounds up.
fn java_min_bits(max_abs: u64, floor: u32) -> usize {
    let mut val: u64 = 1;
    let mut bits = floor;
    let mut x: u64 = 1;
    while val <= max_abs && bits <= 64 {
        val |= x;
        bits += 1;
        x <<= 1;
    }
    bits as usize
}

fn read_u16(payload: &[u8], pos: usize) -> Option<u16> {
    let b = payload.get(pos..pos + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_entry(payload: &[u8], pos: usize, wide: bool) -> Option<usize> {
    if wide {
        let b = payload.get(pos..pos + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    } else {
        Some(usize::from(read_u16(payload, pos)?))
    }
}

/// Java-form byte length of one glyph shape in `payload[start..end]`
/// (header byte plus records). Decodes live records with the live
/// fill/line widths, rejects styles redefinition (outside the
/// DefineFont class: glyph shapes carry no style lists, so Java
/// keeps the header widths for every record), fill indices that
/// do not fit Java's 2 bits, and nonzero line indices (Java
/// writes them in 0 bits). The live span must be consumed exactly.
fn edge_java_bits(bits: &mut Bits<'_>, straight: u32, nbits: usize) -> Option<usize> {
    if straight == 1 {
        let kind = bits.ubits(2)?;
        let (deltas, slots): ([i64; 2], usize) = match kind {
            0 => ([bits.sbits(nbits)?, 0], 1),
            1 => ([0, bits.sbits(nbits)?], 1),
            3 => ([bits.sbits(nbits)?, bits.sbits(nbits)?], 2),
            _ => return None,
        };
        let max_abs = deltas[0].unsigned_abs().max(deltas[1].unsigned_abs());
        let edge_wide = java_min_bits(max_abs, 1).max(2);
        Some(1 + 1 + 4 + 2 + slots * edge_wide)
    } else {
        let mut max_abs = 0u64;
        for _ in 0..4 {
            max_abs = max_abs.max(bits.sbits(nbits)?.unsigned_abs());
        }
        let edge_wide = java_min_bits(max_abs, 1).max(2);
        Some(1 + 1 + 4 + 4 * edge_wide)
    }
}

fn style_change_java_bits(
    bits: &mut Bits<'_>,
    flags: u32,
    fill_bits: usize,
    line_bits: usize,
) -> Option<usize> {
    if flags & 0b10000 != 0 {
        return None;
    }
    let mut total = 6usize;
    if flags & 0b00001 != 0 {
        let move_bits = bits.ubits(5)? as usize;
        let dx = bits.sbits(move_bits)?;
        let dy = bits.sbits(move_bits)?;
        let java_move = java_min_bits(dx.unsigned_abs().max(dy.unsigned_abs()), 1);
        total += 5 + 2 * java_move;
    }
    if flags & 0b00010 != 0 {
        if bits.ubits(fill_bits)? > 3 {
            return None;
        }
        total += 2;
    }
    if flags & 0b00100 != 0 {
        if bits.ubits(fill_bits)? > 3 {
            return None;
        }
        total += 2;
    }
    if flags & 0b01000 != 0 && bits.ubits(line_bits)? != 0 {
        return None;
    }
    Some(total)
}

fn glyph_java_len(payload: &[u8], start: usize, end: usize) -> Option<usize> {
    let header = *payload.get(start)?;
    let fill_bits = usize::from(header >> 4);
    let line_bits = usize::from(header & 0x0F);
    let mut bits = Bits::new(payload, start + 1);
    let mut total_bits: usize = 0;
    loop {
        if bits.bit()? == 1 {
            let straight = bits.bit()?;
            let nbits = bits.ubits(4)? as usize + 2;
            total_bits += edge_java_bits(&mut bits, straight, nbits)?;
        } else {
            let flags = bits.ubits(5)?;
            if flags == 0 {
                total_bits += 6;
                break;
            }
            total_bits += style_change_java_bits(&mut bits, flags, fill_bits, line_bits)?;
        }
    }
    let consumed = bits.pos - (start + 1) * 8;
    if start + 1 + consumed.div_ceil(8) != end {
        return None;
    }
    Some(1 + total_bits.div_ceil(8))
}

/// Font name (one trailing NUL stripped for the Java-form length)
/// and glyph count; `None` for a zero-glyph font or a name whose
/// NUL-terminated length would overflow the u8 length byte.
fn font_header(payload: &[u8]) -> Option<(usize, usize, usize)> {
    let mut pos = 4;
    let name_len = usize::from(*payload.get(pos)?);
    pos += 1;
    let name = payload.get(pos..pos + name_len)?;
    let stripped = name.len() - usize::from(name.last() == Some(&0));
    if stripped >= 255 {
        return None;
    }
    pos += name_len;
    let num_glyphs = usize::from(read_u16(payload, pos)?);
    pos += 2;
    if num_glyphs == 0 {
        return None;
    }
    Some((stripped, num_glyphs, pos))
}

/// Java-form length of a live DefineFont3 payload, or `None` when
/// the payload is outside the guard class (narrow codes — Java
/// forces wide codes for tag 75, `TagEncoder.java:1112-1114` —,
/// zero glyphs, styles-redefining records, or any structural
/// inconsistency). Decoded values (codes, metrics, advances,
/// shapes) are semantically preserved; only widths/NUL spellings
/// are re-rendered.
#[must_use]
pub fn live_define_font3_java_len(payload: &[u8]) -> Option<usize> {
    let flags = *payload.get(2)?;
    let wide_codes = flags & 0x04 != 0;
    let wide_offsets = flags & 0x08 != 0;
    let has_layout = flags & 0x80 != 0;
    if !wide_codes {
        return None;
    }
    let (stripped, num_glyphs, mut pos) = font_header(payload)?;
    let entry = if wide_offsets { 4 } else { 2 };
    let offsets_start = pos;
    let mut offsets = Vec::with_capacity(num_glyphs);
    for _ in 0..num_glyphs {
        offsets.push(read_entry(payload, pos, wide_offsets)?);
        pos += entry;
    }
    let code_table_rel = read_entry(payload, pos, wide_offsets)?;
    if offsets.first() != Some(&(entry * (num_glyphs + 1))) {
        return None;
    }
    let mut shapes_len = 0usize;
    for (i, &off) in offsets.iter().enumerate() {
        let end_rel = if i + 1 < num_glyphs {
            offsets[i + 1]
        } else {
            code_table_rel
        };
        if end_rel <= off {
            return None;
        }
        shapes_len += glyph_java_len(
            payload,
            offsets_start.checked_add(off)?,
            offsets_start.checked_add(end_rel)?,
        )?;
    }
    // Code table: wide codes (guard class), values not needed here.
    pos = offsets_start.checked_add(code_table_rel)?;
    pos = pos.checked_add(2 * num_glyphs)?;
    payload.get(pos..pos)?;
    let mut total =
        4 + (1 + stripped + 1) + 2 + entry * (num_glyphs + 1) + shapes_len + 2 * num_glyphs;
    if has_layout {
        let (layout_len, end) = layout_java_len(payload, pos, num_glyphs)?;
        total += layout_len;
        pos = end;
    }
    if pos != payload.len() {
        return None;
    }
    Some(total)
}

/// Java-form length of the layout tail (ascent/descent/leading,
/// advances, bounds RECTs, kernings) starting at `pos`, plus the
/// live end position. Metric values are read for span validation
/// only; widths are fixed SI16 except bounds, whose Java field
/// width floors at 1 bit per coordinate.
fn layout_java_len(payload: &[u8], mut pos: usize, num_glyphs: usize) -> Option<(usize, usize)> {
    payload.get(pos..pos + 6 + 2 * num_glyphs)?;
    pos += 6 + 2 * num_glyphs;
    let mut total = 6 + 2 * num_glyphs;
    for _ in 0..num_glyphs {
        let mut bits = Bits::new(payload, pos);
        let rect_bits = bits.ubits(5)? as usize;
        let mut max_abs = 0u64;
        for _ in 0..4 {
            max_abs = max_abs.max(bits.sbits(rect_bits)?.unsigned_abs());
        }
        let java_rect_bits = 5 + 4 * java_min_bits(max_abs, 1);
        total += java_rect_bits.div_ceil(8);
        pos = bits.pos.div_ceil(8);
    }
    let kern_count = usize::from(read_u16(payload, pos)?);
    pos += 2;
    total += 2 + 6 * kern_count;
    pos = pos.checked_add(6 * kern_count)?;
    Some((total, pos))
}

/// `DEFINEFONT3-ENCODING` fabricated excuse, multiset form: every
/// live tag-75 payload must decode in the guard class, and the
/// sorted Java-form lengths must equal the sorted blessed
/// DefineFont3 sizes from the fingerprint (compact-table name
/// `DefineFontInfo2` or descriptive `DefineFont3`). Multiset form
/// because the runner sorts Define runs, so a font's sorted index
/// need not match its raw tag index.
#[must_use]
pub fn define_font3_sizes_match(
    tags: &[(u16, Vec<u8>)],
    want_tags: &[(String, Option<u64>)],
) -> bool {
    let mut live: Vec<u64> = Vec::new();
    for (code, payload) in tags {
        if *code == 75 {
            let Some(len) = live_define_font3_java_len(payload) else {
                return false;
            };
            let Ok(len) = u64::try_from(len) else {
                return false;
            };
            live.push(len);
        }
    }
    let mut blessed: Vec<u64> = Vec::new();
    for (name, size) in want_tags {
        if name == "DefineFont3" || name == "DefineFontInfo2" {
            let Some(size) = size else {
                return false;
            };
            blessed.push(*size);
        }
    }
    if live.is_empty() || live.len() != blessed.len() {
        return false;
    }
    live.sort_unstable();
    blessed.sort_unstable();
    live == blessed
}
