// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared helpers for the sample XFL round-trip
//! test (`xfl_roundtrip_test`): inventory counting,
//! model-computed boundary strips, and the reachable-
//! closure walk used for inventory equivalence.

use ffdec_swf::swf::Swf;
use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) fn kind_counts(swf: &Swf) -> BTreeMap<&'static str, usize> {
    use ffdec_swf::tags::resolved_tag::ResolvedTag;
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

pub(crate) fn walk_frames(tl: &ash_xfl::Timeline, f: &mut impl FnMut(&ash_xfl::Frame)) {
    fn walk(layer: &ash_xfl::Layer, f: &mut impl FnMut(&ash_xfl::Frame)) {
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

pub(crate) fn walk_frames_mut(tl: &mut ash_xfl::Timeline, f: &mut impl FnMut(&mut ash_xfl::Frame)) {
    fn walk(layer: &mut ash_xfl::Layer, f: &mut impl FnMut(&mut ash_xfl::Frame)) {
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

/// Hinted frames in the model (authored morph hints now
/// survive lowering via vertex-first snap in flex-media;
/// counted here as coverage evidence, not stripped).
pub(crate) fn count_hinted_frames(
    doc: &ash_xfl::DomDocument,
    syms: &[ash_xfl::SymbolItem],
) -> usize {
    let mut count = 0usize;
    let mut tally = |fr: &ash_xfl::Frame| {
        if fr.has_morph_hints {
            count += 1;
        }
    };
    for tl in &doc.timelines {
        walk_frames(tl, &mut tally);
    }
    for s in syms {
        if let Some(tl) = &s.timeline {
            walk_frames(tl, &mut tally);
        }
    }
    count
}

pub(crate) fn library_faces(doc: &ash_xfl::DomDocument) -> HashSet<String> {
    doc.fonts
        .iter()
        .filter_map(|f| f.raw_attrs.get("font").cloned())
        .collect()
}

fn is_library_static(el: &ash_xfl::TimelineElement, faces: &HashSet<String>) -> bool {
    el.kind == ash_xfl::ElementKind::Text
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
    els: &mut Vec<ash_xfl::TimelineElement>,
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

/// Boundary: static text in library faces. XFL
/// `DOMFontItem` carries font name + embed
/// ranges/characters only, no glyph outlines
/// (XFLConverter.java:3389-3405, Java parity), and
/// flex-media static lowering resolves faces from
/// system fonts (`xfl_static_text::resolve_font_bytes`).
/// Counted+stripped; test/census docs name the faces.
pub(crate) fn strip_library_static(
    doc: &mut ash_xfl::DomDocument,
    syms: &mut [ash_xfl::SymbolItem],
    orig: &ash_xfl::DomDocument,
) -> usize {
    let faces = library_faces(orig);
    let mut count = 0usize;
    let mut strip_tl = |tl: &mut ash_xfl::Timeline| {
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

#[derive(Default)]
pub(crate) struct Reach {
    pub(crate) syms: HashSet<String>,
    pub(crate) dyn_text: usize,
    pub(crate) static_kept: usize,
    pub(crate) bitmaps: HashSet<String>,
    pub(crate) dyn_faces: HashSet<String>,
    /// Distinct sound-media names expected as
    /// `DefineSound` chars: closure frame placements
    /// plus exported linkage sound media.
    pub(crate) sound_names: HashSet<String>,
}

fn walk_element(
    el: &ash_xfl::TimelineElement,
    by_name: &HashMap<String, usize>,
    faces: &HashSet<String>,
    reach: &mut Reach,
    work: &mut Vec<usize>,
    seen: &mut HashSet<usize>,
) {
    match el.kind {
        ash_xfl::ElementKind::SymbolInstance => {
            if let Some(r) = el.library_item_ref.as_deref()
                && let Some(&i) = by_name.get(r)
            {
                reach.syms.insert(r.to_string());
                if seen.insert(i) {
                    work.push(i);
                }
            }
        }
        ash_xfl::ElementKind::BitmapInstance => {
            if let Some(r) = el.bitmap_item_ref.as_deref() {
                reach.bitmaps.insert(r.to_string());
            }
        }
        ash_xfl::ElementKind::Text => {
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
            if let ash_xfl::FillKind::Bitmap {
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
    tl: &ash_xfl::Timeline,
    by_name: &HashMap<String, usize>,
    faces: &HashSet<String>,
    reach: &mut Reach,
    work: &mut Vec<usize>,
    seen: &mut HashSet<usize>,
) {
    fn walk_layer(
        layer: &ash_xfl::Layer,
        by_name: &HashMap<String, usize>,
        faces: &HashSet<String>,
        reach: &mut Reach,
        work: &mut Vec<usize>,
        seen: &mut HashSet<usize>,
    ) {
        for fr in &layer.frames {
            if let Some(name) = fr.raw_attrs.get("soundName") {
                reach.sound_names.insert(name.clone());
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

/// Reachable closure over the converted model:
/// symbols reachable from the main timeline, plus
/// exported linkage symbols and their transitive
/// instance closure (Flash publish defines the whole
/// exported linkage library, placed or not — symbols
/// only instantiated from code still emit chars, with
/// their nested dependencies). Linkage criteria are
/// derived here from the XFL attrs (`linkageClassName`
/// present and non-empty, `linkageExportForAS` not
/// `"false"`), independent of the lowering code under
/// test. Also counts dynamic/static-kept texts, bitmap
/// paths (instances + fills), dynamic faces, and
/// sound-char names (placements + linkage media)
/// over the same closure.
pub(crate) fn reachable(document: &ash_xfl::DomDocument, symbols: &[ash_xfl::SymbolItem]) -> Reach {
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
    // Seed exported linkage symbols (Flash publish
    // force-lowers the exported library); the worklist
    // loop below walks their timelines transitively.
    for (i, s) in symbols.iter().enumerate() {
        if linkage_class_name(&s.linkage_attrs).is_some()
            && let Some(name) = &s.name
        {
            reach.syms.insert(name.clone());
            if seen.insert(i) {
                work.push(i);
            }
        }
    }
    // Exported linkage sound media force-allocate
    // `DefineSound` chars (Flash publish defines the
    // exported media library, placed or not), deduped
    // by media name against placement sounds.
    for item in &document.media {
        if item.kind == ash_xfl::MediaKind::Sound
            && linkage_class_name(&item.raw_attrs).is_some()
            && let Some(name) = &item.name
        {
            reach.sound_names.insert(name.clone());
        }
    }
    while let Some(i) = work.pop() {
        if let Some(tl) = &symbols[i].timeline {
            walk_timeline_reach(tl, &by_name, &faces, &mut reach, &mut work, &mut seen);
        }
    }
    reach
}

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

/// Exported linkage class of a symbol from its XFL
/// attrs (`linkageClassName` present/non-empty and
/// `linkageExportForAS` not `"false"`), derived here
/// from the source model.
fn linkage_class_name(attrs: &ash_xfl::RawAttrs) -> Option<String> {
    let exported = attrs
        .get("linkageExportForAS")
        .is_none_or(|v| !v.trim().eq_ignore_ascii_case("false"));
    if !exported {
        return None;
    }
    attrs
        .get("linkageClassName")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Scripted symbols that generate a timeline class
/// during lowering: reachable, frame-scripted, and
/// not linkage-owned (linkage classes are authored in
/// `scripts/*.as` and compiled externally — no
/// generated twin).
pub(crate) fn scripted_remaining(symbols: &[ash_xfl::SymbolItem], reach: &Reach) -> usize {
    symbols
        .iter()
        .filter(|s| {
            // Classes record only for lowered (reachable) symbols.
            reach.syms.contains(s.name.as_deref().unwrap_or(""))
                && linkage_class_name(&s.linkage_attrs).is_none()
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

/// Whether the document main timeline carries frame scripts
/// (its generated class counts alongside symbol classes).
pub(crate) fn main_scripted(document: &ash_xfl::DomDocument) -> bool {
    document.timelines.first().is_some_and(|tl| {
        let mut found = false;
        walk_frames(tl, &mut |fr| {
            found |= fr.script.as_ref().is_some_and(|x| !x.is_empty());
        });
        found
    })
}
