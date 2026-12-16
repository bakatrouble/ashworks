#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "filter byte fields round before casting; canvas-bounded values"
)]
//! Element filter lowering (`<filters>` -> SWF filters):
//! drop shadow (slice-4 paired defaults), glow/blur and
//! bevel (Animate paired defaults). Unknown kinds gate.

/// Pass count from an authored `quality` (rounded, clamped
/// to the kind's passes field width; `default` when absent).
fn filter_passes(quality: Option<f64>, default: f64, max: f64) -> Option<u8> {
    u8::try_from(quality.unwrap_or(default).round().clamp(0.0, max) as i32).ok()
}

/// Alpha byte from an authored 0..1 alpha (absent = opaque).
fn filter_alpha(alpha: Option<f64>) -> u8 {
    (alpha.unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn drop_shadow(data: &flex_xfl::DropShadowData) -> Option<swf::Filter> {
    let (r, g, b) = data
        .color
        .as_deref()
        .and_then(crate::xfl::parse_color)
        .unwrap_or((0, 0, 0));
    let passes = filter_passes(data.quality, 3.0, 31.0)?;
    let mut flags = swf::DropShadowFilterFlags::from_passes(passes);
    flags.set(
        swf::DropShadowFilterFlags::COMPOSITE_SOURCE,
        !data.hide_object,
    );
    flags.set(swf::DropShadowFilterFlags::KNOCKOUT, data.knockout);
    flags.set(swf::DropShadowFilterFlags::INNER_SHADOW, data.inner);
    Some(swf::Filter::DropShadowFilter(Box::new(
        swf::DropShadowFilter {
            color: swf::Color {
                r,
                g,
                b,
                a: filter_alpha(data.alpha),
            },
            blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(0.0)),
            blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(0.0)),
            angle: swf::Fixed16::from_f64(data.angle.unwrap_or(45.0).to_radians()),
            distance: swf::Fixed16::from_f64(data.distance.unwrap_or(0.0)),
            strength: swf::Fixed8::from_f64(data.strength.unwrap_or(1.0)),
            flags,
        },
    )))
}

fn glow(data: &flex_xfl::GlowData) -> Option<swf::Filter> {
    let (r, g, b) = match data.color.as_deref() {
        None => (255, 0, 0),
        Some(hex) => crate::xfl::parse_color(hex)?,
    };
    let passes = filter_passes(data.quality, 1.0, 31.0)?;
    let mut flags = swf::GlowFilterFlags::from_passes(passes);
    flags.set(swf::GlowFilterFlags::COMPOSITE_SOURCE, true);
    flags.set(swf::GlowFilterFlags::INNER_GLOW, data.inner);
    flags.set(swf::GlowFilterFlags::KNOCKOUT, data.knockout);
    Some(swf::Filter::GlowFilter(Box::new(swf::GlowFilter {
        color: swf::Color {
            r,
            g,
            b,
            a: filter_alpha(data.alpha),
        },
        blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(5.0)),
        blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(5.0)),
        strength: swf::Fixed8::from_f64(data.strength.unwrap_or(1.0)),
        flags,
    })))
}

fn blur(data: &flex_xfl::BlurData) -> Option<swf::Filter> {
    let passes = filter_passes(data.quality, 1.0, 31.0)?;
    Some(swf::Filter::BlurFilter(Box::new(swf::BlurFilter {
        blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(5.0)),
        blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(5.0)),
        flags: swf::BlurFilterFlags::from_passes(passes),
    })))
}

/// Bevel color: absent = kind default; present-but-malformed
/// gates loudly.
fn bevel_color(
    authored: Option<&str>,
    alpha: Option<f64>,
    default: (u8, u8, u8),
) -> Option<swf::Color> {
    let (r, g, b) = match authored {
        None => default,
        Some(hex) => crate::xfl::parse_color(hex)?,
    };
    Some(swf::Color {
        r,
        g,
        b,
        a: filter_alpha(alpha),
    })
}

fn bevel(data: &flex_xfl::BevelData) -> Option<swf::Filter> {
    // Bevel defaults (FFDec record + Phoenix struct): blur
    // 5, angle 45, distance 5, strength 1, quality 1
    // (4-bit passes), highlight white, shadow black, type
    // absent = inner.
    let highlight_color = bevel_color(
        data.highlight_color.as_deref(),
        data.highlight_alpha,
        (255, 255, 255),
    )?;
    let shadow_color = bevel_color(data.shadow_color.as_deref(), data.shadow_alpha, (0, 0, 0))?;
    let passes = filter_passes(data.quality, 1.0, 15.0)?;
    let mut flags = swf::BevelFilterFlags::from_passes(passes);
    flags.set(swf::BevelFilterFlags::COMPOSITE_SOURCE, true);
    flags.set(swf::BevelFilterFlags::KNOCKOUT, data.knockout);
    match data.bevel_type.as_deref() {
        None | Some("inner") => {
            flags.set(swf::BevelFilterFlags::INNER_SHADOW, true);
        }
        Some("outer") => {}
        Some("full") => {
            flags.set(swf::BevelFilterFlags::ON_TOP, true);
        }
        Some(_) => return None,
    }
    Some(swf::Filter::BevelFilter(Box::new(swf::BevelFilter {
        shadow_color,
        highlight_color,
        blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(5.0)),
        blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(5.0)),
        angle: swf::Fixed16::from_f64(data.angle.unwrap_or(45.0).to_radians()),
        distance: swf::Fixed16::from_f64(data.distance.unwrap_or(5.0)),
        strength: swf::Fixed8::from_f64(data.strength.unwrap_or(1.0)),
        flags,
    })))
}

/// Shared gradient-filter lowering (one SWF record shape
/// for gradient bevel and gradient glow): bevel paired
/// defaults (blur 5, angle 45, distance 5, strength 1,
/// quality 1 as 4-bit passes, type absent = inner).
/// Entry count must fit the writer's u8 count (1..=255);
/// malformed entry colors and unknown types gate.
fn gradient_filter(data: &flex_xfl::GradientFilterData, glow: bool) -> Option<swf::Filter> {
    if data.entries.is_empty() || data.entries.len() > 255 {
        return None;
    }
    let mut colors = Vec::with_capacity(data.entries.len());
    for stop in &data.entries {
        let color = bevel_color(stop.color.as_deref(), stop.alpha, (0, 0, 0))?;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "ratio clamped to 0..=255 before casting"
        )]
        let ratio = (stop.ratio.unwrap_or(0.0) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8;
        colors.push(swf::GradientRecord { ratio, color });
    }
    let passes = filter_passes(data.quality, 1.0, 15.0)?;
    let mut flags = swf::GradientFilterFlags::from_passes(passes);
    flags.set(swf::GradientFilterFlags::COMPOSITE_SOURCE, true);
    flags.set(swf::GradientFilterFlags::KNOCKOUT, data.knockout);
    match data.bevel_type.as_deref() {
        None | Some("inner") => {
            flags.set(swf::GradientFilterFlags::INNER_SHADOW, true);
        }
        Some("outer") => {}
        Some("full") => {
            flags.set(swf::GradientFilterFlags::ON_TOP, true);
        }
        Some(_) => return None,
    }
    let record = Box::new(swf::GradientFilter {
        colors,
        blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(5.0)),
        blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(5.0)),
        angle: swf::Fixed16::from_f64(data.angle.unwrap_or(45.0).to_radians()),
        distance: swf::Fixed16::from_f64(data.distance.unwrap_or(5.0)),
        strength: swf::Fixed8::from_f64(data.strength.unwrap_or(1.0)),
        flags,
    });
    Some(if glow {
        swf::Filter::GradientGlowFilter(record)
    } else {
        swf::Filter::GradientBevelFilter(record)
    })
}

/// FFDec `ColorMatrixConvertor` contrast table (index =
/// authored contrast percent 0..=100).
const CONTRAST_MAP: [f64; 101] = [
    0.0, 0.01, 0.02, 0.04, 0.05, 0.06, 0.07, 0.08, 0.1, 0.11, 0.12, 0.14, 0.15, 0.16, 0.17, 0.18,
    0.20, 0.21, 0.22, 0.24, 0.25, 0.27, 0.28, 0.30, 0.32, 0.34, 0.36, 0.38, 0.40, 0.42, 0.44, 0.46,
    0.48, 0.5, 0.53, 0.56, 0.59, 0.62, 0.65, 0.68, 0.71, 0.74, 0.77, 0.80, 0.83, 0.86, 0.89, 0.92,
    0.95, 0.98, 1.0, 1.06, 1.12, 1.18, 1.24, 1.30, 1.36, 1.42, 1.48, 1.54, 1.60, 1.66, 1.72, 1.78,
    1.84, 1.90, 1.96, 2.0, 2.12, 2.25, 2.37, 2.50, 2.62, 2.75, 2.87, 3.0, 3.2, 3.4, 3.6, 3.8, 4.0,
    4.3, 4.7, 4.9, 5.0, 5.5, 6.0, 6.5, 6.8, 7.0, 7.3, 7.5, 7.8, 8.0, 8.4, 8.7, 9.0, 9.4, 9.6, 9.8,
    10.0,
];

fn multiply5(a: [[f64; 5]; 5], b: [[f64; 5]; 5]) -> [[f64; 5]; 5] {
    let mut result = [[0.0; 5]; 5];
    for (i, row) in result.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            for (k, &v) in a[i].iter().enumerate() {
                *cell += v * b[k][j];
            }
        }
    }
    result
}

/// Composed Hue*Saturation*Contrast*Brightness matrix
/// (FFDec `convertToMatrix` 5x5 composition).
fn adjust_matrix(
    brightness: f64,
    contrast_factor: f64,
    saturation_factor: f64,
    hue_rad: f64,
) -> [[f64; 5]; 5] {
    let m_brightness = [
        [1.0, 0.0, 0.0, 0.0, brightness],
        [0.0, 1.0, 0.0, 0.0, brightness],
        [0.0, 0.0, 1.0, 0.0, brightness],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ];
    let contrast_offset = 0.5 * (1.0 - contrast_factor) * 127.0;
    let m_contrast = [
        [contrast_factor, 0.0, 0.0, 0.0, contrast_offset],
        [0.0, contrast_factor, 0.0, 0.0, contrast_offset],
        [0.0, 0.0, contrast_factor, 0.0, contrast_offset],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ];
    let (lr, lg, lb) = (0.3086, 0.6094, 0.0820);
    let m_saturation = [
        [
            saturation_factor + (1.0 - saturation_factor) * lr,
            (1.0 - saturation_factor) * lg,
            (1.0 - saturation_factor) * lb,
            0.0,
            0.0,
        ],
        [
            (1.0 - saturation_factor) * lr,
            saturation_factor + (1.0 - saturation_factor) * lg,
            (1.0 - saturation_factor) * lb,
            0.0,
            0.0,
        ],
        [
            (1.0 - saturation_factor) * lr,
            (1.0 - saturation_factor) * lg,
            saturation_factor + (1.0 - saturation_factor) * lb,
            0.0,
            0.0,
        ],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ];
    let (hr, hg, hb) = (0.213, 0.715, 0.072);
    let (cos_h, sin_h) = (hue_rad.cos(), hue_rad.sin());
    let m_hue = [
        [
            hr + cos_h * (1.0 - hr) + sin_h * (-hr),
            hg + cos_h * (-hg) + sin_h * (-hg),
            hb + cos_h * (-hb) + sin_h * (1.0 - hb),
            0.0,
            0.0,
        ],
        [
            hr + cos_h * (-hr) + sin_h * 0.143,
            hg + cos_h * (1.0 - hg) + sin_h * 0.140,
            hb + cos_h * (-hb) + sin_h * (-0.283),
            0.0,
            0.0,
        ],
        [
            hr + cos_h * (-hr) + sin_h * (-(1.0 - hr)),
            hg + cos_h * (-hg) + sin_h * hg,
            hb + cos_h * (1.0 - hb) + sin_h * hb,
            0.0,
            0.0,
        ],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ];
    multiply5(
        m_hue,
        multiply5(m_saturation, multiply5(m_contrast, m_brightness)),
    )
}

/// AdjustColor parameters -> color matrix, FFDec
/// `ColorMatrixConvertor.convertToMatrix` (order
/// Hue*Saturation*Contrast*Brightness); integer params
/// clamped per FFDec setters (brightness/contrast/
/// saturation ±100, hue ±180), absent = neutral 0.
fn adjust_color(data: &flex_xfl::AdjustColorData) -> swf::Filter {
    let param = |v: Option<f64>, lo: f64, hi: f64| v.unwrap_or(0.0).round().clamp(lo, hi);
    let brightness = param(data.brightness, -100.0, 100.0);
    let ci = param(data.contrast, -100.0, 100.0);
    let contrast_factor = if ci == 0.0 {
        1.0
    } else if ci > 0.0 {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "ci clamped to 0..=100 above"
        )]
        let idx = ci as usize;
        CONTRAST_MAP[idx] + 1.0
    } else {
        ci / 100.0 + 1.0
    };
    let si = param(data.saturation, -100.0, 100.0);
    let saturation_factor = if si == 0.0 {
        1.0
    } else if si > 0.0 {
        1.0 + (3.0 * si / 100.0)
    } else {
        si / 100.0 + 1.0
    };
    let hue_rad = param(data.hue, -180.0, 180.0).to_radians();
    let result = adjust_matrix(brightness, contrast_factor, saturation_factor, hue_rad);
    let mut matrix = [0.0f32; 20];
    for (i, row) in result.iter().take(4).enumerate() {
        for (j, v) in row.iter().enumerate() {
            #[allow(
                clippy::cast_possible_truncation,
                reason = "matrix values are canvas-bounded color factors"
            )]
            {
                matrix[i * 5 + j] = *v as f32;
            }
        }
    }
    swf::Filter::ColorMatrixFilter(Box::new(swf::ColorMatrixFilter { matrix }))
}

/// Convert an element's parsed `<filters>` to SWF filters.
/// `None` gates (unknown filter kind); an empty vec means the
/// element carries no filters. Drop-shadow defaults are the
/// paired-export ones (angle 45°, color black opaque, distance
/// 0, strength 1, quality 3 passes, composite source on);
/// glow/blur defaults are Animate's (blur 5, quality 1,
/// strength 1, glow color red). A present-but-malformed glow
/// or bevel color gates (drop shadow keeps swallow-to-black).
pub(crate) fn element_filters(element: &flex_xfl::TimelineElement) -> Option<Vec<swf::Filter>> {
    let mut out = Vec::with_capacity(element.filters.len());
    for entry in &element.filters {
        let filter = match &entry.kind {
            flex_xfl::FilterKind::DropShadow(data) => drop_shadow(data),
            flex_xfl::FilterKind::Glow(data) => glow(data),
            flex_xfl::FilterKind::Blur(data) => blur(data),
            flex_xfl::FilterKind::Bevel(data) => bevel(data),
            flex_xfl::FilterKind::GradientBevel(data) => gradient_filter(data, false),
            flex_xfl::FilterKind::GradientGlow(data) => gradient_filter(data, true),
            flex_xfl::FilterKind::AdjustColor(data) => Some(adjust_color(data)),
            flex_xfl::FilterKind::Unknown(_) => return None,
        }?;
        out.push(filter);
    }
    Some(out)
}
