// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter identity normalization for tween
//! sampling (Java `FilterTweenDetector.normalizeIdentity`,
//! `FilterTweenDetector.java:262-288`).

use flex_xfl::{FilterKind, TimelineElement};

use super::filter_tween_detector::FilterChannel;

/// Identity-normalize an element's filters:
/// recognized channels have their numeric /
/// color fields cleared (Java
/// `normalizeIdentity` attribute removal).
#[must_use]
pub fn normalize_identity(
    element: &TimelineElement,
    channels: &[FilterChannel],
) -> TimelineElement {
    let mut normalized = element.clone();
    for (entry, channel) in normalized.filters.iter_mut().zip(channels) {
        match (&mut entry.kind, channel.prefix) {
            (FilterKind::Blur(d), "Blur") => {
                d.blur_x = None;
                d.blur_y = None;
            }
            (FilterKind::Glow(d), "Glow") => {
                d.blur_x = None;
                d.blur_y = None;
                d.strength = None;
                d.color = None;
                d.alpha = None;
            }
            (FilterKind::DropShadow(d), "DropShadow") => {
                d.blur_x = None;
                d.blur_y = None;
                d.strength = None;
                d.angle = None;
                d.distance = None;
                d.color = None;
                d.alpha = None;
            }
            (FilterKind::Bevel(d), "Bevel") => {
                d.blur_x = None;
                d.blur_y = None;
                d.strength = None;
                d.angle = None;
                d.distance = None;
                d.shadow_color = None;
                d.shadow_alpha = None;
                d.highlight_color = None;
                d.highlight_alpha = None;
            }
            (FilterKind::GradientBevel(d) | FilterKind::GradientGlow(d), _) => {
                d.blur_x = None;
                d.blur_y = None;
                d.strength = None;
                d.angle = None;
                d.distance = None;
                for stop in &mut d.entries {
                    stop.color = None;
                    stop.alpha = None;
                    stop.ratio = None;
                }
            }
            (FilterKind::AdjustColor(d), "AdjustColor") => {
                d.brightness = None;
                d.contrast = None;
                d.saturation = None;
                d.hue = None;
            }
            _ => {}
        }
    }
    normalized
}
