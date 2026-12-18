// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel `convert_symbols` driver (FLEX-261 slice A).
//!
//! Per-symbol conversion runs on the decompile pool
//! (`build_decompile_pool`, `settings.threads`, 0 = rayon
//! default sizing; never inline on the caller thread).
//! Workers compute against cloned converter snapshots in
//! sentinel mode: order-dependent counters (outline colors,
//! item IDs, component uniqueIDs, imported-name numbering)
//! emit per-symbol sentinels instead of advancing shared
//! state. The merge then walks results in `character_ids()`
//! order assigning the real counters exactly as the former
//! sequential loop did, so output is identical.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use flex_xfl::{RawAttrs, SymbolItem};

use super::context::Converter;
use super::library::convert_one_symbol;
use crate::flash::abc::types::method_body::batch::build_decompile_pool;

struct SymbolWork {
    symbol: Option<(String, SymbolItem)>,
    colors: u32,
    items: u32,
    uids: u32,
    imported: Vec<(i32, String)>,
    names_diff: Vec<(i32, String)>,
    files_diff: Vec<(String, Vec<u8>)>,
    dat_diff: Vec<(String, Vec<u8>)>,
}

/// Convert all library symbols in parallel; see module doc.
pub fn convert_symbols_parallel(
    converter: &mut Converter<'_>,
    timestamp: i64,
) -> Vec<(String, SymbolItem)> {
    crate::flash::abc::types::method_body::install_panic_message_hook();
    let ids = converter.character_ids();
    // Build the shared scene pool once here so
    // every worker clone inherits the same pool
    // (FLEX-271; per-symbol pool builds churned
    // 2275 thread sets on SDT.swf).
    let _shared_pool = converter.scene_pool_shared();
    if let Some(sink) = &converter.progress {
        sink.phase(crate::flash::xfl::progress::XflPhase::Symbols);
        sink.symbols_total(ids.len());
    }
    let template = converter.worker_clone();
    let threads = converter.settings.threads;
    let resolved = if threads == 0 {
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    } else {
        threads
    };
    let pool = build_decompile_pool(threads);
    let slots: Vec<Mutex<Option<SymbolWork>>> = (0..ids.len()).map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let ids_ref = &ids;
    pool.scope(|scope| {
        for _ in 0..(resolved * 2).max(2) {
            let base = template.worker_clone();
            let slots_ref = &slots;
            let next_ref = &next;
            scope.spawn(move |_| {
                loop {
                    let idx = next_ref.fetch_add(1, Ordering::SeqCst);
                    if idx >= ids_ref.len() {
                        break;
                    }
                    let mut conv = base.worker_clone();
                    let symbol = convert_one_symbol(&mut conv, ids_ref[idx], timestamp);
                    let work = SymbolWork {
                        symbol,
                        colors: conv.color_sentinel.unwrap_or(0),
                        items: conv.item_sentinel.unwrap_or(0),
                        uids: conv.uid_sentinel.unwrap_or(0),
                        imported: std::mem::take(&mut conv.imported_events),
                        // FLEX-271: every names-map insertion
                        // during conversion is recorded in
                        // `names_inserted` (symbol_name_full
                        // defaults + depth-merge replay in
                        // sentinel mode); imported sentinel
                        // inserts travel via `imported` above.
                        // This replaces the former whole-map
                        // diff scan per symbol.
                        names_diff: conv.names_inserted.clone(),
                        files_diff: conv.files.split_off(base.files.len()),
                        dat_diff: conv.dat_files.split_off(base.dat_files.len()),
                    };
                    *slots_ref[idx]
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(work);
                    if let Some(sink) = &conv.progress {
                        sink.symbol_completed();
                    }
                }
            });
        }
    });
    merge(converter, &slots)
}

fn merge(
    converter: &mut Converter<'_>,
    slots: &[Mutex<Option<SymbolWork>>],
) -> Vec<(String, SymbolItem)> {
    let mut out = Vec::new();
    for slot in slots {
        let work = slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .unwrap_or_else(|| panic!("every symbol processed"));
        // Real counter assignment in character order — the
        // exact sequence the sequential loop produced.
        let colors: Vec<String> = (0..work.colors)
            .map(|_| converter.next_outline_color())
            .collect();
        let items: Vec<String> = (0..work.items).map(|_| converter.next_item_id()).collect();
        let uids: Vec<String> = (0..work.uids)
            .map(|_| {
                converter.component_instance_counter =
                    converter.component_instance_counter.saturating_add(1);
                converter.component_instance_counter.to_string()
            })
            .collect();
        let mut imported_map: Vec<(String, String)> = Vec::new();
        for (seq, (id, kind)) in work.imported.iter().enumerate() {
            converter.imported_counter += 1;
            let final_name = if kind == "Font" {
                format!("imported/Imported Font {}", converter.imported_counter)
            } else {
                format!("imported/{kind} {}", converter.imported_counter)
            };
            converter.names.insert(*id, final_name.clone());
            imported_map.push((format!("\u{1}imp{seq}\u{2}"), final_name));
        }
        for (id, name) in &work.names_diff {
            converter.names.entry(*id).or_insert_with(|| name.clone());
        }
        converter.files.extend(work.files_diff);
        converter.dat_files.extend(work.dat_diff);
        if let Some((href, mut symbol)) = work.symbol {
            rewrite_symbol(&mut symbol, &colors, &items, &uids, &imported_map);
            out.push((href, symbol));
        }
    }
    out
}

fn sentinel_index(value: &str, prefix: &str) -> Option<usize> {
    value.strip_prefix(prefix)?.parse().ok()
}

fn rewrite_imp(text: &mut String, imp: &[(String, String)]) {
    if text.contains('\u{1}') {
        for (sentinel, fin) in imp {
            *text = text.replace(sentinel, fin);
        }
    }
}

pub(crate) fn rewrite_raw(
    raw: &mut RawAttrs,
    colors: &[String],
    items: &[String],
    uids: &[String],
    imp: &[(String, String)],
) {
    for value in raw.values_mut() {
        if let Some(n) = sentinel_index(value, "#WS") {
            if let Some(real) = colors.get(n) {
                value.clone_from(real);
            }
        } else if let Some(n) = sentinel_index(value, "itemWS") {
            if let Some(real) = items.get(n) {
                value.clone_from(real);
            }
        } else if let Some(n) = sentinel_index(value, "uidWS") {
            if let Some(real) = uids.get(n) {
                value.clone_from(real);
            }
        } else {
            rewrite_imp(value, imp);
        }
    }
}

fn rewrite_symbol(
    symbol: &mut SymbolItem,
    colors: &[String],
    items: &[String],
    uids: &[String],
    imp: &[(String, String)],
) {
    if let Some(name) = &mut symbol.name {
        rewrite_imp(name, imp);
    }
    rewrite_raw(&mut symbol.linkage_attrs, colors, items, uids, imp);
    if let Some(xml) = &mut symbol.parameters_xml {
        rewrite_imp(xml, imp);
    }
    if let Some(xml) = &mut symbol.class_properties_xml {
        rewrite_imp(xml, imp);
    }
    if let Some(icon) = &mut symbol.custom_icon {
        rewrite_raw(icon, colors, items, uids, imp);
    }
    rewrite_raw(&mut symbol.raw_attrs, colors, items, uids, imp);
    if let Some(timeline) = &mut symbol.timeline {
        rewrite_raw(&mut timeline.raw_attrs, colors, items, uids, imp);
        for layer in &mut timeline.layers {
            rewrite_layer(layer, colors, items, uids, imp);
        }
    }
}

fn rewrite_layer(
    layer: &mut flex_xfl::Layer,
    colors: &[String],
    items: &[String],
    uids: &[String],
    imp: &[(String, String)],
) {
    if let Some(name) = &mut layer.name {
        rewrite_imp(name, imp);
    }
    rewrite_raw(&mut layer.raw_attrs, colors, items, uids, imp);
    for frame in &mut layer.frames {
        rewrite_raw(&mut frame.raw_attrs, colors, items, uids, imp);
        if let Some(label) = &mut frame.label {
            rewrite_imp(label, imp);
        }
        if let Some(script) = &mut frame.script {
            rewrite_imp(script, imp);
        }
        for hint in &mut frame.morph_hints {
            rewrite_raw(&mut hint.raw_attrs, colors, items, uids, imp);
        }
        for element in &mut frame.elements {
            rewrite_element(element, colors, items, uids, imp);
        }
    }
    for child in &mut layer.children {
        rewrite_layer(child, colors, items, uids, imp);
    }
}

pub(crate) fn rewrite_element(
    element: &mut flex_xfl::TimelineElement,
    colors: &[String],
    items: &[String],
    uids: &[String],
    imp: &[(String, String)],
) {
    rewrite_raw(&mut element.raw_attrs, colors, items, uids, imp);
    for text in [
        &mut element.library_item_ref,
        &mut element.bitmap_item_ref,
        &mut element.name,
    ]
    .into_iter()
    .flatten()
    {
        rewrite_imp(text, imp);
    }
    if let Some(color) = &mut element.color {
        rewrite_raw(&mut color.raw_attrs, colors, items, uids, imp);
    }
    for filter in &mut element.filters {
        rewrite_raw(&mut filter.raw_attrs, colors, items, uids, imp);
    }
    if let Some(text) = &mut element.text {
        rewrite_raw(&mut text.raw_attrs, colors, items, uids, imp);
        for run in &mut text.runs {
            if let Some(face) = &mut run.face {
                rewrite_imp(face, imp);
            }
            rewrite_raw(&mut run.raw_attrs, colors, items, uids, imp);
        }
    }
    for member in &mut element.members {
        rewrite_element(member, colors, items, uids, imp);
    }
}

/// Rewrite sentinel uniqueIDs/imported names in one depth's
/// collapsed frames (scene-level merge, FLEX-261 slice A
/// step 2). Colors/itemIDs never appear inside frames.
pub(crate) fn rewrite_frames(
    frames: &mut [flex_xfl::Frame],
    uids: &[String],
    imp: &[(String, String)],
) {
    for frame in frames {
        rewrite_raw(&mut frame.raw_attrs, &[], &[], uids, imp);
        if let Some(label) = &mut frame.label {
            rewrite_imp(label, imp);
        }
        if let Some(script) = &mut frame.script {
            rewrite_imp(script, imp);
        }
        for hint in &mut frame.morph_hints {
            rewrite_raw(&mut hint.raw_attrs, &[], &[], uids, imp);
        }
        for element in &mut frame.elements {
            rewrite_element(element, &[], &[], uids, imp);
        }
    }
}
