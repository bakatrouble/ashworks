//! `define_dedup::keys`: split from `define_dedup.rs`.
#![allow(
    clippy::cast_possible_truncation,
    reason = "canonical keys mirror SWF enum field widths (u8), which are bounded by the encoding"
)]

/// Canonical content key for one shape record.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum RecKey {
    StyleChange {
        move_to: Option<(i32, i32)>,
        fill_0: Option<u32>,
        fill_1: Option<u32>,
        line: Option<u32>,
        new_styles: Option<(Vec<FillKey>, Vec<LineKey>)>,
    },
    StraightEdge {
        dx: i32,
        dy: i32,
    },
    CurvedEdge {
        cdx: i32,
        cdy: i32,
        adx: i32,
        ady: i32,
    },
}

/// Canonical content key for one fill style. Bitmap targets recurse.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum FillKey {
    Color {
        rgba: [u8; 4],
    },
    LinearGradient {
        gradient: GradientKey,
    },
    RadialGradient {
        gradient: GradientKey,
    },
    FocalGradient {
        gradient: GradientKey,
        focal: i16,
    },
    Bitmap {
        target: Box<CanonKey>,
        matrix: MatrixKey,
        smoothed: bool,
        repeating: bool,
    },
}

/// Canonical content key for one line style (join style included: it
/// changes the rendered stroke like width/fill do).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct LineKey {
    pub(crate) width: i32,
    pub(crate) fill: FillKey,
    pub(crate) flags: u16,
    pub(crate) join: JoinKey,
}

/// Canonical content key for a line join style.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum JoinKey {
    Round,
    Bevel,
    Miter(i16),
}

/// Canonical content key for one gradient.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct GradientKey {
    pub(crate) matrix: MatrixKey,
    pub(crate) spread: u8,
    pub(crate) interpolation: u8,
    pub(crate) records: Vec<(u8, [u8; 4])>,
}

/// SWF matrix as raw field bits (mirrors the Java field compares).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct MatrixKey {
    pub(crate) a: i32,
    pub(crate) b: i32,
    pub(crate) c: i32,
    pub(crate) d: i32,
    pub(crate) tx: i32,
    pub(crate) ty: i32,
}

/// CXForm as raw field bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ColorTransformKey {
    pub(crate) mult: [i16; 4],
    pub(crate) add: [i16; 4],
}

/// Canonical content key for one `PlaceObject`'s action target.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum PlaceTargetKey {
    Place(Box<CanonKey>),
    Replace(Box<CanonKey>),
    Modify,
    None,
}

/// Canonical content key for one `PlaceObject` (Java `PlaceObject.equals`
/// field list: flags/depth/matrix/CXForm/ref/...; filters are explicitly
/// NOT compared, and the Ruffle-only visibility/cache/amf fields are not
/// part of the Java model either).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlaceKey {
    pub(crate) version: u8,
    pub(crate) target: PlaceTargetKey,
    pub(crate) depth: u16,
    pub(crate) matrix: Option<MatrixKey>,
    pub(crate) color_transform: Option<ColorTransformKey>,
    pub(crate) ratio: Option<u16>,
    pub(crate) name: Option<Vec<u8>>,
    pub(crate) clip_depth: Option<u16>,
    pub(crate) class_name: Option<Vec<u8>>,
    pub(crate) blend_mode: Option<u8>,
}

/// Canonical content key for one font glyph.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FontGlyphKey {
    pub(crate) records: Vec<RecKey>,
    pub(crate) code: u16,
    pub(crate) advance: u16,
    pub(crate) bounds: [i32; 4],
}

/// Canonical content key for one font's layout + kerning tables.
type FontLayoutKey = (u16, u16, i16, Vec<(u16, u16, i32)>);

/// Canonical content key for one define tag (mirrors the Java `equals`
/// field lists; ids are never part of a key).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum CanonKey {
    Shape {
        version: u8,
        bounds: [i32; 4],
        edge: [i32; 4],
        flags: u8,
        styles: (Vec<FillKey>, Vec<LineKey>),
        records: Vec<RecKey>,
        /// `DefineScalingGrid` splitter rect keyed by temp id
        /// (`DefineShape.scalingGrid` participates in Java `equals`,
        /// `MovieEncoder.java:251`; grid equality compares the
        /// scaling target by identity, `DefineScalingGrid.equals` —
        /// see `classify::key_of`).
        grid: Option<(u16, [i32; 4])>,
    },
    Sprite {
        frames: u16,
        places: Vec<PlaceKey>,
        /// `DefineScalingGrid` splitter rect keyed by temp id
        /// (`DefineSprite.equals` compares `scalingGrid`,
        /// `DefineSprite.java:107`; grid equality is identity-based).
        grid: Option<(u16, [i32; 4])>,
    },
    BitsJpeg {
        data: Vec<u8>,
    },
    BitsJpeg3 {
        version: u8,
        deblocking: i16,
        data: Vec<u8>,
        alpha_data: Vec<u8>,
    },
    BitsLossless {
        version: u8,
        format: u8,
        width: u16,
        height: u16,
        data: Vec<u8>,
    },
    Binary {
        data: Vec<u8>,
    },
    /// `DefineSound` never dedups: the reference's `DefineSound` has no
    /// content `equals`, so identical embeds (`[Embed]` twice on one file)
    /// keep separate tags. The temp id keeps each sound's key unique.
    Sound {
        id: u16,
        compression: u8,
        rate: u16,
        stereo: bool,
        bits_16: bool,
        samples: u32,
        data: Vec<u8>,
    },
    Font2 {
        version: u8,
        name: Vec<u8>,
        flags: u8,
        glyphs: Vec<FontGlyphKey>,
        layout: Option<FontLayoutKey>,
    },
    Font4 {
        italic: bool,
        bold: bool,
        name: Vec<u8>,
        data: Vec<u8>,
    },
    FontName {
        name: Vec<u8>,
        copyright: Vec<u8>,
    },
}

pub(super) fn rect_key(r: &swf::Rectangle<swf::Twips>) -> [i32; 4] {
    [r.x_min.get(), r.x_max.get(), r.y_min.get(), r.y_max.get()]
}

pub(super) fn matrix_key(m: &swf::Matrix) -> MatrixKey {
    MatrixKey {
        a: m.a.get(),
        b: m.b.get(),
        c: m.c.get(),
        d: m.d.get(),
        tx: m.tx.get(),
        ty: m.ty.get(),
    }
}

pub(super) fn color_transform_key(c: &swf::ColorTransform) -> ColorTransformKey {
    ColorTransformKey {
        mult: [
            c.a_multiply.get(),
            c.r_multiply.get(),
            c.g_multiply.get(),
            c.b_multiply.get(),
        ],
        add: [c.a_add, c.r_add, c.g_add, c.b_add],
    }
}

pub(super) fn bitmap_format_key(f: swf::BitmapFormat) -> u8 {
    match f {
        swf::BitmapFormat::ColorMap8 { .. } => 3,
        swf::BitmapFormat::Rgb15 => 4,
        swf::BitmapFormat::Rgb32 => 5,
    }
}

pub(super) fn gradient_key(g: &swf::Gradient) -> GradientKey {
    GradientKey {
        matrix: matrix_key(&g.matrix),
        spread: g.spread as u8,
        interpolation: g.interpolation as u8,
        records: g
            .records
            .iter()
            .map(|r| (r.ratio, [r.color.r, r.color.g, r.color.b, r.color.a]))
            .collect(),
    }
}
