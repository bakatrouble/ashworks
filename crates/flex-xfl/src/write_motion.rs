// SPDX-License-Identifier: LGPL-3.0-or-later
//! `<motionObjectXML><AnimationCore>` emission
//! for motion-object frames (Java
//! `MotionTweenDetector` writer structure):
//! TimeMaps, metadata/Settings, and property
//! containers (`Basic_Motion`, `Transformation`,
//! `Colors`, `Filters`) grouped by property id.

use std::fmt::Write as _;

use crate::model::RawAttrs;
use crate::motion_object::{MotionObject, MotionProperty};
use crate::write::escape_attr;

#[allow(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    reason = "integral millisecond/point values print as integers (Java BigDecimal)"
)]
fn fmt_num(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn point(time: f64, value: f64) -> String {
    format!("{},{}", fmt_num(time), fmt_num(value))
}

fn property_xml(prop: &MotionProperty, out: &mut String) {
    let mut attrs: RawAttrs = prop.raw_attrs.clone();
    attrs.insert("id".to_string(), prop.id.clone());
    attrs.insert(
        "enabled".to_string(),
        if prop.enabled { "1" } else { "0" }.to_string(),
    );
    if let Some(ignore) = prop.ignore_time_map {
        attrs.insert(
            "ignoreTimeMap".to_string(),
            if ignore { "1" } else { "0" }.to_string(),
        );
    }
    if let Some(index) = prop.time_map_index {
        attrs.insert("TimeMapIndex".to_string(), index.to_string());
    }
    out.push_str("<Property");
    for (name, value) in &attrs {
        let _ = write!(out, " {}=\"{}\"", name, escape_attr(value));
    }
    if prop.keyframes.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for key in &prop.keyframes {
        let _ = write!(
            out,
            "<Keyframe timevalue=\"{}\" roving=\"0\"",
            fmt_num(key.time)
        );
        if let Some(value) = key.color_value {
            let _ = write!(out, " value=\"0x{value:08x}\"");
        } else if key.gradient_colors.is_some() || key.gradient_indexes.is_some() {
            if let Some(colors) = &key.gradient_colors {
                let packed = colors
                    .iter()
                    .map(|c| format!("0x{c:08x}"))
                    .collect::<Vec<_>>()
                    .join(",");
                let _ = write!(out, " colors=\"{}\"", escape_attr(&packed));
            }
            if let Some(indexes) = &key.gradient_indexes {
                let packed = indexes
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                let _ = write!(out, " indexes=\"{}\"", escape_attr(&packed));
            }
        } else {
            let _ = write!(
                out,
                " anchor=\"{}\" previous=\"{}\" next=\"{}\"",
                escape_attr(&point(0.0, key.anchor)),
                escape_attr(&point(key.previous.0, key.previous.1)),
                escape_attr(&point(key.next.0, key.next.1))
            );
        }
        out.push_str("/>");
    }
    out.push_str("</Property>");
}

fn container(id: &str, props: &[&MotionProperty], out: &mut String) {
    if props.is_empty() {
        return;
    }
    let _ = write!(out, "<PropertyContainer id=\"{id}\">");
    for prop in props {
        property_xml(prop, out);
    }
    out.push_str("</PropertyContainer>");
}

const FILTER_PREFIXES: &[&str] = &[
    "Blur",
    "Glow",
    "DropShadow",
    "Bevel",
    "GradientGlow",
    "GradientBevel",
    "AdjustColor",
    "AdjColor",
];

fn filter_container_of(id: &str) -> Option<&'static str> {
    for prefix in FILTER_PREFIXES {
        if let Some(rest) = id.strip_prefix(prefix)
            && rest.starts_with('_')
        {
            return Some(match *prefix {
                "AdjColor" => "AdjustColor",
                other => other,
            });
        }
    }
    None
}

/// Serialize one frame's motion-object payload
/// (Java writer structure, lines 409-494).
#[allow(
    clippy::too_many_lines,
    reason = "mirrors the Java AnimationCore writer orchestration"
)]
pub(crate) fn motion_object_xml(mo: &MotionObject, out: &mut String) {
    out.push_str("<motionObjectXML>");
    let _ = write!(
        out,
        "<AnimationCore TimeScale=\"{}\" Version=\"1\" duration=\"{}\">",
        fmt_num(mo.time_scale),
        fmt_num(mo.duration)
    );
    for map in &mo.time_maps {
        if map.intervals != 0 {
            let _ = write!(
                out,
                "<TimeMap strength=\"{}\" type=\"{}\" intervals=\"{}\"/>",
                map.strength,
                escape_attr(&map.type_name),
                map.intervals
            );
        } else {
            let _ = write!(
                out,
                "<TimeMap strength=\"{}\" type=\"{}\"/>",
                map.strength,
                escape_attr(&map.type_name)
            );
        }
    }
    out.push_str("<metadata><names><name langID=\"en_US\" value=\"\"/></names>");
    let _ = write!(
        out,
        "<Settings orientToPath=\"{}\" xformPtXOffsetPct=\"{}\" xformPtYOffsetPct=\"{}\" xformPtZOffsetPixels=\"{}\"/>",
        fmt_num(mo.settings.orient_to_path),
        fmt_num(mo.settings.xform_pt_x_offset_pct),
        fmt_num(mo.settings.xform_pt_y_offset_pct),
        fmt_num(mo.settings.xform_pt_z_offset_px)
    );
    out.push_str("</metadata>");
    out.push_str("<PropertyContainer id=\"headContainer\">");
    let basic: Vec<&MotionProperty> = mo
        .properties
        .iter()
        .filter(|p| p.id.starts_with("Motion_") || p.id == "Rotation_Z")
        .collect();
    container("Basic_Motion", &basic, out);
    let transform: Vec<&MotionProperty> = mo
        .properties
        .iter()
        .filter(|p| p.id.starts_with("Skew_") || p.id.starts_with("Scale_"))
        .collect();
    container("Transformation", &transform, out);
    let adv_color: Vec<&MotionProperty> = mo
        .properties
        .iter()
        .filter(|p| p.id.starts_with("AdvClr_"))
        .collect();
    let alpha: Vec<&MotionProperty> = mo
        .properties
        .iter()
        .filter(|p| p.id == "Alpha_Amount")
        .collect();
    if !adv_color.is_empty() || !alpha.is_empty() {
        out.push_str("<PropertyContainer id=\"Colors\">");
        container("Advanced_ColorXform", &adv_color, out);
        container("Alpha_ColorXform", &alpha, out);
        out.push_str("</PropertyContainer>");
    }
    // Filters grouped by writer container prefix.
    let mut filter_groups: Vec<(&'static str, Vec<&MotionProperty>)> = Vec::new();
    for prop in &mo.properties {
        if let Some(prefix) = filter_container_of(&prop.id) {
            match filter_groups.iter_mut().find(|(p, _)| *p == prefix) {
                Some((_, group)) => group.push(prop),
                None => filter_groups.push((prefix, vec![prop])),
            }
        }
    }
    if !filter_groups.is_empty() {
        out.push_str("<PropertyContainer id=\"Filters\">");
        for (prefix, group) in &filter_groups {
            container(&format!("{prefix}_Filter"), group, out);
        }
        out.push_str("</PropertyContainer>");
    }
    // Properties outside the known groups stay at
    // head level (authored round-trip).
    let grouped: std::collections::HashSet<&str> = mo
        .properties
        .iter()
        .filter(|p| {
            p.id.starts_with("Motion_")
                || p.id == "Rotation_Z"
                || p.id.starts_with("Skew_")
                || p.id.starts_with("Scale_")
                || p.id.starts_with("AdvClr_")
                || p.id == "Alpha_Amount"
                || filter_container_of(&p.id).is_some()
        })
        .map(|p| p.id.as_str())
        .collect();
    for prop in &mo.properties {
        if !grouped.contains(prop.id.as_str()) {
            property_xml(prop, out);
        }
    }
    out.push_str("</PropertyContainer></AnimationCore></motionObjectXML>");
}
