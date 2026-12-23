// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter channel read walk of
//! `FilterTweenDetector.read` (split of
//! `filter_tween_detector` for the layout limit).

use std::collections::HashSet;

use ash_xfl::{
    AdjustColorData, BevelData, BlurData, DropShadowData, FilterEntry, FilterKind, GlowData,
    GradientFilterData,
};

use super::filter_tween_detector::FilterChannel;
use super::filter_tween_values::{channel_values, quality_setting};

fn flag(value: bool) -> String {
    if value {
        "1".to_string()
    } else {
        "0".to_string()
    }
}

/// Mutable state of the filter channel read.
pub(crate) struct FilterReadWalk {
    result: Vec<FilterChannel>,
    seen: HashSet<&'static str>,
    offset: usize,
}

impl FilterReadWalk {
    /// Seeds the read walk (Java `offset` starts
    /// at 14).
    pub(crate) fn new() -> Self {
        Self {
            result: Vec::new(),
            seen: HashSet::new(),
            offset: 14,
        }
    }

    /// Reads all entries into channels.
    pub(crate) fn run(&mut self, entries: &[FilterEntry]) -> Option<Vec<FilterChannel>> {
        for entry in entries {
            if entry
                .raw_attrs
                .get("isEnabled")
                .is_some_and(|v| v == "false")
            {
                return None;
            }
            match &entry.kind {
                FilterKind::AdjustColor(data) => self.adjust_color(data)?,
                FilterKind::Blur(data) => self.blur(data)?,
                FilterKind::Glow(data) => self.glow(data)?,
                FilterKind::DropShadow(data) => self.drop_shadow(data)?,
                FilterKind::Bevel(data) => self.bevel(data)?,
                FilterKind::GradientBevel(data) => self.gradient(data, "GradientBevel")?,
                FilterKind::GradientGlow(data) => self.gradient(data, "GradientGlow")?,
                FilterKind::Unknown(_) => return None,
            }
        }
        Some(std::mem::take(&mut self.result))
    }

    /// AdjustColor arm.
    fn adjust_color(&mut self, data: &AdjustColorData) -> Option<()> {
        if !self.seen.insert("AdjustColor") {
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
        self.result.push(FilterChannel {
            prefix: "AdjustColor",
            numeric: &["brightness", "contrast", "saturation", "hue"],
            colors: &[],
            values,
            tolerances: vec![1.0; 4],
            offset: self.offset,
            gradient_stops: 0,
            settings: Vec::new(),
        });
        self.offset += 4;
        Some(())
    }

    /// Blur arm.
    fn blur(&mut self, data: &BlurData) -> Option<()> {
        if !self.seen.insert("Blur") {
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
        let off = self.offset;
        self.offset += values.len();
        self.result.push(FilterChannel {
            prefix: "Blur",
            numeric: &["blurX", "blurY"],
            colors: &[],
            values,
            tolerances,
            offset: off,
            gradient_stops: 0,
            settings: vec![("Quality", quality.to_string())],
        });
        Some(())
    }

    /// Glow arm.
    fn glow(&mut self, data: &GlowData) -> Option<()> {
        if !self.seen.insert("Glow") {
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
        let off = self.offset;
        self.offset += values.len();
        self.result.push(FilterChannel {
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
        Some(())
    }

    /// DropShadow arm.
    fn drop_shadow(&mut self, data: &DropShadowData) -> Option<()> {
        if !self.seen.insert("DropShadow") {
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
        let off = self.offset;
        self.offset += values.len();
        self.result.push(FilterChannel {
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
        Some(())
    }

    /// Bevel arm.
    fn bevel(&mut self, data: &BevelData) -> Option<()> {
        if !self.seen.insert("Bevel") {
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
        let off = self.offset;
        self.offset += values.len();
        self.result.push(FilterChannel {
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
        Some(())
    }

    /// GradientBevel/GradientGlow arm.
    fn gradient(&mut self, data: &GradientFilterData, prefix: &'static str) -> Option<()> {
        if !self.seen.insert(prefix) {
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
        let off = self.offset;
        self.offset += values.len();
        self.result.push(FilterChannel {
            prefix,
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
        Some(())
    }
}
