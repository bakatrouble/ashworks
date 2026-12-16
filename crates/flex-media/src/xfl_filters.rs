#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "filter byte fields round before casting; canvas-bounded values"
)]
//! Element filter lowering (`<filters>` -> SWF filters):
//! drop shadow (slice-4 paired defaults), glow and blur
//! (Animate paired defaults). Unknown kinds gate.

/// Pass count from an authored `quality` (rounded, clamped
/// to the 5-bit field; `default` when absent).
fn filter_passes(quality: Option<f64>, default: f64) -> Option<u8> {
    u8::try_from(quality.unwrap_or(default).round().clamp(0.0, 31.0) as i32).ok()
}

/// Alpha byte from an authored 0..1 alpha (absent = opaque).
fn filter_alpha(alpha: Option<f64>) -> u8 {
    (alpha.unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Convert an element's parsed `<filters>` to SWF filters.
/// `None` gates (unknown filter kind); an empty vec means the
/// element carries no filters. Drop-shadow defaults are the
/// paired-export ones (angle 45°, color black opaque, distance
/// 0, strength 1, quality 3 passes, composite source on);
/// glow/blur defaults are Animate's (blur 5, quality 1,
/// strength 1, glow color red). A present-but-malformed glow
/// color gates (drop shadow keeps its swallow-to-black).
pub(crate) fn element_filters(element: &flex_xfl::TimelineElement) -> Option<Vec<swf::Filter>> {
    if element.filters.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::with_capacity(element.filters.len());
    for entry in &element.filters {
        match &entry.kind {
            flex_xfl::FilterKind::DropShadow(data) => {
                let (r, g, b) = data
                    .color
                    .as_deref()
                    .and_then(crate::xfl::parse_color)
                    .unwrap_or((0, 0, 0));
                let alpha = filter_alpha(data.alpha);
                let passes = filter_passes(data.quality, 3.0)?;
                let mut flags = swf::DropShadowFilterFlags::from_passes(passes);
                flags.set(
                    swf::DropShadowFilterFlags::COMPOSITE_SOURCE,
                    !data.hide_object,
                );
                flags.set(swf::DropShadowFilterFlags::KNOCKOUT, data.knockout);
                flags.set(swf::DropShadowFilterFlags::INNER_SHADOW, data.inner);
                out.push(swf::Filter::DropShadowFilter(Box::new(
                    swf::DropShadowFilter {
                        color: swf::Color { r, g, b, a: alpha },
                        blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(0.0)),
                        blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(0.0)),
                        angle: swf::Fixed16::from_f64(data.angle.unwrap_or(45.0).to_radians()),
                        distance: swf::Fixed16::from_f64(data.distance.unwrap_or(0.0)),
                        strength: swf::Fixed8::from_f64(data.strength.unwrap_or(1.0)),
                        flags,
                    },
                )));
            }
            flex_xfl::FilterKind::Glow(data) => {
                let (r, g, b) = match data.color.as_deref() {
                    None => (255, 0, 0),
                    Some(hex) => crate::xfl::parse_color(hex)?,
                };
                let alpha = filter_alpha(data.alpha);
                let passes = filter_passes(data.quality, 1.0)?;
                let mut flags = swf::GlowFilterFlags::from_passes(passes);
                flags.set(swf::GlowFilterFlags::COMPOSITE_SOURCE, true);
                flags.set(swf::GlowFilterFlags::INNER_GLOW, data.inner);
                flags.set(swf::GlowFilterFlags::KNOCKOUT, data.knockout);
                out.push(swf::Filter::GlowFilter(Box::new(swf::GlowFilter {
                    color: swf::Color { r, g, b, a: alpha },
                    blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(5.0)),
                    blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(5.0)),
                    strength: swf::Fixed8::from_f64(data.strength.unwrap_or(1.0)),
                    flags,
                })));
            }
            flex_xfl::FilterKind::Blur(data) => {
                let passes = filter_passes(data.quality, 1.0)?;
                out.push(swf::Filter::BlurFilter(Box::new(swf::BlurFilter {
                    blur_x: swf::Fixed16::from_f64(data.blur_x.unwrap_or(5.0)),
                    blur_y: swf::Fixed16::from_f64(data.blur_y.unwrap_or(5.0)),
                    flags: swf::BlurFilterFlags::from_passes(passes),
                })));
            }
            flex_xfl::FilterKind::Unknown(_) => return None,
        }
    }
    Some(out)
}
