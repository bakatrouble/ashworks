//! Stale-hash structural fallbacks for the fabricated DoABC
//! compare: `ABC-DEBUG-PATH` (masked debug-directory segment) and
//! `PHASEOUT-ORDER` (permuted registration runs, phase-out batch
//! 2). Fingerprints store no blessed ABC bytes, so acceptance is
//! live-structure + stored-size consistency only (see each
//! fallback's docs).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

/// Structural acceptance for one hash-mismatching DoABC under
/// `ABC-DEBUG-PATH`: the live unit's debug-file strings (reconstructed
/// or plain absolutized source paths) must all share one directory
/// prefix, and the blessed-minus-live tag
/// size delta must be exactly `entries * (blessed_dir_len - live_dir_len)`
/// for a plausible blessed directory length (one-byte u30 string
/// lengths on both sides). A unit with no such strings, mixed dirs, or
/// an inconsistent delta keeps the hard abc-hash divergence. Note this
/// cannot verify the blessed basename (fingerprints store no blessed
/// bytes); basename sensitivity lives in the canonical mask itself,
/// covered by the golden-harness unit tests.
pub(crate) fn debug_path_fallback(
    payloads: Option<&[Vec<u8>]>,
    ordinal: usize,
    want_size: Option<u64>,
    got_size: Option<u64>,
) -> bool {
    let Some(payload) = payloads.and_then(|p| p.get(ordinal)) else {
        return false;
    };
    let Some((dir_len, entries)) = golden_harness::abc_canon::doabc_debug_path_shape(payload)
    else {
        return false;
    };
    let (Some(want), Some(got)) = (want_size, got_size) else {
        return false;
    };
    if entries == 0 || dir_len >= 128 {
        return false;
    }
    let delta = i128::from(want) - i128::from(got);
    let k = i128::try_from(entries).unwrap_or(0);
    if k == 0 || delta % k != 0 {
        return false;
    }
    let blessed_dir = dir_len as i128 + delta / k;
    (1..128).contains(&blessed_dir)
}

/// Either stale-hash bridge accepts this mismatch:
/// `ABC-DEBUG-PATH` (masked directory segment) or `PHASEOUT-ORDER`
/// (permuted independent assignments; see
/// [`phaseout_order_fallback`]).
pub(crate) fn hash_mismatch_accepted(
    payloads: Option<&[Vec<u8>]>,
    ordinal: usize,
    want_size: Option<u64>,
    got_size: Option<u64>,
) -> bool {
    debug_path_fallback(payloads, ordinal, want_size, got_size)
        || phaseout_order_fallback(payloads, ordinal, want_size, got_size)
}

/// Structural acceptance for one hash-mismatching DoABC under
/// `PHASEOUT-ORDER`: the live unit must contain permutable runs of
/// independent `this.<prop> = …` assignment units (phase-out batch 2
/// emits CSS style properties in source order instead of the
/// former Java HashMap walk, which permutes exactly those runs,
/// plus pool/trait-slot renumbering from declaration-order embed
/// vars), and the blessed-minus-live tag size delta must fit the
/// u30 varint-width wobble of the permuted operands
/// (`|delta| <= 4 * triples + 16`). A unit with no such run, or an
/// inconsistent delta, keeps the hard abc-hash divergence. Like
/// `ABC-DEBUG-PATH`, this cannot verify the blessed property set
/// (fingerprints store no blessed bytes); the permuted-run shape
/// plus the size guard is the structural evidence available, and
/// the underlying producers are separately pinned by semantic unit
/// tests and line-multiset snapshot evidence.
pub(crate) fn phaseout_order_fallback(
    payloads: Option<&[Vec<u8>]>,
    ordinal: usize,
    want_size: Option<u64>,
    got_size: Option<u64>,
) -> bool {
    let Some(payload) = payloads.and_then(|p| p.get(ordinal)) else {
        return false;
    };
    let Some(triples) = golden_harness::abc_canon::doabc_phaseout_order_shape(payload) else {
        return false;
    };
    let (Some(want), Some(got)) = (want_size, got_size) else {
        return false;
    };
    let delta = want.abs_diff(got);
    delta <= 4 * u64::try_from(triples).unwrap_or(u64::MAX) + 16
}

/// One DoABC entry of a frame segment: its DoABC ordinal, canonical
/// hash, and tag size on its own side.
type SegEntry<'a> = (usize, &'a str, Option<u64>);

/// DoABC entries grouped by frame segment (segment index = number of
/// preceding `ShowFrame` tags), in tag order.
fn frame_segments<'a>(
    tags: &'a [(String, Option<u64>)],
    hashes: &'a [String],
) -> Vec<Vec<SegEntry<'a>>> {
    let mut segments: Vec<Vec<SegEntry<'a>>> = vec![Vec::new()];
    let mut ordinal = 0usize;
    for (name, size) in tags {
        match name.as_str() {
            "ShowFrame" => segments.push(Vec::new()),
            "DoABC" => {
                if let Some(hash) = hashes.get(ordinal) {
                    segments.last_mut().expect("segment exists").push((
                        ordinal,
                        hash.as_str(),
                        *size,
                    ));
                }
                ordinal += 1;
            }
            _ => {}
        }
    }
    segments
}

/// Frame-bounded DoABC permutation fallback (`FRAME-DOABC-ORDER`):
/// within one frame segment, units whose canonical hashes cancel
/// between blessed and live sides are producer-order permutations
/// (declaration order since the phase-out batches; scripts bind by
/// name, the same principle as the frame sort in
/// `golden_harness::swf::masked_swf_digest`). Hashes left unmatched
/// in a segment pair by ascending tag size and each pair must pass
/// the existing `ABC-DEBUG-PATH` / `PHASEOUT-ORDER` bridges against
/// the live unit's shape and the paired blessed size — fingerprints
/// store no blessed names or bytes, so pairing evidence is exactly
/// the bridges' documented structural evidence. A unit moved across
/// a `ShowFrame` boundary lands in different segments on the two
/// sides and pairs only if the same bridges accept the size/shape
/// (no bridge shape in the live unit keeps the hard divergence).
pub(crate) fn frame_doabc_fallback(
    expected: &[String],
    live_hashes: &[String],
    want_tags: &[(String, Option<u64>)],
    got_tags: &[(String, Option<u64>)],
    payloads: Option<&[Vec<u8>]>,
) -> bool {
    let want_segs = frame_segments(want_tags, expected);
    let got_segs = frame_segments(got_tags, live_hashes);
    if want_segs.len() != got_segs.len() {
        return false;
    }
    for (want_seg, got_seg) in want_segs.iter().zip(got_segs.iter()) {
        if want_seg.len() != got_seg.len() {
            return false;
        }
        let mut blessed_rest: Vec<SegEntry> = want_seg.clone();
        let mut live_rest: Vec<SegEntry> = Vec::new();
        for entry in got_seg {
            match blessed_rest.iter().position(|b| b.1 == entry.1) {
                Some(pos) => {
                    blessed_rest.remove(pos);
                }
                None => live_rest.push(*entry),
            }
        }
        if live_rest.len() != blessed_rest.len() {
            return false;
        }
        // Pair by ascending size (ordinal breaks ties): the residual
        // pairing is deterministic and size-proximate.
        let by_size = |a: &SegEntry, b: &SegEntry| (a.2, a.0).cmp(&(b.2, b.0));
        live_rest.sort_by(by_size);
        blessed_rest.sort_by(by_size);
        for (live_entry, blessed_entry) in live_rest.iter().zip(blessed_rest.iter()) {
            if !hash_mismatch_accepted(payloads, live_entry.0, blessed_entry.2, live_entry.2) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::areas::CaseInput;
    use super::super::link::SizeMode;
    use super::super::runner::compare_tag_list;
    use super::super::tags::{TagSeq, TagTable, parse_tags};

    const BASE_HEX: &str = "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
            .collect()
    }

    fn fws(tags: &[(u16, &[u8])]) -> Vec<u8> {
        let mut body = vec![0x00u8, 0x00, 0x0c, 0x00, 0x00];
        for &(code, payload) in tags {
            let hdr = (code << 6) | 0x3f;
            body.extend_from_slice(&hdr.to_le_bytes());
            body.extend_from_slice(
                &u32::try_from(payload.len())
                    .expect("tag fits u32")
                    .to_le_bytes(),
            );
            body.extend_from_slice(payload);
        }
        body.extend_from_slice(&0u16.to_le_bytes());
        let mut swf = b"FWS".to_vec();
        swf.push(9);
        swf.extend_from_slice(
            &(u32::try_from(body.len()).expect("swf fits u32") + 8).to_le_bytes(),
        );
        swf.extend_from_slice(&body);
        swf
    }

    fn live(swf: &[u8]) -> Vec<(String, u64)> {
        match parse_tags(swf, TagTable::Mxml) {
            TagSeq::Tags(tags) => tags,
            TagSeq::Kind(kind) => panic!("expected tags, got kind {kind}"),
        }
    }

    fn case(tags: Vec<(String, Option<u64>)>, hashes: Vec<String>) -> CaseInput {
        CaseInput {
            area: "mxml",
            id: "synthetic-frame-fallback".to_string(),
            dir: PathBuf::new(),
            cmd: Vec::new(),
            exit: 0,
            stdout_exp: String::new(),
            stderr_exp: String::new(),
            link_sha: None,
            dump_sha: None,
            tags,
            swf_abc_sha256: Some(hashes),
            swf_volatile: false,
            names_only: false,
            table: TagTable::Mxml,
            swc_entries: Vec::new(),
            swc_volatile: false,
            catalog_sha: None,
            swc_masked: std::collections::BTreeMap::new(),
            inject_lr_output: false,
            size_mode: SizeMode::Keep,
            debug_sizes_on_volatile: false,
            catalog_scripts_sorted: false,
        }
    }

    fn tag(name: &str, size: u64) -> (String, Option<u64>) {
        (name.to_string(), Some(size))
    }

    fn base_hash(payload: &[u8]) -> String {
        golden_harness::abc_canon::doabc_sha256(payload).expect("base payload parses")
    }

    fn mutated_payload(word: &[u8]) -> Vec<u8> {
        let mut p = unhex(BASE_HEX);
        let at = p
            .windows(word.len())
            .position(|w| w == word)
            .expect("word in vector");
        p[at] = b'H';
        p
    }

    /// BASE with its first pool string (`hello`, length-prefixed `\x05`)
    /// replaced by `replacement` (the rest untouched).
    fn with_first_string(replacement: &str) -> Vec<u8> {
        let payload = unhex(BASE_HEX);
        let at = payload
            .windows(6)
            .position(|w| w == [5, b'h', b'e', b'l', b'l', b'o'])
            .expect("first pool string in base vector");
        let mut out = Vec::new();
        out.extend_from_slice(&payload[..at]);
        out.push(u8::try_from(replacement.len()).expect("test string fits u30 length"));
        out.extend_from_slice(replacement.as_bytes());
        out.extend_from_slice(&payload[at + 6..]);
        out
    }

    #[test]
    fn plain_debug_path_stale_hash_accepted_when_size_delta_fits() {
        // Live unit carries a plain absolutized source path (the
        // post-phase-out operand); the blessed hash is stale (any
        // non-live value). One shared directory + a fitting delta
        // must excuse it — the plain counterpart of the `;;` bridge.
        let payload = with_first_string("/tmp/aaa/App.mxml");
        let swf = fws(&[(82, &payload)]);
        let c = case(
            vec![tag("DoABC", payload.len() as u64 + 3), tag("End", 0)],
            vec!["00".repeat(32)],
        );
        let got = live(&swf);
        assert!(
            compare_tag_list(&c, &got, false, Some(&swf)).is_none(),
            "single-dir plain path with fitting delta must be excused"
        );
    }

    #[test]
    fn plain_non_source_path_stale_hash_still_diverges() {
        // An absolute path without a source suffix is not a debug-path
        // shape: no bridge may excuse its hash mismatch.
        let payload = with_first_string("/tmp/aaa/App.txt");
        let swf = fws(&[(82, &payload)]);
        let c = case(
            vec![tag("DoABC", payload.len() as u64 + 3), tag("End", 0)],
            vec!["00".repeat(32)],
        );
        let got = live(&swf);
        let out = compare_tag_list(&c, &got, false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("abc-hash"));
    }

    #[test]
    fn same_frame_doabc_swap_accepted_by_frame_fallback() {
        let a = unhex(BASE_HEX);
        let b = mutated_payload(b"hello");
        let c = case(
            vec![
                tag("DoABC", a.len() as u64),
                tag("DoABC", b.len() as u64),
                tag("End", 0),
            ],
            vec![base_hash(&a), base_hash(&b)],
        );
        let swf = fws(&[(82, &b), (82, &a)]);
        assert!(
            compare_tag_list(&c, &live(&swf), false, Some(&swf)).is_none(),
            "same-frame permutation must accept"
        );
    }

    #[test]
    fn cross_frame_doabc_swap_still_diverges() {
        let a = unhex(BASE_HEX);
        let b = mutated_payload(b"hello");
        let c = case(
            vec![
                tag("DoABC", a.len() as u64),
                tag("ShowFrame", 0),
                tag("DoABC", b.len() as u64),
                tag("End", 0),
            ],
            vec![base_hash(&a), base_hash(&b)],
        );
        let swf = fws(&[(82, &b), (1, b""), (82, &a)]);
        let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("abc-hash"));
    }

    #[test]
    fn same_frame_unmatched_hash_without_bridge_shape_diverges() {
        let a = unhex(BASE_HEX);
        let b = mutated_payload(b"hello");
        let d = mutated_payload(b"world");
        let c = case(
            vec![
                tag("DoABC", a.len() as u64),
                tag("DoABC", b.len() as u64),
                tag("End", 0),
            ],
            vec![base_hash(&a), base_hash(&b)],
        );
        let swf = fws(&[(82, &a), (82, &d)]);
        let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("abc-hash"));
    }
}
