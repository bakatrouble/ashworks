// SPDX-License-Identifier: LGPL-3.0-or-later
use super::text::twip_to_pixel;
use super::text_html::{Layout, State};
use ash_xfl::TextRun;
/// One text chunk as a run (Java `putText`,
/// `:7296-7348`).
pub(super) fn put_text(state: &State, layout: &Layout, runs: &mut Vec<TextRun>, text: &str) {
    let mut raw = ash_xfl::RawAttrs::new();
    if let Some(alignment) = &state.alignment {
        raw.insert("alignment".to_string(), alignment.clone());
    }
    raw.insert("rotation".to_string(), "true".to_string());
    if layout.indent > -1 {
        raw.insert(
            "indent".to_string(),
            format!("{}", twip_to_pixel(f64::from(layout.indent))),
        );
    }
    if layout.left_margin > -1 {
        raw.insert(
            "leftMargin".to_string(),
            format!("{}", twip_to_pixel(f64::from(layout.left_margin))),
        );
    }
    raw.insert(
        "autoKern".to_string(),
        if state.auto_kern { "true" } else { "false" }.to_string(),
    );
    if state.letter_spacing != 0.0 {
        raw.insert(
            "letterSpacing".to_string(),
            format!("{}", state.letter_spacing),
        );
    }
    if layout.leading > -1 {
        raw.insert(
            "lineSpacing".to_string(),
            format!("{}", twip_to_pixel(f64::from(layout.leading))),
        );
    }
    if layout.right_margin > -1 {
        raw.insert(
            "rightMargin".to_string(),
            format!("{}", twip_to_pixel(f64::from(layout.right_margin))),
        );
    }
    if state.color.as_deref().is_some_and(|c| !c.is_empty()) && state.color_alpha != 255 {
        raw.insert(
            "alpha".to_string(),
            format!("{}", f64::from(state.color_alpha) / 255.0),
        );
    }
    if let Some(url) = &state.url {
        raw.insert("url".to_string(), url.clone());
    }
    if let Some(target) = &state.target {
        raw.insert("target".to_string(), target.clone());
    }
    let (size, bitmap_size) = if state.size > -1 {
        (
            Some(f64::from(state.size)),
            Some(f64::from(state.size) * 20.0),
        )
    } else {
        (None, None)
    };
    runs.push(TextRun {
        characters: text.to_string(),
        face: state.face.clone().filter(|f| !f.is_empty()),
        size,
        bitmap_size,
        fill_color: state.color.clone().filter(|c| !c.is_empty()),
        alignment: state.alignment.clone(),
        line_spacing: (layout.leading > -1).then(|| twip_to_pixel(f64::from(layout.leading))),
        paragraph_start: false,
        raw_attrs: raw,
    });
}
