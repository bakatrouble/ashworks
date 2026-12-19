#![expect(
    clippy::cast_possible_truncation,
    reason = "px-to-twips margin conversion rounds before casting (layout precedent)"
)]
//! Static run preparation shared by line planning:
//! alignment validation (TLF separator/textAlignLast
//! gates), px margin conversion, explicit-break
//! segment splitting. Paragraph boundaries are NOT
//! decided here (see `xfl_static_layout::plan_lines`,
//! which stamps structural paragraph flags).

use crate::xfl_static_text::StaticAlign;

/// One run's alignment (unknown values gate).
pub(crate) fn validate_run(run: &flex_xfl::TextRun) -> Option<StaticAlign> {
    // TLF-internal separators (U+2029 is model-synthesized;
    // FFDec writes \r breaks) and non-start textAlignLast
    // (TLF-model property) gate here, not by glyph coverage.
    let attrs = &run.raw_attrs;
    let tal = attrs.get("textAlignLast").is_some_and(|v| v != "start");
    // Static glyphs carry no underline form (dynamic
    // fields encode `<u>`; TLF static underline gates).
    let underlined = attrs.get("underline").is_some_and(|v| v == "true");
    // Static glyphs carry no anchor form either
    // (dynamic fields encode `<a>`; url/target gate).
    let anchored = ["url", "target"]
        .iter()
        .any(|k| attrs.get(*k).is_some_and(|v| !v.is_empty()));
    let gated = tal
        || underlined
        || anchored
        || run.characters.contains('\u{2028}')
        || run.characters.contains('\u{2029}');
    if gated {
        return None;
    }
    match run.alignment.as_deref() {
        None | Some("left") => Some(StaticAlign::Left),
        Some("center") => Some(StaticAlign::Center),
        Some("right") => Some(StaticAlign::Right),
        Some("justify") => Some(StaticAlign::Justify),
        _ => None,
    }
}

/// Px margin attr to twips (absent = 0; malformed gates).
pub(crate) fn margin_twips(run: &flex_xfl::TextRun, name: &str) -> Option<i32> {
    match run.raw_attrs.get(name) {
        None => Some(0),
        Some(raw) => raw
            .trim()
            .parse::<f64>()
            .ok()
            .map(|v| (v * 20.0).round() as i32),
    }
}

/// Split run characters on explicit breaks (`\r\n` as one;
/// a leading break yields an empty first segment).
pub(crate) fn split_segments(chars: &[char]) -> Vec<Vec<char>> {
    let mut segments: Vec<Vec<char>> = vec![Vec::new()];
    let mut iter = chars.iter().peekable();
    while let Some(c) = iter.next() {
        match c {
            '\r' => {
                if iter.peek() == Some(&&'\n') {
                    iter.next();
                }
                segments.push(Vec::new());
            }
            '\n' => segments.push(Vec::new()),
            c => {
                if let Some(last) = segments.last_mut() {
                    last.push(*c);
                }
            }
        }
    }
    segments
}
