//! `define_dedup::walk`: split from `define_dedup.rs`.
use super::classify::key_of;
use super::keys::CanonKey;
use std::collections::HashMap;

pub(super) fn key_subtree<S: std::hash::BuildHasher>(
    id: u16,
    lookup: &HashMap<u16, &swf::Tag<'_>>,
    memo: &mut HashMap<u16, CanonKey>,
    grids: &HashMap<u16, [i32; 4], S>,
) -> Result<(), String> {
    if memo.contains_key(&id) {
        return Ok(());
    }
    let tag = lookup.get(&id).ok_or_else(|| format!("unknown tag {id}"))?;
    for child in child_ids(tag) {
        key_subtree(child, lookup, memo, grids)?;
    }
    let key = key_of(id, lookup, memo, grids)?;
    memo.insert(id, key);
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "recursive walk state (lookup, memos, templates, exempt set, owning frame) threads through one call"
)]
pub(super) fn define_subtree(
    id: u16,
    lookup: &HashMap<u16, &swf::Tag<'_>>,
    key_memo: &HashMap<u16, CanonKey>,
    key2final: &mut HashMap<CanonKey, u16>,
    temp2final: &mut HashMap<u16, u16>,
    templates: &mut Vec<(u16, usize)>,
    exempt: &std::collections::HashSet<u16>,
    frame: usize,
    first_id: u16,
) -> Result<u16, String> {
    if let Some(&f) = temp2final.get(&id) {
        return Ok(f);
    }
    let tag = lookup.get(&id).ok_or_else(|| format!("unknown tag {id}"))?;
    for child in child_ids(tag) {
        define_subtree(
            child, lookup, key_memo, key2final, temp2final, templates, exempt, frame, first_id,
        )?;
    }
    // Exempt subtrees (compiler-generated FXG art; see `dedup_defines`)
    // always take a fresh final id and never enter the content map.
    if !exempt.contains(&id) {
        let key = key_memo
            .get(&id)
            .ok_or_else(|| format!("unkeyed tag {id}"))?
            .clone();
        if let Some(&f) = key2final.get(&key) {
            temp2final.insert(id, f);
            return Ok(f);
        }
        let f =
            u16::try_from(u32::from(first_id) + u32::try_from(templates.len()).unwrap_or(u32::MAX))
                .map_err(|_| "dedup defines exceed u16 character ids".to_string())?;
        key2final.insert(key, f);
        temp2final.insert(id, f);
        templates.push((id, frame));
        return Ok(f);
    }
    let f = u16::try_from(u32::from(first_id) + u32::try_from(templates.len()).unwrap_or(u32::MAX))
        .map_err(|_| "dedup defines exceed u16 character ids".to_string())?;
    temp2final.insert(id, f);
    templates.push((id, frame));
    Ok(f)
}

/// Temp ids reachable from `tops` (themselves included), following
/// `getReferences` edges — the subtree closed over for exemption.
pub(super) fn exempt_closure(
    lookup: &HashMap<u16, &swf::Tag<'_>>,
    tops: &[u16],
) -> std::collections::HashSet<u16> {
    let mut out = std::collections::HashSet::new();
    let mut stack: Vec<u16> = tops.to_vec();
    while let Some(id) = stack.pop() {
        if !out.insert(id) {
            continue;
        }
        if let Some(tag) = lookup.get(&id) {
            stack.extend(child_ids(tag));
        }
    }
    out
}

/// Reference ids held by one tag, in walk order (Java `getReferences`).
fn child_ids(tag: &swf::Tag<'_>) -> Vec<u16> {
    match tag {
        swf::Tag::DefineSprite(sprite) => sprite
            .tags
            .iter()
            .filter_map(|t| match t {
                swf::Tag::PlaceObject(place) => match place.action {
                    swf::PlaceObjectAction::Place(id) | swf::PlaceObjectAction::Replace(id) => {
                        Some(id)
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect(),
        swf::Tag::DefineShape(shape) => {
            let mut ids = Vec::new();
            let mut push = |fill: &swf::FillStyle| {
                if let swf::FillStyle::Bitmap { id, .. } = fill {
                    ids.push(*id);
                }
            };
            for fill in &shape.styles.fill_styles {
                push(fill);
            }
            for rec in &shape.shape {
                if let swf::ShapeRecord::StyleChange(s) = rec
                    && let Some(styles) = &s.new_styles
                {
                    for fill in &styles.fill_styles {
                        push(fill);
                    }
                }
            }
            ids
        }
        _ => Vec::new(),
    }
}

/// Character id carried by one define tag (temp or final numbering).
///
/// One arm per SWF define tag mirrors the tag table; `DefineShape` and
/// `DefineSprite` (like `DefineFont2` and `DefineFont4`) share an
/// identical body because both structs carry `.id`, but the bindings have
/// different types so the arms cannot merge.
#[expect(
    clippy::match_same_arms,
    reason = "one arm per SWF define tag (ids live on different structs, so identical bodies cannot merge)"
)]
pub(super) fn tag_id(tag: &swf::Tag<'_>) -> Option<u16> {
    match tag {
        swf::Tag::DefineShape(s) => Some(s.id),
        swf::Tag::DefineSprite(s) => Some(s.id),
        swf::Tag::DefineBitsJpeg2 { id, .. } => Some(*id),
        swf::Tag::DefineBitsJpeg3(bits) => Some(bits.id),
        swf::Tag::DefineBitsLossless(b) => Some(b.id),
        swf::Tag::DefineBinaryData(d) => Some(d.id),
        swf::Tag::DefineSound(s) => Some(s.id),
        swf::Tag::DefineFont2(f) => Some(f.id),
        swf::Tag::DefineFont4(f) => Some(f.id),
        swf::Tag::DefineFontName { id, .. } => Some(*id),
        _ => None,
    }
}
