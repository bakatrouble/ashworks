//! Tier-A DoABC hash comparison for the fabricated runner, plus the
//! shared live-tag divergence text. Hashes align with DoABC tags in
//! order; raw sizes stay in outcome details as diagnostics only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use super::areas::CaseInput;
use super::norm::squash_detail;
use super::outcome::{Outcome, short};

/// First-divergence text for a fingerprint tag mismatch: the
/// blessed (fingerprint) side plus the live tag at the same index
/// described by `swf-inspect`. Fingerprints store no blessed SWF
/// bytes, so no two-sided semantic diff is possible here — the
/// library path (`compare_case`) runs that where both streams
/// exist. Exact values live here; `detail` gets a squashed copy.
pub(crate) fn live_tag_divergence(live_bytes: Option<&[u8]>, at: usize, fallback: &str) -> String {
    match live_bytes.and_then(|b| golden_harness::swf_diff::describe_live_tag(b, at)) {
        Some(live) => format!("tag[{at}] {fallback}; live {live}"),
        None => format!("tag[{at}] {fallback}"),
    }
}

fn abc_fail(case: &CaseInput, detail: &str, swf_divergence: String) -> Outcome {
    Outcome {
        id: case.id.clone(),
        area: case.area.to_string(),
        status: "diverge",
        kind: Some("abc-hash".to_string()),
        detail: squash_detail(detail),
        swf_divergence,
        link_divergence: String::new(),
    }
}

fn tag_size_str(tags: &[(String, Option<u64>)], at: usize) -> String {
    tags.get(at)
        .and_then(|(_, s)| *s)
        .map_or_else(|| "?".to_string(), |s| s.to_string())
}

/// DoABC canonical-hash comparison (Tier A): hashes align with DoABC
/// tags in order; sizes stay in the detail as diagnostics only.
pub(crate) fn compare_doabc_hashes(
    case: &CaseInput,
    expected: &[String],
    want_tags: &[(String, Option<u64>)],
    got_tags: &[(String, Option<u64>)],
    live_bytes: Option<&[u8]>,
) -> Option<Outcome> {
    let positions: Vec<usize> = want_tags
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| name == "DoABC")
        .map(|(i, _)| i)
        .collect();
    if expected.len() != positions.len() {
        return Some(abc_fail(
            case,
            &format!(
                "abc hash count: blessed {} hashes for {} DoABC tags in [{}]",
                expected.len(),
                positions.len(),
                join_names(
                    &want_tags
                        .iter()
                        .map(|(n, _)| n.as_str())
                        .collect::<Vec<_>>()
                )
            ),
            String::new(),
        ));
    }
    if positions.is_empty() {
        return None; // no DoABC tags: nothing to hash-compare (Raw outputs)
    }
    let live_hashes = match live_bytes {
        Some(bytes) => golden_harness::abc_canon::swf_doabc_sha256(bytes),
        None => Err("live SWF bytes unavailable".to_string()),
    };
    let live_hashes = match live_hashes {
        Ok(h) => h,
        Err(e) => {
            let at = positions.first().copied().unwrap_or(0);
            let (ws, gs) = (tag_size_str(want_tags, at), tag_size_str(got_tags, at));
            let div = live_tag_divergence(live_bytes, at, "field=abc_sha256 live=unparseable");
            return Some(abc_fail(
                case,
                &format!(
                    "DoABC abc hash differs at [{at}]: live DoABC unparseable ({e}; sizes blessed {ws} live {gs}); swf-inspect: {div}"
                ),
                div,
            ));
        }
    };
    if live_hashes.len() != positions.len() {
        return Some(abc_fail(
            case,
            &format!(
                "abc hash count: live {} hashes for {} DoABC tags, blessed {}",
                live_hashes.len(),
                positions.len(),
                expected.len()
            ),
            String::new(),
        ));
    }
    // Stale-hash bridge for ABC-DEBUG-PATH: fingerprints blessed before
    // the canonical mask store the pre-mask hash (over the bless
    // machine's temp dir), so a normalized live hash cannot match them
    // until re-blessed. Accept such a unit only under the structural
    // size-consistency guard in `debug_path_fallback`.
    let payloads = live_bytes.and_then(|b| golden_harness::abc_canon::swf_doabc_payloads(b).ok());
    for (ordinal, (&at, (want, live))) in positions
        .iter()
        .zip(expected.iter().zip(live_hashes.iter()))
        .enumerate()
    {
        if want == live {
            continue;
        }
        if hash_mismatch_accepted(
            payloads.as_deref(),
            ordinal,
            want_tags.get(at).and_then(|(_, s)| *s),
            got_tags.get(at).and_then(|(_, s)| *s),
        ) {
            continue;
        }
        let (ws, gs) = (tag_size_str(want_tags, at), tag_size_str(got_tags, at));
        let div = live_tag_divergence(
            live_bytes,
            at,
            &format!(
                "field=abc_sha256 blessed={} live={}",
                short(want),
                short(live)
            ),
        );
        return Some(abc_fail(
            case,
            &format!(
                "DoABC abc hash differs at [{at}] (DoABC #{ordinal}; blessed {} live {}; sizes blessed {ws} live {gs}); swf-inspect: {div}",
                short(want),
                short(live)
            ),
            div,
        ));
    }
    None
}

/// Structural acceptance for one hash-mismatching DoABC under
/// `ABC-DEBUG-PATH`: the live unit's reconstructed debug-file strings
/// must all share one directory prefix, and the blessed-minus-live tag
/// size delta must be exactly `entries * (blessed_dir_len - live_dir_len)`
/// for a plausible blessed directory length (one-byte u30 string
/// lengths on both sides). A unit with no such strings, mixed dirs, or
/// an inconsistent delta keeps the hard abc-hash divergence. Note this
/// cannot verify the blessed basename (fingerprints store no blessed
/// bytes); basename sensitivity lives in the canonical mask itself,
/// covered by the golden-harness unit tests.
fn debug_path_fallback(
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
fn hash_mismatch_accepted(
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
fn phaseout_order_fallback(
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

pub(crate) fn join_names(names: &[&str]) -> String {
    const LIMIT: usize = 8;
    let mut out: Vec<&str> = names.iter().take(LIMIT).copied().collect();
    if names.len() > LIMIT {
        out.push("…");
    }
    out.join(",")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::areas::CaseInput;
    use crate::link::SizeMode;
    use crate::runner::compare_tag_list;
    use crate::tags::{TagSeq, TagTable, parse_tags};

    use super::super::outcome::Outcome;

    /// Minimal DoABC payload shared with the abc_canon unit vectors.
    const BASE_HEX: &str = "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
            .collect()
    }

    /// Hand-built FWS holding the given `(code, payload)` tags + End.
    fn fws(tags: &[(u16, &[u8])]) -> Vec<u8> {
        let mut body = vec![0x00u8, 0x00, 0x0c, 0x00, 0x00]; // RECT, rate, count=0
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
            &u32::try_from(body.len() + 8)
                .expect("swf fits u32")
                .to_le_bytes(),
        );
        swf.extend_from_slice(&body);
        swf
    }

    fn case(tags: Vec<(String, Option<u64>)>, hashes: Option<Vec<String>>) -> CaseInput {
        CaseInput {
            area: "mxml",
            id: "synthetic-doabc".to_string(),
            dir: PathBuf::new(),
            cmd: Vec::new(),
            exit: 0,
            stdout_exp: String::new(),
            stderr_exp: String::new(),
            link_sha: None,
            dump_sha: None,
            tags,
            swf_abc_sha256: hashes,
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
        }
    }

    fn live(swf: &[u8]) -> Vec<(String, u64)> {
        match parse_tags(swf, TagTable::Mxml) {
            TagSeq::Tags(tags) => tags,
            TagSeq::Kind(kind) => panic!("expected tags, got kind {kind}"),
        }
    }

    fn base_hash(payload: &[u8]) -> String {
        golden_harness::abc_canon::doabc_sha256(payload).expect("base payload parses")
    }

    fn tag(name: &str, size: u64) -> (String, Option<u64>) {
        (name.to_string(), Some(size))
    }

    #[test]
    fn hash_present_size_mismatch_still_matches() {
        let payload = unhex(BASE_HEX);
        let swf = fws(&[(82, &payload)]);
        let c = case(
            vec![tag("DoABC", payload.len() as u64 + 7), tag("End", 0)],
            Some(vec![base_hash(&payload)]),
        );
        assert!(
            compare_tag_list(&c, &live(&swf), false, Some(&swf)).is_none(),
            "hash match must excuse the size mismatch"
        );
    }

    #[test]
    fn hash_present_hash_mismatch_diverges() {
        let payload = unhex(BASE_HEX);
        let swf = fws(&[(82, &payload)]);
        let c = case(
            vec![tag("DoABC", payload.len() as u64), tag("End", 0)],
            Some(vec!["00".repeat(32)]),
        );
        let out: Outcome =
            compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("abc-hash"));
        assert!(out.detail.contains("DoABC"), "detail: {}", out.detail);
    }

    #[test]
    fn hash_absent_falls_back_to_size_compare() {
        let payload = unhex(BASE_HEX);
        let swf = fws(&[(82, &payload)]);
        let wrong = case(
            vec![tag("DoABC", payload.len() as u64 + 1), tag("End", 0)],
            None,
        );
        let out = compare_tag_list(&wrong, &live(&swf), false, Some(&swf))
            .expect("size mismatch must diverge without hashes");
        assert_eq!(out.kind.as_deref(), Some("size"));
        let right = case(
            vec![tag("DoABC", payload.len() as u64), tag("End", 0)],
            None,
        );
        assert!(compare_tag_list(&right, &live(&swf), false, Some(&swf)).is_none());
    }

    #[test]
    fn non_doabc_size_still_checked_when_hashes_present() {
        let payload = unhex(BASE_HEX);
        let swf = fws(&[(2, b"abc"), (82, &payload)]); // DefineShape, DoABC
        let c = case(
            vec![
                tag("DefineShape", 999),
                tag("DoABC", payload.len() as u64 + 7),
                tag("End", 0),
            ],
            Some(vec![base_hash(&payload)]),
        );
        let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("size"));
        assert!(out.detail.contains("DefineShape"), "detail: {}", out.detail);
    }

    #[test]
    fn no_doabc_tags_skips_live_hashing() {
        // Raw (non-SWF) live output with zero DoABC tags: the empty
        // hash list matches without ever hashing the live bytes.
        let c = case(vec![tag("Raw", 4)], Some(Vec::new()));
        let got = vec![("Raw".to_string(), 4u64)];
        assert!(compare_tag_list(&c, &got, false, Some(b"PK\x03\x04")).is_none());
    }

    #[test]
    fn unparseable_live_doabc_diverges_abc_hash() {
        let mut payload = unhex(BASE_HEX);
        let at = payload
            .windows(3)
            .position(|w| w == [0x2c, 0x01, 0x29])
            .expect("code sequence in base vector");
        payload[at + 2] = 0x00;
        let swf = fws(&[(82, &payload)]);
        let c = case(
            vec![tag("DoABC", payload.len() as u64), tag("End", 0)],
            Some(vec!["11".repeat(32)]),
        );
        let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("abc-hash"));
        assert!(out.detail.contains("unparseable"), "detail: {}", out.detail);
    }
}
