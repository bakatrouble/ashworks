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
//! content keys (`crate::define_dedup::define_content_keys`),
//! anchors between runs compare pairwise under the existing
//! allow-list (with `SymbolClass`/`ExportAssets` as name
//! multisets, ids dropped). Anything else — a missing/extra
//! define, a changed payload, a moved anchor — stays divergent.

use std::collections::{HashMap, HashSet};

use crate::swf_parity::{mask_embed_hash_segments, tag_bytes, tag_pair_entry};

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

fn divergent(detail: String) -> crate::swf_parity::SwfParity {
    crate::swf_parity::SwfParity::Divergent {
        kind: "tag-names".to_string(),
        detail,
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
) -> Result<Vec<&'static str>, crate::swf_parity::SwfParity> {
    let mut applied: HashSet<&'static str> = HashSet::from(["A5"]);
    let o_keys = crate::define_dedup::define_content_keys(o_tags)
        .map_err(|e| divergent(format!("ours define content keys: {e}")))?;
    let b_keys = crate::define_dedup::define_content_keys(b_tags)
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
            if oj - oi != bj - bi {
                return Err(divergent(format!(
                    "define run length: ours={} blessed={} at ours#{oi}/blessed#{bi}",
                    oj - oi,
                    bj - bi
                )));
            }
            let mut o_run_names: Vec<&str> = o_names[oi..oj].iter().map(String::as_str).collect();
            let mut b_run_names: Vec<&str> = b_names[bi..bj].iter().map(String::as_str).collect();
            o_run_names.sort_unstable();
            b_run_names.sort_unstable();
            if o_run_names != b_run_names {
                return Err(divergent(format!(
                    "define run names: ours={o_run_names:?} blessed={b_run_names:?}"
                )));
            }
            let o_payloads: Option<Vec<String>> = o_tags[oi..oj]
                .iter()
                .zip(&o_names[oi..oj])
                .map(|(tag, name)| run_tag_key(tag, name, &o_keys))
                .collect::<Option<Vec<_>>>();
            let b_payloads: Option<Vec<String>> = b_tags[bi..bj]
                .iter()
                .zip(&b_names[bi..bj])
                .map(|(tag, name)| run_tag_key(tag, name, &b_keys))
                .collect::<Option<Vec<_>>>();
            let (Some(mut o_payloads), Some(mut b_payloads)) = (o_payloads, b_payloads) else {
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
        // Anchor pair: byte-equal, or an allow-listed payload rule.
        // SymbolClass/ExportAssets bind by name — ids are
        // producer-assigned labels under renumbering, so compare
        // name multisets (embed-hash masked for SymbolClass).
        let (o_tag, b_tag) = (&o_tags[oi], &b_tags[bi]);
        if tag_bytes(o_tag, version) != tag_bytes(b_tag, version) {
            let name = &o_names[oi];
            match (o_tag, b_tag) {
                (swf::Tag::SymbolClass(o_links), swf::Tag::SymbolClass(b_links)) => {
                    let masked = |links: &[swf::SymbolClassLink]| {
                        let mut names: Vec<String> = links
                            .iter()
                            .map(|l| {
                                mask_embed_hash_segments(&l.class_name.to_string_lossy(swf::UTF_8))
                            })
                            .collect();
                        names.sort_unstable();
                        names
                    };
                    let (o_masked, b_masked) = (masked(o_links), masked(b_links));
                    if o_masked != b_masked {
                        return Err(crate::swf_parity::SwfParity::Divergent {
                            kind: "SymbolClass".to_string(),
                            detail: format!("tag {oi} SymbolClass name sets differ under reorder"),
                        });
                    }
                    // Record A6 when masking actually mattered
                    // (raw name multisets differ, masked ones match).
                    let raw = |links: &[swf::SymbolClassLink]| {
                        let mut names: Vec<String> = links
                            .iter()
                            .map(|l| l.class_name.to_string_lossy(swf::UTF_8))
                            .collect();
                        names.sort_unstable();
                        names
                    };
                    if raw(o_links) != raw(b_links) {
                        applied.insert("A6");
                    }
                }
                (swf::Tag::ExportAssets(o_assets), swf::Tag::ExportAssets(b_assets)) => {
                    let mut o_names_e: Vec<String> = o_assets
                        .iter()
                        .map(|a| a.name.to_string_lossy(swf::UTF_8))
                        .collect();
                    let mut b_names_e: Vec<String> = b_assets
                        .iter()
                        .map(|a| a.name.to_string_lossy(swf::UTF_8))
                        .collect();
                    o_names_e.sort_unstable();
                    b_names_e.sort_unstable();
                    if o_names_e != b_names_e {
                        return Err(crate::swf_parity::SwfParity::Divergent {
                            kind: "ExportAssets".to_string(),
                            detail: format!("tag {oi} ExportAssets name sets differ under reorder"),
                        });
                    }
                }
                _ => match tag_pair_entry(o_tag, b_tag, name, oi) {
                    Ok(entry) => {
                        applied.insert(entry);
                    }
                    Err(div) => return Err(div),
                },
            }
        }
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
