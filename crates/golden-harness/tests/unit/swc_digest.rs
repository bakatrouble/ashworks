//! Synthetic tests for `masked_swf_digest` (`SWC-MASKED-BODY`).
//!
//! Vectors are hand-built FWS/CWS streams carrying a ProductInfo tag
//! (compilation-date `u64`), an EnableDebugger2 tag (reserved `u16` +
//! password), a Metadata tag with `<dc:date>`, and one DoABC whose
//! string pool holds a reconstructed debug path. The expected digest
//! literal was computed by the Python bless twin
//! (`tests/fabricated/link-swc/gen/common.py::masked_swf_digest`) on
//! the identical bytes; drift on either side fails here.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use golden_harness::swf::masked_swf_digest;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
        .collect()
}

/// FWS: ProductInfo(date=1_111_111_111_111), EnableDebugger2(reserved
/// 0x1975, as Java TagEncoder.java:1950 emits), Metadata(dc:date
/// 2026-01-01), DoABC(PATH_A), End.
const SWF_A: &str = "46575309b1000000000c0000005a0a0300000006000000041015cd5b0700000000c71162b3020100000e1075194e4f2d50415353574f52440062133c64633a646174653e323032362d30312d30313c2f64633a646174653e68656c6c6fbf144c00000000000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c01294700000000";
/// The same body as a CWS (zlib stored blocks): compressed-only change.
const SWF_A_CWS: &str = "43575309b1000000780101a90056ff000c0000005a0a0300000006000000041015cd5b0700000000c71162b3020100000e1075194e4f2d50415353574f52440062133c64633a646174653e323032362d30312d30313c2f64633a646174653e68656c6c6fbf144c00000000000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c012947000000000dbd1f70";
/// Digest of both, from the Python twin on these exact bytes.
const DIGEST_A: &str = "bcaa68fe1ca0a683c567dd28df1b9c923b554caf6800fe973c700d1a4f7b14aa";

const PATH_A: &str = "00000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
const PATH_B: &str = "00000000746573740010002e0000000004152f746d702f626262622d783b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
const PATH_OTHER: &str = "00000000746573740010002e0000000004142f746d702f6161613b3b4f746865722e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
const CHANGED: &str = "00000000746573740010002e00000000040568616c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";

fn find_subslice(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len())
        .position(|w| w == needle)
        .expect("subsequence present")
}

/// Replace the DoABC payload (found by content) with another payload,
/// fixing the tag length and the SWF total-length fields.
fn swap_doabc(swf: &[u8], old_payload: &[u8], new_payload: &[u8]) -> Vec<u8> {
    let at = find_subslice(swf, old_payload);
    let mut out = Vec::with_capacity(swf.len() + new_payload.len());
    out.extend_from_slice(&swf[..at]);
    out.extend_from_slice(new_payload);
    out.extend_from_slice(&swf[at + old_payload.len()..]);
    let delta = i64::try_from(new_payload.len()).expect("len fits i64")
        - i64::try_from(old_payload.len()).expect("len fits i64");
    let tag_len_at = at - 4;
    let old_tag_len = i64::from(u32::from_le_bytes([
        out[tag_len_at],
        out[tag_len_at + 1],
        out[tag_len_at + 2],
        out[tag_len_at + 3],
    ]));
    let new_tag_len = u32::try_from(old_tag_len + delta).expect("tag len fits");
    out[tag_len_at..tag_len_at + 4].copy_from_slice(&new_tag_len.to_le_bytes());
    let total_at = 4;
    let old_total = i64::from(u32::from_le_bytes([
        out[total_at],
        out[total_at + 1],
        out[total_at + 2],
        out[total_at + 3],
    ]));
    let new_total = u32::try_from(old_total + delta).expect("swf len fits");
    out[total_at..total_at + 4].copy_from_slice(&new_total.to_le_bytes());
    out
}

#[test]
fn masked_digest_matches_python_twin_literal() {
    assert_eq!(masked_swf_digest(&unhex(SWF_A)).as_deref(), Some(DIGEST_A));
}

#[test]
fn masked_digest_ignores_compression_only_differences() {
    // Same masked body, different deflate stream (stored blocks):
    // compressed size/content must not enter the digest.
    assert_eq!(
        masked_swf_digest(&unhex(SWF_A_CWS)).as_deref(),
        Some(DIGEST_A)
    );
}

#[test]
fn masked_digest_masks_date_reserved_and_debug_dir() {
    let mut variant = unhex(SWF_A);
    // ProductInfo compilation date (last 8 payload bytes of tag 41).
    let date_at = find_subslice(&variant, &1_111_111_111_111u64.to_le_bytes());
    variant[date_at..date_at + 8].copy_from_slice(&2_222_222_222_222u64.to_le_bytes());
    // EnableDebugger2 reserved u16 (TagEncoder.java:1950): non-behavioral,
    // any value accepted — mask must ignore it.
    let reserved_at = find_subslice(&variant, &[0x75, 0x19]);
    variant[reserved_at..reserved_at + 2].copy_from_slice(&[0, 0]);
    // Metadata dc:date text.
    let dc_at = find_subslice(&variant, b"2026-01-01");
    variant[dc_at..dc_at + 10].copy_from_slice(b"2027-12-31");
    // Debug workdir inside the DoABC string pool.
    let variant = swap_doabc(&variant, &unhex(PATH_A), &unhex(PATH_B));
    assert_eq!(
        masked_swf_digest(&variant).as_deref(),
        Some(DIGEST_A),
        "date/reserved/dc-date/debug-dir differences must mask out"
    );
}

/// Hand-built FWS holding the given `(code, payload)` tags plus End.
fn build_fws(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body = vec![0x00u8, 0x00, 0x0c, 0x00, 0x00]; // RECT, rate, count=0
    for &(code, payload) in tags {
        if payload.len() < 0x3f {
            let hdr = (code << 6) | u16::try_from(payload.len()).expect("len fits u16");
            body.extend_from_slice(&hdr.to_le_bytes());
        } else {
            body.extend_from_slice(&((code << 6) | 0x3f).to_le_bytes());
            body.extend_from_slice(
                &u32::try_from(payload.len())
                    .expect("len fits")
                    .to_le_bytes(),
            );
        }
        body.extend_from_slice(payload);
    }
    body.extend_from_slice(&0u16.to_le_bytes());
    let mut swf = b"FWS".to_vec();
    swf.push(9);
    swf.extend_from_slice(
        &u32::try_from(body.len() + 8)
            .expect("len fits")
            .to_le_bytes(),
    );
    swf.extend_from_slice(&body);
    swf
}

#[test]
fn masked_digest_sorts_doabc_within_a_frame_only() {
    let a = unhex(PATH_A);
    let b = unhex(PATH_OTHER);
    // Same frame segment (no ShowFrame between): order is producer
    // declaration order inside an SWC library, digest must not care.
    let ab = build_fws(&[(82, &a), (82, &b)]);
    let ba = build_fws(&[(82, &b), (82, &a)]);
    assert_eq!(masked_swf_digest(&ab), masked_swf_digest(&ba));
    // Across a ShowFrame boundary the swap is runtime-visible and the
    // digest must still diverge.
    let a_sf_b = build_fws(&[(82, &a), (1, &[]), (82, &b)]);
    let b_sf_a = build_fws(&[(82, &b), (1, &[]), (82, &a)]);
    assert_ne!(masked_swf_digest(&a_sf_b), masked_swf_digest(&b_sf_a));
    // Content multiplicity inside the segment still matters.
    let aa = build_fws(&[(82, &a), (82, &a)]);
    assert_ne!(masked_swf_digest(&aa), masked_swf_digest(&ab));
}

fn symbol_payload(entries: &[(u16, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(id, name) in entries {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(0);
    }
    out
}

#[test]
fn masked_digest_sorts_symbol_class_entries() {
    // Entry order is producer order, not observable (ids bind by
    // name): permutations mask equal, content changes diverge.
    let ab = symbol_payload(&[(2, "b/B"), (1, "a/A")]);
    let ba = symbol_payload(&[(1, "a/A"), (2, "b/B")]);
    assert_eq!(
        masked_swf_digest(&build_fws(&[(76, &ab)])),
        masked_swf_digest(&build_fws(&[(76, &ba)]))
    );
    let changed = symbol_payload(&[(1, "a/A"), (2, "b/z")]);
    assert_ne!(
        masked_swf_digest(&build_fws(&[(76, &changed)])),
        masked_swf_digest(&build_fws(&[(76, &ba)]))
    );
    // Malformed entry (no NUL terminator) passes through verbatim
    // and still digests.
    let bad = vec![2, 0, b'b'];
    assert!(masked_swf_digest(&build_fws(&[(76, &bad)])).is_some());
}

#[test]
fn masked_digest_still_diverges_on_real_content_changes() {
    let base = unhex(SWF_A);
    // Different debug basename (same directory): content, must diverge.
    let other = swap_doabc(&base, &unhex(PATH_A), &unhex(PATH_OTHER));
    assert_ne!(masked_swf_digest(&other).as_deref(), Some(DIGEST_A));
    // One pool string mutated (hello -> hallo): content, must diverge.
    let changed = swap_doabc(&base, &unhex(PATH_A), &unhex(CHANGED));
    assert_ne!(masked_swf_digest(&changed).as_deref(), Some(DIGEST_A));
    // Garbage is unparseable, never a match.
    assert_eq!(masked_swf_digest(b"not a swf"), None);
}
