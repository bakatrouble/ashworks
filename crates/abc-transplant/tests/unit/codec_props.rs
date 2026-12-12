// SPDX-License-Identifier: LGPL-3.0-or-later
//! Codec property tests: round-trip, branch stability, identity remap.
//!
//! Streams are built from the opcode table with canonical LEB128 operands,
//! so decode/encode must be byte-identical. Branch offsets stay arbitrary;
//! target comparison by exact instruction index treats garbage as `None`
//! on both sides.

use abc_transplant::cast;
use abc_transplant::codec::{
    CodeModel, apply_delta, decode, encode_model, insn_width, remap_ops, width_of_u30,
};
use abc_transplant::doabc::{TAG_DO_ABC2, parse_abc, split_doabc2};
use abc_transplant::opcodes::{Width, operands_for};
use flex_swf::raw::RawSwf;
use proptest::prelude::*;
use swf::avm2::types::Exception;

/// Canonical U30 emission (shortest LEB128).
fn enc_u30(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let mut b = cast::trunc_u8(v & 0x7f);
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

/// S24 emission: low 24 bits, little-endian.
fn enc_s24(out: &mut Vec<u8>, v: i32) {
    let u = cast::bits_u32(v) & 0xff_ff_ff;
    out.push(cast::trunc_u8(u & 0xff));
    out.push(cast::trunc_u8((u >> 8) & 0xff));
    out.push(cast::trunc_u8((u >> 16) & 0xff));
}

fn pick_u30(pool: &[u32], idx: &mut usize) -> u32 {
    let v = if *idx < pool.len() { pool[*idx] } else { 0 };
    *idx += 1;
    v & 0x3fff_ffff
}

fn pick_s24(pool: &[i32], idx: &mut usize) -> i32 {
    let v = if *idx < pool.len() { pool[*idx] } else { 0 };
    *idx += 1;
    v
}

fn pick_raw(pool: &[u8], idx: &mut usize) -> u8 {
    let v = if *idx < pool.len() { pool[*idx] } else { 0 };
    *idx += 1;
    v
}

/// Build a complete stream: every operand present, canonical encodings.
fn build_stream(minor: u16, ops: &[u8], u30s: &[u32], s24s: &[i32], raw: &[u8]) -> Vec<u8> {
    struct Cursor {
        u30: usize,
        s24: usize,
        bytes: usize,
    }
    let mut at = Cursor {
        u30: 0,
        s24: 0,
        bytes: 0,
    };
    let mut out = Vec::new();
    for &op in ops {
        out.push(op);
        for d in operands_for(minor, op) {
            match d.width {
                Width::U8 | Width::S8 => out.push(pick_raw(raw, &mut at.bytes)),
                Width::U30 | Width::S16 => enc_u30(&mut out, pick_u30(u30s, &mut at.u30)),
                Width::S24 => enc_s24(&mut out, pick_s24(s24s, &mut at.s24)),
                Width::Cases => {
                    let count = pick_u30(u30s, &mut at.u30) % 5;
                    enc_u30(&mut out, count);
                    for _ in 0..=count {
                        enc_s24(&mut out, pick_s24(s24s, &mut at.s24));
                    }
                }
            }
        }
    }
    out
}

/// Opcode list plus operand pools; minor covers the 0x7a version twin.
fn arb_stream_parts() -> impl Strategy<Value = (u16, Vec<u8>, Vec<u32>, Vec<i32>, Vec<u8>)> {
    (
        prop_oneof![Just(16_u16), Just(17_u16)],
        proptest::collection::vec(any::<u8>(), 0..24),
        proptest::collection::vec(0..0x4000_0000_u32, 0..64),
        proptest::collection::vec(-0x80_00_00_i32..0x80_00_00_i32, 0..64),
        proptest::collection::vec(any::<u8>(), 0..64),
    )
}

fn is_branch(op: u8) -> bool {
    (0x0c..=0x1a).contains(&op)
}

fn branch_target(addr: i64, width: usize, off: u32) -> i64 {
    addr + cast::to_i64(width) + i64::from(cast::wrap_i32(off))
}

fn switch_target(addr: i64, off: u32) -> i64 {
    addr + i64::from(cast::wrap_i32(off))
}

fn index_of(addrs: &[i64], target: i64) -> Option<usize> {
    addrs.iter().position(|&a| a == target)
}

/// Every branch/switch target as an instruction index (`None` = garbage).
fn target_indices(model: &CodeModel) -> Vec<Option<usize>> {
    let addrs: Vec<i64> = model.insns.iter().map(|i| i.addr).collect();
    let mut out = Vec::new();
    for ins in &model.insns {
        if is_branch(ins.op) {
            let w = insn_width(ins);
            out.push(index_of(
                &addrs,
                branch_target(ins.addr, w, ins.ops[0].value),
            ));
        } else if ins.op == 0x1b {
            out.push(index_of(&addrs, switch_target(ins.addr, ins.ops[0].value)));
            for k in 2..ins.ops.len() {
                out.push(index_of(&addrs, switch_target(ins.addr, ins.ops[k].value)));
            }
        }
    }
    out
}

/// Growable operands: variable-width U30s outside switches (switch counts
/// would change arity, branch offsets are fixed-width S24).
fn grow_candidates(model: &CodeModel) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (i, ins) in model.insns.iter().enumerate() {
        if ins.op == 0x1b {
            continue;
        }
        for (k, o) in ins.ops.iter().enumerate() {
            if matches!(o.width, Width::U30 | Width::S16) {
                out.push((i, k));
            }
        }
    }
    out
}

/// Minimal value needing one more byte than `v` (`None` at max width).
fn grown_value(v: u32) -> Option<u32> {
    match width_of_u30(v) {
        1 => Some(0x80),
        2 => Some(0x40_00),
        3 => Some(0x20_00_00),
        4 => Some(0x10_00_00_00),
        _ => None,
    }
}

fn arb_exception() -> impl Strategy<Value = Exception> {
    (
        any::<u32>(),
        any::<u32>(),
        any::<u32>(),
        any::<u32>(),
        any::<u32>(),
    )
        .prop_map(|(from, to, target, var, ty)| Exception {
            from_offset: from,
            to_offset: to,
            target_offset: target,
            variable_name: swf::avm2::types::Index::new(var),
            type_name: swf::avm2::types::Index::new(ty),
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn roundtrip_is_byte_identical(
        (minor, ops, u30s, s24s, raw) in arb_stream_parts(),
    ) {
        let bytes = build_stream(minor, &ops, &u30s, &s24s, &raw);
        let model = decode(&bytes, minor);
        prop_assert!(model.tail.is_empty());
        prop_assert_eq!(encode_model(&model), bytes);
    }

    #[test]
    fn branch_targets_survive_growth(
        ((minor, ops, u30s, s24s, raw), seed) in (arb_stream_parts(), any::<usize>()),
    ) {
        let bytes = build_stream(minor, &ops, &u30s, &s24s, &raw);
        let mut model = decode(&bytes, minor);
        prop_assume!(!model.insns.is_empty());
        let before = target_indices(&model);
        let cands = grow_candidates(&model);
        prop_assume!(!cands.is_empty());
        let (i, k) = cands[seed % cands.len()];
        let old = model.insns[i].ops[k].value;
        prop_assume!(grown_value(old).is_some());
        let new = grown_value(old).unwrap_or(old);
        let old_w = insn_width(&model.insns[i]);
        model.insns[i].ops[k].value = new;
        let new_w = insn_width(&model.insns[i]);
        prop_assume!(new_w > old_w);
        let delta = cast::to_i64(new_w) - cast::to_i64(old_w);
        let at = model.insns[i].addr;
        apply_delta(&mut model, &mut [], at, delta);
        prop_assert_eq!(target_indices(&model), before);
    }

    #[test]
    fn identity_remap_changes_nothing(
        ((minor, ops, u30s, s24s, raw), exc) in
            (arb_stream_parts(), proptest::collection::vec(arb_exception(), 0..8)),
    ) {
        let bytes = build_stream(minor, &ops, &u30s, &s24s, &raw);
        let mut model = decode(&bytes, minor);
        let before_code = encode_model(&model);
        let before_exc = exc.clone();
        let mut exc_mut = exc;
        let dirty = remap_ops(&mut model, &mut exc_mut, |_, _, v| Some(v));
        prop_assert!(!dirty);
        prop_assert_eq!(encode_model(&model), before_code);
        prop_assert_eq!(exc_mut, before_exc);
    }
}

/// Every frame2 method body of the blessed `spark-hello-world` SWF
/// decodes and re-encodes byte-identically. Cross-checked against
/// `swf-inspect`'s summary (body count + per-body code ranges) and
/// `flex-swf`'s round-trip harness (the file parses and re-encodes).
#[test]
fn blessed_frame2_method_bodies_roundtrip_byte_identical() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/blessed/cases/spark-hello-world/output.swf"
    );
    let data = std::fs::read(path).unwrap();

    // flex-swf harness: decompress -> parse -> re-encode must succeed.
    let mem = flex_swf::roundtrip::roundtrip_bytes(
        &data,
        &flex_swf::roundtrip::RoundTripOptions::default(),
    )
    .unwrap();
    assert!(mem.num_tags > 0, "blessed SWF has no tags");

    // swf-inspect summary: frame2 unit must walk cleanly.
    let inspected = swf_inspect::parse_bytes(&data).unwrap();
    let frame2_summary = inspected
        .abc_units()
        .into_iter()
        .find(|(_, r)| r.name.as_deref() == Some("frame2"))
        .expect("no DoABC2 tag named frame2 in swf-inspect summary")
        .1
        .summary
        .clone();
    assert!(
        frame2_summary.error.is_none(),
        "swf-inspect frame2 summary error: {:?}",
        frame2_summary.error
    );

    let sw = RawSwf::parse(&data).unwrap();
    let mut found = false;
    for loc in &sw.tags {
        if loc.code != TAG_DO_ABC2 {
            continue;
        }
        let payload = &sw.data[loc.payload_range.clone()];
        let (_, name, rel) = split_doabc2(payload).unwrap();
        if name != b"frame2" {
            continue;
        }
        found = true;
        let abc = parse_abc(&payload[rel]).unwrap();
        assert_ne!(abc.method_bodies.len(), 0);
        assert_eq!(
            abc.method_bodies.len(),
            frame2_summary.body_count,
            "raw container vs swf-inspect body count for frame2"
        );
        assert_eq!(
            abc.method_bodies.len(),
            frame2_summary.bodies.len(),
            "raw container vs swf-inspect walked bodies for frame2"
        );
        for body in &abc.method_bodies {
            let model = decode(&body.code, abc.minor_version);
            assert_eq!(
                encode_model(&model),
                body.code,
                "method {} round trip",
                body.method.as_u30()
            );
        }
    }
    assert!(found, "no DoABC2 tag named frame2");
}
