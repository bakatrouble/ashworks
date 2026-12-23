//! Stage 4 optimizer integration tests: requested-vs-effective
//! reporting, pass selection, skipped/unsupported reasons, the
//! unsupported-input fallback policy, and size/time metrics on
//! representative fixtures (quality signals, never gates beyond the
//! shrink assertion on the nop/dead-heavy fixture).

use std::time::Instant;

use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::optimizer::file::optimize_abc;
use ash_abc_core::optimizer::file::optimize_abc_with;
use ash_abc_core::reader::Writer;
use ash_abc_core::verify::verify_abc;
use ash_abc_core::{
    EffectiveMode, OptimizeConfig, OptimizeOutcome, OptimizePass, OptimizeSkip, PassSelection,
};

fn pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0, 42],
        uints: vec![0, 7],
        doubles: vec![0, 0],
        decimals: None,
        strings: vec![Vec::new(), b"void".to_vec(), b"x".to_vec()],
        namespaces: vec![(0, 0), (C_PACKAGE_NS, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 2 },
        ],
    }
}

type BodySpec = (u32, Vec<u8>, u32, u32, Vec<(u32, u32, u32, u32, u32)>);

/// Minimal ABC file (mirrors the `optimizer_ir_file` harness):
/// one void method, bodies as `(method, code, max_stack, max_regs,
/// exceptions)` with exceptions `(from, to, target, type, name)`.
fn abc_bytes(bodies: &[BodySpec]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    pool().encode(&mut w);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u8(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(u32::try_from(bodies.len()).unwrap_or(u32::MAX));
    for (m, code, ms, mr, exs) in bodies {
        w.write_u30(*m);
        w.write_u30(*ms);
        w.write_u30(*mr);
        w.write_u30(0);
        w.write_u30(0);
        w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
        w.write_bytes(code);
        w.write_u30(u32::try_from(exs.len()).unwrap_or(u32::MAX));
        for (f, t, tg, tn, n) in exs {
            w.write_u30(*f);
            w.write_u30(*t);
            w.write_u30(*tg);
            w.write_u30(*tn);
            w.write_u30(*n);
        }
        w.write_u30(0);
    }
    w.into_bytes()
}

/// nop; jump->j2; nop; j2: jump->ret; pushnull; ret: returnvoid; dead
fn transformable_file() -> Vec<u8> {
    let code = vec![
        0x02, 0x10, 1, 0, 0, 0x02, 0x10, 1, 0, 0, 0x20, 0x02, 0x47, 0x24, 1, 0x29, 0x47,
    ];
    abc_bytes(&[(0, code, 9, 9, vec![])])
}

fn plain_file() -> Vec<u8> {
    abc_bytes(&[(0, vec![0x20, 0x47], 1, 1, vec![])])
}

#[test]
fn disabled_reports_not_requested_and_passes_bytes_through() {
    let file = transformable_file();
    let (bytes, report) = OptimizeConfig::default()
        .optimize_reported(&file)
        .expect("disabled");
    assert_eq!(bytes, file);
    assert!(!report.requested);
    assert_eq!(report.outcome, OptimizeOutcome::NotRequested);
    assert_eq!(report.effective_mode(), EffectiveMode::Off);
    assert!(report.selected_passes.is_empty());
    assert!(report.executed_passes.is_empty());
    assert!(report.skipped.is_empty());
    assert!(!report.applied_transforms);
    assert_eq!(report.bodies, 0);
    assert_eq!(report.bytes_out, file.len());
}

#[test]
fn enabled_no_change_returns_original_bytes() {
    let file = plain_file();
    let cfg = OptimizeConfig::new(true);
    let (bytes, report) = cfg.optimize_reported(&file).expect("enabled");
    assert_eq!(bytes, file, "ran-but-unchanged must be byte-identical");
    assert!(report.requested);
    assert_eq!(report.outcome, OptimizeOutcome::RanUnchanged);
    assert_eq!(report.effective_mode(), EffectiveMode::On);
    assert_eq!(
        report.selected_passes,
        vec!["nop-removal", "jump-simplification", "dead-code"]
    );
    assert_eq!(report.executed_passes, report.selected_passes);
    assert!(!report.applied_transforms);
    assert_eq!(report.bodies, 1);
    assert_eq!(report.transformed_bodies, 0);
    assert!(report.applied_pass_names().is_empty());
    assert_eq!(report.size_delta(), 0);
}

#[test]
fn enabled_applies_and_reports_truthfully() {
    let file = transformable_file();
    let cfg = OptimizeConfig::new(true);
    let (bytes, report) = cfg.optimize_reported(&file).expect("enabled");
    assert_eq!(report.outcome, OptimizeOutcome::Applied);
    assert_eq!(report.effective_mode(), EffectiveMode::On);
    assert!(report.applied_transforms);
    assert_eq!(report.transformed_bodies, 1);
    assert!(report.nops_removed > 0 && report.dead_removed > 0);
    assert_eq!(report.executed_passes, report.selected_passes);
    for name in report.applied_pass_names() {
        assert!(
            report.selected_passes.contains(&name),
            "applied pass {name} was not selected"
        );
    }
    assert_eq!(report.bytes_out, bytes.len());
    assert!(report.size_delta() < 0, "fixture must shrink");
    let verified = verify_abc(&bytes).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    // The plain entry point agrees on bytes.
    assert_eq!(cfg.optimize(&file).expect("plain"), bytes);
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one selection scenario: only/nop, only/dead, and the file helper in sequence"
)]
fn pass_selection_limits_what_runs_and_reports() {
    let file = transformable_file();
    // Only nop removal: no dead/jump counts, only its name applied.
    let cfg = OptimizeConfig::only(OptimizePass::NopRemoval);
    let (bytes, report) = cfg.optimize_reported(&file).expect("nop only");
    assert_eq!(report.selected_passes, vec!["nop-removal"]);
    assert_eq!(report.executed_passes, vec!["nop-removal"]);
    assert!(report.nops_removed > 0);
    assert_eq!(report.jumps_threaded, 0);
    assert_eq!(report.jumps_removed, 0);
    assert_eq!(report.dead_removed, 0);
    assert_eq!(report.applied_pass_names(), &["nop-removal"]);
    assert_eq!(report.outcome, OptimizeOutcome::Applied);
    let verified = verify_abc(&bytes).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    // Only dead code: nops survive, so no nop count.
    let cfg = OptimizeConfig::with_passes(PassSelection::only(OptimizePass::DeadCode));
    let (_, report) = cfg.optimize_reported(&file).expect("dead only");
    assert_eq!(report.selected_passes, vec!["dead-code"]);
    assert_eq!(report.nops_removed, 0);
    assert_eq!(report.jumps_threaded + report.jumps_removed, 0);
    assert!(report.dead_removed > 0);
    // Selection is also honored by the file-level helper.
    let (via_file, stats) = optimize_abc_with(&file, PassSelection::only(OptimizePass::NopRemoval))
        .expect("file helper");
    assert!(stats.any_change());
    assert_eq!(stats.dead_removed, 0);
    assert_eq!(
        stats.ran_passes,
        PassSelection::only(OptimizePass::NopRemoval)
    );
    let verified = verify_abc(&via_file).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
}

#[test]
fn unknown_pass_name_is_a_bounded_error_never_ignored() {
    let err = OptimizePass::parse("constant-folding").expect_err("unknown must fail");
    assert_eq!(err.name, "constant-folding");
    assert!(err.to_string().contains("constant-folding"));
    assert!(err.to_string().contains("nop-removal"));
    let err = PassSelection::from_names(&["nop-removal", "bogus"]).expect_err("must fail");
    assert_eq!(err.name, "bogus");
    // Known names round-trip, duplicates collapse.
    let sel =
        PassSelection::from_names(&["dead-code", "nop-removal", "dead-code"]).expect("known names");
    assert_eq!(sel.names(), vec!["nop-removal", "dead-code"]);
    assert_eq!(
        sel,
        PassSelection::ALL.without(OptimizePass::JumpSimplification)
    );
}

#[test]
fn empty_selection_is_reported_unavailable() {
    let file = transformable_file();
    let cfg = OptimizeConfig::with_passes(PassSelection::NONE);
    let (bytes, report) = cfg.optimize_reported(&file).expect("reported");
    assert_eq!(bytes, file);
    assert!(report.requested);
    assert_eq!(report.outcome, OptimizeOutcome::Unavailable);
    assert_eq!(report.effective_mode(), EffectiveMode::Unavailable);
    assert_eq!(report.skipped, vec![OptimizeSkip::NoPassesSelected]);
    assert!(report.executed_passes.is_empty());
    assert!(!report.applied_transforms);
    // The plain entry point stays loud (stage 1-3 contract).
    assert!(cfg.optimize(&file).is_err());
}

#[test]
fn unsupported_input_falls_back_with_reason_in_reported_form() {
    // pushdecimal: the IR refuses it (stage 1-2 supported surface).
    let file = abc_bytes(&[(0, vec![0x33, 1, 0x29, 0x47], 1, 1, vec![])]);
    let cfg = OptimizeConfig::new(true);
    let (bytes, report) = cfg.optimize_reported(&file).expect("reported fallback");
    assert_eq!(bytes, file, "fallback emits the unoptimized input");
    assert_eq!(report.outcome, OptimizeOutcome::Unavailable);
    assert_eq!(report.effective_mode(), EffectiveMode::Unavailable);
    assert!(!report.applied_transforms);
    assert!(report.executed_passes.is_empty());
    assert!(
        report
            .skipped
            .iter()
            .any(|s| matches!(s, OptimizeSkip::UnsupportedInput { .. })),
        "skipped: {:?}",
        report.skipped
    );
    // Garbage is the same reported fallback, never success/panic.
    let (bytes, report) = cfg.optimize_reported(&[1, 2, 3]).expect("garbage fallback");
    assert_eq!(bytes, vec![1, 2, 3]);
    assert_eq!(report.outcome, OptimizeOutcome::Unavailable);
    // The plain entry point stays loud for both.
    assert!(cfg.optimize(&file).is_err());
    assert!(cfg.optimize(&[1, 2, 3]).is_err());
    // `round_trip_abc`/`optimize_abc` file helpers stay loud too.
    assert!(optimize_abc(&file).is_err());
}

#[test]
fn pass_skip_reason_is_reported_for_exception_only_nop_range() {
    // try{nop} pushbyte; pop; jump END; handler{newcatch; pop; END: ret}
    // Removing the lone nop would empty the exception range: the
    // nop pass must skip with a reason, the file still ran.
    let code = vec![0x02, 0x24, 1, 0x29, 0x10, 3, 0, 0, 0x5a, 0, 0x29, 0x47];
    let file = abc_bytes(&[(0, code, 9, 9, vec![(0, 1, 8, 2, 0)])]);
    let cfg = OptimizeConfig::new(true);
    let (bytes, report) = cfg.optimize_reported(&file).expect("reported");
    assert_eq!(report.outcome, OptimizeOutcome::RanUnchanged, "{report:?}");
    assert_eq!(bytes, file);
    assert_eq!(report.skipped_bodies, 1);
    assert!(
        report.skipped.iter().any(|s| matches!(
            s,
            OptimizeSkip::PassSkipped {
                pass: "nop-removal",
                ..
            }
        )),
        "skipped: {:?}",
        report.skipped
    );
    // A selection without nop-removal reports no nop skip.
    let cfg = OptimizeConfig::only(OptimizePass::DeadCode);
    let (_, report) = cfg.optimize_reported(&file).expect("reported");
    assert!(
        !report.skipped.iter().any(|s| matches!(
            s,
            OptimizeSkip::PassSkipped {
                pass: "nop-removal",
                ..
            }
        )),
        "skipped: {:?}",
        report.skipped
    );
}

#[test]
fn from_mxmlc_flag_still_forces_effective_off() {
    // Historic wiring (resolved flag defaults on in flex-config):
    // must never enable passes by itself.
    let (cfg, requested) = OptimizeConfig::from_mxmlc_flag(true);
    assert!(requested);
    assert!(!cfg.enabled);
    assert_eq!(cfg.passes, PassSelection::ALL);
    let file = transformable_file();
    let (bytes, report) = cfg.optimize_reported(&file).expect("off");
    assert_eq!(bytes, file);
    assert_eq!(report.outcome, OptimizeOutcome::NotRequested);
}

#[test]
fn selected_unchanged_output_is_idempotent() {
    let file = transformable_file();
    let cfg = OptimizeConfig::only(OptimizePass::NopRemoval);
    let (once, _) = cfg.optimize_reported(&file).expect("once");
    let (twice, report2) = cfg.optimize_reported(&once).expect("twice");
    assert_eq!(twice, once);
    assert_eq!(report2.outcome, OptimizeOutcome::RanUnchanged);
    assert_eq!(report2.nops_removed, 0);
}

/// Metrics (recorded in; this
/// test only asserts the shrink on the nop/dead-heavy fixture and
/// prints the numbers for the doc on `--nocapture` runs).
#[test]
fn metrics_sizes_and_time_on_representative_fixtures() {
    // Nop/dead-heavy hand fixture: 300 nops + dead tail.
    let mut code = vec![0x02; 300];
    code.extend_from_slice(&[0x47, 0x24, 1, 0x29, 0x47]);
    let heavy = abc_bytes(&[(0, code, 9, 9, vec![])]);
    // Real emitter program (try/loop/switch).
    let src = "package { public class C { \
               public function C() {} \
               public function f(n:int):int { \
                 var s:int = 0; \
                 try { for (var i:int = 0; i < n; i++) { s += i; } } \
                 catch (e:Error) { s = -1; } \
                 switch (n) { case 1: s += 10; break; default: s += 20; } \
                 return s; } } }";
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let (emitted, _) = ash_abc_emit::emit_program(&prog).expect("fixture must emit");
    let cfg = OptimizeConfig::new(true);
    for (label, input) in [("nop-heavy", &heavy), ("emitter-try-loop-switch", &emitted)] {
        let started = Instant::now();
        let (out, report) = cfg.optimize_reported(input).expect("optimize");
        let elapsed = started.elapsed();
        eprintln!(
            "METRIC {label}: in={} out={} delta={} ms={:.3} outcome={:?} \
             nops={} threaded={} jumps_removed={} dead={}",
            report.bytes_in,
            report.bytes_out,
            report.size_delta(),
            elapsed.as_secs_f64() * 1000.0,
            report.outcome,
            report.nops_removed,
            report.jumps_threaded,
            report.jumps_removed,
            report.dead_removed,
        );
        assert_eq!(out.len(), report.bytes_out);
        assert_eq!(report.bytes_in, input.len());
        let verified = verify_abc(&out).expect("decodes");
        assert!(verified.is_ok(), "failures: {:?}", verified.failures);
        if label == "nop-heavy" {
            assert!(report.size_delta() < 0, "nop-heavy fixture must shrink");
            assert!(report.nops_removed >= 300);
        }
    }
}
