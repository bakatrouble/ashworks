// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel per-depth frame-collapse work for
//! `convert_depth_layers`: each depth item runs on
//! the scene pool against a sentinel-mode converter
//! clone; ordinary depths are mask-trimmed after
//! collapse (Java `depthToFrames.clear` coverage,
//! `XFLConverter.java:5373-5403`).

use ash_xfl::Frame as XflFrame;

use super::depth::collapse_depth_frames;
use super::scene_depth::{DepthItem, DepthPlan};
use super::scene_depth_trim::trim_covered_frames;
use crate::xfl::converter::context::Converter;
use ffdec_swf::timeline::builder::Timeline;

pub(super) struct DepthWork {
    pub(super) frames: Vec<XflFrame>,
    pub(super) uids: u32,
    pub(super) imported: Vec<(i32, String)>,
    pub(super) names_inserted: Vec<(i32, String)>,
    pub(super) files_diff: Vec<(String, Vec<u8>)>,
    pub(super) dat_diff: Vec<(String, Vec<u8>)>,
}

pub(super) fn phase_run_depth_work(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    items: &[DepthItem],
    scene_start: usize,
    scene_end: usize,
    plans: &std::collections::HashMap<i32, DepthPlan>,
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
                        DepthItem::Ordinary { depth } => {
                            let collapsed = collapse_depth_frames(
                                &mut conv,
                                timeline,
                                *depth,
                                item.work_range(scene_start, scene_end),
                            );
                            match plans.get(depth) {
                                Some(plan) => trim_covered_frames(collapsed, &plan.covered),
                                None => collapsed,
                            }
                        }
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
