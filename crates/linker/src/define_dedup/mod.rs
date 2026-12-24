//! Content-dedup frame define walk: `MovieEncoder.define` port.
//!
//! Java map (`flash.swf.MovieEncoder`, `flash.swf.Frame.getReferences`):
//!
//! - `frame.getReferences()` yields `exportDefs` (asset insertion order)
//!   then `symbolClass.values()` (the `HashMap` walk — already defined by
//!   then, so skipped via `done`).
//! - `define(tag)` recurses into references first, then assigns the next
//!   character id — unless `done` already contains a content-equal tag, in
//!   which case the existing id is reused. Equality is per tag class
//!   (`DefineShape`: bounds + records + edge bounds + flags;
//!   `DefineSprite`: framecount + tag list; `PlaceObject`: flags, depth,
//!   matrix, CXForm, ref (recursively), ...; binaries/bits/sounds: payload
//!   bytes; fonts: tables). `done` spans the whole movie, so identical art
//!   embedded under several symbols (e.g. the cursor sprites in
//!   `Assets.swf`) is defined once and shared.
//! - The encoder resolves references through the id dictionary, so shared
//!   sub-tags are referenced by their (single) final id.
//!
//! This module implements the same walk over Ruffle tags:
//! [`dedup_defines`] takes temp-id-tagged defines (any numbering) plus the
//! per-asset top-tag temp ids in insertion order, and returns the final-id
//! tags (emission order = id order) plus the temp→final map for
//! `ExportAssets`/`SymbolClass`/`DefineScalingGrid` rewriting. Canonical
//! keys ([`CanonKey`]) mirror the Java `equals` field lists exactly; the
//! `HashMap` itself only needs consistency (equal keys → equal hashes),
//! which the derived impls provide.

use keys::CanonKey;
use rewrite::rewrite_tag;
use std::collections::HashMap;
use walk::{define_subtree, key_subtree, tag_id};

/// Run the dedup define walk.
///
/// `temp_tags`: every asset define tag with unique temp ids (any base).
/// `tops`: per-asset top-tag temp ids in asset (insertion) order.
/// `exempt_tops`: top-tag temp ids whose whole subtrees bypass the
/// content map (fresh final id per tag, never shared). Compiler-
/// generated FXG art takes this path: in the reference the FXG unit
/// asset's defines enter the movie outside `MovieEncoder.define`
/// (`FXGCompiler.java:888-907` registers the transcoded `DefineSprite`
/// as a unit asset; `FlexFXG2SWFTranscoder.java:121-134`), so
/// content-identical shapes/sprites repeat per occurrence instead of
/// collapsing (e.g. `bg01.fxg`'s repeated ellipse triples).
/// Returns the final tags (id order = emission order) plus the temp→final
/// map for `ExportAssets`/`SymbolClass`/`DefineScalingGrid` rewriting.
pub fn dedup_defines<'a>(
    temp_tags: &[swf::Tag<'a>],
    tops: &[u16],
    exempt_tops: &[u16],
) -> Result<(Vec<swf::Tag<'a>>, HashMap<u16, u16>), String> {
    dedup_defines_with_grids(temp_tags, tops, exempt_tops, &HashMap::new())
}

/// [`dedup_defines`] with scaling grids: `grids` maps temp tag id to
/// its `DefineScalingGrid` splitter rect ([x_min, x_max, y_min,
/// y_max] twips). Java shape/sprite equality includes the attached
/// grid (`DefineSprite.equals` compares `scalingGrid`), so identical
/// payloads carrying different grids stay distinct defines.
pub fn dedup_defines_with_grids<'a, S: std::hash::BuildHasher>(
    temp_tags: &[swf::Tag<'a>],
    tops: &[u16],
    exempt_tops: &[u16],
    grids: &HashMap<u16, [i32; 4], S>,
) -> Result<(Vec<swf::Tag<'a>>, HashMap<u16, u16>), String> {
    let (mut frames, temp2final) =
        dedup_defines_by_frame(temp_tags, &[tops.to_vec()], exempt_tops, grids)?;
    Ok((frames.pop().unwrap_or_default(), temp2final))
}

/// Frame-partitioned dedup walk: tops grouped by frame (`frame_tops[i]`
/// in emission order). Final ids are global (the Java `done` set spans
/// the whole movie, `MovieEncoder.define`): a tag first defined while
/// walking frame `i`'s tops emits on frame `i`, later frames reference
/// it by id. Returns one tag vec per frame (final-id order within the
/// frame) plus the temp→final map.
#[expect(
    clippy::type_complexity,
    reason = "per-frame tag buckets plus the temp→final map are the walk's whole output"
)]
pub fn dedup_defines_by_frame<'a, S: std::hash::BuildHasher>(
    temp_tags: &[swf::Tag<'a>],
    frame_tops: &[Vec<u16>],
    exempt_tops: &[u16],
    grids: &HashMap<u16, [i32; 4], S>,
) -> Result<(Vec<Vec<swf::Tag<'a>>>, HashMap<u16, u16>), String> {
    dedup_defines_by_frame_from(temp_tags, frame_tops, exempt_tops, grids, 1)
}

/// Per-frame dedup output: one tag vec per frame plus the
/// temp→final map.
pub type DedupByFrameResult<'a> = Result<(Vec<Vec<swf::Tag<'a>>>, HashMap<u16, u16>), String>;

/// [`dedup_defines_by_frame`] with final ids assigned from
/// `first_id` instead of 1: callers that stage pre-numbered
/// defines in the same frame (XFL `defs()` characters) seed above
/// their maximum so the asset defines cannot collide with them.
pub fn dedup_defines_by_frame_from<'a, S: std::hash::BuildHasher>(
    temp_tags: &[swf::Tag<'a>],
    frame_tops: &[Vec<u16>],
    exempt_tops: &[u16],
    grids: &HashMap<u16, [i32; 4], S>,
    first_id: u16,
) -> DedupByFrameResult<'a> {
    let lookup: HashMap<u16, &swf::Tag<'a>> = temp_tags
        .iter()
        .filter_map(|t| tag_id(t).map(|id| (id, t)))
        .collect();
    // Key every reachable tag bottom-up (children before parents), like
    // Java `define` recursing into references first.
    let mut key_memo: HashMap<u16, CanonKey> = HashMap::new();
    for tops in frame_tops {
        for &top in tops {
            key_subtree(top, &lookup, &mut key_memo, grids)?;
        }
    }
    // Assign final ids in Java define order: refs first (post-order),
    // frame by frame. `key2final` is the `done` set.
    let mut key2final: HashMap<CanonKey, u16> = HashMap::new();
    let mut temp2final: HashMap<u16, u16> = HashMap::new();
    let mut templates: Vec<(u16, usize)> = Vec::new(); // (temp id, owning frame)
    let exempt = walk::exempt_closure(&lookup, exempt_tops);
    for (frame, tops) in frame_tops.iter().enumerate() {
        for &top in tops {
            define_subtree(
                top,
                &lookup,
                &key_memo,
                &mut key2final,
                &mut temp2final,
                &mut templates,
                &exempt,
                frame,
                first_id,
            )?;
        }
    }
    // Emit per frame in final-id order, references rewritten.
    let mut out: Vec<Vec<swf::Tag<'a>>> = (0..frame_tops.len()).map(|_| Vec::new()).collect();
    for (offset, (temp_id, frame)) in templates.iter().enumerate() {
        let final_id =
            u16::try_from(u32::from(first_id) + u32::try_from(offset).unwrap_or(u32::MAX))
                .map_err(|_| "dedup defines exceed u16 character ids".to_string())?;
        let template = lookup
            .get(temp_id)
            .ok_or_else(|| format!("missing template {temp_id}"))?;
        out[*frame].push(rewrite_tag(template, final_id, &temp2final)?);
    }
    Ok((out, temp2final))
}

/// Id-free content keys for every define tag in `tags`, keyed by
/// character id (debug rendering of the canonical content key:
/// equal payloads — references resolved recursively — render
/// equal regardless of the ids either side assigned). Used by the
/// SWF parity comparator's define-run reorder rule (A5 in
/// `golden_harness::swf_parity`): character ids are file-local labels, so
/// payload identity must be structural. `DefineScalingGrid` and
/// `DefineFontName` share their target's id and are excluded
/// (callers key them by their id-erased rect/name payloads).
pub fn define_content_keys(tags: &[swf::Tag<'_>]) -> Result<HashMap<u16, String>, String> {
    let lookup: HashMap<u16, &swf::Tag<'_>> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineScalingGrid { .. } | swf::Tag::DefineFontName { .. } => None,
            _ => tag_id(t).map(|id| (id, t)),
        })
        .collect();
    let mut memo: HashMap<u16, CanonKey> = HashMap::new();
    let grids: HashMap<u16, [i32; 4]> = HashMap::new();
    for id in lookup.keys().copied().collect::<Vec<_>>() {
        key_subtree(id, &lookup, &mut memo, &grids)?;
    }
    Ok(memo
        .into_iter()
        .map(|(id, key)| (id, format!("{key:?}")))
        .collect())
}

mod classify;
mod keys;
mod rewrite;
mod walk;
