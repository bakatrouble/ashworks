// SPDX-License-Identifier: LGPL-3.0-or-later
//! Edit-text conversion (Java `convertText`
//! edit branch, `XFLConverter.java:5549-5913`
//! subset).

use ash_xfl::{RawAttrs, TextData, TextRun, TimelineElement};

use ffdec_swf::tags::define_edit_text_tag::DefineEditTextTag;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::matrix::Matrix;

use super::context::Converter;
use super::filter_convert::convert_filters;
use super::shape::compose_matrices;
use super::text::{base_element, csm_settings, twip_to_pixel};
use super::text_layout::{FontInfo, font_info};
use ffdec_swf::types::filters::filter::Filter;

/// Font rendering state of an edit text.
struct EditFontState {
    mode: String,
    anti_alias: Option<(f32, f32)>,
    font_id: Option<i32>,
    info: FontInfo,
}

/// Resolves font rendering mode, anti-alias settings,
/// font id, and font info for an edit text.
fn edit_font_state(
    converter: &mut Converter<'_>,
    character_id: i32,
    det: &DefineEditTextTag,
) -> EditFontState {
    let mut mode = "standard".to_string();
    let mut anti_alias: Option<(f32, f32)> = None;
    if let Some((thickness, sharpness)) = csm_settings(converter, character_id) {
        if thickness == 0.0 && sharpness == 0.0 {
            mode.clear();
        } else {
            mode = "customThicknessSharpness".to_string();
        }
        anti_alias = Some((thickness, sharpness));
    }
    let font_id = if det.has_font {
        Some(det.font_id)
    } else if det.has_font_class {
        det.font_class
            .as_deref()
            .and_then(|class| converter.swf.get_character_by_class(class))
            .and_then(super::character::character_id)
    } else {
        None
    };
    let info = font_id.map_or_else(FontInfo::default, |id| font_info(converter, id));
    if info.small() {
        mode = "bitmap".to_string();
    }
    if !det.use_outlines {
        mode = "device".to_string();
    }
    EditFontState {
        mode,
        anti_alias,
        font_id,
        info,
    }
}

/// Element raw attrs plus pixel width/height of an edit text.
fn edit_text_raw_attrs(
    det: &DefineEditTextTag,
    mode: String,
    anti_alias: Option<(f32, f32)>,
) -> (RawAttrs, f64, f64) {
    let mut raw_attrs = RawAttrs::new();
    if det.auto_size {
        raw_attrs.insert("autoExpand".to_string(), "true".to_string());
    }
    if !mode.is_empty() {
        raw_attrs.insert("fontRenderingMode".to_string(), mode);
    }
    if let Some((thickness, sharpness)) = anti_alias {
        raw_attrs.insert("antiAliasSharpness".to_string(), format!("{sharpness}"));
        raw_attrs.insert("antiAliasThickness".to_string(), format!("{thickness}"));
    }
    let width = twip_to_pixel(f64::from(det.bounds.x_max - det.bounds.x_min)) - 4.0;
    let height = twip_to_pixel(f64::from(det.bounds.y_max - det.bounds.y_min)) - 4.0;
    raw_attrs.insert("width".to_string(), format!("{width}"));
    raw_attrs.insert("height".to_string(), format!("{height}"));
    if det.border {
        raw_attrs.insert("border".to_string(), "true".to_string());
    }
    if det.html {
        raw_attrs.insert("renderAsHTML".to_string(), "true".to_string());
    }
    if det.no_select {
        raw_attrs.insert("isSelectable".to_string(), "false".to_string());
    }
    if det.multiline && det.word_wrap {
        raw_attrs.insert("lineType".to_string(), "multiline".to_string());
    } else if det.multiline {
        raw_attrs.insert("lineType".to_string(), "multiline no wrap".to_string());
    } else if det.password {
        raw_attrs.insert("lineType".to_string(), "password".to_string());
    }
    if det.has_max_length {
        raw_attrs.insert("maxCharacters".to_string(), det.max_length.to_string());
    }
    if !det.variable_name.is_empty() {
        raw_attrs.insert("variableName".to_string(), det.variable_name.clone());
    }
    (raw_attrs, width, height)
}

/// Run raw attrs, alignment, and line spacing of an edit text.
fn edit_text_run_attrs(det: &DefineEditTextTag) -> (RawAttrs, Option<String>, i32) {
    let mut alignment = None;
    let (mut indent, mut left_margin, mut right_margin, mut line_spacing) = (-1, -1, -1, -1);
    if det.has_layout {
        left_margin = det.left_margin;
        right_margin = det.right_margin;
        indent = det.indent;
        line_spacing = det.leading;
        alignment = Some(
            match det.align {
                0 => "left",
                1 => "right",
                2 => "center",
                3 => "justify",
                _ => "unknown",
            }
            .to_string(),
        );
    }
    let mut run_raw = RawAttrs::new();
    if let Some(alignment) = &alignment {
        run_raw.insert("alignment".to_string(), alignment.clone());
    }
    run_raw.insert("rotation".to_string(), "true".to_string());
    if indent > -1 {
        run_raw.insert(
            "indent".to_string(),
            format!("{}", twip_to_pixel(f64::from(indent))),
        );
    }
    if left_margin > -1 {
        run_raw.insert(
            "leftMargin".to_string(),
            format!("{}", twip_to_pixel(f64::from(left_margin))),
        );
    }
    if line_spacing > -1 {
        run_raw.insert(
            "lineSpacing".to_string(),
            format!("{}", twip_to_pixel(f64::from(line_spacing))),
        );
    }
    if right_margin > -1 {
        run_raw.insert(
            "rightMargin".to_string(),
            format!("{}", twip_to_pixel(f64::from(right_margin))),
        );
    }
    run_raw.insert("autoKern".to_string(), "false".to_string());
    (run_raw, alignment, line_spacing)
}

/// Face and size of an edit text run; also inserts the
/// fill color/alpha attrs into the run attrs.
fn edit_text_face(
    converter: &mut Converter<'_>,
    det: &DefineEditTextTag,
    font_id: Option<i32>,
    info: &FontInfo,
    run_raw: &mut RawAttrs,
) -> (Option<String>, Option<f64>, Option<f64>) {
    let mut size = None;
    let mut bitmap_size = None;
    if font_id.is_some() && det.font_height > -1 {
        size = Some(twip_to_pixel(f64::from(det.font_height)));
        bitmap_size = Some(f64::from(det.font_height));
    }
    let mut face = if font_id.is_some() {
        Some(info.name.clone())
    } else {
        None
    };
    if let Some(fid) = font_id
        && converter.import_urls.contains_key(&fid)
    {
        let imported = converter.symbol_name_full(fid, "Font", false);
        face = Some(format!("{imported}*"));
    }
    if det.has_text_color
        && let Some(color) = det.text_color
    {
        run_raw.insert(
            "fillColor".to_string(),
            format!("#{:02X}{:02X}{:02X}", color.red, color.green, color.blue),
        );
        run_raw.insert(
            "alpha".to_string(),
            format!("{}", f64::from(color.alpha) / 255.0),
        );
    }
    (face, size, bitmap_size)
}

pub fn convert_edit_text(
    converter: &mut Converter<'_>,
    character_id: i32,
    matrix: &Matrix,
    filters: &[Option<Filter>],
    instance_name: Option<&str>,
) -> Option<TimelineElement> {
    let tag = converter.swf.get_character(character_id)?;
    let det = match tag {
        ResolvedTag::DefineEditText(t) => t.clone(),
        _ => return None,
    };
    let EditFontState {
        mode,
        anti_alias,
        font_id,
        info,
    } = edit_font_state(converter, character_id, &det);
    let (dynamic, input) = if det.was_static {
        (false, false)
    } else if det.read_only {
        (true, false)
    } else {
        (true, true)
    };
    let (raw_attrs, width, height) = edit_text_raw_attrs(&det, mode, anti_alias);
    // Matrix with bounds-origin offset (Java
    // preConcatenate translate(Xmin+40, Ymin+40)).
    let offset = Matrix {
        translate_x: det.bounds.x_min + 40,
        translate_y: det.bounds.y_min + 40,
        ..Matrix::default()
    };
    let composed = compose_matrices(&offset, matrix);
    let mut element = base_element(ash_xfl::ElementKind::Text, matrix, raw_attrs);
    element.matrix = Some(composed);
    element.name = instance_name.map(str::to_string);
    element.filters = convert_filters(filters);

    let txt = if det.has_text {
        det.initial_text.clone().unwrap_or_default()
    } else {
        String::new()
    };
    let (mut run_raw, alignment, line_spacing) = edit_text_run_attrs(&det);
    let (face, size, bitmap_size) = edit_text_face(converter, &det, font_id, &info, &mut run_raw);
    // HTML fields export their initial markup as
    // plain-text runs (Java `convertHTMLText`,
    // `XFLConverter.java:5815`); plain fields keep the
    // single run over the raw initial text.
    let runs = if det.html {
        super::text_html::html_text_runs(converter, &det, font_id, face.clone(), &txt)
    } else {
        vec![TextRun {
            characters: txt,
            face,
            size,
            bitmap_size,
            fill_color: None,
            alignment: alignment.clone(),
            line_spacing: (line_spacing > -1).then(|| twip_to_pixel(f64::from(line_spacing))),
            paragraph_start: false,
            raw_attrs: run_raw,
        }]
    };
    element.text = Some(TextData {
        dynamic,
        input,
        width,
        height,
        runs,
        raw_attrs: RawAttrs::new(),
    });
    Some(element)
}
