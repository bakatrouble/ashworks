//! A5 define-run reorder comparison for `crate::swf_parity`.
//!
//! The reference emits asset defines in its internal walk order;
//! the port emits in recorded staging order (phase-out R3 in
//! `docs/workflow/phaseout-r3.md`). Character ids are file-local
//! labels — defines precede every use by construction and name
//! binding (`SymbolClass`/`ExportAssets`) is by class name — so a
//! pure permutation inside one maximal consecutive `Define*` run
//! is not observable. This module accepts exactly that: maximal
//! `Define*` runs are compared as payload multisets under id-free
//! content keys (`flex_linker::define_dedup::define_content_keys`),
//! anchors between runs compare pairwise under the existing
//! allow-list (with `SymbolClass`/`ExportAssets` as name
//! multisets, ids dropped). Anything else — a missing/extra
//! define, a changed payload, a moved anchor — stays divergent.

use std::collections::{HashMap, HashSet};

use crate::swf_parity::{SwfParity, mask_embed_hash_segments, tag_bytes, tag_pair_entry};

type ParityResult<T> = Result<T, SwfParity>;

/// Character id carried by one define tag (temp or final numbering).
fn tag_char_id(tag: &swf::Tag<'_>) -> Option<u16> {
    match tag {
        swf::Tag::DefineShape(s) => Some(s.id),
        swf::Tag::DefineSprite(s) => Some(s.id),
        swf::Tag::DefineBitsJpeg2 { id, .. } | swf::Tag::DefineFontName { id, .. } => Some(*id),
        swf::Tag::DefineBitsJpeg3(bits) => Some(bits.id),
        swf::Tag::DefineBitsLossless(b) => Some(b.id),
        swf::Tag::DefineBinaryData(d) => Some(d.id),
        swf::Tag::DefineSound(s) => Some(s.id),
        swf::Tag::DefineFont2(f) => Some(f.id),
        swf::Tag::DefineFont4(f) => Some(f.id),
        _ => None,
    }
}

/// Id-free payload key for one define tag in a run.
fn run_tag_key(
    tag: &swf::Tag<'_>,
    name: &str,
    content_keys: &HashMap<u16, String>,
) -> Option<String> {
    match tag {
        swf::Tag::DefineScalingGrid { splitter_rect, .. } => Some(format!(
            "DefineScalingGrid:{:?}",
            (
                splitter_rect.x_min.get(),
                splitter_rect.x_max.get(),
                splitter_rect.y_min.get(),
                splitter_rect.y_max.get(),
            )
        )),
        swf::Tag::DefineFontName {
            name: font_name,
            copyright_info,
            ..
        } => Some(format!(
            "DefineFontName:{}:{}",
            font_name.to_string_lossy(swf::UTF_8),
            copyright_info.to_string_lossy(swf::UTF_8)
        )),
        _ => {
            let id = tag_char_id(tag)?;
            content_keys.get(&id).map(|key| format!("{name}:{key}"))
        }
    }
}

fn divergent(detail: String) -> SwfParity {
    SwfParity::Divergent {
        kind: "tag-names".to_string(),
        detail,
    }
}

/// Compare one maximal `Define*` run pair (ours `[oi..oj)`, blessed
/// `[bi..bj)` already bounded by the caller): lengths, name
/// multisets, and id-free payload multisets must all match.
#[expect(
    clippy::too_many_arguments,
    reason = "run slices plus both key tables and origins"
)]
fn compare_define_run(
    o_run: &[swf::Tag<'_>],
    o_run_names: &[String],
    b_run: &[swf::Tag<'_>],
    b_run_names: &[String],
    o_keys: &HashMap<u16, String>,
    b_keys: &HashMap<u16, String>,
    oi: usize,
    bi: usize,
) -> ParityResult<()> {
    if o_run.len() != b_run.len() {
        return Err(divergent(format!(
            "define run length: ours={} blessed={} at ours#{oi}/blessed#{bi}",
            o_run.len(),
            b_run.len()
        )));
    }
    let mut o_names_sorted: Vec<&str> = o_run_names.iter().map(String::as_str).collect();
    let mut b_names_sorted: Vec<&str> = b_run_names.iter().map(String::as_str).collect();
    o_names_sorted.sort_unstable();
    b_names_sorted.sort_unstable();
    if o_names_sorted != b_names_sorted {
        return Err(divergent(format!(
            "define run names: ours={o_names_sorted:?} blessed={b_names_sorted:?}"
        )));
    }
    let payloads = |run: &[swf::Tag<'_>], names: &[String], keys: &HashMap<u16, String>| {
        run.iter()
            .zip(names)
            .map(|(tag, name)| run_tag_key(tag, name, keys))
            .collect::<Option<Vec<_>>>()
    };
    let (Some(mut o_payloads), Some(mut b_payloads)) = (
        payloads(o_run, o_run_names, o_keys),
        payloads(b_run, b_run_names, b_keys),
    ) else {
        return Err(divergent(
            "define run payload has no content key".to_string(),
        ));
    };
    o_payloads.sort_unstable();
    b_payloads.sort_unstable();
    if o_payloads != b_payloads {
        return Err(divergent(format!(
            "define run payloads differ at ours#{oi}/blessed#{bi}"
        )));
    }
    Ok(())
}

/// Sorted SymbolClass names, optionally embed-hash masked (A6).
fn symbol_names(links: &[swf::SymbolClassLink], masked: bool) -> Vec<String> {
    let mut names: Vec<String> = links
        .iter()
        .map(|l| {
            let name = l.class_name.to_string_lossy(swf::UTF_8);
            if masked {
                mask_embed_hash_segments(&name)
            } else {
                name
            }
        })
        .collect();
    names.sort_unstable();
    names
}

/// Compare one anchor pair (non-define tags in stream order):
/// byte-equal, an allow-listed payload rule, or — for
/// `SymbolClass`/`ExportAssets`, which bind by name — equal name
/// multisets with ids dropped (embed-hash masked for SymbolClass).
fn compare_anchor(
    o_tag: &swf::Tag<'_>,
    b_tag: &swf::Tag<'_>,
    name: &str,
    index: usize,
    version: u8,
    applied: &mut HashSet<&'static str>,
) -> ParityResult<()> {
    if tag_bytes(o_tag, version) == tag_bytes(b_tag, version) {
        return Ok(());
    }
    match (o_tag, b_tag) {
        (swf::Tag::SymbolClass(o_links), swf::Tag::SymbolClass(b_links)) => {
            if symbol_names(o_links, true) != symbol_names(b_links, true) {
                return Err(SwfParity::Divergent {
                    kind: "SymbolClass".to_string(),
                    detail: format!("tag {index} SymbolClass name sets differ under reorder"),
                });
            }
            // Record A6 when masking actually mattered.
            if symbol_names(o_links, false) != symbol_names(b_links, false) {
                applied.insert("A6");
            }
            Ok(())
        }
        (swf::Tag::ExportAssets(o_assets), swf::Tag::ExportAssets(b_assets)) => {
            let sorted = |assets: &[swf::ExportedAsset]| {
                let mut names: Vec<String> = assets
                    .iter()
                    .map(|a| a.name.to_string_lossy(swf::UTF_8))
                    .collect();
                names.sort_unstable();
                names
            };
            if sorted(o_assets) != sorted(b_assets) {
                return Err(SwfParity::Divergent {
                    kind: "ExportAssets".to_string(),
                    detail: format!("tag {index} ExportAssets name sets differ under reorder"),
                });
            }
            Ok(())
        }
        _ => {
            let entry = tag_pair_entry(o_tag, b_tag, name, index)?;
            applied.insert(entry);
            Ok(())
        }
    }
}

/// Compare two tag streams that differ only by define-run order.
/// `Ok(applied)` carries the allow-list entries exercised (always
/// includes `A5`); `Err` is the divergent verdict to return.
pub(crate) fn compare_reordered(
    o_tags: &[swf::Tag<'_>],
    b_tags: &[swf::Tag<'_>],
    o_names: &[String],
    b_names: &[String],
    version: u8,
) -> ParityResult<Vec<&'static str>> {
    let mut applied: HashSet<&'static str> = HashSet::from(["A5"]);
    let o_keys = flex_linker::define_dedup::define_content_keys(o_tags)
        .map_err(|e| divergent(format!("ours define content keys: {e}")))?;
    let b_keys = flex_linker::define_dedup::define_content_keys(b_tags)
        .map_err(|e| divergent(format!("blessed define content keys: {e}")))?;
    let (mut oi, mut bi) = (0usize, 0usize);
    while oi < o_tags.len() && bi < b_tags.len() {
        let o_define = o_names[oi].starts_with("Define");
        let b_define = b_names[bi].starts_with("Define");
        if o_define && b_define {
            let mut oj = oi + 1;
            while oj < o_tags.len() && o_names[oj].starts_with("Define") {
                oj += 1;
            }
            let mut bj = bi + 1;
            while bj < b_tags.len() && b_names[bj].starts_with("Define") {
                bj += 1;
            }
            compare_define_run(
                &o_tags[oi..oj],
                &o_names[oi..oj],
                &b_tags[bi..bj],
                &b_names[bi..bj],
                &o_keys,
                &b_keys,
                oi,
                bi,
            )?;
            oi = oj;
            bi = bj;
            continue;
        }
        if o_define != b_define || o_names[oi] != b_names[bi] {
            return Err(divergent(format!(
                "anchor mismatch: ours={} blessed={}",
                o_names.get(oi).map_or("<none>", String::as_str),
                b_names.get(bi).map_or("<none>", String::as_str)
            )));
        }
        compare_anchor(
            &o_tags[oi],
            &b_tags[bi],
            &o_names[oi],
            oi,
            version,
            &mut applied,
        )?;
        oi += 1;
        bi += 1;
    }
    if oi != o_tags.len() || bi != b_tags.len() {
        return Err(divergent(format!(
            "length: ours={} blessed={}",
            o_tags.len(),
            b_tags.len()
        )));
    }
    let mut applied: Vec<&'static str> = applied.into_iter().collect();
    applied.sort_unstable();
    Ok(applied)
}
