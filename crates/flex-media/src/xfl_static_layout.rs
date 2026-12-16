#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Static-text line layout: explicit-newline splitting is
//! planned in `xfl_static_text`; here lines become records.
//! Line advance = line ascent + descent + leading (FFDec
//! `TextTag` derives the XFL `lineSpacing` attr exactly as
//! yOffset delta minus ascent+descent; TLF `BaseCompose`
//! offsets centered/right lines by extraSpace/2 / extraSpace
//! within the parcel minus margins).

use crate::xfl_static_text::{
    FontEntry, Plan, StaticAlign, StaticFontKey, run_flag, scaled_metrics,
};
use std::collections::{BTreeSet, HashMap};

/// One planned line: sequential run segments on one baseline.
pub(crate) struct LinePlan<'a> {
    pub(crate) plans: Vec<Plan<'a>>,
}

/// Run height (twips): `size`*20, else `bitmapSize`, else 240.
fn run_height(run: &flex_xfl::TextRun) -> Option<i32> {
    let height = match (run.size, run.bitmap_size) {
        (Some(size), _) => (size * 20.0).round(),
        (None, Some(bitmap)) => bitmap.round(),
        (None, None) => 240.0,
    };
    (height > 0.0 && height <= f64::from(u16::MAX)).then_some(height as i32)
}

fn run_color(run: &flex_xfl::TextRun) -> swf::Color {
    run.fill_color
        .as_deref()
        .and_then(crate::xfl::parse_color)
        .map_or(swf::Color::BLACK, |(r, g, b)| swf::Color {
            r,
            g,
            b,
            a: 255,
        })
}

/// One run's alignment (justify and unknown values gate;
/// a nonzero first-line indent is unmodeled and gates).
fn validate_run(run: &flex_xfl::TextRun) -> Option<StaticAlign> {
    if let Some(raw) = run.raw_attrs.get("indent")
        && raw.trim().parse::<f64>().ok().is_none_or(|v| v != 0.0)
    {
        return None;
    }
    match run.alignment.as_deref() {
        None | Some("left") => Some(StaticAlign::Left),
        Some("center") => Some(StaticAlign::Center),
        Some("right") => Some(StaticAlign::Right),
        _ => None,
    }
}

/// Px margin attr to twips (absent = 0; malformed gates).
fn margin_twips(run: &flex_xfl::TextRun, name: &str) -> Option<i32> {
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
/// a leading break yields an empty first segment — the
/// FFDec paragraph form).
fn split_segments(chars: &[char]) -> Vec<Vec<char>> {
    let mut segments: Vec<Vec<char>> = vec![Vec::new()];
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\r' => {
                segments.push(Vec::new());
                if chars.get(i + 1) == Some(&'\n') {
                    i += 1;
                }
            }
            '\n' => segments.push(Vec::new()),
            c => {
                if let Some(last) = segments.last_mut() {
                    last.push(c);
                }
            }
        }
        i += 1;
    }
    segments
}

/// Validate runs and plan lines: each run splits on explicit
/// breaks into segments flowing on successive lines.
pub(crate) fn plan_lines<'a>(data: &'a flex_xfl::TextData) -> Option<Vec<LinePlan<'a>>> {
    let mut lines: Vec<LinePlan<'a>> = vec![LinePlan { plans: Vec::new() }];
    let mut any_plan = false;
    for run in &data.runs {
        if run.characters.is_empty() {
            continue;
        }
        let align = validate_run(run)?;
        if align != StaticAlign::Left
            && data.width.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        {
            return None;
        }
        let face = run.face.as_deref()?;
        let height = run_height(run)?;
        let leading_twips = run.line_spacing.map_or(40, |v| (v * 20.0).round() as i32);
        let left_margin = margin_twips(run, "leftMargin")?;
        let right_margin = margin_twips(run, "rightMargin")?;
        let chars: Vec<char> = run.characters.chars().collect();
        for (i, segment) in split_segments(&chars).iter().enumerate() {
            if i > 0 {
                lines.push(LinePlan { plans: Vec::new() });
            }
            if segment.is_empty() {
                continue;
            }
            let conflict = lines
                .last()
                .is_some_and(|l| l.plans.iter().any(|p| p.align != align));
            if conflict {
                return None;
            }
            let charset: Vec<char> = segment
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if let Some(line) = lines.last_mut() {
                line.plans.push(Plan {
                    face,
                    key: (
                        face.to_string(),
                        run_flag(run, "bold"),
                        run_flag(run, "italic"),
                        charset,
                    ),
                    height,
                    color: run_color(run),
                    chars: segment.clone(),
                    align,
                    leading_twips,
                    left_margin,
                    right_margin,
                });
                any_plan = true;
            }
        }
    }
    any_plan.then_some(lines)
}

/// Resolve each line's advance: content lines use their own
/// ascent+descent maxima plus the first run's leading;
/// blank lines inherit the nearest content advance.
fn line_advances(
    lines: &[LinePlan<'_>],
    fonts: &HashMap<StaticFontKey, FontEntry>,
) -> Option<Vec<i32>> {
    let mut advances: Vec<Option<i32>> = Vec::with_capacity(lines.len());
    for line in lines {
        if line.plans.is_empty() {
            advances.push(None);
            continue;
        }
        let mut ascent = 0i32;
        let mut descent = 0i32;
        for plan in &line.plans {
            let entry = fonts.get(&plan.key)?;
            let (a, d) = scaled_metrics(&entry.data, plan.height);
            ascent = ascent.max(a);
            descent = descent.max(d);
        }
        let advance = ascent
            .checked_add(descent)?
            .checked_add(line.plans[0].leading_twips)?;
        if advance <= 0 {
            return None;
        }
        advances.push(Some(advance));
    }
    let first_content = advances.iter().flatten().next().copied()?;
    let mut previous = first_content;
    let mut resolved = Vec::with_capacity(lines.len());
    for advance in advances {
        match advance {
            Some(a) => {
                previous = a;
                resolved.push(a);
            }
            None => resolved.push(previous),
        }
    }
    Some(resolved)
}

/// One plan's glyph chunk: plan index, entries, width.
type PlanChunk = (usize, Vec<swf::GlyphEntry>, i32);

/// Glyph entries for one line (chunks of at most 255 per
/// plan, like the single-line route) plus the line width.
fn plan_entries(
    line: &LinePlan<'_>,
    fonts: &HashMap<StaticFontKey, FontEntry>,
) -> Option<(Vec<PlanChunk>, i32)> {
    let mut line_entries: Vec<PlanChunk> = Vec::new();
    let mut line_width = 0i32;
    for (pi, plan) in line.plans.iter().enumerate() {
        let entry = fonts.get(&plan.key)?;
        let mut entries: Vec<swf::GlyphEntry> = Vec::with_capacity(plan.chars.len());
        for ch in &plan.chars {
            let (index, advance_tag) = entry.data.glyphs.get(ch)?;
            let adv = (f64::from(*advance_tag) * f64::from(plan.height) / 1024.0).round() as i32;
            entries.push(swf::GlyphEntry {
                index: *index,
                advance: adv,
            });
        }
        for chunk in entries.chunks(255) {
            let chunk_advance: i32 = chunk.iter().map(|g| g.advance).sum();
            line_entries.push((pi, chunk.to_vec(), chunk_advance));
            line_width = line_width.checked_add(chunk_advance)?;
        }
    }
    Some((line_entries, line_width))
}

/// Build records for all lines; returns (records, x_min,
/// x_max, y extent past the first baseline). `baseline0` is
/// the first line's record y offset.
pub(crate) fn build_line_records(
    lines: &[LinePlan<'_>],
    fonts: &HashMap<StaticFontKey, FontEntry>,
    baseline0: i32,
    box_width: i32,
) -> Option<(Vec<swf::TextRecord>, i32, i32, i32)> {
    let advances = line_advances(lines, fonts)?;
    let last_content = lines.iter().rposition(|l| !l.plans.is_empty())?;
    let mut records = Vec::new();
    let mut x_min = 0i32;
    let mut x_max = 0i32;
    let mut baseline = baseline0;
    let mut extent = 0i32;
    for (li, line) in lines.iter().enumerate().take(last_content + 1) {
        let advance = advances[li];
        if !line.plans.is_empty() {
            let (line_entries, line_width) = plan_entries(line, fonts)?;
            let first = &line.plans[0];
            if line.plans.iter().any(|p| p.align != first.align) {
                return None;
            }
            let extra = box_width
                .checked_sub(first.left_margin)?
                .checked_sub(first.right_margin)?
                .checked_sub(line_width)?;
            let line_offset = match first.align {
                StaticAlign::Left => first.left_margin,
                StaticAlign::Center => first.left_margin.checked_add(extra / 2)?,
                StaticAlign::Right => first.left_margin.checked_add(extra)?,
            };
            x_min = x_min.min(line_offset);
            x_max = x_max.max(line_offset.checked_add(line_width)?);
            let mut pen = line_offset;
            for (pi, chunk, chunk_advance) in &line_entries {
                let plan = &line.plans[*pi];
                let entry = fonts.get(&plan.key)?;
                records.push(swf::TextRecord {
                    font_id: Some(entry.id),
                    color: Some(plan.color),
                    x_offset: Some(swf::Twips::new(pen)),
                    y_offset: Some(swf::Twips::new(baseline)),
                    height: Some(swf::Twips::new(plan.height)),
                    glyphs: chunk.clone(),
                });
                pen = pen.checked_add(*chunk_advance)?;
            }
        }
        extent = baseline.checked_sub(baseline0)?;
        baseline = baseline.checked_add(advance)?;
    }
    Some((records, x_min, x_max, extent))
}
