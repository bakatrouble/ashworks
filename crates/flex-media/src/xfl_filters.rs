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
            flex_xfl::FilterKind::Unknown(_) => return None,
        }?;
        out.push(filter);
    }
    Some(out)
}
