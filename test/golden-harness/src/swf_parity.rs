//! SWF output parity: tag-stream + payload comparison with an explicit
//! allow-list of accepted differences.
//!
//! Java map: this is the harness side of `flex2.linker` output parity —
//! `flash.swf.MovieEncoder` output compared tag by tag. The reference
//! stamps volatile fields at link time and runs the `adobe.abc`
//! `GlobalOptimizer` over every ABC; both are gaps on our side (blockers
//! 1 + 10), so they are allow-listed below instead of matched.
//!
//! | # | location | field | reason | until |
//! |---|---|---|---|
//! | A1 | `Metadata` tag | `<dc:date>` | volatile compile date stamped at link time on both sides, never equal across builds | always masked |
//! | A2 | `ProductInfo` tag | `compilation_date` (+ `build_number`) | volatile link-time millis, masked so cross-SDK builds stay comparable | always masked |
//! | A3 | `DoAbc2` tags | payload bytes | reference links compiler-emitted, globally-optimized ABC; ours links unoptimized (and partly placeholder) ABC until the `abc` optimizer + real codegen land (blocker 1); names and lazy flags ARE compared | until the optimizer exists |
//! | A4 | `SymbolClass` tag | entry order | entries bind by (character id, class name); the reference emits them in `HashMap` walk order (`TagEncoder.symbolClass` iterates `class2tag.entrySet()`, `SymbolClass.java:47`/`TagEncoder.java:1971ff`) and its own `SymbolClass.equals` compares the `class2tag` maps — order is producer-incidental, the (id, name) set is the contract. Duplicate/missing entries still diverge. | always masked (order only) |
//! | A5 | tag stream | `Define*` order inside a run | character ids are file-local labels and defines precede every use by construction; the reference emits in walk order, the port in recorded staging order (phase-out R3). Maximal consecutive `Define*` runs compare as id-free payload multisets (`define_dedup::define_content_keys`); anchors stay ordered and `SymbolClass`/`ExportAssets` compare as name multisets. A missing/extra/resized definition still diverges. | always masked (order only) |
//! | A6 | `SymbolClass` tag | embed-hash digit segments | `AtEmbed.createMangledName` appends `_<abs(hash)>` over attrs xor the resolved-file path hash (`AtEmbed.java:358-395`) — bless-machine paths, so whole `_<digits>` segments of `_embed_css_`/`_embed_mxml_` carriers mask (mirrors golden-harness `EMBED-MANGLED-HASH` in `parity_mask`). Stems and ids stay exact. | always masked (hash segments only) |
//!
//! Everything else — header (version, stage size, frame rate, frame
//! count, compression), tag-name sequence, and every non-allow-listed
//! payload byte (`FileAttributes`, `ScriptLimits`, `SetBackgroundColor`,
//! `FrameLabel`, all asset `Define*` tags, `ExportAssets`,
//! `SymbolClass` entry set, `DoAbc2` names/flags) — must match exactly.
//! Any difference outside the table above is [`SwfParity::Divergent`].

use std::collections::HashSet;

/// One documented, tolerated SWF difference (see the module table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParityAllowEntry {
    /// Stable id used in reports (`A1`/`A2`/`A3`).
    pub id: &'static str,
    /// Tag carrying the tolerated field.
    pub location: &'static str,
    /// Tolerated field within the tag.
    pub field: &'static str,
    /// Why the difference is accepted.
    pub reason: &'static str,
}

/// The documented allow-list: volatile stamps + optimizer-dependent ABC
/// bytes. Any tolerated difference MUST name one of these entries —
/// never a blanket skip.
pub const SWF_PARITY_ALLOW_LIST: &[ParityAllowEntry] = &[
    ParityAllowEntry {
        id: "A1",
        location: "Metadata",
        field: "<dc:date>",
        reason: "volatile compile date stamped at link time on both sides",
    },
    ParityAllowEntry {
        id: "A2",
        location: "ProductInfo",
        field: "compilation_date (+build_number)",
        reason: "volatile link-time millis (build pinned today, masked for cross-SDK stability)",
    },
    ParityAllowEntry {
        id: "A3",
        location: "DoAbc2",
        field: "payload bytes",
        reason: "unoptimized ABC until the GlobalOptimizer port exists (names/flags still compared)",
    },
    ParityAllowEntry {
        id: "A4",
        location: "SymbolClass",
        field: "entry order",
        reason: "entries bind by (id, class name); reference order is a HashMap walk (TagEncoder.symbolClass), equality is map equality (SymbolClass.equals) — entry set still compared exactly",
    },
    ParityAllowEntry {
        id: "A5",
        location: "tag stream",
        field: "Define* order within a run",
        reason: "character ids are file-local labels; maximal Define* runs compare as id-free payload multisets (define_dedup content keys), anchors ordered, SymbolClass/ExportAssets as name multisets — a missing/extra/changed definition still diverges; applies whether the permutation changes the tag-name sequence or hides inside an equal one (alternating Shape/Sprite runs)",
    },
    ParityAllowEntry {
        id: "A6",
        location: "SymbolClass",
        field: "embed-hash digit segments",
        reason: "AtEmbed carrier hashes embed the bless-machine resolved path (AtEmbed.java:358-395); whole _<digits> segments of _embed_css_/_embed_mxml_ names mask (golden EMBED-MANGLED-HASH) — stems and ids still compared exactly",
    },
];

/// Outcome of comparing one emitted SWF against a reference output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwfParity {
    /// Raw bytes equal.
    ByteIdentical,
    /// Tag names equal and every payload difference is allow-listed
    /// (`applied` names the entries used — always non-empty here, since
    /// byte-identical pairs take the first arm).
    AllowListed { applied: Vec<&'static str> },
    /// A difference outside the allow-list (`kind` is `header`,
    /// `tag-names`, or the offending tag name; `detail` carries both
    /// sides).
    Divergent { kind: String, detail: String },
}

impl SwfParity {
    /// Bucket predicate: names equal (byte-identical counts too).
    #[must_use]
    pub fn is_tag_stream_identical(&self) -> bool {
        !matches!(
            self,
            SwfParity::Divergent { kind, .. } if kind == "tag-names" || kind == "probe" || kind == "header"
        )
    }
}

/// Mask the volatile `<dc:date>…</dc:date>` in a `Metadata` payload.
fn mask_metadata_date(xml: &str) -> String {
    let mut out = xml.to_string();
    if let Some(start) = out.find("<dc:date>")
        && let Some(rel) = out[start..].find("</dc:date>")
    {
        out.replace_range(
            start..start + rel + "</dc:date>".len(),
            "<dc:date>MASKED</dc:date>",
        );
    }
    out
}

pub(crate) fn tag_bytes(tag: &swf::Tag<'_>, version: u8) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    swf::write::write_tag(tag, version, &mut buf).ok()?;
    Some(buf)
}

/// Mask whole `_<digits>` segments (6+ digits) of `AtEmbed`
/// carrier names (`_embed_css_…`, `_embed_mxml_…`) to `_<HASH>`:
/// `AtEmbed.createMangledName` appends `'_' + abs(hash)`
/// (`AtEmbed.java:395`) over the attrs hashCode (`:358`) xor the
/// resolved file's hashCode (`:369`) — absolute paths, so the
/// segments are bless-machine-specific (golden-harness
/// `parity_mask` `EMBED-MANGLED-HASH` masks the trailing segment;
/// SWF `SymbolClass` carriers carry the resolved-file segment
/// mid-name as well, so every whole digit segment masks here).
/// Non-carrier names return unchanged; stems stay exact.
pub(crate) fn mask_embed_hash_segments(name: &str) -> String {
    if !(name.contains("_embed_css_") || name.contains("_embed_mxml_")) {
        return name.to_string();
    }
    name.split('_')
        .map(|seg| {
            if seg.len() >= 6 && seg.bytes().all(|b| b.is_ascii_digit()) {
                "<HASH>"
            } else {
                seg
            }
        })
        .collect::<Vec<_>>()
        .join("_")
}

fn tag_names_divergence(o_names: &[String], b_names: &[String]) -> Option<SwfParity> {
    if o_names == b_names {
        return None;
    }
    let first = o_names
        .iter()
        .zip(b_names.iter())
        .position(|(o, b)| o != b)
        .map_or_else(
            || format!("length: ours={} blessed={}", o_names.len(), b_names.len()),
            |i| {
                format!(
                    "tag {i}: ours={} blessed={}",
                    o_names.get(i).cloned().unwrap_or_default(),
                    b_names.get(i).cloned().unwrap_or_default()
                )
            },
        );
    Some(SwfParity::Divergent {
        kind: "tag-names".to_string(),
        detail: format!(
            "ours=[{}] blessed=[{}] FIRST-DIVERGENCE {first}",
            o_names.join(","),
            b_names.join(",")
        ),
    })
}

/// Compare one tag pair under the allow-list: `Ok(entry)` names the
/// applied entry, `Err(divergent)` pinpoints the first gap.
pub(crate) fn tag_pair_entry(
    o_tag: &swf::Tag<'_>,
    b_tag: &swf::Tag<'_>,
    name: &str,
    index: usize,
) -> Result<&'static str, SwfParity> {
    let divergent = |detail: String| SwfParity::Divergent {
        kind: name.to_string(),
        detail,
    };
    match (o_tag, b_tag) {
        (swf::Tag::Metadata(o_xml), swf::Tag::Metadata(b_xml)) => {
            let o_masked = mask_metadata_date(&o_xml.to_string_lossy(swf::UTF_8));
            let b_masked = mask_metadata_date(&b_xml.to_string_lossy(swf::UTF_8));
            if o_masked == b_masked {
                Ok("A1")
            } else {
                Err(divergent(format!(
                    "tag {index} Metadata differs outside <dc:date>"
                )))
            }
        }
        (swf::Tag::ProductInfo(o_p), swf::Tag::ProductInfo(b_p)) => {
            if o_p.product_id == b_p.product_id
                && o_p.edition == b_p.edition
                && o_p.major_version == b_p.major_version
                && o_p.minor_version == b_p.minor_version
            {
                Ok("A2")
            } else {
                Err(divergent(format!(
                    "tag {index} ProductInfo differs outside stamps: ours={o_p:?} blessed={b_p:?}"
                )))
            }
        }
        (swf::Tag::SymbolClass(o_links), swf::Tag::SymbolClass(b_links)) => {
            // Order-insensitive: entries bind by (id, name) — the
            // reference emits its `class2tag` HashMap in bucket order
            // and compares maps (`SymbolClass.equals`), so only the
            // multiset is contractual. Duplicates stay visible.
            let mut o_entries: Vec<(u16, &[u8])> = o_links
                .iter()
                .map(|l| (l.id, l.class_name.as_bytes()))
                .collect();
            let mut b_entries: Vec<(u16, &[u8])> = b_links
                .iter()
                .map(|l| (l.id, l.class_name.as_bytes()))
                .collect();
            o_entries.sort_unstable();
            b_entries.sort_unstable();
            if o_entries == b_entries {
                Ok("A4")
            } else {
                // A6: embed-hash digit segments differ (bless-machine
                // resolved-path hashes). Ids and stems stay exact.
                let masked = |entries: &[(u16, &[u8])]| -> Vec<(u16, String)> {
                    entries
                        .iter()
                        .map(|(id, name)| {
                            (
                                *id,
                                mask_embed_hash_segments(&String::from_utf8_lossy(name)),
                            )
                        })
                        .collect()
                };
                if masked(&o_entries) == masked(&b_entries) {
                    Ok("A6")
                } else {
                    Err(divergent(format!(
                        "tag {index} SymbolClass entry sets differ: ours={o_entries:?} blessed={b_entries:?}"
                    )))
                }
            }
        }
        (swf::Tag::DoAbc2(o_d), swf::Tag::DoAbc2(b_d)) => {
            if o_d.flags == b_d.flags && o_d.name.as_bytes() == b_d.name.as_bytes() {
                Ok("A3")
            } else {
                Err(divergent(format!(
                    "tag {index} DoAbc2 name/flags differ: ours={}/{:?} blessed={}/{:?}",
                    o_d.name.to_string_lossy(swf::UTF_8),
                    o_d.flags,
                    b_d.name.to_string_lossy(swf::UTF_8),
                    b_d.flags
                )))
            }
        }
        _ => Err(divergent(format!(
            "tag {index} ({name}) payload bytes differ"
        ))),
    }
}

/// Compare one emitted SWF against a reference under
/// [`SWF_PARITY_ALLOW_LIST`].
pub fn compare_swf(ours: &[u8], blessed: &[u8]) -> SwfParity {
    if ours == blessed {
        return SwfParity::ByteIdentical;
    }
    let probe = |bytes: &[u8]| swf::decompress_swf(bytes).ok();
    let (Some(o_buf), Some(b_buf)) = (probe(ours), probe(blessed)) else {
        return SwfParity::Divergent {
            kind: "probe".to_string(),
            detail: "one side fails to decompress".to_string(),
        };
    };
    // Tags borrow the decompressed buffers: everything below shares this
    // scope so the borrows stay alive through the comparison.
    let (Some(o_movie), Some(b_movie)) = (swf::parse_swf(&o_buf).ok(), swf::parse_swf(&b_buf).ok())
    else {
        return SwfParity::Divergent {
            kind: "probe".to_string(),
            detail: "one side fails to parse".to_string(),
        };
    };
    let (o_header, b_header) = (
        o_movie.header.swf_header().clone(),
        b_movie.header.swf_header().clone(),
    );
    // Header: nothing volatile lives here (dates ride in tags).
    if o_header != b_header {
        return SwfParity::Divergent {
            kind: "header".to_string(),
            detail: format!("ours={o_header:?} blessed={b_header:?}"),
        };
    }
    let (o_tags, b_tags) = (o_movie.tags, b_movie.tags);
    let o_names: Vec<String> = o_tags.iter().map(flex_swf::roundtrip::tag_name).collect();
    let b_names: Vec<String> = b_tags.iter().map(flex_swf::roundtrip::tag_name).collect();
    if o_names != b_names {
        // A5: a pure permutation inside maximal Define* runs (with
        // equal id-free payload multisets) masks; anything else in
        // the reordered comparison stays divergent.
        return match crate::swf_parity_runs::compare_reordered(
            &o_tags,
            &b_tags,
            &o_names,
            &b_names,
            o_header.version,
        ) {
            Ok(applied) => SwfParity::AllowListed { applied },
            // Keep the canonical first-divergence detail for
            // tag-stream failures; payload-kind verdicts from the
            // run comparison (SymbolClass/ExportAssets) pass through.
            Err(divergent) => {
                if matches!(&divergent, SwfParity::Divergent { kind, .. } if kind == "tag-names") {
                    tag_names_divergence(&o_names, &b_names).unwrap_or(divergent)
                } else {
                    divergent
                }
            }
        };
    }
    let mut applied: HashSet<&'static str> = HashSet::new();
    for (i, (o_tag, b_tag)) in o_tags.iter().zip(b_tags.iter()).enumerate() {
        let name = &o_names[i];
        // Fast path: encoded bytes identical.
        if tag_bytes(o_tag, o_header.version) == tag_bytes(b_tag, b_header.version) {
            continue;
        }
        match tag_pair_entry(o_tag, b_tag, name, i) {
            Ok(entry) => {
                applied.insert(entry);
            }
            Err(divergent) => {
                // A5 also covers this stream shape: an equal tag-name
                // sequence can still hide a permutation inside a
                // maximal `Define*` run (alternating Shape/Sprite
                // patterns keep the names aligned while the members
                // swap places, and `SymbolClass` ids follow the
                // emission order). The run comparison is value-based
                // (id-free content keys), so only a clean A5 pass
                // masks — anything else keeps the exact divergence.
                return match crate::swf_parity_runs::compare_reordered(
                    &o_tags,
                    &b_tags,
                    &o_names,
                    &b_names,
                    o_header.version,
                ) {
                    Ok(applied) => SwfParity::AllowListed { applied },
                    Err(_) => divergent,
                };
            }
        }
    }
    // Byte-differing inputs that mask down to nothing still differ only
    // in allow-listed fields (e.g. dates equal today, ABCs stub-short):
    // report the entries actually exercised, defaulting to the ABC entry
    // (merged frame ABCs differ until the optimizer port lands).
    if applied.is_empty() {
        applied.insert("A3");
    }
    let mut applied: Vec<&'static str> = applied.into_iter().collect();
    applied.sort_unstable();
    SwfParity::AllowListed { applied }
}
