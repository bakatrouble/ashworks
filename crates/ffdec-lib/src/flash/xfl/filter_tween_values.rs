// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter channel value extraction helpers
//! (Java `FilterTweenDetector.read` inner
//! numeric/color/gradient parsing,
//! `FilterTweenDetector.java:165-236` subset).

use flex_xfl::GradientEntryData;

fn parse_hex_color(hex: &str) -> Option<u32> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

pub(crate) fn channel_values(
    numeric: &'static [&'static str],
    colors: &'static [&'static str],
    raw_numeric: &[Option<f64>],
    raw_colors: &[(Option<String>, Option<f64>)],
    color_defaults: &[&str],
    entries: &[GradientEntryData],
) -> Option<(Vec<f64>, Vec<f64>)> {
    let mut values = Vec::new();
    let mut tolerances = Vec::new();
    for (i, name) in numeric.iter().enumerate() {
        let fallback = match *name {
            "strength" => 1.0,
            "angle" => 45.0,
            "distance" => 5.0,
            _ => 4.0,
        };
        let mut value = raw_numeric.get(i).copied().flatten().unwrap_or(fallback);
        let mut tolerance = 1.0 / 65536.0;
        if *name == "strength" {
            value *= 100.0;
            tolerance = 1.0;
        } else if *name == "angle" {
            tolerance = f64::to_degrees(1.0 / 65536.0);
        }
        if !value.is_finite() || (*name != "angle" && value < 0.0) {
            return None;
        }
        values.push(value);
        tolerances.push(tolerance);
    }
    for (i, _) in colors.iter().enumerate() {
        let (hex, alpha) = raw_colors.get(i).cloned().unwrap_or((None, None));
        let hex = hex.as_deref().unwrap_or(color_defaults[i]);
        let rgb = parse_hex_color(hex)?;
        let alpha = alpha.unwrap_or(1.0);
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return None;
        }
        values.push(f64::from((rgb >> 16) & 0xFF));
        values.push(f64::from((rgb >> 8) & 0xFF));
        values.push(f64::from(rgb & 0xFF));
        values.push((alpha * 255.0).round());
        tolerances.extend([1.0; 4]);
    }
    let mut previous_ratio = -1_i32;
    for entry in entries {
        let rgb = parse_hex_color(entry.color.as_deref()?)?;
        let alpha = entry.alpha.unwrap_or(1.0);
        let ratio = entry.ratio.unwrap_or(0.0);
        if !alpha.is_finite()
            || !(0.0..=1.0).contains(&alpha)
            || !ratio.is_finite()
            || !(0.0..=1.0).contains(&ratio)
        {
            return None;
        }
        #[expect(clippy::cast_possible_truncation, reason = "ratio in 0..=1 validated")]
        let index = (ratio * 255.0).round() as i32;
        if index < previous_ratio {
            return None;
        }
        previous_ratio = index;
        values.push(f64::from((rgb >> 16) & 0xFF));
        values.push(f64::from((rgb >> 8) & 0xFF));
        values.push(f64::from(rgb & 0xFF));
        values.push((alpha * 255.0).round());
        values.push(f64::from(index));
        tolerances.extend([1.0; 5]);
    }
    Some((values, tolerances))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "integer percent validated by fract check"
)]
pub(crate) fn quality_setting(quality: Option<f64>) -> Option<i64> {
    let value = quality.unwrap_or(1.0);
    if !value.is_finite() || value.fract() != 0.0 || !(1.0..=3.0).contains(&value) {
        return None;
    }
    Some(value as i64)
}
