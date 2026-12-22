// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.ShapeLayers`
//! (split/combine SWF shape layers delimited by
//! style banks).
//!
//! Java `SHAPEWITHSTYLE.createEmpty` ports as a
//! local helper; style-change records are
//! cloned per layer like the Java `clone()`
//! call sites, edge records are cloned values
//! (Java shares the objects; values are equal).

use std::collections::HashSet;

use super::fill_style::FillStyle;
use super::fill_style_array::FillStyleArray;
use super::line_style::LineStyle;
use super::line_style_array::LineStyleArray;
use super::line_style2::LineStyle2;
use super::shape_with_style::ShapeWithStyle;
use super::shaperecords::end_shape_record::EndShapeRecord;
use super::shaperecords::shape_record::ShapeRecord;
use super::shaperecords::style_change_record::StyleChangeRecord;

/// Shape layers helper (Java stateless class).
#[derive(Debug, Clone, Copy, Default)]
pub struct ShapeLayers;

fn create_empty(shape_num: i32) -> ShapeWithStyle {
    ShapeWithStyle {
        shape_records: vec![ShapeRecord::End(EndShapeRecord::default())],
        fill_styles: FillStyleArray::default(),
        line_styles: if shape_num <= 3 {
            LineStyleArray::V1(Vec::new())
        } else {
            LineStyleArray::V2(Vec::new())
        },
        ..ShapeWithStyle::default()
    }
}

fn lines_v1(styles: &LineStyleArray) -> Vec<LineStyle> {
    match styles {
        LineStyleArray::V1(v) => v.clone(),
        LineStyleArray::V2(_) => Vec::new(),
    }
}

fn lines2_v2(styles: &LineStyleArray) -> Vec<LineStyle2> {
    match styles {
        LineStyleArray::V1(_) => Vec::new(),
        LineStyleArray::V2(v) => v.clone(),
    }
}

fn layer_at(shape_num: i32, x: i32, y: i32, fill0: i32, fill1: i32, line: i32) -> ShapeWithStyle {
    let mut layer = create_empty(shape_num);
    layer.shape_records.clear();
    let start = StyleChangeRecord {
        state_move_to: x != 0 || y != 0,
        move_delta_x: x,
        move_delta_y: y,
        state_fill_style0: fill0 != 0,
        fill_style0: fill0,
        state_fill_style1: fill1 != 0,
        fill_style1: fill1,
        state_line_style: line != 0,
        line_style: line,
        ..StyleChangeRecord::default()
    };
    layer.shape_records.push(ShapeRecord::StyleChange(start));
    layer
}

fn finish_layer(
    layers: &mut Vec<ShapeWithStyle>,
    layer: ShapeWithStyle,
    has_edges: bool,
    shape_num: i32,
) {
    if has_edges {
        let mut layer = layer;
        if let Some(ShapeRecord::StyleChange(start)) = layer.shape_records.first()
            && !start.state_move_to
            && !start.state_fill_style0
            && !start.state_fill_style1
            && !start.state_line_style
        {
            layer.shape_records.remove(0);
        }
        layer
            .shape_records
            .push(ShapeRecord::End(EndShapeRecord::default()));
        layers.push(layer);
    } else {
        layers.push(create_empty(shape_num));
    }
}

impl ShapeLayers {
    /// Splits a shape into style-bank layers
    /// (Java `split`).
    #[must_use]
    #[expect(
        clippy::cognitive_complexity,
        reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
    )]
    pub fn split(source: &ShapeWithStyle, shape_num: i32) -> Vec<ShapeWithStyle> {
        let layered = source
            .shape_records
            .iter()
            .any(|record| matches!(record, ShapeRecord::StyleChange(scr) if scr.state_new_styles));
        if !layered {
            return vec![source.clone()];
        }
        let mut layers: Vec<ShapeWithStyle> = Vec::new();
        let mut bank_fills: Vec<FillStyle> = source.fill_styles.fill_styles.clone();
        let mut lines: Vec<LineStyle> = Vec::new();
        let mut lines2: Vec<LineStyle2> = Vec::new();
        if shape_num <= 3 {
            lines.extend(lines_v1(&source.line_styles));
        } else {
            lines2.extend(lines2_v2(&source.line_styles));
        }
        let (mut fill_offset, mut line_offset) = (0_i32, 0_i32);
        let (mut cur_fill0, mut cur_fill1, mut line) = (0_i32, 0_i32, 0_i32);
        let (mut x, mut y) = (0_i32, 0_i32);
        let mut has_edges = false;
        let mut layer = layer_at(shape_num, x, y, cur_fill0, cur_fill1, line);
        for record in &source.shape_records {
            x = record.change_x(x);
            y = record.change_y(y);
            if let ShapeRecord::StyleChange(scr) = record {
                let mut change = scr.clone();
                if change.state_new_styles {
                    finish_layer(
                        &mut layers,
                        std::mem::replace(&mut layer, create_empty(shape_num)),
                        has_edges,
                        shape_num,
                    );
                    has_edges = false;
                    fill_offset = i32::try_from(bank_fills.len()).unwrap_or(i32::MAX);
                    line_offset = i32::try_from(if shape_num <= 3 {
                        lines.len()
                    } else {
                        lines2.len()
                    })
                    .unwrap_or(i32::MAX);
                    if let Some(fa) = &change.fill_styles {
                        bank_fills.extend(fa.fill_styles.iter().cloned());
                    }
                    if shape_num <= 3 {
                        if let Some(la) = &change.line_styles {
                            lines.extend(lines_v1(la));
                        }
                    } else if let Some(la) = &change.line_styles {
                        lines2.extend(lines2_v2(la));
                    }
                }
                if change.state_fill_style0 {
                    cur_fill0 = if change.fill_style0 == 0 {
                        0
                    } else {
                        change.fill_style0 + fill_offset
                    };
                    change.fill_style0 = cur_fill0;
                }
                if change.state_fill_style1 {
                    cur_fill1 = if change.fill_style1 == 0 {
                        0
                    } else {
                        change.fill_style1 + fill_offset
                    };
                    change.fill_style1 = cur_fill1;
                }
                if change.state_line_style {
                    line = if change.line_style == 0 {
                        0
                    } else {
                        change.line_style + line_offset
                    };
                    change.line_style = line;
                }
                if change.state_new_styles {
                    layer = layer_at(shape_num, x, y, cur_fill0, cur_fill1, line);
                } else {
                    if change.state_move_to
                        && !has_edges
                        && let Some(ShapeRecord::StyleChange(start)) =
                            layer.shape_records.first_mut()
                    {
                        start.state_move_to = false;
                    }
                    layer.shape_records.push(ShapeRecord::StyleChange(change));
                }
            } else if !matches!(record, ShapeRecord::End(_)) {
                layer.shape_records.push(record.clone());
                has_edges = true;
            }
        }
        finish_layer(&mut layers, layer, has_edges, shape_num);
        for part in &mut layers {
            if Self::has_edges(part) {
                compact_styles(part, &bank_fills, &lines, &lines2, shape_num);
            }
        }
        layers
    }

    /// Whether a layer carries edge records
    /// (Java `hasEdges`).
    #[must_use]
    pub fn has_edges(layer: &ShapeWithStyle) -> bool {
        layer
            .shape_records
            .iter()
            .any(|r| matches!(r, ShapeRecord::Straight(_) | ShapeRecord::Curved(_)))
    }

    /// Joins layers in paint order (Java
    /// `combine`).
    #[must_use]
    pub fn combine(layers: &[ShapeWithStyle]) -> ShapeWithStyle {
        let mut combined = ShapeWithStyle::default();
        if let Some(first) = layers.first() {
            combined.fill_styles = first.fill_styles.clone();
            combined.line_styles = first.line_styles.clone();
        }
        for (i, layer) in layers.iter().enumerate() {
            if i > 0 {
                let start = StyleChangeRecord {
                    state_new_styles: true,
                    fill_styles: Some(layer.fill_styles.clone()),
                    line_styles: Some(layer.line_styles.clone()),
                    state_move_to: starts_with_implicit_move(layer),
                    state_fill_style0: true,
                    state_fill_style1: true,
                    state_line_style: true,
                    ..StyleChangeRecord::default()
                };
                combined.shape_records.push(ShapeRecord::StyleChange(start));
            }
            for record in &layer.shape_records {
                if !matches!(record, ShapeRecord::End(_)) {
                    combined.shape_records.push(record.clone());
                }
            }
        }
        combined
            .shape_records
            .push(ShapeRecord::End(EndShapeRecord::default()));
        combined
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
fn compact_styles(
    layer: &mut ShapeWithStyle,
    bank_fills: &[FillStyle],
    lines: &[LineStyle],
    lines2: &[LineStyle2],
    shape_num: i32,
) {
    let mut used_fills: HashSet<i32> = HashSet::new();
    let mut used_lines: HashSet<i32> = HashSet::new();
    let (mut cur_fill0, mut cur_fill1, mut line) = (0_i32, 0_i32, 0_i32);
    for record in &layer.shape_records {
        match record {
            ShapeRecord::StyleChange(change) => {
                if change.state_fill_style0 {
                    cur_fill0 = change.fill_style0;
                }
                if change.state_fill_style1 {
                    cur_fill1 = change.fill_style1;
                }
                if change.state_line_style {
                    line = change.line_style;
                }
            }
            ShapeRecord::Straight(_) | ShapeRecord::Curved(_) => {
                used_fills.insert(cur_fill0);
                used_fills.insert(cur_fill1);
                used_lines.insert(line);
            }
            ShapeRecord::End(_) => {}
        }
    }
    let mut fill_map: Vec<i32> = vec![0; bank_fills.len() + 1];
    let mut local_fills: Vec<FillStyle> = Vec::new();
    let mut sorted_fills: Vec<i32> = used_fills.into_iter().filter(|i| *i >= 1).collect();
    sorted_fills.sort_unstable();
    for i in sorted_fills {
        if let Some(style) = bank_fills.get(usize::try_from(i - 1).unwrap_or(usize::MAX)) {
            local_fills.push(style.clone());
            fill_map[usize::try_from(i).unwrap_or(0)] =
                i32::try_from(local_fills.len()).unwrap_or(i32::MAX);
        }
    }
    let total_lines = if shape_num <= 3 {
        lines.len()
    } else {
        lines2.len()
    };
    let mut line_map: Vec<i32> = vec![0; total_lines + 1];
    let mut local_lines: Vec<LineStyle> = Vec::new();
    let mut local_lines2: Vec<LineStyle2> = Vec::new();
    let mut sorted_lines: Vec<i32> = used_lines.into_iter().filter(|i| *i >= 1).collect();
    sorted_lines.sort_unstable();
    for i in sorted_lines {
        if shape_num <= 3 {
            if let Some(style) = lines.get(usize::try_from(i - 1).unwrap_or(usize::MAX)) {
                local_lines.push(style.clone());
                line_map[usize::try_from(i).unwrap_or(0)] =
                    i32::try_from(local_lines.len()).unwrap_or(i32::MAX);
            }
        } else if let Some(style) = lines2.get(usize::try_from(i - 1).unwrap_or(usize::MAX)) {
            local_lines2.push(style.clone());
            line_map[usize::try_from(i).unwrap_or(0)] =
                i32::try_from(local_lines2.len()).unwrap_or(i32::MAX);
        }
    }
    layer.fill_styles.fill_styles = local_fills;
    layer.line_styles = if shape_num <= 3 {
        LineStyleArray::V1(local_lines)
    } else {
        LineStyleArray::V2(local_lines2)
    };
    for record in &mut layer.shape_records {
        if let ShapeRecord::StyleChange(change) = record {
            if change.state_fill_style0
                && let Some(mapped) =
                    fill_map.get(usize::try_from(change.fill_style0).unwrap_or(usize::MAX))
            {
                change.fill_style0 = *mapped;
            }
            if change.state_fill_style1
                && let Some(mapped) =
                    fill_map.get(usize::try_from(change.fill_style1).unwrap_or(usize::MAX))
            {
                change.fill_style1 = *mapped;
            }
            if change.state_line_style
                && let Some(mapped) =
                    line_map.get(usize::try_from(change.line_style).unwrap_or(usize::MAX))
            {
                change.line_style = *mapped;
            }
        }
    }
}

fn starts_with_implicit_move(layer: &ShapeWithStyle) -> bool {
    for record in &layer.shape_records {
        let is_move = match record {
            ShapeRecord::StyleChange(scr) => scr.state_move_to,
            _ => record.is_move(),
        };
        if is_move {
            return false;
        }
        if matches!(record, ShapeRecord::Straight(_) | ShapeRecord::Curved(_)) {
            return true;
        }
    }
    false
}
