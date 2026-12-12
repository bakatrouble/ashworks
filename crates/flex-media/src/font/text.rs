use super::model::{FontGlyphSet, extract_ttf_index};
use super::shapes::flatten_cubic;
use ab_glyph::Font as _;

/// Adaptive cubic flattening, shared with the FXG port (`fxg.rs`):
/// subdivide until both control points sit within
/// `tolerance` of the chord, then emit the endpoint. `flatten_cubic` (fixed
/// 8 steps) is the depth-exceeded fallback so output stays bounded.
pub fn flatten_cubic_adaptive(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    tolerance: f32,
    out: &mut Vec<(f32, f32)>,
    depth: u8,
) {
    // Distance of controls from the chord p0→p3 (area of parallelogram / len).
    let dx = p3.0 - p0.0;
    let dy = p3.1 - p0.1;
    let len_sq = dx * dx + dy * dy;
    let dist = |px: f32, py: f32| {
        if len_sq == 0.0 {
            ((px - p0.0).powi(2) + (py - p0.1).powi(2)).sqrt()
        } else {
            ((dy * px - dx * py + p3.0 * p0.1 - p3.1 * p0.0).abs()) / len_sq.sqrt()
        }
    };
    if depth >= 10 || (dist(p1.0, p1.1) <= tolerance && dist(p2.0, p2.1) <= tolerance) {
        if depth >= 10 {
            // Bounded fallback: fixed-step tail from here.
            out.extend(flatten_cubic(p0, p1, p2, p3));
        } else {
            out.push(p3);
        }
        return;
    }
    let mid = |a: (f32, f32), b: (f32, f32)| (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1));
    let first = [mid(p0, p1), mid(p1, p2), mid(p2, p3)];
    let second = [mid(first[0], first[1]), mid(first[1], first[2])];
    let center = mid(second[0], second[1]);
    flatten_cubic_adaptive(p0, first[0], second[0], center, tolerance, out, depth + 1);
    flatten_cubic_adaptive(center, second[1], first[2], p3, tolerance, out, depth + 1);
}

/// Parse an `Embed unicodeRange` spec into inclusive codepoint ranges.
///
/// Mirrors `FontManager.getUnicodeRanges`/`parseRanges` (CSS-2 syntax with
/// the Flex legacy allowance): entries split on `,`; `;`/newlines/CR/FF are
/// whitespace; each entry is `U+` + hex with `?` wildcards (`U+00??`), an
/// explicit `low-high` range (the high side may repeat the `U+` prefix), or
/// a single value up to 8 hex digits. Anything else is
/// `InvalidUnicodeRange`.
pub fn parse_unicode_ranges(spec: &str) -> Result<Vec<(u32, u32)>, String> {
    let cleaned: String = spec
        .chars()
        .map(|c| match c {
            ';' | '\n' | '\r' | '\u{000C}' => ',',
            c => c,
        })
        .collect();
    let mut ranges = Vec::new();
    for element in cleaned.split(',') {
        let element = element.trim().to_uppercase();
        if element.is_empty() {
            continue;
        }
        let Some(range) = element.strip_prefix("U+") else {
            return Err(format!("invalid unicodeRange: {element}"));
        };
        let range = range.trim();
        let (low, high) = if range.contains('?') {
            // Wildcard range, e.g. U+00??: '?' means 'any value'.
            if range.contains('-') {
                return Err(format!("invalid unicodeRange: {element}"));
            }
            (range.replace('?', "0"), range.replace('?', "F"))
        } else if let Some(dash) = range.find('-') {
            let low = range[..dash].trim().to_string();
            let mut high = range[dash + 1..].trim().to_string();
            // Flex legacy: the high side may repeat the U+ prefix.
            if let Some(stripped) = high.strip_prefix("U+") {
                high = stripped.trim().to_string();
            }
            (low, high)
        } else if range.len() <= 8 && !range.is_empty() {
            (range.to_string(), range.to_string())
        } else {
            return Err(format!("invalid unicodeRange: {element}"));
        };
        let parse_hex = |s: &str| {
            u32::from_str_radix(s, 16).map_err(|_| format!("invalid unicodeRange: {element}"))
        };
        let lo = parse_hex(low.trim())?;
        let hi = parse_hex(high.trim())?;
        if lo > hi {
            return Err(format!("invalid unicodeRange: {element}"));
        }
        ranges.push((lo, hi));
    }
    Ok(ranges)
}

/// Expand parsed ranges to a charset (`FontBuilder.addCharset` input).
/// Unassigned/surrogate codepoints are skipped, mirroring the glyph-miss
/// path (misses recorded, not fatal).
#[must_use]
pub fn charset_from_ranges(ranges: &[(u32, u32)]) -> Vec<char> {
    let mut out = Vec::new();
    for &(lo, hi) in ranges {
        for cp in lo..=hi {
            if let Some(c) = char::from_u32(cp) {
                out.push(c);
            }
        }
    }
    out
}

/// Walk the whole face (`FontBuilder.addAllChars` on the Batik face):
/// start at the OS/2 `usFirstCharIndex`, walk BMP chars upward, and stop
/// after `maxp.numGlyphs` successful adds (misses do not decrement the
/// budget). A cmap hit on glyph 0 (`.notdef`) is a miss, matching
/// `BatikFontFace.canDisplay` (`mapCharCode > 0`).
pub fn full_face_charset(bytes: &[u8], index: u32) -> Result<Vec<char>, String> {
    let face = ttf_parser::Face::parse(bytes, index).map_err(|e| format!("parse: {e:?}"))?;
    let first = face_first_char_index(bytes, index).unwrap_or(0);
    let mut remaining = usize::from(face.number_of_glyphs());
    let mut out = Vec::new();
    for cp in u32::from(first)..=0xFFFF {
        if remaining == 0 {
            break;
        }
        if let Some(c) = char::from_u32(cp)
            && face.glyph_index(c).is_some_and(|gid| gid.0 != 0)
        {
            out.push(c);
            remaining -= 1;
        }
    }
    Ok(out)
}

/// OS/2 `fsType` embedding bits, mirroring `flash.fonts.FSType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the Java flash.fonts.FSType option bitset one field per bit"
)]
pub struct FontLicense {
    /// Raw `fsType` value.
    pub fs_type: u16,
    pub installable: bool,
    pub editable: bool,
    pub preview_and_print: bool,
    pub no_embedding: bool,
    pub description: &'static str,
    /// Java sets `usableByFlex = true` unconditionally (the
    /// `installable || editable` gate is commented out), so embedding
    /// proceeds and license info lands in `DefineFontName` instead.
    pub usable_by_flex: bool,
}

/// Classify raw `fsType` bits (`FSType.getFSType(int)`); the most
/// permissive set bit wins.
#[must_use]
pub fn classify_fs_type(fs_type: u16) -> FontLicense {
    let editable = fs_type & 0x0008 != 0;
    let preview = fs_type & 0x0004 != 0;
    let no_embed = fs_type & 0x0002 != 0;
    let (installable, editable, preview_and_print, no_embedding, description) = if editable {
        (false, true, false, false, "Editable embedding")
    } else if preview {
        (false, false, true, false, "Preview and Print embedding")
    } else if no_embed {
        (false, false, false, true, "No embedding allowed")
    } else {
        (true, false, false, false, "Installable embedding")
    };
    FontLicense {
        fs_type,
        installable,
        editable,
        preview_and_print,
        no_embedding,
        description,
        usable_by_flex: true,
    }
}

/// Read the OS/2 `fsType` field (offset 8, big-endian) for face `index`.
/// `None` when the table is absent or truncated (CFF/bitmap-only faces).
#[must_use]
pub fn face_fs_type(bytes: &[u8], index: u32) -> Option<u16> {
    let face = ttf_parser::Face::parse(bytes, index).ok()?;
    let table = face
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"OS/2"))?;
    let raw: [u8; 2] = table.get(8..10)?.try_into().ok()?;
    Some(u16::from_be_bytes(raw))
}

/// Verbatim `CFF ` table bytes for a `DefineFont4` passthrough.
///
/// Java never builds `DefineFont4` (decode + clone only), so there is no
/// lowering to mirror: the bytes ride through untouched. `None` for
/// TrueType-glyph faces.
pub fn cff_table_bytes(bytes: &[u8], index: u32) -> Option<Vec<u8>> {
    let face = ttf_parser::Face::parse(bytes, index).ok()?;
    face.raw_face()
        .table(ttf_parser::Tag::from_bytes(b"CFF "))
        .map(<[u8]>::to_vec)
}

/// Options for [`transcode_font`]: which face, which charset, which tag.
#[derive(Debug, Clone, Default)]
pub struct FontOptions {
    /// Face index inside TTC/DFONT collections (0 = plain TTF/OTF).
    pub face_index: u32,
    /// `Embed unicodeRange` spec; parsed via [`parse_unicode_ranges`].
    /// Takes precedence over `full_charset` and the caller charset.
    pub unicode_range: Option<String>,
    /// Walk the whole face (`addAllChars`) instead of a subset.
    pub full_charset: bool,
    /// `true` → `DefineFont3` (twips), `false` → `DefineFont2` (EM square).
    pub define_font3: bool,
}

/// One fully-resolved font embed: glyph set + tag version + license +
/// optional verbatim CFF payload for a `DefineFont4` passthrough.
#[derive(Debug)]
pub struct FontTranscode {
    pub set: FontGlyphSet,
    pub version: u8,
    pub license: FontLicense,
    /// Name-table copyright notice (nameID 0), the `DefineFontName`
    /// payload Java writes from `FontFace.getCopyright()`.
    pub copyright: Option<String>,
    pub cff: Option<Vec<u8>>,
}

/// Resolve a font embed end to end: charset selection (`unicodeRange` >
/// full-face walk > caller charset) → outline extraction → license read →
/// CFF passthrough probe. The caller wraps `set` with [`to_swf_font`]
/// using the alias as the tag name (or emits `cff` as `DefineFont4.data`).
pub fn transcode_font(
    bytes: &[u8],
    opts: &FontOptions,
    charset: &[char],
) -> Result<FontTranscode, String> {
    let selected: Vec<char> = if let Some(spec) = opts.unicode_range.as_deref() {
        charset_from_ranges(&parse_unicode_ranges(spec)?)
    } else if opts.full_charset {
        full_face_charset(bytes, opts.face_index)?
    } else {
        charset.to_vec()
    };
    let set = extract_ttf_index(bytes, opts.face_index, &selected)?;
    let license = classify_fs_type(face_fs_type(bytes, opts.face_index).unwrap_or(0));
    let copyright = face_copyright(bytes, opts.face_index);
    let cff = cff_table_bytes(bytes, opts.face_index);
    Ok(FontTranscode {
        set,
        version: if opts.define_font3 { 3 } else { 2 },
        license,
        copyright,
        cff,
    })
}

/// OS/2 `usFirstCharIndex` (offset 64, big-endian) for face `index`.
/// `None` when the table is absent or truncated.
#[must_use]
pub fn face_first_char_index(bytes: &[u8], index: u32) -> Option<u16> {
    let face = ttf_parser::Face::parse(bytes, index).ok()?;
    let table = face
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"OS/2"))?;
    let raw: [u8; 2] = table.get(64..66)?.try_into().ok()?;
    Some(u16::from_be_bytes(raw))
}

/// Name-table copyright notice (nameID 0) for face `index`, if present.
/// Batik's `NameTable.getRecord(0)` / Java's `FontFace.getCopyright()`.
#[must_use]
pub fn face_copyright(bytes: &[u8], index: u32) -> Option<String> {
    let face = ttf_parser::Face::parse(bytes, index).ok()?;
    face.names()
        .into_iter()
        .find(|name| name.name_id == 0)
        .and_then(|name| name.to_string())
}

/// One resolved system font (bytes + on-disk path when file-sourced).
#[derive(Debug, Clone)]
pub struct SystemFontHit {
    pub bytes: Vec<u8>,
    pub path: Option<String>,
}

/// System-font lookup for `Embed(systemFont="<family>")`.
/// Ports the `JREFontManager` half of `FontTranscoder.doTranscode` (AWT's
/// installed-font query): loads the system database through `fontdb`
/// (already in the tree via `usvg`), matches `family` case-insensitively
/// against face families, and returns the raw font file bytes. Style
/// picks the best bold/italic face for the family (AWT `Font.decode`
/// semantics); first match wins ties. The caller still selects the face
/// via `face_index` (TTC/DFONT collections stay whole files).
///
/// Returns `None` when no face matches; set `FLEX_SYSTEM_FONT_DIRS`
/// (colon-separated dirs) to search only those directories instead of
/// the host font database (hermetic builds/tests).
#[must_use]
pub fn find_system_font_bytes(family: &str) -> Option<Vec<u8>> {
    find_system_font(family, false, false).map(|hit| hit.bytes)
}

/// Style-aware lookup (see [`find_system_font_bytes`]).
#[must_use]
pub fn find_system_font(family: &str, bold: bool, italic: bool) -> Option<SystemFontHit> {
    match std::env::var("FLEX_SYSTEM_FONT_DIRS") {
        Ok(dirs) if !dirs.is_empty() => find_system_font_in(
            &dirs
                .split(':')
                .filter(|d| !d.is_empty())
                .map(std::path::PathBuf::from)
                .collect::<Vec<_>>(),
            family,
            bold,
            italic,
        ),
        _ => find_system_font_in(&[], family, bold, italic),
    }
}

/// [`find_system_font`] over explicit dirs (empty = host database).
#[must_use]
pub fn find_system_font_in(
    dirs: &[std::path::PathBuf],
    family: &str,
    bold: bool,
    italic: bool,
) -> Option<SystemFontHit> {
    let mut db = usvg::fontdb::Database::new();
    if dirs.is_empty() {
        db.load_system_fonts();
    } else {
        for dir in dirs {
            db.load_fonts_dir(dir);
        }
    }
    let mut best: Option<(i32, usvg::fontdb::FaceInfo)> = None;
    for face in db.faces() {
        if !face
            .families
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(family))
        {
            continue;
        }
        let mut score = 0i32;
        if (face.weight.0 >= 700) == bold {
            score += 2;
        }
        if (face.style != usvg::fontdb::Style::Normal) == italic {
            score += 2;
        }
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, face.clone()));
        }
    }
    let face = best?.1;
    let (bytes, path) = match &face.source {
        usvg::fontdb::Source::Binary(data) => (data.as_ref().as_ref().to_vec(), None),
        usvg::fontdb::Source::SharedFile(path, data) => (
            data.as_ref().as_ref().to_vec(),
            Some(path.to_string_lossy().into_owned()),
        ),
        usvg::fontdb::Source::File(path) => (
            std::fs::read(path).ok()?,
            Some(path.to_string_lossy().into_owned()),
        ),
    };
    Some(SystemFontHit { bytes, path })
}
/// `ab_glyph` cross-check: advance of `c` in font units, for parity
/// against the `ttf-parser` advance. Uses the unscaled advance on
/// purpose: `as_scaled` normalises to em *height* (`ascent − descent`),
/// not `units_per_em`, so pixel-scaled values need height
/// normalisation before they compare.
#[must_use]
pub fn ab_glyph_advance(bytes: &[u8], c: char) -> Option<f32> {
    let font = ab_glyph::FontRef::try_from_slice(bytes).ok()?;
    let gid = font.glyph_id(c);
    if gid.0 == 0 && c != '\0' {
        // `ab_glyph` maps misses to glyph 0; treat as missing.
        return None;
    }
    Some(font.h_advance_unscaled(gid))
}
