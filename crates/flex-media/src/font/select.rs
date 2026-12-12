//! Charset selection for font embeds, mirroring Java
//! `CachedFontManager.createDefineFont` + `FontBuilder` on the Batik
//! face: an unconditional always-space add, then per-range / full-face
//! found-budget scans (`addCharset` / `addAllChars`).

use super::text::face_first_char_index;
use std::collections::BTreeSet;

/// Whether the face supports a codepoint the way Java's
/// `BatikFontFace.canDisplay` does: the selected cmap maps it to a
/// nonzero glyph id (a glyph-0/`.notdef` hit is a miss).
pub(super) fn face_supports(face: &ttf_parser::Face<'_>, cp: u32) -> bool {
    char::from_u32(cp).is_some_and(|c| face.glyph_index(c).is_some_and(|gid| gid.0 != 0))
}

/// One Java `FontBuilder.addCharset(fromChar, count)` scan: walk upward
/// from `start` (loop bound `i < Character.MAX_VALUE`, i.e. the last
/// scanned codepoint is U+FFFE) and stop after `budget` *found* glyphs —
/// misses do not decrement, and the spec range end is never enforced, so
/// sparse ranges spill into later supported chars. Re-found chars count
/// against the budget again, mirroring `addChar` returning the cached
/// entry; the accumulated set dedups.
fn budget_scan(face: &ttf_parser::Face<'_>, start: u32, budget: u64, out: &mut BTreeSet<u32>) {
    let mut remaining = budget;
    for cp in start..0xFFFF {
        if remaining == 0 {
            break;
        }
        if face_supports(face, cp) {
            out.insert(cp);
            remaining -= 1;
        }
    }
}

/// `FontBuilder.init` unconditionally adds U+0020 ("Add at least a space
/// char by default") before any range/full selection.
pub(super) fn add_always_space(face: &ttf_parser::Face<'_>, out: &mut BTreeSet<u32>) {
    if face_supports(face, 0x20) {
        out.insert(0x20);
    }
}

pub(super) fn set_to_chars(set: &BTreeSet<u32>) -> Vec<char> {
    // Every member passed `char::from_u32` in `face_supports`, so the
    // filter here never drops an admitted codepoint.
    set.iter().filter_map(|&cp| char::from_u32(cp)).collect()
}

/// Select glyphs for parsed `unicodeRange` ranges the way
/// `CachedFontManager.createDefineFont` + `FontBuilder` do: always-space,
/// then one found-budget scan per range with a fresh budget equal to the
/// range span. The result is sorted ascending (Java's glyph map is
/// codepoint-sorted) and deduped.
pub fn range_charset(bytes: &[u8], index: u32, ranges: &[(u32, u32)]) -> Result<Vec<char>, String> {
    let face = ttf_parser::Face::parse(bytes, index).map_err(|e| format!("parse: {e:?}"))?;
    let mut set = BTreeSet::new();
    add_always_space(&face, &mut set);
    for &(lo, hi) in ranges {
        budget_scan(&face, lo, u64::from(hi) - u64::from(lo) + 1, &mut set);
    }
    Ok(set_to_chars(&set))
}

/// Walk the whole face (`FontBuilder.addAllChars` on the Batik face):
/// always-space, then scan from the OS/2 `usFirstCharIndex` upward and
/// stop after `maxp.numGlyphs` successful adds (misses do not decrement
/// the budget).
pub fn full_face_charset(bytes: &[u8], index: u32) -> Result<Vec<char>, String> {
    let face = ttf_parser::Face::parse(bytes, index).map_err(|e| format!("parse: {e:?}"))?;
    let first = face_first_char_index(bytes, index).unwrap_or(0);
    let mut set = BTreeSet::new();
    add_always_space(&face, &mut set);
    budget_scan(
        &face,
        u32::from(first),
        u64::from(face.number_of_glyphs()),
        &mut set,
    );
    Ok(set_to_chars(&set))
}
