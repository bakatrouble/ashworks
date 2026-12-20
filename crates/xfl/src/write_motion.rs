// SPDX-License-Identifier: LGPL-3.0-or-later
//! `<motionObjectXML><AnimationCore>` emission
//! for motion-object frames (Java
//! `MotionTweenDetector` writer structure):
//! TimeMaps, metadata/Settings, and property
//! containers (`Basic_Motion`, `Transformation`,
//! `Colors`, `Filters`) grouped by property id.
//! Emission is genco-xml tokens (see
//! `write_tokens`).

use genco_lang_xml::Tokens;

use crate::model::RawAttrs;
use crate::motion_object::{MotionObject, MotionProperty};
use crate::write_tokens::{Attr, attrs_of, concat, container, element, empty, pair};

#[expect(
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

fn property_xml(prop: &MotionProperty) -> Tokens {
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
    let open_attrs = attrs_of(&attrs);
    if prop.keyframes.is_empty() {
        return empty("Property", &open_attrs);
    }
    let keyframes: Vec<Tokens> = prop
        .keyframes
        .iter()
        .map(|key| {
            let mut key_attrs: Vec<Attr> =
                vec![pair("timevalue", &fmt_num(key.time)), pair("roving", "0")];
            if let Some(value) = key.color_value {
                key_attrs.push(pair("value", &format!("0x{value:08x}")));
            } else if key.gradient_colors.is_some() || key.gradient_indexes.is_some() {
                if let Some(colors) = &key.gradient_colors {
                    let packed = colors
                        .iter()
                        .map(|c| format!("0x{c:08x}"))
                        .collect::<Vec<_>>()
                        .join(",");
                    key_attrs.push(pair("colors", &packed));
                }
                if let Some(indexes) = &key.gradient_indexes {
                    let packed = indexes
                        .iter()
                        .map(u8::to_string)
                        .collect::<Vec<_>>()
                        .join(",");
                    key_attrs.push(pair("indexes", &packed));
                }
            } else {
                key_attrs.push(pair("anchor", &point(0.0, key.anchor)));
                key_attrs.push(pair("previous", &point(key.previous.0, key.previous.1)));
                key_attrs.push(pair("next", &point(key.next.0, key.next.1)));
            }
            empty("Keyframe", &key_attrs)
        })
        .collect();
    element("Property", &open_attrs, &concat(&keyframes))
}

fn container_of(id: &str, props: &[&MotionProperty]) -> Tokens {
    if props.is_empty() {
        return Tokens::new();
    }
    let children: Vec<Tokens> = props.iter().map(|prop| property_xml(prop)).collect();
    container("PropertyContainer", &[pair("id", id)], &children)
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
#[expect(
    clippy::too_many_lines,
    reason = "mirrors the Java AnimationCore writer orchestration"
)]
pub(crate) fn motion_object_xml(mo: &MotionObject) -> Tokens {
    let mut core_parts: Vec<Tokens> = Vec::new();
    for map in &mo.time_maps {
        if map.intervals != 0 {
            core_parts.push(empty(
                "TimeMap",
                &[
                    pair("strength", &map.strength.to_string()),
                    pair("type", &map.type_name),
                    pair("intervals", &map.intervals.to_string()),
                ],
            ));
        } else {
            core_parts.push(empty(
                "TimeMap",
                &[
                    pair("strength", &map.strength.to_string()),
                    pair("type", &map.type_name),
                ],
            ));
        }
    }
    core_parts.push(container(
        "metadata",
        &[],
        &[
            container(
                "names",
                &[],
                &[empty("name", &[pair("langID", "en_US"), pair("value", "")])],
            ),
            empty(
                "Settings",
                &[
                    pair("orientToPath", &fmt_num(mo.settings.orient_to_path)),
                    pair(
                        "xformPtXOffsetPct",
                        &fmt_num(mo.settings.xform_pt_x_offset_pct),
                    ),
                    pair(
                        "xformPtYOffsetPct",
                        &fmt_num(mo.settings.xform_pt_y_offset_pct),
                    ),
                    pair(
                        "xformPtZOffsetPixels",
                        &fmt_num(mo.settings.xform_pt_z_offset_px),
                    ),
                ],
            ),
        ],
    ));
    let mut head_parts: Vec<Tokens> = Vec::new();
    let basic: Vec<&MotionProperty> = mo
        .properties
        .iter()
        .filter(|p| p.id.starts_with("Motion_") || p.id == "Rotation_Z")
        .collect();
    head_parts.push(container_of("Basic_Motion", &basic));
    let transform: Vec<&MotionProperty> = mo
        .properties
        .iter()
        .filter(|p| p.id.starts_with("Skew_") || p.id.starts_with("Scale_"))
        .collect();
    head_parts.push(container_of("Transformation", &transform));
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
        head_parts.push(container(
            "PropertyContainer",
            &[pair("id", "Colors")],
            &[
                container_of("Advanced_ColorXform", &adv_color),
                container_of("Alpha_ColorXform", &alpha),
            ],
        ));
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
        let groups: Vec<Tokens> = filter_groups
            .iter()
            .map(|(prefix, group)| container_of(&format!("{prefix}_Filter"), group))
            .collect();
        head_parts.push(container(
            "PropertyContainer",
            &[pair("id", "Filters")],
            &groups,
        ));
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
            head_parts.push(property_xml(prop));
        }
    }
    core_parts.push(container(
        "PropertyContainer",
        &[pair("id", "headContainer")],
        &head_parts,
    ));
    container(
        "motionObjectXML",
        &[],
        &[element(
            "AnimationCore",
            &[
                pair("TimeScale", &fmt_num(mo.time_scale)),
                pair("Version", "1"),
                pair("duration", &fmt_num(mo.duration)),
            ],
            &concat(&core_parts),
        )],
    )
}
