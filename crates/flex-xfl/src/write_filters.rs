// SPDX-License-Identifier: LGPL-3.0-or-later
//! `<filters>` emission for timeline
//! elements (FFDec `convertFilter`,
//! `XFLConverter.java:1555-1691`).

use std::fmt::Write as _;

use crate::filters::{
    AdjustColorData, BevelData, BlurData, DropShadowData, FilterEntry, FilterKind, GlowData,
    GradientFilterData,
};
use crate::model::RawAttrs;
use crate::write::{fmt_num, write_attrs};

fn bool_attr(attrs: &mut RawAttrs, name: &str, value: bool) {
    if value && !attrs.contains_key(name) {
        attrs.insert(name.to_string(), "true".to_string());
    }
}

fn num_fields(attrs: &mut RawAttrs, fields: &[(&str, Option<f64>)]) {
    for (name, value) in fields {
        if let Some(value) = value {
            attrs
                .entry((*name).to_string())
                .or_insert_with(|| fmt_num(*value));
        }
    }
}

fn str_fields(attrs: &mut RawAttrs, fields: &[(&str, &Option<String>)]) {
    for (name, value) in fields {
        if let Some(value) = value {
            attrs
                .entry((*name).to_string())
                .or_insert_with(|| value.clone());
        }
    }
}

fn common_filter_fields(
    attrs: &mut RawAttrs,
    blur_x: Option<f64>,
    blur_y: Option<f64>,
    quality: Option<f64>,
) {
    num_fields(
        attrs,
        &[("blurX", blur_x), ("blurY", blur_y), ("quality", quality)],
    );
}

fn drop_shadow_attrs(entry: &FilterEntry, data: &DropShadowData) -> RawAttrs {
    let mut attrs = entry.raw_attrs.clone();
    common_filter_fields(&mut attrs, data.blur_x, data.blur_y, data.quality);
    num_fields(
        &mut attrs,
        &[
            ("angle", data.angle),
            ("distance", data.distance),
            ("strength", data.strength),
            ("alpha", data.alpha),
        ],
    );
    bool_attr(&mut attrs, "knockout", data.knockout);
    bool_attr(&mut attrs, "inner", data.inner);
    bool_attr(&mut attrs, "hideObject", data.hide_object);
    str_fields(&mut attrs, &[("color", &data.color)]);
    attrs
}

fn glow_attrs(entry: &FilterEntry, data: &GlowData) -> RawAttrs {
    let mut attrs = entry.raw_attrs.clone();
    common_filter_fields(&mut attrs, data.blur_x, data.blur_y, data.quality);
    num_fields(
        &mut attrs,
        &[("strength", data.strength), ("alpha", data.alpha)],
    );
    bool_attr(&mut attrs, "inner", data.inner);
    bool_attr(&mut attrs, "knockout", data.knockout);
    str_fields(&mut attrs, &[("color", &data.color)]);
    attrs
}

fn blur_attrs(entry: &FilterEntry, data: &BlurData) -> RawAttrs {
    let mut attrs = entry.raw_attrs.clone();
    common_filter_fields(&mut attrs, data.blur_x, data.blur_y, data.quality);
    attrs
}

fn bevel_attrs(entry: &FilterEntry, data: &BevelData) -> RawAttrs {
    let mut attrs = entry.raw_attrs.clone();
    common_filter_fields(&mut attrs, data.blur_x, data.blur_y, data.quality);
    num_fields(
        &mut attrs,
        &[
            ("angle", data.angle),
            ("distance", data.distance),
            ("strength", data.strength),
            ("highlightAlpha", data.highlight_alpha),
            ("shadowAlpha", data.shadow_alpha),
        ],
    );
    bool_attr(&mut attrs, "knockout", data.knockout);
    str_fields(
        &mut attrs,
        &[
            ("type", &data.bevel_type),
            ("highlightColor", &data.highlight_color),
            ("shadowColor", &data.shadow_color),
        ],
    );
    attrs
}

fn adjust_color_attrs(entry: &FilterEntry, data: &AdjustColorData) -> RawAttrs {
    let mut attrs = entry.raw_attrs.clone();
    num_fields(
        &mut attrs,
        &[
            ("brightness", data.brightness),
            ("contrast", data.contrast),
            ("saturation", data.saturation),
            ("hue", data.hue),
        ],
    );
    attrs
}

fn gradient_filter_xml(
    tag: &str,
    entry: &FilterEntry,
    data: &GradientFilterData,
    out: &mut String,
) {
    let mut attrs = entry.raw_attrs.clone();
    common_filter_fields(&mut attrs, data.blur_x, data.blur_y, data.quality);
    num_fields(
        &mut attrs,
        &[
            ("angle", data.angle),
            ("distance", data.distance),
            ("strength", data.strength),
        ],
    );
    bool_attr(&mut attrs, "knockout", data.knockout);
    str_fields(&mut attrs, &[("type", &data.bevel_type)]);
    let _ = write!(out, "<{tag}");
    write_attrs(out, &attrs);
    out.push('>');
    for stop in &data.entries {
        out.push_str("<GradientEntry");
        let mut stop_attrs = RawAttrs::new();
        str_fields(&mut stop_attrs, &[("color", &stop.color)]);
        num_fields(
            &mut stop_attrs,
            &[("alpha", stop.alpha), ("ratio", stop.ratio)],
        );
        write_attrs(out, &stop_attrs);
        out.push_str("/>");
    }
    let _ = write!(out, "</{tag}>");
}

fn filter_entry_xml(entry: &FilterEntry, out: &mut String) {
    let (tag, attrs) = match &entry.kind {
        FilterKind::DropShadow(data) => ("DropShadowFilter", drop_shadow_attrs(entry, data)),
        FilterKind::Glow(data) => ("GlowFilter", glow_attrs(entry, data)),
        FilterKind::Blur(data) => ("BlurFilter", blur_attrs(entry, data)),
        FilterKind::Bevel(data) => ("BevelFilter", bevel_attrs(entry, data)),
        FilterKind::GradientBevel(data) => {
            gradient_filter_xml("GradientBevelFilter", entry, data, out);
            return;
        }
        FilterKind::GradientGlow(data) => {
            gradient_filter_xml("GradientGlowFilter", entry, data, out);
            return;
        }
        FilterKind::AdjustColor(data) => ("AdjustColorFilter", adjust_color_attrs(entry, data)),
        FilterKind::Unknown(name) => (name.as_str(), entry.raw_attrs.clone()),
    };
    let _ = write!(out, "<{tag}");
    write_attrs(out, &attrs);
    out.push_str("/>");
}

/// `<filters>` block for one element (FFDec
/// `convertFilter`, `XFLConverter.java:1555-1691`).
pub(crate) fn filters_xml(filters: &[FilterEntry], out: &mut String) {
    if filters.is_empty() {
        return;
    }
    out.push_str("<filters>");
    for entry in filters {
        filter_entry_xml(entry, out);
    }
    out.push_str("</filters>");
}
