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
pub fn dedup_defines<'t, 'a>(
    temp_tags: &'t [swf::Tag<'a>],
    tops: &[u16],
    exempt_tops: &[u16],
) -> Result<(Vec<swf::Tag<'a>>, HashMap<u16, u16>), String> {
    let lookup: HashMap<u16, &swf::Tag<'a>> = temp_tags
        .iter()
        .filter_map(|t| tag_id(t).map(|id| (id, t)))
        .collect();
    // Key every reachable tag bottom-up (children before parents), like
    // Java `define` recursing into references first.
    let mut key_memo: HashMap<u16, CanonKey> = HashMap::new();
    for &top in tops {
        key_subtree(top, &lookup, &mut key_memo)?;
    }
    // Assign final ids in Java define order: refs first (post-order),
    // insertion-order tops. `key2final` is the `done` set.
    let mut key2final: HashMap<CanonKey, u16> = HashMap::new();
    let mut temp2final: HashMap<u16, u16> = HashMap::new();
    let mut templates: Vec<u16> = Vec::new(); // final id → temp id
    let exempt = walk::exempt_closure(&lookup, exempt_tops);
    for &top in tops {
        define_subtree(
            top,
            &lookup,
            &key_memo,
            &mut key2final,
            &mut temp2final,
            &mut templates,
            &exempt,
        )?;
    }
    // Emit in final-id order with references rewritten to final ids.
    let mut out = Vec::with_capacity(templates.len());
    for (final_id, temp_id) in templates.iter().enumerate() {
        let final_id = u16::try_from(final_id + 1)
            .map_err(|_| "dedup defines exceed u16 character ids".to_string())?;
        let template = lookup
            .get(temp_id)
            .ok_or_else(|| format!("missing template {temp_id}"))?;
        out.push(rewrite_tag(template, final_id, &temp2final)?);
    }
    Ok((out, temp2final))
}

mod classify;
mod keys;
mod rewrite;
mod walk;
