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
/// `ABC-DEBUG-PATH`: the live unit's reconstructed debug-file strings
/// must all share one directory prefix, and the blessed-minus-live tag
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
