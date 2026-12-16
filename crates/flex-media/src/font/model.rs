/// EM square the Java side normalises glyph space to
/// (`FontFace.SWF_EM_SQUARE`).
pub const SWF_EM_SQUARE: f32 = 1024.0;

/// One outline segment in font units, y-up (raw `ttf-parser` space).
/// The y-flip to SWF space happens at tag emission.
#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

/// One extracted glyph: outline + advance + bbox, all in font units.
#[derive(Debug, Clone)]
pub struct GlyphOutline {
    pub character: char,
    pub glyph_id: u16,
    pub advance_font_units: u16,
    pub bbox_font_units: Option<(i16, i16, i16, i16)>,
    pub segments: Vec<Segment>,
    /// False for whitespace/control glyphs (space has an advance but no
    /// outline — same as `GlyphEntry` with an empty shape in Java).
    pub has_outline: bool,
}

/// Whole-face extraction result for one charset pass.
#[derive(Debug, Clone)]
pub struct FontGlyphSet {
    pub family: String,
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
    pub num_glyphs: u16,
    pub is_bold: bool,
    pub is_italic: bool,
    /// True when the face carries a CFF table (OTF): outlines still
    /// extract through the same `ttf-parser` path, but the raw CFF bytes
    /// a `DefineFont4` would embed are only passed through, never rebuilt.
    pub has_cff: bool,
    pub glyphs: Vec<GlyphOutline>,
    /// Charset members with no glyph id (`glyph_index` miss).
    pub missing: Vec<char>,
}

struct Collector {
    segments: Vec<Segment>,
}

impl ttf_parser::OutlineBuilder for Collector {
    fn move_to(&mut self, x: f32, y: f32) {
        self.segments.push(Segment::Move(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.segments.push(Segment::Line(x, y));
    }
    fn quad_to(&mut self, x0: f32, y0: f32, x: f32, y: f32) {
        self.segments.push(Segment::Quad(x0, y0, x, y));
    }
    fn curve_to(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, x: f32, y: f32) {
        self.segments.push(Segment::Cubic(x0, y0, x1, y1, x, y));
    }
    fn close(&mut self) {
        self.segments.push(Segment::Close);
    }
}

/// Extract outlines + advances for `charset` from raw font bytes.
///
/// Mirrors `CachedFontManager.createDefineFont` + `FontBuilder.addCharset`:
/// one entry per displayable char; misses recorded, not fatal.
///
/// `index` selects the face inside TTC/DFONT collections (0 for plain TTF/OTF).
pub fn extract_ttf(bytes: &[u8], charset: &[char]) -> Result<FontGlyphSet, String> {
    extract_ttf_index(bytes, 0, charset)
}

/// Face-count probe for TTC/DFONT collections (`Face::parse` per index).
///
/// `ttf-parser` exposes no `num_faces` query, so indices are probed in order
/// (faces are contiguous from 0); capped so a corrupt offset table cannot
/// spin. Plain TTF/OTF returns 1.
#[must_use]
pub fn ttc_face_count(bytes: &[u8]) -> usize {
    const MAX_FACES: u32 = 128;
    let mut count = 0;
    for index in 0..MAX_FACES {
        match ttf_parser::Face::parse(bytes, index) {
            Ok(_) => count += 1,
            Err(_) => break,
        }
    }
    count
}

/// Same as [`extract_ttf`], but selects face `index` inside a TTC/DFONT
/// collection (Java: `FontManager` resolves one `FontFace` per location).
pub fn extract_ttf_index(
    bytes: &[u8],
    index: u32,
    charset: &[char],
) -> Result<FontGlyphSet, String> {
    let face = ttf_parser::Face::parse(bytes, index).map_err(|e| format!("parse: {e:?}"))?;
    let family = face
        .names()
        .into_iter()
        .find_map(|n| {
            (n.name_id == 1 || n.name_id == 16)
                .then(|| n.to_string())
                .flatten()
        })
        .unwrap_or_else(|| "unknown".to_string());

    let mut glyphs = Vec::new();
    let mut missing = Vec::new();
    for &c in charset {
        // Glyph 0 is the `.notdef` fallback: Java's `canDisplay` gates on
        // a nonzero cmap result, so a gid-0 hit counts as missing.
        let Some(gid) = face.glyph_index(c).filter(|gid| gid.0 != 0) else {
            missing.push(c);
            continue;
        };
        let advance = face.glyph_hor_advance(gid).unwrap_or(0);
        let bbox = face
            .glyph_bounding_box(gid)
            .map(|r| (r.x_min, r.y_min, r.x_max, r.y_max));
        let mut col = Collector {
            segments: Vec::new(),
        };
        let outlined = face.outline_glyph(gid, &mut col).is_some();
        glyphs.push(GlyphOutline {
            character: c,
            glyph_id: gid.0,
            advance_font_units: advance,
            bbox_font_units: bbox,
            has_outline: outlined && !col.segments.is_empty(),
            segments: col.segments,
        });
    }

    // BatikFontFace metrics: OS/2 win ascent/descent + typo line gap win
    // over hhea when the OS/2 table exists (processOS2Table runs last).
    let os2 = face.tables().os2;
    Ok(FontGlyphSet {
        family,
        units_per_em: face.units_per_em(),
        ascender: os2.map_or_else(|| face.ascender(), |o| o.windows_ascender()),
        descender: os2.map_or_else(|| face.descender(), |o| o.windows_descender()),
        line_gap: os2.map_or_else(|| face.line_gap(), |o| o.typographic_line_gap()),
        num_glyphs: face.number_of_glyphs(),
        is_bold: face.is_bold(),
        is_italic: face.is_italic(),
        has_cff: face.tables().cff.is_some(),
        glyphs,
        missing,
    })
}
