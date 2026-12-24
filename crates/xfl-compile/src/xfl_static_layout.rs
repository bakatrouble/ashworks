#![expect(
    clippy::cast_possible_truncation,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Static-text line layout (explicit-newline splitting
//! planned in `xfl_static_text`): line advance is ascent
//! plus descent plus leading (FFDec `TextTag` yOffset
//! rule; TLF `BaseCompose` extraSpace offsets minus
//! margins). Justified lines widen internal spaces
//! (FFDec `TextTag.alignText` integerization) except the
//! paragraph-last line (textAlignLast START); first lines
//! take the run indent. Paragraphs are blank-line-delimited.

use crate::xfl_static_runs::{margin_twips, split_segments, validate_run};
use crate::xfl_static_text::{
    FontEntry, Plan, StaticAlign, StaticFontKey, run_flag, scaled_metrics,
};
use std::collections::{BTreeSet, HashMap};

/// One planned line: sequential run segments on one baseline.
/// Paragraph flags are structural records stamped by
/// `plan_lines` (blank-line derivation today; explicit
/// break boundaries later) and consumed as data below.
pub(crate) struct LinePlan<'a> {
    pub(crate) plans: Vec<Plan<'a>>,
    pub(crate) para_first: bool,
    pub(crate) para_last: bool,
}

/// Run height (twips): `size`*20, else `bitmapSize`, else 240.
fn run_height(run: &ash_xfl::TextRun) -> Option<i32> {
    let height = match (run.size, run.bitmap_size) {
        (Some(size), _) => (size * 20.0).round(),
        (None, Some(bitmap)) => bitmap.round(),
        (None, None) => 240.0,
    };
    (height > 0.0 && height <= f64::from(u16::MAX)).then_some(height as i32)
}

fn run_color(run: &ash_xfl::TextRun) -> swf::Color {
    run.fill_color
        .as_deref()
        .and_then(crate::xfl::parse_color)
        .map_or(swf::Color::BLACK, |(r, g, b)| {
            swf::Color::from_rgb(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b), 255)
        })
}

fn blank_line<'a>() -> LinePlan<'a> {
    LinePlan {
        plans: Vec::new(),
        para_first: false,
        para_last: false,
    }
}

/// Explicit paragraph boundary: close previous line, open fresh when mid-line.
fn stamp_boundary(lines: &mut Vec<LinePlan<'_>>, prev: Option<usize>) {
    if let Some(prev) = prev {
        lines[prev].para_last = true;
    }
    if lines.last().is_some_and(|l| !l.plans.is_empty()) {
        lines.push(blank_line());
    }
}

/// Validate runs and plan lines: each run splits on explicit breaks
/// into segments on successive lines. `paragraph_start` runs
/// (TLF-origin) stamp explicit boundaries; classic uses post-pass.
#[expect(
    clippy::cognitive_complexity,
    reason = "single planning loop over runs/segments; boundary stamping is inseparable state"
)]
pub(crate) fn plan_lines<'a>(data: &'a ash_xfl::TextData) -> Option<Vec<LinePlan<'a>>> {
    let mut lines: Vec<LinePlan<'a>> = vec![blank_line()];
    let mut any_plan = false;
    let explicit = data.runs.iter().any(|run| run.paragraph_start);
    let mut pending_first = true;
    let mut last_content_li: Option<usize> = None;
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
        let letter_spacing_twips = margin_twips(run, "letterSpacing")?;
        let left_margin = margin_twips(run, "leftMargin")?;
        let right_margin = margin_twips(run, "rightMargin")?;
        let indent_twips = margin_twips(run, "indent")?;
        if explicit && run.paragraph_start && any_plan {
            stamp_boundary(&mut lines, last_content_li);
            pending_first = true;
        }
        let chars: Vec<char> = run.characters.chars().collect();
        for (i, segment) in split_segments(&chars).iter().enumerate() {
            if i > 0 {
                lines.push(blank_line());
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
            let li = lines.len() - 1;
            if let Some(line) = lines.last_mut() {
                if explicit && pending_first {
                    line.para_first = true;
                    pending_first = false;
                }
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
                    letter_spacing_twips,
                    left_margin,
                    right_margin,
                    indent_twips,
                });
                any_plan = true;
                last_content_li = Some(li);
            }
        }
    }
    if explicit {
        if let Some(prev) = last_content_li {
            lines[prev].para_last = true;
        }
    } else if any_plan && let Some(last) = lines.iter().rposition(|line| !line.plans.is_empty()) {
        for li in 0..lines.len() {
            let first = li == 0 || lines[li - 1].plans.is_empty();
            let last_flag =
                li == last || lines.get(li + 1).is_some_and(|next| next.plans.is_empty());
            lines[li].para_first = first;
            lines[li].para_last = last_flag;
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
        // Negative leading is legitimate (tight/overlapping
        // lines, single-line elements); only a zero advance
        // signals degenerate metrics.
        if advance == 0 {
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

/// One flat line entry: plan index, character, glyph entry.
type FlatEntry = (usize, char, swf::GlyphEntry);

/// Flat glyph entries for one line plus the line width.
fn plan_entries(
    line: &LinePlan<'_>,
    fonts: &HashMap<StaticFontKey, FontEntry>,
) -> Option<(Vec<FlatEntry>, i32)> {
    let mut flat: Vec<FlatEntry> = Vec::new();
    let mut line_width = 0i32;
    for (pi, plan) in line.plans.iter().enumerate() {
        let entry = fonts.get(&plan.key)?;
        for ch in &plan.chars {
            let (index, advance_tag) = entry.data.glyphs.get(ch)?;
            let adv = (f64::from(*advance_tag) * f64::from(plan.height) / 1024.0).round() as i32
                + plan.letter_spacing_twips;
            flat.push((
                pi,
                *ch,
                swf::GlyphEntry {
                    index: *index,
                    advance: adv,
                },
            ));
            line_width = line_width.checked_add(adv)?;
        }
    }
    Some((flat, line_width))
}

/// Group flat entries into per-plan chunks of at most 255.
fn chunk_entries(flat: Vec<FlatEntry>) -> Vec<PlanChunk> {
    let mut chunks: Vec<PlanChunk> = Vec::new();
    let mut current: Option<(usize, Vec<swf::GlyphEntry>)> = None;
    for (pi, _, entry) in flat {
        let split = current
            .as_ref()
            .is_none_or(|(cpi, entries)| *cpi != pi || entries.len() >= 255);
        if split {
            if let Some((cpi, entries)) = current.take() {
                let width = entries.iter().map(|g| g.advance).sum();
                chunks.push((cpi, entries, width));
            }
            current = Some((pi, Vec::new()));
        }
        if let Some((_, entries)) = current.as_mut() {
            entries.push(entry);
        }
    }
    if let Some((cpi, entries)) = current {
        let width = entries.iter().map(|g| g.advance).sum();
        chunks.push((cpi, entries, width));
    }
    chunks
}

/// Whitespace eligible for justification expansion (Java
/// `Character.isWhitespace` approximation: NBSP excluded).
fn justifiable_space(ch: char) -> bool {
    ch.is_whitespace() && ch != '\u{00A0}'
}

/// Distribute `extra` twips over the eligible internal
/// spaces (FFDec `TextTag.alignText` JUSTIFY: truncating
/// share each, remainder +1 to the earliest spaces).
/// Leading and trailing whitespace runs never expand.
fn distribute_extra(flat: &mut [FlatEntry], extra: i32) -> Option<()> {
    let mut eligible: Vec<usize> = Vec::new();
    let mut pending: Vec<usize> = Vec::new();
    let mut seen_text = false;
    for (idx, (_, ch, _)) in flat.iter().enumerate() {
        if justifiable_space(*ch) {
            if seen_text {
                pending.push(idx);
            }
        } else {
            seen_text = true;
            eligible.append(&mut pending);
        }
    }
    if eligible.is_empty() || extra <= 0 {
        return Some(());
    }
    let count = i32::try_from(eligible.len()).ok()?;
    let fix = extra / count;
    let remainder = extra % count;
    for (i, &idx) in eligible.iter().enumerate() {
        let bump = fix + i32::from(i32::try_from(i).ok()? < remainder);
        flat[idx].2.advance = flat[idx].2.advance.checked_add(bump)?;
    }
    Some(())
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
            // Structural paragraph flags (plan_lines):
            // first line takes the indent, last line of
            // a justified paragraph stays left (START).
            let (mut line_records, line_offset, line_width) = emit_line(
                line,
                fonts,
                baseline,
                box_width,
                line.para_first,
                line.para_last,
            )?;
            records.append(&mut line_records);
            x_min = x_min.min(line_offset);
            x_max = x_max.max(line_offset.checked_add(line_width)?);
        }
        extent = baseline.checked_sub(baseline0)?;
        baseline = baseline.checked_add(advance)?;
    }
    Some((records, x_min, x_max, extent))
}

/// Records for one content line: entries, justification
/// distribution, alignment offset, and chunked records.
/// Returns (records, line offset, final line width).
fn emit_line(
    line: &LinePlan<'_>,
    fonts: &HashMap<StaticFontKey, FontEntry>,
    baseline: i32,
    box_width: i32,
    para_first: bool,
    para_last: bool,
) -> Option<(Vec<swf::TextRecord>, i32, i32)> {
    let (mut flat, mut line_width) = plan_entries(line, fonts)?;
    let first = &line.plans[0];
    if line.plans.iter().any(|p| p.align != first.align) {
        return None;
    }
    let left_eff =
        first
            .left_margin
            .checked_add(if para_first { first.indent_twips } else { 0 })?;
    let extra = box_width
        .checked_sub(left_eff)?
        .checked_sub(first.right_margin)?
        .checked_sub(line_width)?;
    if first.align == StaticAlign::Justify && !para_last && extra > 0 {
        distribute_extra(&mut flat, extra)?;
        line_width = line_width.checked_add(extra)?;
    }
    let line_entries = chunk_entries(flat);
    let line_offset = match first.align {
        StaticAlign::Left | StaticAlign::Justify => left_eff,
        StaticAlign::Center => left_eff.checked_add(extra / 2)?,
        StaticAlign::Right => left_eff.checked_add(extra)?,
    };
    let mut records = Vec::new();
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
    Some((records, line_offset, line_width))
}
