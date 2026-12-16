//! DefineSprite halves of the size guards: the `SVG-SHAPE-SCALE`
//! guard (see [`crate::shape_cmp`] for the shape half and the
//! rationale) pairs PlaceObject2 sprites by identical id/frames/
//! inner-code sequence with scale-only uniform matrices (magnitudes
//! free — the reference sprite carries the reciprocal of the
//! host-font glyph scale, the port carries unit scale). The
//! `SPRITE-PO3-ENCODING` PlaceObject3 guard lives in
//! [`crate::sprite3_cmp`].

use crate::shape_cmp::Bits;

/// Parsed PlaceObject2 under the guard: flags/depth/character plus a
/// scale-only uniform matrix with zero skew and zero translation.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PlaceInfo {
    flags: u8,
    depth: u16,
    character: u16,
}

fn parse_place_object2(payload: &[u8]) -> Option<PlaceInfo> {
    if payload.len() < 5 {
        return None;
    }
    let flags = payload[0];
    if flags != 0x06 {
        return None; // HasMatrix | HasCharacter only (MOVE clear included)
    }
    let depth = u16::from_le_bytes([payload[1], payload[2]]);
    let character = u16::from_le_bytes([payload[3], payload[4]]);
    // Matrix, MSB-first from the next byte boundary.
    let mut bits = Bits::new(&payload[5..], 0);
    if bits.bit()? == 1 {
        let nb = bits.ubits(5)? as usize;
        let sx = bits.sbits(nb)?;
        let sy = bits.sbits(nb)?;
        if sx == 0 || sx != sy {
            return None; // uniform nonzero scale only
        }
    } else {
        return None; // a scale must be present to carry the guard
    }
    if bits.bit()? == 1 {
        let nb = bits.ubits(5)? as usize;
        if bits.sbits(nb)? != 0 || bits.sbits(nb)? != 0 {
            return None;
        }
    }
    let nt = bits.ubits(5)? as usize;
    if nt > 0 && (bits.sbits(nt)? != 0 || bits.sbits(nt)? != 0) {
        return None;
    }
    // Nothing but zero padding may follow the matrix.
    let used_bytes = bits.pos.div_ceil(8);
    if payload.len() - 5 != used_bytes {
        return None;
    }
    for i in bits.pos..used_bytes * 8 {
        let byte = payload[5 + i / 8];
        if (byte >> (7 - (i % 8))) & 1 != 0 {
            return None;
        }
    }
    Some(PlaceInfo {
        flags,
        depth,
        character,
    })
}

struct ParsedSprite {
    id: u16,
    frames: u16,
    places: Vec<PlaceInfo>,
    inner_codes: Vec<u16>,
}

fn parse_define_sprite(payload: &[u8]) -> Option<ParsedSprite> {
    if payload.len() < 4 {
        return None;
    }
    let id = u16::from_le_bytes([payload[0], payload[1]]);
    let frames = u16::from_le_bytes([payload[2], payload[3]]);
    let mut pos = 4usize;
    let mut places = Vec::new();
    let mut inner_codes = Vec::new();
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
        inner_codes.push(code);
        if code == 26 {
            places.push(parse_place_object2(body)?);
        } else if code != 0 {
            return None; // only PlaceObject2 and End are inside the guard
        }
        pos += len;
        if code == 0 {
            break;
        }
    }
    if pos != payload.len() {
        return None;
    }
    Some(ParsedSprite {
        id,
        frames,
        places,
        inner_codes,
    })
}

/// Both-sides sprite equivalence modulo placement scale (module docs).
#[must_use]
pub fn define_sprite_equivalent_modulo_scale(a: &[u8], b: &[u8]) -> bool {
    let (Some(x), Some(y)) = (parse_define_sprite(a), parse_define_sprite(b)) else {
        return false;
    };
    x.id == y.id
        && x.frames == y.frames
        && x.inner_codes == y.inner_codes
        && x.places.len() == y.places.len()
        && x.places
            .iter()
            .zip(y.places.iter())
            .all(|(p, q)| p.flags == q.flags && p.depth == q.depth && p.character == q.character)
}

/// Live-side sprite guard for the fabricated size comparison: exactly
/// one guarded PlaceObject2 (placing `shape_id`) plus End.
#[must_use]
pub fn live_define_sprite_guard(payload: &[u8], shape_id: u16) -> bool {
    let Some(sprite) = parse_define_sprite(payload) else {
        return false;
    };
    sprite.inner_codes == [26, 0]
        && sprite.places.len() == 1
        && sprite.places[0].character == shape_id
        && sprite.places[0].depth == 1
}

/// The `SVG-SHAPE-SCALE` DefineSprite arm: `at` follows a blessed
/// DefineShape3 and the live sprite there holds exactly one guarded
/// PlaceObject2 placing that shape (raw-stream indices, as before).
#[must_use]
pub fn shape_sprite_size_excused(
    at: usize,
    bytes: &[u8],
    want_tags: &[(String, Option<u64>)],
) -> bool {
    let prev_is_shape = at > 0
        && want_tags
            .get(at - 1)
            .is_some_and(|(n, _)| n == "DefineShape3");
    if !prev_is_shape {
        return false;
    }
    let (Some(shape), Some(sprite)) = (
        crate::swf::swf_tag_payload_at(bytes, at - 1),
        crate::swf::swf_tag_payload_at(bytes, at),
    ) else {
        return false;
    };
    let Some(shape_id) = crate::shape_cmp::live_define_shape3_guard(&shape) else {
        return false;
    };
    live_define_sprite_guard(&sprite, shape_id)
}
