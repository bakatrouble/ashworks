// SPDX-License-Identifier: LGPL-3.0-or-later
//! Text conversion (Java `convertText`,
//! `XFLConverter.java:5549-5913`, plus the
//! `TextTag.getTextRecordsAttributes`
//! layout-metrics subset,
//! `tags/base/TextTag.java:413-570`).
//!
//! Deviations (documented): AWT `FontMetrics`
//! for non-layout device fonts is unavailable
//! in the port (letterSpacing 0 / no line
//! spacing accumulation there, matching the
//! upstream `!flaExportUseMappedFontLayout`
//! branch); installed-font PostScript-name
//! mapping is skipped (raw font name used);
//! HTML edit-text (`convertHTMLText` SAX
//! parser) keeps the raw markup as the run
//! characters (the flex-xfl/FXG HTML text
//! lowering parses it at compile time).

use ash_xfl::{RawAttrs, TextData, TextRun, TimelineElement};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rect::Rect;
use crate::flash::types::text_record::TextRecord;

use super::context::Converter;
use super::filter_convert::convert_filters;
use super::shape::UNIT_DIVISOR;

pub use super::text_edit::convert_edit_text;

pub use super::text_layout::{
    DEFAULT_FONT_NAME, FontInfo, font_info, glyph_to_char, record_text, records_attributes,
};
use crate::flash::types::filters::filter::Filter;

pub(crate) fn twip_to_pixel(tw: f64) -> f64 {
    tw / UNIT_DIVISOR
}

pub(crate) fn csm_settings(converter: &Converter<'_>, character_id: i32) -> Option<(f32, f32)> {
    converter.swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::CsmSettings(c) if c.text_id == character_id => {
            Some((c.thickness, c.sharpness))
        }
        _ => None,
    })
}

pub(crate) fn base_element(
    kind: ash_xfl::ElementKind,
    matrix: &Matrix,
    raw_attrs: RawAttrs,
) -> TimelineElement {
    TimelineElement {
        kind,
        library_item_ref: None,
        name: None,
        color: None,
        bitmap_item_ref: None,
        matrix: Some(super::shape::matrix_to_2d(matrix)),
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: None,
        filters: Vec::new(),
        button_actionscript: None,
        clip_actionscript: None,
        members: Vec::new(),
        raw_attrs,
    }
}

/// Convert static text (Java `convertText`
/// DefineText/DefineText2 branch).
/// Font rendering mode and anti-alias settings.
fn static_text_font_mode(
    converter: &mut Converter<'_>,
    character_id: i32,
    records: &[TextRecord],
) -> (String, Option<(f32, f32)>) {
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
    for record in records {
        if record.style_flags_has_font {
            let info = font_info(converter, record.font_id);
            if info.small() {
                mode = "bitmap".to_string();
                break;
            }
        }
    }
    (mode, anti_alias)
}

/// Element raw attrs of static text.
fn static_text_raw_attrs(
    text_matrix: &Matrix,
    mode: String,
    instance_name: Option<&str>,
    anti_alias: Option<(f32, f32)>,
    bounds: &Rect,
    records_empty: bool,
) -> RawAttrs {
    let mut raw_attrs = RawAttrs::new();
    raw_attrs.insert(
        "left".to_string(),
        format!("{}", twip_to_pixel(f64::from(text_matrix.translate_x))),
    );
    if !mode.is_empty() {
        raw_attrs.insert("fontRenderingMode".to_string(), mode);
    }
    if let Some(name) = instance_name {
        raw_attrs.insert("instanceName".to_string(), name.to_string());
    }
    if let Some((thickness, sharpness)) = anti_alias {
        raw_attrs.insert("antiAliasSharpness".to_string(), format!("{sharpness}"));
        raw_attrs.insert("antiAliasThickness".to_string(), format!("{thickness}"));
    }
    raw_attrs.insert(
        "width".to_string(),
        if records_empty {
            "0".to_string()
        } else {
            ((bounds.x_max - bounds.x_min) / 2).to_string()
        },
    );
    raw_attrs.insert(
        "height".to_string(),
        if records_empty {
            "0".to_string()
        } else {
            (bounds.y_max - bounds.y_min).to_string()
        },
    );
    raw_attrs.insert("autoExpand".to_string(), "true".to_string());
    raw_attrs.insert("isSelectable".to_string(), "false".to_string());
    raw_attrs
}

/// Shared state of the static-text run walk.
struct StaticRunsWalk<'a, 'b, 'c> {
    converter: &'a mut Converter<'b>,
    left_margins: &'c [i32],
    letter_spacings: &'c [i32],
    line_spacing: i32,
    text_color: Option<(i32, i32, i32)>,
    text_color_a: Option<(i32, i32, i32, i32)>,
    runs: Vec<TextRun>,
    first_run: bool,
    current_info: FontInfo,
    has_font: bool,
    text_height: i32,
}

impl StaticRunsWalk<'_, '_, '_> {
    /// One record-to-run step.
    fn record_run(&mut self, r: usize, record: &TextRecord) {
        if record.style_flags_has_color {
            if let Some(c) = record.text_color {
                self.text_color = Some((c.red, c.green, c.blue));
            }
            if let Some(c) = record.text_color_a {
                self.text_color_a = Some((c.red, c.green, c.blue, c.alpha));
            }
        }
        if record.style_flags_has_font {
            self.has_font = true;
            self.text_height = record.text_height;
            self.current_info = font_info(self.converter, record.font_id);
        }
        let newline = !self.first_run && record.style_flags_has_y_offset;
        self.first_run = false;
        if !self.has_font {
            return;
        }
        let mut characters = if newline {
            "\r".to_string()
        } else {
            String::new()
        };
        characters.push_str(&record_text(&self.current_info, record));
        let mut face = self.current_info.name.clone();
        if self.converter.import_urls.contains_key(&record.font_id) {
            let imported = self
                .converter
                .symbol_name_full(record.font_id, "Font", false);
            face = format!("{imported}*");
        }
        let mut run_raw = RawAttrs::new();
        run_raw.insert("aliasText".to_string(), "false".to_string());
        run_raw.insert("rotation".to_string(), "true".to_string());
        run_raw.insert(
            "letterSpacing".to_string(),
            format!(
                "{}",
                twip_to_pixel(f64::from(self.letter_spacings.get(r).copied().unwrap_or(0)))
            ),
        );
        run_raw.insert("indent".to_string(), "0".to_string());
        run_raw.insert(
            "leftMargin".to_string(),
            format!(
                "{}",
                twip_to_pixel(f64::from(self.left_margins.get(r).copied().unwrap_or(0)))
            ),
        );
        run_raw.insert(
            "lineSpacing".to_string(),
            format!("{}", twip_to_pixel(f64::from(self.line_spacing))),
        );
        run_raw.insert("rightMargin".to_string(), "0".to_string());
        if let Some((red, green, blue)) = self.text_color {
            run_raw.insert(
                "fillColor".to_string(),
                format!("#{red:02X}{green:02X}{blue:02X}"),
            );
        } else if let Some((red, green, blue, alpha)) = self.text_color_a {
            run_raw.insert(
                "fillColor".to_string(),
                format!("#{red:02X}{green:02X}{blue:02X}"),
            );
            run_raw.insert("alpha".to_string(), format!("{}", f64::from(alpha) / 255.0));
        }
        self.runs.push(TextRun {
            characters,
            face: Some(face),
            size: Some(twip_to_pixel(f64::from(self.text_height))),
            bitmap_size: Some(f64::from(self.text_height)),
            fill_color: None,
            alignment: None,
            line_spacing: None,
            paragraph_start: false,
            raw_attrs: run_raw,
        });
    }

    /// Runs every record.
    fn run_all(&mut self, records: &[TextRecord]) {
        for (r, record) in records.iter().enumerate() {
            self.record_run(r, record);
        }
    }
}

pub fn convert_static_text(
    converter: &mut Converter<'_>,
    character_id: i32,
    matrix: &Matrix,
    filters: &[Option<Filter>],
    instance_name: Option<&str>,
) -> Option<TimelineElement> {
    let tag = converter.swf.get_character(character_id)?;
    let (bounds, text_matrix, records, is_v2) = match tag {
        ResolvedTag::DefineText(t) => (
            t.text_bounds,
            t.text_matrix.clone(),
            t.text_records.clone(),
            false,
        ),
        ResolvedTag::DefineText2(t) => (
            t.text_bounds,
            t.text_matrix.clone(),
            t.text_records.clone(),
            true,
        ),
        _ => return None,
    };
    let (left_margins, letter_spacings, line_spacing) = records_attributes(converter, &records);
    let (mode, anti_alias) = static_text_font_mode(converter, character_id, &records);
    let raw_attrs = static_text_raw_attrs(
        &text_matrix,
        mode,
        instance_name,
        anti_alias,
        &bounds,
        records.is_empty(),
    );
    let _ = is_v2;
    let mut walk = StaticRunsWalk {
        converter,
        left_margins: &left_margins,
        letter_spacings: &letter_spacings,
        line_spacing,
        text_color: None,
        text_color_a: None,
        runs: Vec::new(),
        first_run: true,
        current_info: FontInfo::default(),
        has_font: false,
        text_height: 0,
    };
    walk.run_all(&records);
    let runs = walk.runs;
    let mut element = base_element(ash_xfl::ElementKind::Text, matrix, raw_attrs);
    element.filters = convert_filters(filters);
    element.text = Some(TextData {
        dynamic: false,
        input: false,
        width: f64::from(bounds.x_max - bounds.x_min) / 2.0,
        height: f64::from(bounds.y_max - bounds.y_min),
        runs,
        raw_attrs: RawAttrs::new(),
    });
    Some(element)
}

/// Convert any text character (Java
/// `convertText` dispatch).
#[must_use]
pub fn convert_text_element(
    converter: &mut Converter<'_>,
    character_id: i32,
    matrix: &Matrix,
    filters: &[Option<Filter>],
    instance_name: Option<&str>,
) -> Option<TimelineElement> {
    match converter.swf.get_character(character_id)? {
        ResolvedTag::DefineEditText(_) => {
            convert_edit_text(converter, character_id, matrix, filters, instance_name)
        }
        _ => convert_static_text(converter, character_id, matrix, filters, instance_name),
    }
}

/// Text bounds of a text character (Java
/// `TextTag.getBounds()`).
#[must_use]
pub fn text_bounds(tag: &ResolvedTag) -> Option<Rect> {
    match tag {
        ResolvedTag::DefineText(t) => Some(t.text_bounds),
        ResolvedTag::DefineText2(t) => Some(t.text_bounds),
        ResolvedTag::DefineEditText(t) => Some(t.bounds),
        _ => None,
    }
}
