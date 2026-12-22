// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-depth layer conversion for `convert_scene`
//! (step 2): span discovery and layer
//! assembly stay sequential in the original order;
//! per-depth frame collapse runs on the scene pool
//! against sentinel-mode converter clones, and the
//! merge assigns outline colors / uniqueIDs / imported
//! numbering in the original call order.

use ash_xfl::{Frame as XflFrame, Layer, LayerType, RawAttrs};

use crate::flash::timeline::builder::Timeline;
use crate::flash::xfl::converter::context::Converter;

use super::depth::collapse_depth_frames;
use super::scene::empty_frame;
use crate::flash::xfl::converter::symbols_par::rewrite_frames;

/// Depth/mask/ordinary layer assembly (Java
/// `maxDepth..0` loop body of `convertTimelines`).
#[derive(Clone, Copy)]
enum DepthItem {
    Mask {
        depth: i32,
        start: usize,
        end: usize,
    },
    Masked {
        depth: i32,
        start: usize,
        end: usize,
    },
    Fallback {
        end: usize,
    },
    Ordinary {
        depth: i32,
    },
}
impl DepthItem {
    fn work_depth(&self) -> i32 {
        match self {
            Self::Mask { depth, .. } | Self::Masked { depth, .. } | Self::Ordinary { depth } => {
                *depth
            }
            Self::Fallback { .. } => 0,
        }
    }
    fn work_range(&self, scene_start: usize, scene_end: usize) -> std::ops::RangeInclusive<usize> {
        match self {
            Self::Mask { start, end, .. } | Self::Masked { start, end, .. } => *start..=*end,
            Self::Fallback { .. } => 0..=0,
            Self::Ordinary { .. } => scene_start..=scene_end,
        }
    }
}
struct DepthPlan {
    spans_empty: bool,
    covered_by_mask: bool,
}
struct DepthWork {
    frames: Vec<XflFrame>,
    uids: u32,
    imported: Vec<(i32, String)>,
    names_inserted: Vec<(i32, String)>,
    files_diff: Vec<(String, Vec<u8>)>,
    dat_diff: Vec<(String, Vec<u8>)>,
}

pub(super) fn convert_depth_layers(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    scene_start: usize,
    scene_end: usize,
    frame_count: usize,
    layers: &mut Vec<Layer>,
    index: &mut i32,
) {
    let (items, plans) = phase_discover_depth_spans(timeline, scene_start, scene_end, frame_count);
    let results = phase_run_depth_work(converter, timeline, &items, scene_start, scene_end);
    // Deterministic merge in the original loop order:
    // outline colors, uniqueIDs and imported numbering are
    // assigned here exactly as the sequential loop did.
    let mut state = MergeState {
        cur_mask_index: -1,
        span_emitted: false,
    };
    for (item, mut work) in items.into_iter().zip(results) {
        merge_work_preamble(converter, &mut work);
        merge_depth_item(converter, item, work, &plans, layers, index, &mut state);
    }
}

/// Merge state threaded over depth items.
struct MergeState {
    cur_mask_index: i32,
    span_emitted: bool,
}

/// Per-depth work merge preamble: uid/import numbering,
/// names/files replay, and frame rewriting.
fn merge_work_preamble(converter: &mut Converter<'_>, work: &mut DepthWork) {
    let uid_map: Vec<String> = (0..work.uids)
        .map(|k| {
            if let Some(seq) = &mut converter.uid_sentinel {
                let value = format!("uidWS{}", *seq + k);
                value
            } else {
                converter.component_instance_counter =
                    converter.component_instance_counter.saturating_add(1);
                converter.component_instance_counter.to_string()
            }
        })
        .collect();
    if let Some(seq) = &mut converter.uid_sentinel {
        *seq += work.uids;
    }
    let mut imp_map: Vec<(String, String)> = Vec::new();
    for (seq, (id, kind)) in work.imported.iter().enumerate() {
        if converter.color_sentinel.is_some() {
            let parent_seq = converter.imported_events.len();
            converter.imported_events.push((*id, kind.clone()));
            imp_map.push((
                format!("\u{1}imp{seq}\u{2}"),
                format!("\u{1}imp{parent_seq}\u{2}"),
            ));
        } else {
            converter.imported_counter += 1;
            let final_name = if kind == "Font" {
                format!("imported/Imported Font {}", converter.imported_counter)
            } else {
                format!("imported/{kind} {}", converter.imported_counter)
            };
            converter.names.insert(*id, final_name.clone());
            imp_map.push((format!("\u{1}imp{seq}\u{2}"), final_name));
        }
    }
    for (id, name) in &work.names_inserted {
        converter.names.entry(*id).or_insert_with(|| name.clone());
        // in sentinel (worker) mode also
        // record the insertion upward, so the
        // symbol-pool merge can replay it instead
        // of diffing the whole names map per symbol.
        if converter.color_sentinel.is_some() {
            converter.names_inserted.push((*id, name.clone()));
        }
    }
    converter.files.extend(std::mem::take(&mut work.files_diff));
    converter
        .dat_files
        .extend(std::mem::take(&mut work.dat_diff));
    rewrite_frames(&mut work.frames, &uid_map, &imp_map);
}

/// Emits one merged depth layer.
fn merge_depth_item(
    converter: &mut Converter<'_>,
    item: DepthItem,
    work: DepthWork,
    plans: &std::collections::HashMap<i32, DepthPlan>,
    layers: &mut Vec<Layer>,
    index: &mut i32,
    state: &mut MergeState,
) {
    match item {
        DepthItem::Mask { depth, .. } => {
            let color = converter.next_outline_color();
            state.cur_mask_index = *index;
            state.span_emitted = false;
            let mut raw = RawAttrs::from([
                ("color".to_string(), color),
                ("locked".to_string(), "true".to_string()),
            ]);
            let _ = &mut raw;
            layers.push(Layer {
                name: Some(format!("Layer {}", *index + 1)),
                layer_type: LayerType::Mask,
                parent_layer_index: None,
                frames: work.frames,
                children: Vec::new(),
                raw_attrs: raw,
            });
            *index += 1;
            let _ = depth;
        }
        DepthItem::Masked { .. } => {
            let color = converter.next_outline_color();
            if work.frames.is_empty() || work.frames.iter().all(|f| f.elements.is_empty()) {
                return;
            }
            layers.push(Layer {
                name: Some(format!("Layer {}", *index + 1)),
                layer_type: LayerType::Masked,
                parent_layer_index: Some(state.cur_mask_index),
                frames: work.frames,
                children: Vec::new(),
                raw_attrs: RawAttrs::from([
                    ("color".to_string(), color),
                    ("locked".to_string(), "true".to_string()),
                ]),
            });
            *index += 1;
            state.span_emitted = true;
        }
        DepthItem::Fallback { end, .. } => {
            if !state.span_emitted {
                let color = converter.next_outline_color();
                layers.push(Layer {
                    name: Some(format!("Layer {}", *index + 1)),
                    layer_type: LayerType::Masked,
                    parent_layer_index: Some(state.cur_mask_index),
                    frames: vec![empty_frame(0, u32::try_from(end + 1).unwrap_or(u32::MAX))],
                    children: Vec::new(),
                    raw_attrs: RawAttrs::from([
                        ("color".to_string(), color),
                        ("locked".to_string(), "true".to_string()),
                    ]),
                });
                *index += 1;
            }
        }
        DepthItem::Ordinary { depth } => {
            let plan = plans
                .get(&depth)
                .unwrap_or_else(|| panic!("depth plan recorded for {depth}"));
            if (work.frames.is_empty() || work.frames.iter().all(|f| f.elements.is_empty()))
                && plan.spans_empty
            {
                return;
            }
            let color = converter.next_outline_color();
            let mut raw = RawAttrs::from([("color".to_string(), color)]);
            if depth == 1 {
                raw.insert("current".to_string(), "true".to_string());
                raw.insert("isSelected".to_string(), "true".to_string());
            }
            if plan.covered_by_mask && !plan.spans_empty {
                return;
            }
            layers.push(Layer {
                name: Some(format!("Layer {}", *index + 1)),
                layer_type: LayerType::Normal,
                parent_layer_index: None,
                frames: work.frames,
                children: Vec::new(),
                raw_attrs: raw,
            });
            *index += 1;
        }
    }
}

fn phase_discover_depth_spans(
    timeline: &Timeline,
    scene_start: usize,
    scene_end: usize,
    frame_count: usize,
) -> (Vec<DepthItem>, std::collections::HashMap<i32, DepthPlan>) {
    // Depth layers with mask handling (Java
    // maxDepth..0 loop), parallelized per depth
    // (step 2): span discovery and layer
    // assembly stay sequential in the original order;
    // per-depth frame collapse runs on the scene pool
    // against sentinel-mode converter clones, and the
    // merge assigns outline colors / uniqueIDs / imported
    // numbering in the original call order.
    let depths_present: Vec<i32> = {
        let mut set = std::collections::BTreeSet::new();
        for frame in timeline.frames.iter().skip(scene_start).take(frame_count) {
            set.extend(frame.layers.keys().copied());
        }
        set.into_iter().collect()
    };
    let max_depth = depths_present.iter().max().copied().unwrap_or(-1);
    let mut items: Vec<DepthItem> = Vec::new();
    let mut plans: std::collections::HashMap<i32, DepthPlan> = std::collections::HashMap::new();
    let mut handled_mask_spans: Vec<(i32, usize, usize)> = Vec::new();
    for depth in (0..=max_depth).rev() {
        // Mask spans starting at this depth.
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut span_start: Option<usize> = None;
        for offset in scene_start..=scene_end {
            let state = timeline.frames.get(offset).and_then(|f| f.layer(depth));
            let clipped = state.is_some_and(|s| s.clip_depth > depth);
            match (clipped, span_start) {
                (true, None) => span_start = Some(offset),
                (false, Some(start)) => {
                    spans.push((start, offset - 1));
                    span_start = None;
                }
                _ => {}
            }
        }
        if let Some(start) = span_start {
            spans.push((start, scene_end));
        }
        for (start, end) in &spans {
            if handled_mask_spans.contains(&(depth, *start, *end)) {
                continue;
            }
            handled_mask_spans.push((depth, *start, *end));
            let clip_depth = timeline
                .frames
                .get(*start)
                .and_then(|f| f.layer(depth))
                .map_or(depth, |s| s.clip_depth);
            items.push(DepthItem::Mask {
                depth,
                start: *start,
                end: *end,
            });
            // Masked depths inside the span.
            for nd in (depth + 1..clip_depth).rev() {
                items.push(DepthItem::Masked {
                    depth: nd,
                    start: *start,
                    end: *end,
                });
            }
            items.push(DepthItem::Fallback { end: *end });
        }
        // Depths inside a mask span whose layer was already
        // emitted as masked are skipped by Java's
        // depthToFrames clearing; detect via handled spans
        // (state after this depth's spans, as in the
        // original sequential loop).
        let covered_by_mask = handled_mask_spans.iter().any(|(mask_depth, start, end)| {
            let clip = timeline
                .frames
                .get(*start)
                .and_then(|f| f.layer(*mask_depth))
                .map_or(*mask_depth, |s| s.clip_depth);
            depth > *mask_depth && depth < clip && *start <= scene_end && *end >= scene_start
        });
        plans.insert(
            depth,
            DepthPlan {
                spans_empty: spans.is_empty(),
                covered_by_mask,
            },
        );
        items.push(DepthItem::Ordinary { depth });
    }
    (items, plans)
}

fn phase_run_depth_work(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    items: &[DepthItem],
    scene_start: usize,
    scene_end: usize,
) -> Vec<DepthWork> {
    let pool = converter.scene_pool_shared();
    let template = converter.worker_clone();
    let base_files_len = template.files.len();
    let base_dat_len = template.dat_files.len();
    let results: Vec<DepthWork> = {
        use rayon::prelude::*;
        pool.install(|| {
            items
                .par_iter()
                .map(|item| {
                    let mut conv = template.worker_clone();
                    let frames = match item {
                        DepthItem::Fallback { .. } => Vec::new(),
                        _ => collapse_depth_frames(
                            &mut conv,
                            timeline,
                            item.work_depth(),
                            item.work_range(scene_start, scene_end),
                        ),
                    };
                    DepthWork {
                        frames,
                        uids: conv.uid_sentinel.unwrap_or(0),
                        imported: std::mem::take(&mut conv.imported_events),
                        names_inserted: std::mem::take(&mut conv.names_inserted),
                        files_diff: conv.files.split_off(base_files_len),
                        dat_diff: conv.dat_files.split_off(base_dat_len),
                    }
                })
                .collect()
        })
    };
    results
}
