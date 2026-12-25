// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachable single-frame shape-only Graphic symbol count
//! (placed as shape characters, no wrapper sprite).

use std::collections::HashSet;

use super::xfl_roundtrip_support_test::{Reach, walk_frames};

pub(crate) fn main_total_frames(document: &ash_xfl::DomDocument) -> usize {
    // Sum per-scene spans (an empty scene still emits one ShowFrame).
    let mut total = 0usize;
    for timeline in &document.timelines {
        let mut scene = 0usize;
        walk_frames(timeline, &mut |fr| {
            scene = scene.max(fr.index + fr.duration as usize);
        });
        total += scene.max(1);
    }
    total
}

pub(crate) fn count_shape_graphics(symbols: &[ash_xfl::SymbolItem], reach: &Reach) -> usize {
    let mut button_refs: HashSet<String> = HashSet::new();
    for s in symbols {
        if s.symbol_type != ash_xfl::SymbolType::Button
            || !reach.syms.contains(s.name.as_deref().unwrap_or(""))
        {
            continue;
        }
        if let Some(tl) = &s.timeline {
            walk_frames(tl, &mut |fr| {
                for el in &fr.elements {
                    if let Some(r) = el.library_item_ref.as_deref() {
                        button_refs.insert(r.to_string());
                    }
                }
            });
        }
    }
    symbols
        .iter()
        .filter(|s| {
            reach.syms.contains(s.name.as_deref().unwrap_or(""))
                && !button_refs.contains(s.name.as_deref().unwrap_or(""))
                && s.symbol_type == ash_xfl::SymbolType::Graphic
                && s.timeline.as_ref().is_some_and(|tl| {
                    let mut total = 0usize;
                    let mut ok = false;
                    walk_frames(tl, &mut |fr| {
                        total = total.max(fr.index + fr.duration as usize);
                        for el in &fr.elements {
                            ok = matches!(
                                el.kind,
                                ash_xfl::ElementKind::Shape | ash_xfl::ElementKind::Primitive
                            ) && el.filters.is_empty()
                                && !el.raw_attrs.contains_key("blendMode")
                                && !el.raw_attrs.contains_key("cacheAsBitmap");
                        }
                    });
                    total == 1 && ok
                })
        })
        .count()
}
