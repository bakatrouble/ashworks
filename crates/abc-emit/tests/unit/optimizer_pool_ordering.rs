//! Pool-cleanup ordering and hazard tests (see `optimizer_pool`).

use ash_abc_core::model::{Abc, MultinameIdx};
use ash_abc_core::optimizer::file::{decode_abc_ir, optimize_abc_with, optimize_abc_with_roots};
use ash_abc_core::optimizer::pool::PoolDecision;
use ash_abc_core::optimizer::pool_live::analyze;
use ash_abc_core::structured::{decode_abc, encode_abc};
use ash_abc_core::{OptimizeConfig, OptimizePass, PassSelection};

use crate::optimizer_pool::{assert_verifies, cleanup, emit, fixture, pool_lens};
use crate::optimizer_pool_resolved::resolved;

#[test]
fn dead_code_then_pool_cleanup_and_treeshake_then_pool_cleanup() {
    let src = "package {\n\
public class C {\n\
public function C() {}\n\
private function h():void { trace(\"alive\"); return; trace(\"dead-only\"); }\n\
public function go():void { h(); }\n\
}\n\
}\n";
    let input = emit(src);
    let dead_sel = PassSelection::only(OptimizePass::DeadCode);
    let (dead_out, dead_stats) = optimize_abc_with(&input, dead_sel).expect("dead");
    assert!(dead_stats.dead_removed > 0, "{dead_stats:?}");
    let both_sel = dead_sel.with(OptimizePass::PoolCleanup);
    let (both_out, both_stats) = optimize_abc_with(&input, both_sel).expect("both");
    assert!(
        both_stats.dead_removed > 0 && both_stats.pool_entries_removed > 0,
        "{both_stats:?}"
    );
    assert_verifies(&both_out);
    assert_eq!(resolved(&both_out), resolved(&dead_out));
    let abc = decode_abc(&both_out).expect("structured");
    assert!(
        !abc.pool.strings.iter().any(|x| x == b"dead-only"),
        "dead-code orphan string must be pool-cleaned when pool runs after dead-code"
    );
    // Tree shaking first, then pool cleanup of its orphans.
    let shake_src = "package pkg {\n\
public class Used { public function Used() {} public function hello():String { return \"hi\"; } }\n\
public class Unused { public function Unused() {} public function poke():void {} }\n\
}\n";
    let shake_input = emit(shake_src);
    let roots = vec!["pkg.Used".to_string()];
    let (shake_out, shake_stats) = optimize_abc_with_roots(
        &shake_input,
        PassSelection::only(OptimizePass::TreeShaking),
        Some(&roots),
    )
    .expect("shake");
    assert_eq!(shake_stats.classes_removed, 1);
    let sel = PassSelection::only(OptimizePass::TreeShaking).with(OptimizePass::PoolCleanup);
    let (both, both_stats) =
        optimize_abc_with_roots(&shake_input, sel, Some(&roots)).expect("both");
    assert_eq!(both_stats.classes_removed, 1);
    assert!(both_stats.pool_entries_removed > 0, "{both_stats:?}");
    assert_verifies(&both);
    assert_eq!(resolved(&both), resolved(&shake_out));
    eprintln!(
        "METRIC pool after treeshake: in={} shake={} both={} pool_removed={}",
        shake_input.len(),
        shake_out.len(),
        both.len(),
        both_stats.pool_entries_removed
    );
}

#[test]
fn hazard_deldescendants_skips_whole_file() {
    // 0x5b: verifier table says bare, `crate::operands` says
    // multiname operand — the tables disagree, so the operand shape
    // is unprovable and the pass must skip the whole file.
    let mut abc = fixture();
    abc.bodies[0].code = vec![0x20, 0x20, 0x5b, 0x29, 0x47];
    abc.bodies[0].exceptions.clear();
    let input = encode_abc(&abc).expect("encode");
    assert_verifies(&input);
    let (out, stats) = cleanup(&input);
    assert_eq!(stats.pool_entries_removed, 0, "{stats:?}");
    assert!(!stats.ran_passes.contains(OptimizePass::PoolCleanup));
    assert!(
        stats
            .skips
            .iter()
            .any(|x| x.to_string().contains("pool-cleanup")),
        "skips: {:?}",
        stats.skips
    );
    assert_eq!(
        pool_lens(&out),
        pool_lens(&input),
        "no entry may be dropped"
    );
    assert_verifies(&out);
    let cfg = OptimizeConfig::only(OptimizePass::PoolCleanup);
    let (bytes, report) = cfg.optimize_reported(&input).expect("reported");
    assert_eq!(bytes, input);
    assert_eq!(report.outcome, ash_abc_core::OptimizeOutcome::RanUnchanged);
    assert!(report.executed_passes.is_empty());
    assert!(report.applied_pass_names().is_empty());
}

#[test]
fn hazard_direct_analyze_mutations_skip() {
    let src = "package {\npublic class C {\n\
public function C() { trace(\"x\"); }\n\
}\n}\n";
    let bytes = emit(src);
    let skip_reason = |abc: &Abc, irs: &[ash_abc_core::optimizer::IrMethod]| match analyze(abc, irs)
    {
        PoolDecision::Skip(r) => r,
        PoolDecision::Plan(p) => panic!("expected skip, got plan removed={}", p.entries_removed),
    };
    // Unknown opcode (callinterface is absent from the verifier table).
    let (abc, mut irs) = decode_abc_ir(&bytes).expect("decode");
    irs[0].instrs[0].op = 0x4d;
    irs[0].instrs[0].operands = vec![0];
    assert!(
        skip_reason(&abc, &irs).contains("verifier table"),
        "unknown opcode"
    );
    // pushdecimal: known to the verifier table but refused by the IR.
    let (abc, mut irs) = decode_abc_ir(&bytes).expect("decode");
    irs[0].instrs[0].op = 0x33;
    irs[0].instrs[0].operands = vec![1];
    assert!(
        skip_reason(&abc, &irs).contains("pushdecimal"),
        "decimal opcode"
    );
    // Out-of-bounds body operand.
    let (abc, mut irs) = decode_abc_ir(&bytes).expect("decode");
    let bi = irs
        .iter()
        .position(|ir| ir.instrs.iter().any(|i| i.op == 0x2c))
        .expect("body");
    let ii = irs[bi]
        .instrs
        .iter()
        .position(|i| i.op == 0x2c)
        .expect("pushstring present");
    irs[bi].instrs[ii].operands[0] = 999;
    assert!(
        skip_reason(&abc, &irs).contains("out of bounds"),
        "operand bounds"
    );
    // Out-of-bounds structured site.
    let (mut abc, irs) = decode_abc_ir(&bytes).expect("decode");
    abc.methods[0].params.push(MultinameIdx(999));
    assert!(
        skip_reason(&abc, &irs).contains("out of bounds"),
        "structured bounds"
    );
    // Body-table mismatch (structured vs IR exception fields).
    let (mut abc, irs) = {
        let (a, i) = decode_abc_ir(&encode_abc(&fixture()).expect("encode")).expect("decode");
        (a, i)
    };
    abc.bodies[0].exceptions[0].type_name = MultinameIdx(3);
    assert!(skip_reason(&abc, &irs).contains("body table"), "mismatch");
    // Unsupported default-value kind (nonzero value, bogus kind).
    let (mut abc, irs) = {
        let (a, i) = decode_abc_ir(&encode_abc(&fixture()).expect("encode")).expect("decode");
        (a, i)
    };
    abc.methods[0].optional[0].kind = 0x63;
    assert!(
        skip_reason(&abc, &irs).contains("default-value kind"),
        "default kind"
    );
}
