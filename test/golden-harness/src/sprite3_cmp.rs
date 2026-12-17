//! DefineSprite `SPRITE-PO3-ENCODING` guard: live PlaceObject3
//! sprites re-encoded at Java matrix widths (explicit scale,
//! `minBits` floors) must land exactly on the stored blessed
//! lengths. See [`crate::sprite_cmp`] for the PlaceObject2 guard
//! and `normalize::ALLOWED_DIFFS` for the rule statement.

use crate::shape_cmp::Bits;

/// PlaceObject3 flag bits in the mask class below (swf crate
/// `PlaceFlag`: HAS_CHARACTER | HAS_MATRIX | HAS_BLEND_MODE).
const PO3_ALLOWED_FLAGS: u16 = (1 << 1) | (1 << 2) | (1 << 9);

/// Java `SwfEncoder.minBits(number, 1)` width: the loop increments
/// `bits` ahead of its `val` (SwfEncoder.java:331-341), so the result
/// is 1 for 0 and `bitlen(number) + 1` otherwise (65536 → 18).
fn java_min_bits(max_abs: u64) -> usize {
    if max_abs == 0 {
        1
    } else {
        (64 - max_abs.leading_zeros() + 1) as usize
    }
}

/// Byte length of the Java-form MATRIX for decoded fbits values
/// `(a, b, c, d, tx, ty)`: Java always writes the scale fields
/// (`hasScale` set by `Matrix.setScale`, Matrix.java:127;
/// `TagEncoder.encodeMatrix`, TagEncoder.java:552-578), the rotate
/// fields iff the live record carries them, and the translate fields
/// at Java `minBits` widths (floored at 1 bit).
fn java_matrix_bytes(a: i64, b: i64, c: i64, d: i64, tx: i64, ty: i64, has_rotate: bool) -> usize {
    let sb = java_min_bits(a.unsigned_abs().max(d.unsigned_abs()));
    let mut bits = 1 + 5 + 2 * sb + 1;
    if has_rotate {
        bits += 5 + 2 * java_min_bits(b.unsigned_abs().max(c.unsigned_abs()));
    }
    bits += 5 + 2 * java_min_bits(tx.unsigned_abs().max(ty.unsigned_abs()));
    bits.div_ceil(8)
}

/// One decoded MATRIX record (fbits scale/skew, twips translate).
struct Matrix3 {
    a: i64,
    b: i64,
    c: i64,
    d: i64,
    tx: i64,
    ty: i64,
    has_rotate: bool,
    end: usize,
}

/// Decode one MATRIX record at byte `off`, absent scale as identity
/// and zero padding to the byte boundary required.
fn decode_matrix(payload: &[u8], off: usize) -> Option<Matrix3> {
    let mut bits = Bits::new(payload, off);
    let (mut a, mut d) = (65536i64, 65536i64);
    if bits.bit()? == 1 {
        let nb = bits.ubits(5)? as usize;
        a = bits.sbits(nb)?;
        d = bits.sbits(nb)?;
    }
    let has_rotate = bits.bit()? == 1;
    let (mut b, mut c) = (0i64, 0i64);
    if has_rotate {
        let nb = bits.ubits(5)? as usize;
        b = bits.sbits(nb)?;
        c = bits.sbits(nb)?;
    }
    let nt = bits.ubits(5)? as usize;
    let tx = bits.sbits(nt)?;
    let ty = bits.sbits(nt)?;
    let used = bits.pos.div_ceil(8);
    for i in bits.pos..used * 8 {
        if (payload[i / 8] >> (7 - (i % 8))) & 1 != 0 {
            return None;
        }
    }
    Some(Matrix3 {
        a,
        b,
        c,
        d,
        tx,
        ty,
        has_rotate,
        end: used,
    })
}

/// Decoded PlaceObject3 in the mask class: flags a subset of
/// character/matrix/blend-mode, blend byte (when present) one of the
/// two Normal spellings, matrix fully consumed with zero padding.
/// Absent scale decodes to identity `(65536, 65536)` — the swf crate
/// likewise defaults a missing scale to `Matrix::IDENTITY`
/// (read_matrix), so absent ≡ explicit identity by construction.
fn parse_place_object3(payload: &[u8]) -> Option<usize> {
    if payload.len() < 4 {
        return None;
    }
    let flags = u16::from_le_bytes([payload[0], payload[1]]);
    if flags & !PO3_ALLOWED_FLAGS != 0 {
        return None;
    }
    let mut off = 4usize;
    if flags & (1 << 1) != 0 {
        off += 2; // character id (value not needed for the length)
    }
    if flags & (1 << 2) != 0 {
        let m = decode_matrix(payload, off)?;
        let used = m.end;
        // Blend byte (if flagged) follows the live matrix.
        let mut end = used;
        if flags & (1 << 9) != 0 {
            match payload.get(end) {
                Some(0 | 1) => {}
                _ => return None,
            }
            end += 1;
        }
        if end != payload.len() {
            return None;
        }
        // Java-form body length: flags+depth+character as flagged,
        // Java matrix, one blend byte as flagged.
        let head = 4 + usize::from(flags & (1 << 1) != 0) * 2;
        return Some(
            head + java_matrix_bytes(m.a, m.b, m.c, m.d, m.tx, m.ty, m.has_rotate)
                + usize::from(flags & (1 << 9) != 0),
        );
    }
    if flags & (1 << 9) != 0 {
        match payload.get(off) {
            Some(0 | 1) => {}
            _ => return None,
        }
        off += 1;
    }
    (off == payload.len()).then_some(off)
}

/// Expected Java payload length of a live DefineSprite in the mask
/// class (`SPRITE-PO3-ENCODING`): every subtag is PlaceObject3 in
/// [`parse_place_object3`]'s class (or the trailing End), at least
/// one placement, and the sprite re-encoded with Java matrix widths
/// (explicit scale, `minBits` floors) yields this length. The
/// fabricated comparator stores only blessed sizes, so this is the
/// strongest available check: live structure in class plus exact
/// stored-size consistency under the Java encoding.
#[must_use]
pub fn live_define_sprite3_java_len(payload: &[u8]) -> Option<usize> {
    if payload.len() < 4 {
        return None;
    }
    let mut total = 4usize;
    let mut pos = 4usize;
    let mut placements = 0usize;
    loop {
        if pos + 2 > payload.len() {
            return None;
        }
        let hdr = u16::from_le_bytes([payload[pos], payload[pos + 1]]);
        pos += 2;
        let code = hdr >> 6;
        let mut len = usize::from(hdr & 0x3f);
        if len == 0x3f {
            if pos + 4 > payload.len() {
                return None;
            }
            len = u32::from_le_bytes([
                payload[pos],
                payload[pos + 1],
                payload[pos + 2],
                payload[pos + 3],
            ]) as usize;
            pos += 4;
        }
        let body = payload.get(pos..pos + len)?;
        if code == 0 {
            if pos + len != payload.len() {
                return None;
            }
            total += 2;
            break;
        }
        if code != 70 {
            return None;
        }
        let java_body = parse_place_object3(body)?;
        total += if java_body >= 63 { 6 } else { 2 };
        total += java_body;
        placements += 1;
        pos += len;
    }
    (placements > 0).then_some(total)
}

/// `SPRITE-PO3-ENCODING` fabricated excuse, multiset form: every
/// live DefineSprite is in the PlaceObject3 mask class and the
/// sorted Java-form lengths equal the sorted blessed sprite sizes.
/// The comparator pairs tags in sorted-run order, where differing
/// sprite sizes shift positions (a 23-byte identity-scale sprite
/// pairs against a 19-byte absent-scale one), so per-position
/// pairing cannot see the equivalence; the multiset can. Searched
/// over the raw stream for the same reason.
#[must_use]
pub fn define_sprite3_sizes_match(
    tags: &[(u16, Vec<u8>)],
    want_tags: &[(String, Option<u64>)],
) -> bool {
    let mut want_sizes: Vec<u64> = Vec::new();
    for (name, size) in want_tags {
        if name == "DefineSprite" {
            let Some(size) = size else {
                return false;
            };
            want_sizes.push(*size);
        }
    }
    let mut java_lens: Vec<u64> = Vec::new();
    for (code, payload) in tags {
        if *code != 39 {
            continue;
        }
        let Some(java_len) = live_define_sprite3_java_len(payload) else {
            return false;
        };
        java_lens.push(java_len as u64);
    }
    if java_lens.is_empty() || java_lens.len() != want_sizes.len() {
        return false;
    }
    java_lens.sort_unstable();
    want_sizes.sort_unstable();
    java_lens.as_slice() == want_sizes
}
