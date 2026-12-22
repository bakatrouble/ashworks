// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter channel extraction for tween
//! detection (Java `FilterTweenDetector.read`
//! / `changing` / `normalizeIdentity`,
//! `FilterTweenDetector.java:28-331` subset),
//! ported onto the typed flex-xfl
//! `FilterEntry` model instead of XML attrs.
//!
//! Deviations (documented): the Java XML
//! attribute allow-list check has no model
//! equivalent (typed fields are the
//! allow-list); absent numeric attributes use
//! the Java defaults (blur 4, strength 1,
//! angle 45, distance 5, quality 1).
//! `write` (motion-object property curves,
//! lines 333-430) is deferred with the
//! MotionTweenDetector slice; `tolerance`
//! and `strengthPercent` are ported for it.

use std::collections::HashSet;

pub(crate) use super::filter_tween_values::{channel_values, quality_setting};

pub use super::filter_tween_identity::normalize_identity;

use ash_xfl::{FilterEntry, FilterKind};

/// One recognized filter's numeric channels
/// (Java `FilterTweenDetector.Filter`).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterChannel {
    /// Native container prefix (`Blur`, `Glow`, ...).
    pub prefix: &'static str,
    /// Numeric attribute names in channel order.
    pub numeric: &'static [&'static str],
    /// Color attribute names in channel order.
    pub colors: &'static [&'static str],
    /// Channel values (strength scaled x100).
    pub values: Vec<f64>,
    /// Per-value tolerances.
    pub tolerances: Vec<f64>,
    /// Offset of `values[0]` in the sample
    /// value vector (Java `offset`, from 14).
    pub offset: usize,
    /// Gradient stop count (0 = not gradient).
    pub gradient_stops: usize,
    /// Discrete settings (name, integer value).
    pub settings: Vec<(&'static str, String)>,
}

/// Read filter channels from typed model
/// entries (Java `FilterTweenDetector.read`).
/// Returns `None` when any entry is not a
/// recognized native channel (Java `null`).
#[must_use]
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "flat dispatch kept together so every case is auditable in one place"
)]
pub fn read(entries: &[FilterEntry]) -> Option<Vec<FilterChannel>> {
    let mut result = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut offset = 14_usize;
    for entry in entries {
        if entry
            .raw_attrs
            .get("isEnabled")
            .is_some_and(|v| v == "false")
        {
            return None;
        }
        match &entry.kind {
            FilterKind::AdjustColor(data) => {
                if !seen.insert("AdjustColor") {
                    return None;
                }
                let raw = [data.brightness, data.contrast, data.saturation, data.hue];
                let mut values = Vec::with_capacity(4);
                for (c, value) in raw.iter().enumerate() {
                    let value = value.unwrap_or(0.0);
                    let limit = if c == 3 { 180.0 } else { 100.0 };
                    if !value.is_finite() || value.fract() != 0.0 || value.abs() > limit {
                        return None;
                    }
                    values.push(value);
                }
                result.push(FilterChannel {
                    prefix: "AdjustColor",
                    numeric: &["brightness", "contrast", "saturation", "hue"],
                    colors: &[],
                    values,
                    tolerances: vec![1.0; 4],
                    offset,
                    gradient_stops: 0,
                    settings: Vec::new(),
                });
                offset += 4;
            }
            FilterKind::Blur(data) => {
                if !seen.insert("Blur") {
                    return None;
                }
                let quality = quality_setting(data.quality)?;
                let (values, tolerances) = channel_values(
                    &["blurX", "blurY"],
                    &[],
                    &[data.blur_x, data.blur_y],
                    &[],
                    &[],
                    &[],
                )?;
                let off = offset;
                offset += values.len();
                result.push(FilterChannel {
                    prefix: "Blur",
                    numeric: &["blurX", "blurY"],
                    colors: &[],
                    values,
                    tolerances,
                    offset: off,
                    gradient_stops: 0,
                    settings: vec![("Quality", quality.to_string())],
                });
            }
            FilterKind::Glow(data) => {
                if !seen.insert("Glow") {
                    return None;
                }
                let quality = quality_setting(data.quality)?;
                let (values, tolerances) = channel_values(
                    &["blurX", "blurY", "strength"],
                    &["color"],
                    &[data.blur_x, data.blur_y, data.strength],
                    &[(data.color.clone(), data.alpha)],
                    &["#FF0000"],
                    &[],
                )?;
                let off = offset;
                offset += values.len();
                result.push(FilterChannel {
                    prefix: "Glow",
                    numeric: &["blurX", "blurY", "strength"],
                    colors: &["color"],
                    values,
                    tolerances,
                    offset: off,
                    gradient_stops: 0,
                    settings: vec![
                        ("Quality", quality.to_string()),
                        ("Knockout", flag(data.knockout)),
                        ("InnerGlow", flag(data.inner)),
                    ],
                });
            }
            FilterKind::DropShadow(data) => {
                if !seen.insert("DropShadow") {
                    return None;
                }
                let quality = quality_setting(data.quality)?;
                let (values, tolerances) = channel_values(
                    &["blurX", "blurY", "strength", "angle", "distance"],
                    &["color"],
                    &[
                        data.blur_x,
                        data.blur_y,
                        data.strength,
                        data.angle,
                        data.distance,
                    ],
                    &[(data.color.clone(), data.alpha)],
                    &["#000000"],
                    &[],
                )?;
                let off = offset;
                offset += values.len();
                result.push(FilterChannel {
                    prefix: "DropShadow",
                    numeric: &["blurX", "blurY", "strength", "angle", "distance"],
                    colors: &["color"],
                    values,
                    tolerances,
                    offset: off,
                    gradient_stops: 0,
                    settings: vec![
                        ("Quality", quality.to_string()),
                        ("Knockout", flag(data.knockout)),
                        ("InnerShadow", flag(data.inner)),
                        ("HideObject", flag(data.hide_object)),
                    ],
                });
            }
            FilterKind::Bevel(data) => {
                if !seen.insert("Bevel") {
                    return None;
                }
                if data.bevel_type.as_deref().is_some_and(|t| t != "inner") {
                    return None;
                }
                let quality = quality_setting(data.quality)?;
                let (values, tolerances) = channel_values(
                    &["blurX", "blurY", "strength", "angle", "distance"],
                    &["shadowColor", "highlightColor"],
                    &[
                        data.blur_x,
                        data.blur_y,
                        data.strength,
                        data.angle,
                        data.distance,
                    ],
                    &[
                        (data.shadow_color.clone(), data.shadow_alpha),
                        (data.highlight_color.clone(), data.highlight_alpha),
                    ],
                    &["#000000", "#FFFFFF"],
                    &[],
                )?;
                let off = offset;
                offset += values.len();
                result.push(FilterChannel {
                    prefix: "Bevel",
                    numeric: &["blurX", "blurY", "strength", "angle", "distance"],
                    colors: &["shadowColor", "highlightColor"],
                    values,
                    tolerances,
                    offset: off,
                    gradient_stops: 0,
                    settings: vec![
                        ("Quality", quality.to_string()),
                        ("Knockout", flag(data.knockout)),
                        ("Type", "0".to_string()),
                    ],
                });
            }
            FilterKind::GradientBevel(data) | FilterKind::GradientGlow(data) => {
                let prefix = if matches!(entry.kind, FilterKind::GradientBevel(_)) {
                    "GradientBevel"
                } else {
                    "GradientGlow"
                };
                if !seen.insert(prefix) {
                    return None;
                }
                if data.entries.is_empty() || data.entries.len() > 255 {
                    return None;
                }
                let type_value = match data.bevel_type.as_deref() {
                    None | Some("inner") => 0,
                    Some("outer") => 1,
                    Some("full") => 2,
                    _ => return None,
                };
                let quality = quality_setting(data.quality)?;
                let stops = data.entries.len();
                let (values, tolerances) = channel_values(
                    &["blurX", "blurY", "strength", "angle", "distance"],
                    &[],
                    &[
                        data.blur_x,
                        data.blur_y,
                        data.strength,
                        data.angle,
                        data.distance,
                    ],
                    &[],
                    &[],
                    &data.entries,
                )?;
                let off = offset;
                offset += values.len();
                result.push(FilterChannel {
                    prefix: if prefix == "GradientBevel" {
                        "GradientBevel"
                    } else {
                        "GradientGlow"
                    },
                    numeric: &["blurX", "blurY", "strength", "angle", "distance"],
                    colors: &[],
                    values,
                    tolerances,
                    offset: off,
                    gradient_stops: stops,
                    settings: vec![
                        ("Quality", quality.to_string()),
                        ("Knockout", flag(data.knockout)),
                        ("Type", type_value.to_string()),
                    ],
                });
            }
            FilterKind::Unknown(_) => return None,
        }
    }
    Some(result)
}

fn flag(value: bool) -> String {
    if value {
        "1".to_string()
    } else {
        "0".to_string()
    }
}

/// Whether any filter channel (value index
/// from index 14) changes across the sample range
/// (Java `FilterTweenDetector.changing`).
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "exact channel equality for change detection by design"
)]
pub fn changing(samples_values: &[&[f64]], start: usize, end: usize) -> bool {
    let first = samples_values[start];
    for values in &samples_values[start + 1..=end] {
        for (offset, &first_c) in first[14..].iter().enumerate() {
            let c = 14 + offset;
            if values.get(c).copied().unwrap_or(0.0) != first_c {
                return true;
            }
        }
    }
    false
}

/// Per-component tolerance for a filter
/// channel component (Java
/// `FilterTweenDetector.tolerance`).
///
/// # Panics
/// Panics when no channel covers the
/// component (Java `IllegalArgumentException`).
#[must_use]
pub fn tolerance(channel: &FilterChannel, component: usize) -> f64 {
    channel.tolerances[component - channel.offset]
}

/// Native CS6 strength percent for a scaled
/// strength value, or -1 (Java
/// `strengthPercent`, lines 327-331).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "fixed8 strength quantization (round/truncate)"
)]
pub fn strength_percent(value: f64) -> i64 {
    let fixed = (value * 256.0 / 100.0).round() as i64;
    let percent = (fixed as f64 * 100.0 / 256.0).ceil() as i64;
    if (percent as f64 * 256.0 / 100.0).floor() as i64 == fixed {
        percent
    } else {
        -1
    }
}
