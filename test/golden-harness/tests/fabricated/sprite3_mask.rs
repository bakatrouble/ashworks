//! `SPRITE-PO3-ENCODING` synthetic tests: PlaceObject3 absent-scale
//! (≡ identity) and blend byte 0≡1 excuse live DefineSprite sizes
//! whose Java-form re-encode lands on the blessed length; anything
//! outside the class (other blend modes, non-identity scale with a
//! mismatched stored length, inconsistent sizes) still diverges.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::similar_names,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::PathBuf;

use golden_harness::sprite3_cmp::live_define_sprite3_java_len;

use super::areas::CaseInput;
use super::link::SizeMode;
use super::runner::compare_tag_list;
use super::tags::{TagSeq, TagTable, parse_tags};

fn sbits_needed(v: i64) -> u32 {
    let mut n = 1u32;
    while v < -(1i64 << (n - 1)) || v >= (1i64 << (n - 1)) {
        n += 1;
    }
    n
}

/// Stock-writer signed width: exact bits, 0 for zero.
fn stock_sbits(v: i64) -> u32 {
    if v == 0 { 0 } else { sbits_needed(v) }
}

#[derive(Default)]
struct BitW {
    bytes: Vec<u8>,
    cur: u32,
    used: u32,
}

impl BitW {
    fn push(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            self.cur = (self.cur << 1) | ((v >> i) & 1);
            self.used += 1;
            if self.used == 8 {
                self.bytes.push(self.cur as u8);
                self.cur = 0;
                self.used = 0;
            }
        }
    }
    fn spush(&mut self, v: i64, n: u32) {
        let masked = (v as u32) & if n >= 32 { u32::MAX } else { (1u32 << n) - 1 };
        self.push(masked, n);
    }
    fn done(mut self) -> Vec<u8> {
        if self.used > 0 {
            self.cur <<= 8 - self.used;
            self.bytes.push(self.cur as u8);
        }
        self.bytes
    }
}

/// One PlaceObject3 body (flags 0x206: character+matrix+blend,
/// depth 1, character 7) at stock widths.
fn po3_body(
    scale: Option<(i64, i64)>,
    skew: Option<(i64, i64)>,
    tx: i64,
    ty: i64,
    blend: u8,
) -> Vec<u8> {
    let mut body = 0x0206u16.to_le_bytes().to_vec();
    body.extend(1u16.to_le_bytes());
    body.extend(7u16.to_le_bytes());
    let mut bits = BitW::default();
    match scale {
        Some((sx, sy)) => {
            let nb = sbits_needed(sx.abs().max(sy.abs()));
            bits.push(1, 1);
            bits.push(nb, 5);
            bits.spush(sx, nb);
            bits.spush(sy, nb);
        }
        None => bits.push(0, 1),
    }
    match skew {
        Some((b, c)) => {
            let nb = sbits_needed(b.abs().max(c.abs()));
            bits.push(1, 1);
            bits.push(nb, 5);
            bits.spush(b, nb);
            bits.spush(c, nb);
        }
        None => bits.push(0, 1),
    }
    let nt = if tx == 0 && ty == 0 {
        0
    } else {
        stock_sbits(tx.abs().max(ty.abs()))
    };
    bits.push(nt, 5);
    bits.spush(tx, nt);
    bits.spush(ty, nt);
    body.extend(bits.done());
    body.push(blend);
    body
}

/// DefineSprite payload (id 2, frames 0) of short-header PlaceObject3
/// bodies plus End.
fn sprite_payload(bodies: &[Vec<u8>]) -> Vec<u8> {
    let mut out = 2u16.to_le_bytes().to_vec();
    out.extend(0u16.to_le_bytes());
    for body in bodies {
        assert!(body.len() < 63);
        out.extend(((70u16 << 6) | body.len() as u16).to_le_bytes());
        out.extend(body);
    }
    out.extend(0u16.to_le_bytes());
    out
}

fn fws(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body = vec![0x00u8, 0x00, 0x0c, 0x00, 0x00];
    for &(code, payload) in tags {
        let hdr = (code << 6) | 0x3f;
        body.extend_from_slice(&hdr.to_le_bytes());
        body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        body.extend_from_slice(payload);
    }
    body.extend_from_slice(&0u16.to_le_bytes());
    let mut swf = b"FWS".to_vec();
    swf.push(9);
    swf.extend_from_slice(&(body.len() as u32 + 8).to_le_bytes());
    swf.extend_from_slice(&body);
    swf
}

fn live(swf: &[u8]) -> Vec<(String, u64)> {
    match parse_tags(swf, TagTable::Mxml) {
        TagSeq::Tags(tags) => tags,
        TagSeq::Kind(kind) => panic!("expected tags, got kind {kind}"),
    }
}

fn case(tags: Vec<(String, Option<u64>)>) -> CaseInput {
    CaseInput {
        area: "mxml",
        id: "synthetic-sprite3-mask".to_string(),
        dir: PathBuf::new(),
        cmd: Vec::new(),
        exit: 0,
        stdout_exp: String::new(),
        stderr_exp: String::new(),
        link_sha: None,
        dump_sha: None,
        tags,
        swf_abc_sha256: None,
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

#[test]
fn po3_absent_scale_java_lengths() {
    // Measured framework shapes: tx=( -150,-160) absent scale is a
    // 19-byte sprite whose Java form (explicit identity) is 24;
    // zero translate: 16 -> 22.
    let absent = sprite_payload(&[po3_body(None, None, -150, -160, 0)]);
    assert_eq!(absent.len(), 19);
    assert_eq!(live_define_sprite3_java_len(&absent), Some(24));
    let absent_zero = sprite_payload(&[po3_body(None, None, 0, 0, 0)]);
    assert_eq!(absent_zero.len(), 16);
    assert_eq!(live_define_sprite3_java_len(&absent_zero), Some(22));
    // Blend spelling does not change the Java length.
    let absent_blend1 = sprite_payload(&[po3_body(None, None, -150, -160, 1)]);
    assert_eq!(live_define_sprite3_java_len(&absent_blend1), Some(24));
    // Explicit identity at stock widths already has the Java length.
    let explicit = sprite_payload(&[po3_body(Some((65536, 65536)), None, -150, -160, 0)]);
    assert_eq!(explicit.len(), 24);
    assert_eq!(live_define_sprite3_java_len(&explicit), Some(24));
}

#[test]
fn po3_out_of_class_rejected() {
    // Blend byte 2 (Layer) is not a Normal spelling.
    let layer = sprite_payload(&[po3_body(None, None, -150, -160, 2)]);
    assert_eq!(live_define_sprite3_java_len(&layer), None);
    // Non-identity scale 32768: Java widths (17 bits) give a 23-byte
    // sprite, distinct from the identity form (24).
    let half = sprite_payload(&[po3_body(Some((32768, 32768)), None, -150, -160, 0)]);
    assert_eq!(live_define_sprite3_java_len(&half), Some(23));
    // Absent scale with rotate/skew: Java re-encode carries the skew
    // at minBits widths (1000 -> 11 bits): matrix 77 bits -> 10 bytes,
    // sprite 4 + 2 + (2+2+2+10+1) + 2 = 25.
    let skewed = sprite_payload(&[po3_body(None, Some((1000, -1000)), 0, 0, 0)]);
    assert_eq!(live_define_sprite3_java_len(&skewed), Some(25));
}

#[test]
fn po3_absent_scale_size_excused() {
    let sprite = sprite_payload(&[po3_body(None, None, -150, -160, 0)]);
    let swf = fws(&[(39, &sprite)]);
    let c = case(vec![tag("DefineSprite", 24), tag("End", 0)]);
    assert!(
        compare_tag_list(&c, &live(&swf), false, Some(&swf)).is_none(),
        "absent-scale sprite at Java length must be excused"
    );
}

#[test]
fn po3_multiset_pairing_excused() {
    // Sorted pairing misaligns when sizes shift: blessed sprites
    // [23, 24] pair positionally against live [19, 23], but the
    // multisets agree (19->24 absent-scale, 23->23 explicit).
    let absent = sprite_payload(&[po3_body(None, None, -150, -160, 0)]);
    let explicit = sprite_payload(&[po3_body(Some((56174, 56174)), None, -129, -138, 0)]);
    assert_eq!(explicit.len(), 23);
    assert_eq!(live_define_sprite3_java_len(&explicit), Some(23));
    let swf = fws(&[(39, &absent), (39, &explicit)]);
    let c = case(vec![
        tag("DefineSprite", 23),
        tag("DefineSprite", 24),
        tag("End", 0),
    ]);
    assert!(
        compare_tag_list(&c, &live(&swf), false, Some(&swf)).is_none(),
        "multiset-equal sprite sizes must be excused"
    );
}

#[test]
fn po3_other_blend_still_diverges() {
    let sprite = sprite_payload(&[po3_body(None, None, -150, -160, 2)]);
    let swf = fws(&[(39, &sprite)]);
    let c = case(vec![tag("DefineSprite", 24), tag("End", 0)]);
    let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
    assert_eq!(out.kind.as_deref(), Some("size"));
}

#[test]
fn po3_nonidentity_scale_wrong_size_still_diverges() {
    // Live scale is 0.5 (Java length 23); blessed stores the identity
    // length (24) — a different matrix, not a spelling difference.
    let sprite = sprite_payload(&[po3_body(Some((32768, 32768)), None, -150, -160, 0)]);
    let swf = fws(&[(39, &sprite)]);
    let c = case(vec![tag("DefineSprite", 24), tag("End", 0)]);
    let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
    assert_eq!(out.kind.as_deref(), Some("size"));
    // Inconsistent stored length (neither live nor Java form) diverges.
    let absent = sprite_payload(&[po3_body(None, None, -150, -160, 0)]);
    let swf2 = fws(&[(39, &absent)]);
    let c2 = case(vec![tag("DefineSprite", 20), tag("End", 0)]);
    let out2 = compare_tag_list(&c2, &live(&swf2), false, Some(&swf2)).expect("must diverge");
    assert_eq!(out2.kind.as_deref(), Some("size"));
}
