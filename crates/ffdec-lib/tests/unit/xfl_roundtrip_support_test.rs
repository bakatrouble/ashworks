// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared helpers for the SDT XFL round-trip co-bar
//! test (`xfl_roundtrip_test`): inventory counting,
//! model-computed boundary strips, and the reachable-
//! closure walk used for inventory equivalence.

use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) fn kind_counts(swf: &ffdec_lib::flash::swf::Swf) -> BTreeMap<&'static str, usize> {
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
    let mut kinds: BTreeMap<&'static str, usize> = BTreeMap::new();
    for id in swf.character_ids() {
        let kind = match swf.get_character(id) {
            Some(ResolvedTag::DefineSprite(_)) => "sprite",
            Some(
                ResolvedTag::DefineShape(_)
                | ResolvedTag::DefineShape2(_)
                | ResolvedTag::DefineShape3(_)
                | ResolvedTag::DefineShape4(_),
            ) => "shape",
            Some(ResolvedTag::DefineMorphShape(_) | ResolvedTag::DefineMorphShape2(_)) => "morph",
            Some(ResolvedTag::DefineText(_) | ResolvedTag::DefineText2(_)) => "text",
            Some(ResolvedTag::DefineEditText(_)) => "edittext",
            Some(ResolvedTag::DefineButton(_) | ResolvedTag::DefineButton2(_)) => "button",
            Some(
                ResolvedTag::DefineFont(_)
                | ResolvedTag::DefineFont2(_)
                | ResolvedTag::DefineFont3(_)
                | ResolvedTag::DefineFont4(_),
            ) => "font",
            Some(
                ResolvedTag::DefineBits(_)
                | ResolvedTag::DefineBitsJpeg2(_)
                | ResolvedTag::DefineBitsJpeg3(_)
                | ResolvedTag::DefineBitsLossless(_)
                | ResolvedTag::DefineBitsLossless2(_)
                | ResolvedTag::DefineBitsJpeg4(_),
            ) => "image",
            Some(ResolvedTag::DefineSound(_)) => "sound",
            Some(ResolvedTag::DefineVideoStream(_)) => "video",
            Some(_) => "other",
            None => "missing",
        };
        *kinds.entry(kind).or_default() += 1;
    }
    kinds
}

pub(crate) fn walk_frames(tl: &flex_xfl::Timeline, f: &mut impl FnMut(&flex_xfl::Frame)) {
    fn walk(layer: &flex_xfl::Layer, f: &mut impl FnMut(&flex_xfl::Frame)) {
        for frame in &layer.frames {
            f(frame);
        }
        for c in &layer.children {
            walk(c, f);
        }
    }
    for l in &tl.layers {
        walk(l, f);
    }
}

pub(crate) fn walk_frames_mut(
    tl: &mut flex_xfl::Timeline,
    f: &mut impl FnMut(&mut flex_xfl::Frame),
) {
    fn walk(layer: &mut flex_xfl::Layer, f: &mut impl FnMut(&mut flex_xfl::Frame)) {
        for frame in &mut layer.frames {
            f(frame);
        }
        for c in &mut layer.children {
            walk(c, f);
        }
    }
    for l in &mut tl.layers {
        walk(l, f);
    }
}

fn timeline_scripted_and_tweened(tl: &flex_xfl::Timeline) -> bool {
    let (mut s, mut t) = (false, false);
    walk_frames(tl, &mut |fr| {
        s |= fr.script.as_ref().is_some_and(|x| !x.is_empty());
        t |= fr.tween_type.is_some();
    });
    s && t
}

/// Boundary: scripted+tweened timelines (flex-media
/// `Tweened` gate) lose frame scripts, names recorded.
pub(crate) fn strip_tweened_scripted(
    document: &flex_xfl::DomDocument,
    symbols: &[flex_xfl::SymbolItem],
) -> (
    flex_xfl::DomDocument,
    Vec<flex_xfl::SymbolItem>,
    Vec<String>,
) {
    let mut doc = document.clone();
    let mut syms = symbols.to_vec();
    let mut stripped = Vec::new();
    if let Some(main) = doc.timelines.first_mut()
        && timeline_scripted_and_tweened(main)
    {
        walk_frames_mut(main, &mut |fr| fr.script = None);
        stripped.push("<Document:main>".to_string());
    }
    for s in &mut syms {
        let Some(tl) = s.timeline.as_mut() else {
            continue;
        };
        if timeline_scripted_and_tweened(tl) {
            stripped.push(s.name.clone().unwrap_or_default());
            walk_frames_mut(tl, &mut |fr| {
                fr.script = None;
            });
        }
    }
    (doc, syms, stripped)
}

/// Boundary: authored morph hints drop everywhere
/// (automatic pairing substitutes). Returns the
/// hinted-frame count before stripping.
pub(crate) fn strip_hints(
    doc: &mut flex_xfl::DomDocument,
    syms: &mut [flex_xfl::SymbolItem],
) -> usize {
    let mut count = 0usize;
    let mut clear = |fr: &mut flex_xfl::Frame| {
        if fr.has_morph_hints {
            count += 1;
        }
        fr.has_morph_hints = false;
        fr.morph_hints.clear();
    };
    for tl in &mut doc.timelines {
        walk_frames_mut(tl, &mut clear);
    }
    for s in syms.iter_mut() {
        if let Some(tl) = &mut s.timeline {
            walk_frames_mut(tl, &mut clear);
        }
    }
    count
}

pub(crate) fn library_faces(doc: &flex_xfl::DomDocument) -> HashSet<String> {
    doc.fonts
        .iter()
        .filter_map(|f| f.raw_attrs.get("font").cloned())
        .collect()
}

fn is_library_static(el: &flex_xfl::TimelineElement, faces: &HashSet<String>) -> bool {
    el.kind == flex_xfl::ElementKind::Text
        && el.text.as_ref().is_some_and(|t| {
            !t.dynamic
                && t.runs.iter().any(|r| {
                    r.face
                        .as_deref()
                        .is_some_and(|f| faces.contains(f.strip_suffix('*').unwrap_or(f)))
                })
        })
}
fn strip_static_elements(
    els: &mut Vec<flex_xfl::TimelineElement>,
    faces: &HashSet<String>,
    count: &mut usize,
) {
    let mut kept = Vec::with_capacity(els.len());
    for mut el in els.drain(..) {
        if is_library_static(&el, faces) {
            *count += 1;
            continue;
        }
        strip_static_elements(&mut el.members, faces, count);
        kept.push(el);
    }
    *els = kept;
}

/// Boundary: static text in library faces (XFL font
/// items carry no glyph outlines; flex-media resolves
/// static faces from system fonts). Counted+stripped.
pub(crate) fn strip_library_static(
    doc: &mut flex_xfl::DomDocument,
    syms: &mut [flex_xfl::SymbolItem],
    orig: &flex_xfl::DomDocument,
) -> usize {
    let faces = library_faces(orig);
    let mut count = 0usize;
    let mut strip_tl = |tl: &mut flex_xfl::Timeline| {
        walk_frames_mut(tl, &mut |fr| {
            strip_static_elements(&mut fr.elements, &faces, &mut count);
        });
    };
    for tl in &mut doc.timelines {
        strip_tl(tl);
    }
    for s in syms.iter_mut() {
        if let Some(tl) = &mut s.timeline {
            strip_tl(tl);
        }
    }
    count
}

/// Boundary: scale grids flex-media gates (negative
/// or partial corners; tested authored-XFL semantics)
/// are stripped, names recorded.
pub(crate) fn strip_gated_scale_grids(syms: &mut [flex_xfl::SymbolItem]) -> Vec<String> {
    let mut stripped = Vec::new();
    for s in syms.iter_mut() {
        let corners = [
            "scaleGridLeft",
            "scaleGridRight",
            "scaleGridTop",
            "scaleGridBottom",
        ];
        let gated = s.raw_attrs.contains_key("scaleGrid")
            || s.scale_grid_corners
                .is_some_and(|(l, r, t, b)| l < 0.0 || t < 0.0 || l >= r || t >= b)
            || (s.scale_grid_corners.is_none()
                && corners.iter().any(|k| s.raw_attrs.contains_key(*k)));
        if gated {
            stripped.push(s.name.clone().unwrap_or_default());
            s.scale_grid_corners = None;
            s.raw_attrs.remove("scaleGrid");
            for k in corners {
                s.raw_attrs.remove(k);
            }
        }
    }
    stripped
}

#[derive(Default)]
pub(crate) struct Reach {
    pub(crate) syms: HashSet<String>,
    pub(crate) dyn_text: usize,
    pub(crate) static_kept: usize,
    pub(crate) bitmaps: HashSet<String>,
    pub(crate) dyn_faces: HashSet<String>,
    pub(crate) sound_frames: usize,
}

fn walk_element(
    el: &flex_xfl::TimelineElement,
    by_name: &HashMap<String, usize>,
    faces: &HashSet<String>,
    reach: &mut Reach,
    work: &mut Vec<usize>,
    seen: &mut HashSet<usize>,
) {
    match el.kind {
        flex_xfl::ElementKind::SymbolInstance => {
            if let Some(r) = el.library_item_ref.as_deref()
                && let Some(&i) = by_name.get(r)
            {
                reach.syms.insert(r.to_string());
                if seen.insert(i) {
                    work.push(i);
                }
            }
        }
        flex_xfl::ElementKind::BitmapInstance => {
            if let Some(r) = el.bitmap_item_ref.as_deref() {
                reach.bitmaps.insert(r.to_string());
            }
        }
        flex_xfl::ElementKind::Text => {
            if let Some(t) = &el.text {
                if t.dynamic || t.input {
                    reach.dyn_text += 1;
                    if let Some(f) = t.runs.first().and_then(|r| r.face.as_deref()) {
                        reach
                            .dyn_faces
                            .insert(f.strip_suffix('*').unwrap_or(f).to_string());
                    }
                } else if !t.runs.iter().any(|r| {
                    r.face
                        .as_deref()
                        .is_some_and(|f| faces.contains(f.strip_suffix('*').unwrap_or(f)))
                }) {
                    reach.static_kept += 1;
                }
            }
        }
        _ => {}
    }
    if let Some(shape) = &el.shape {
        for fill in shape
            .fills
            .iter()
            .map(|e| &e.fill)
            .chain(shape.strokes.iter().map(|e| &e.paint))
        {
            if let flex_xfl::FillKind::Bitmap {
                bitmap_path: Some(p),
                ..
            } = fill
            {
                reach.bitmaps.insert(p.clone());
            }
        }
    }
    for m in &el.members {
        walk_element(m, by_name, faces, reach, work, seen);
    }
}

fn walk_timeline_reach(
    tl: &flex_xfl::Timeline,
    by_name: &HashMap<String, usize>,
    faces: &HashSet<String>,
    reach: &mut Reach,
    work: &mut Vec<usize>,
    seen: &mut HashSet<usize>,
) {
    fn walk_layer(
        layer: &flex_xfl::Layer,
        by_name: &HashMap<String, usize>,
        faces: &HashSet<String>,
        reach: &mut Reach,
        work: &mut Vec<usize>,
        seen: &mut HashSet<usize>,
    ) {
        for fr in &layer.frames {
            if fr.raw_attrs.contains_key("soundName") {
                reach.sound_frames += 1;
            }
            for el in &fr.elements {
                walk_element(el, by_name, faces, reach, work, seen);
            }
        }
        for c in &layer.children {
            walk_layer(c, by_name, faces, reach, work, seen);
        }
    }
    for l in &tl.layers {
        walk_layer(l, by_name, faces, reach, work, seen);
    }
}

/// Reachable-from-main closure over the converted
/// model: symbols, dynamic/static-kept texts, bitmap
/// paths (instances + fills), dynamic faces, and
/// timeline sound placements.
pub(crate) fn reachable(
    document: &flex_xfl::DomDocument,
    symbols: &[flex_xfl::SymbolItem],
) -> Reach {
    let by_name: HashMap<String, usize> = symbols
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.name.clone().map(|n| (n, i)))
        .collect();
    let faces = library_faces(document);
    let mut reach = Reach::default();
    let (mut work, mut seen) = (Vec::new(), HashSet::new());
    if let Some(main) = document.timelines.first() {
        walk_timeline_reach(main, &by_name, &faces, &mut reach, &mut work, &mut seen);
    }
    while let Some(i) = work.pop() {
        if let Some(tl) = &symbols[i].timeline {
            walk_timeline_reach(tl, &by_name, &faces, &mut reach, &mut work, &mut seen);
        }
    }
    reach
}

pub(crate) fn main_total_frames(document: &flex_xfl::DomDocument) -> usize {
    let mut total = 0usize;
    if let Some(main) = document.timelines.first() {
        walk_frames(main, &mut |fr| {
            total = total.max(fr.index + fr.duration as usize);
        });
    }
    total
}

pub(crate) fn scripted_remaining(
    symbols: &[flex_xfl::SymbolItem],
    stripped: &HashSet<String>,
) -> usize {
    symbols
        .iter()
        .filter(|s| {
            !stripped.contains(s.name.as_deref().unwrap_or(""))
                && s.timeline.as_ref().is_some_and(|tl| {
                    let mut found = false;
                    walk_frames(tl, &mut |fr| {
                        found |= fr.script.as_ref().is_some_and(|x| !x.is_empty());
                    });
                    found
                })
        })
        .count()
}
