#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "font-unit to tag-unit scaling clamps to the target range before casting; step ratios use small ints exact in f32"
)]
use super::model::{FontGlyphSet, GlyphOutline, SWF_EM_SQUARE, Segment};
use super::text::flatten_cubic_adaptive;
use swf::{Font, FontFlag, FontLayout, Glyph, Language, Rectangle, ShapeRecord, SwfStr, Twips};
use swf::{Point, PointDelta, StyleChangeData};

/// Advance in tag units, mirroring `GlyphEntry.advance`:
/// `(int)(advance * (1024/upem) [* 20 for DefineFont3 twips])` — Java
/// casts (truncates), it does not round.
#[must_use]
pub fn advance_tag_units(g: &GlyphOutline, units_per_em: u16, define_font3: bool) -> u16 {
    let mut scale = SWF_EM_SQUARE / f32::from(units_per_em);
    if define_font3 {
        scale *= 20.0;
    }
    (f32::from(g.advance_font_units) * scale).clamp(0.0, 65535.0) as u16
}

/// Flatten one cubic (CFF-only shape) into straight runs.
/// `DefineFont2/3` has no cubic edge; Java's Batik path only ever saw
/// TrueType quads, so anything cubic must be lowered before emission.
#[must_use]
pub fn flatten_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
) -> Vec<(f32, f32)> {
    const STEPS: usize = 8;
    let mut pts = Vec::with_capacity(STEPS);
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let mt = 1.0 - t;
        let x = mt * mt * mt * p0.0
            + 3.0 * mt * mt * t * p1.0
            + 3.0 * mt * t * t * p2.0
            + t * t * t * p3.0;
        let y = mt * mt * mt * p0.1
            + 3.0 * mt * mt * t * p1.1
            + 3.0 * mt * t * t * p2.1
            + t * t * t * p3.1;
        pts.push((x, y));
    }
    pts
}

/// Lower a glyph outline to SWF `ShapeRecord`s.
///
/// `define_font3` selects the 20x (twips) resolution that separates
/// `DefineFont3` from `DefineFont2`. Font y-up is flipped to SWF y-down.
///
/// Cubic segments (CFF faces) are flattened with an adaptive subdivision
/// (tolerance scales with `units_per_em`); TrueType quads pass through
/// exactly.
#[must_use]
pub fn glyph_shape_records(
    glyph: &GlyphOutline,
    units_per_em: u16,
    define_font3: bool,
) -> Vec<ShapeRecord> {
    let mut scale = SWF_EM_SQUARE / f32::from(units_per_em);
    if define_font3 {
        scale *= 20.0;
    }
    let map = |x: f32, y: f32| -> Point<Twips> {
        Point::new(
            Twips::new((x * scale).round() as i32),
            Twips::new((-y * scale).round() as i32),
        )
    };

    let mut out = Vec::new();
    let mut pen = (0.0f32, 0.0f32);
    let mut contour_start: Option<(f32, f32)> = None;
    let mut started = false;

    let edge_to = |to: (f32, f32), out: &mut Vec<ShapeRecord>, pen: &mut (f32, f32)| {
        let from_pt = map(pen.0, pen.1);
        let to_pt = map(to.0, to.1);
        let dx = to_pt.x.get() - from_pt.x.get();
        let dy = to_pt.y.get() - from_pt.y.get();
        if dx != 0 || dy != 0 {
            out.push(ShapeRecord::StraightEdge {
                delta: PointDelta::new(Twips::new(dx), Twips::new(dy)),
            });
        }
        *pen = to;
    };

    for seg in &glyph.segments {
        match *seg {
            Segment::Move(x, y) => {
                out.push(ShapeRecord::StyleChange(Box::new(StyleChangeData {
                    move_to: Some(map(x, y)),
                    fill_style_0: None,
                    fill_style_1: if started { None } else { Some(1) },
                    line_style: None,
                    new_styles: None,
                })));
                started = true;
                pen = (x, y);
                contour_start = Some((x, y));
            }
            Segment::Line(x, y) => edge_to((x, y), &mut out, &mut pen),
            Segment::Quad(x0, y0, x, y) => {
                let from_pt = map(pen.0, pen.1);
                let ctrl_pt = map(x0, y0);
                let to_pt = map(x, y);
                let cd = PointDelta::new(
                    Twips::new(ctrl_pt.x.get() - from_pt.x.get()),
                    Twips::new(ctrl_pt.y.get() - from_pt.y.get()),
                );
                let ad = PointDelta::new(
                    Twips::new(to_pt.x.get() - ctrl_pt.x.get()),
                    Twips::new(to_pt.y.get() - ctrl_pt.y.get()),
                );
                if (cd.dx.get() != 0 || cd.dy.get() != 0) || (ad.dx.get() != 0 || ad.dy.get() != 0)
                {
                    out.push(ShapeRecord::CurvedEdge {
                        control_delta: cd,
                        anchor_delta: ad,
                    });
                }
                pen = (x, y);
            }
            Segment::Cubic(x0, y0, x1, y1, x, y) => {
                // Adaptive flatten (CFF-only shape): tolerance in font
                // units so output error stays a fraction of the EM square.
                let tol = (f32::from(units_per_em) / 2048.0).max(0.05);
                let mut pts = Vec::new();
                flatten_cubic_adaptive(pen, (x0, y0), (x1, y1), (x, y), tol, &mut pts, 0);
                for pt in pts {
                    edge_to(pt, &mut out, &mut pen);
                }
            }
            Segment::Close => {
                if let Some(start) = contour_start {
                    edge_to(start, &mut out, &mut pen);
                }
                contour_start = None;
            }
        }
    }
    out
}

/// Pack an extraction into a Ruffle `swf::Font` (tag 48 `DefineFont2`
/// for `version = 2`, tag 75 `DefineFont3` for `version = 3`).
///
/// Mirrors `FontBuilder.build`: code-ordered glyph tables, layout
/// metrics when `has_layout`, empty kerning, identity bounds (the
/// player ignores `boundsTable`; Java writes `IDENTITY_RECT` too).
#[must_use]
pub fn to_swf_font<'a>(set: &FontGlyphSet, name: &'a SwfStr, version: u8) -> Font<'a> {
    assert!(
        version == 2 || version == 3,
        "DefineFont version must be 2 or 3"
    );
    let define_font3 = version == 3;
    let scale = SWF_EM_SQUARE / f32::from(set.units_per_em) * if define_font3 { 20.0 } else { 1.0 };
    let glyphs = set
        .glyphs
        .iter()
        .map(|g| Glyph {
            shape_records: glyph_shape_records(g, set.units_per_em, define_font3),
            code: g.character as u16,
            advance: advance_tag_units(g, set.units_per_em, define_font3),
            bounds: Some(Rectangle {
                x_min: Twips::ZERO,
                x_max: Twips::ZERO,
                y_min: Twips::ZERO,
                y_max: Twips::ZERO,
            }),
        })
        .collect();

    let mut flags = FontFlag::empty();
    if set.is_bold {
        flags |= FontFlag::IS_BOLD;
    }
    if set.is_italic {
        flags |= FontFlag::IS_ITALIC;
    }
    flags |= FontFlag::HAS_WIDE_CODES | FontFlag::HAS_LAYOUT;

    Font {
        version,
        id: 1,
        name,
        language: Language::Unknown,
        layout: Some(FontLayout {
            ascent: (f32::from(set.ascender) * scale)
                .round()
                .clamp(0.0, 65535.0) as u16,
            descent: (f32::from(set.descender).abs() * scale)
                .round()
                .clamp(0.0, 65535.0) as u16,
            leading: (f32::from(set.line_gap) * scale)
                .round()
                .clamp(-32768.0, 32767.0) as i16,
            kerning: Vec::new(),
        }),
        glyphs,
        flags,
    }
}
