//! Synthetic tests for the `swf_stable=false` verdict
//! ([`golden_harness::reference::swf_stable_problems`]).
//!
//! Measured Java variance this branch must absorb (binary SDK 4.16.1,
//! `spark-form` input, 40 runs each): pinned (`LC_ALL=C`,
//! `hashCode=2`) every run is decompressed-identical except the
//! ProductInfo compile-date bytes; unpinned, ~11/40 runs emit a second
//! DoABC shape (30,633 differing bytes, same decompressed length,
//! identical canonical ABC hash — constant-pool renumbering under
//! hash-order iteration). The verdict is therefore masked-body digest
//! equality plus masked-length equality, never raw compressed size:
//! any other content change, even at identical size, must diverge.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use golden_harness::reference::swf_stable_problems;
use golden_harness::swf::{mask_swf, masked_swf_digest};

fn tag(code: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 0x3f {
        out.extend_from_slice(
            &((code << 6) | u16::try_from(payload.len()).expect("len")).to_le_bytes(),
        );
    } else {
        out.extend_from_slice(&((code << 6) | 0x3f_u16).to_le_bytes());
        out.extend_from_slice(&u32::try_from(payload.len()).expect("len").to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

fn product_info(date: u64, major: u8) -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(&1_u32.to_le_bytes());
    p.extend_from_slice(&2_u32.to_le_bytes());
    p.push(major);
    p.push(0);
    p.extend_from_slice(&12_345_u64.to_le_bytes());
    p.extend_from_slice(&date.to_le_bytes());
    p
}

/// DoABC payload (flags + name + ABC) whose string pool is `strings`
/// (index 0 first) and whose single method body pushes `code_strings`
/// in order, then returns.
fn doabc(strings: &[&str], code_strings: &[usize]) -> Vec<u8> {
    let mut abc: Vec<u8> = vec![16, 0, 46, 0];
    abc.extend_from_slice(&[1, 1, 1]); // int, uint, double counts (empty)
    abc.extend_from_slice(&u32::try_from(strings.len()).expect("len").to_le_bytes()[..1]);
    for s in &strings[1..] {
        abc.push(u8::try_from(s.len()).expect("len"));
        abc.extend_from_slice(s.as_bytes());
    }
    abc.extend_from_slice(&[1, 1, 1]); // namespace, ns_set, multiname (empty)
    abc.extend_from_slice(&[1, 0, 0, 0, 0]); // 1 method: 0 params, name 0
    abc.extend_from_slice(&[0, 0, 0]); // metadata, classes, scripts
    let mut code: Vec<u8> = Vec::new();
    for &i in code_strings {
        code.push(0x2c); // pushstring
        code.push(u8::try_from(i).expect("index"));
    }
    code.push(0x47); // returnvoid
    abc.extend_from_slice(&[1, 0, 1, 1, 0, 0]);
    abc.push(u8::try_from(code.len()).expect("code len"));
    abc.extend_from_slice(&code);
    abc.extend_from_slice(&[0, 0]); // exceptions, traits
    let mut payload: Vec<u8> = vec![0, 0, 0, 0];
    payload.extend_from_slice(b"frame1\0");
    payload.extend_from_slice(&abc);
    payload
}

fn tiny_swf(date: u64, major: u8, dc_date: &str, strings: &[&str], code: &[usize]) -> Vec<u8> {
    let mut body: Vec<u8> = vec![0x10, 0x88, 0x00, 0x18, 0x01, 0x00];
    body.extend_from_slice(&tag(41, &product_info(date, major)));
    let meta = format!("<rdf><dc:date>{dc_date}</dc:date></rdf>");
    body.extend_from_slice(&tag(77, meta.as_bytes()));
    body.extend_from_slice(&tag(82, &doabc(strings, code)));
    body.extend_from_slice(&[0x40, 0x00, 0x00, 0x00]);
    let mut out: Vec<u8> = b"FWS".to_vec();
    out.push(9);
    out.extend_from_slice(&u32::try_from(8 + body.len()).expect("total").to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn spec_for(blessed: &[u8]) -> String {
    let masked_len = mask_swf(&blessed[8..], &[]).len();
    format!(
        "{{\"swf_bytes\":{},\"swf_uncompressed_bytes\":{}}}",
        blessed.len(),
        masked_len
    )
}

#[test]
fn unstable_accepts_genuine_java_variance() {
    let base = tiny_swf(
        1_111_111_111_111,
        6,
        "2026-01-01",
        &["", "hello", "world"],
        &[1, 2],
    );
    // Compile-date + dc:date text (different length) + constant-pool
    // permutation with operand indices remapped to match: the two
    // shapes Java's hash-order codegen emits.
    let variant = tiny_swf(
        1_797_273_165_828,
        6,
        "Jan 3, 2020",
        &["", "world", "hello"],
        &[2, 1],
    );
    assert_eq!(
        masked_swf_digest(&base),
        masked_swf_digest(&variant),
        "pool permutation + dates must be digest-invariant"
    );
    let spec = spec_for(&base);
    let problems = swf_stable_problems(&variant, Some(&base), &spec);
    assert!(
        problems.is_empty(),
        "genuine variance must pass: {problems:?}"
    );
}

#[test]
fn unstable_rejects_same_size_content_mutation() {
    let base = tiny_swf(
        1_111_111_111_111,
        6,
        "2026-01-01",
        &["", "hello", "world"],
        &[1, 2],
    );
    // One pool-string byte changed, every size identical: inside the
    // old ±1% size band, outside the measured Java variance.
    let mutated = tiny_swf(
        1_111_111_111_111,
        6,
        "2026-01-01",
        &["", "hallo", "world"],
        &[1, 2],
    );
    assert_eq!(base.len(), mutated.len());
    let spec = spec_for(&base);
    let problems = swf_stable_problems(&mutated, Some(&base), &spec);
    assert!(
        !problems.is_empty(),
        "same-size content mutation must diverge"
    );
}

#[test]
fn unstable_rejects_nondate_product_info_change() {
    let base = tiny_swf(
        1_111_111_111_111,
        6,
        "2026-01-01",
        &["", "hello", "world"],
        &[1, 2],
    );
    // ProductInfo major version is not the compile date: must diverge.
    let mutated = tiny_swf(
        1_111_111_111_111,
        7,
        "2026-01-01",
        &["", "hello", "world"],
        &[1, 2],
    );
    let spec = spec_for(&base);
    let problems = swf_stable_problems(&mutated, Some(&base), &spec);
    assert!(
        !problems.is_empty(),
        "non-date ProductInfo change must diverge: {problems:?}"
    );
}

#[test]
fn unstable_rejects_missing_blessed_and_garbage() {
    let base = tiny_swf(
        1_111_111_111_111,
        6,
        "2026-01-01",
        &["", "hello", "world"],
        &[1, 2],
    );
    let spec = spec_for(&base);
    assert!(
        !swf_stable_problems(&base, None, &spec).is_empty(),
        "no blessed bytes to compare against must diverge"
    );
    assert!(
        !swf_stable_problems(b"junk", Some(&base), &spec).is_empty(),
        "unparseable live SWF must diverge"
    );
}
