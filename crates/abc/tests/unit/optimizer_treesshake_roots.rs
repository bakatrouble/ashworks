//! Stage 5b tree-shaking root-supply tests: reported API
//! (`TreeShakeRoots` states) and the PostLink-merged dance
//! shape. See `docs/workflow/optimizer-stage5b.md`; the
//! reachability/hazard core tests live in
//! `optimizer_treesshake.rs`.

use abc::optimizer::file::optimize_abc_with_roots;
use abc::structured::decode_abc;
use abc::verify::verify_abc;
use abc::{OptimizePass, PassSelection};

fn emit(src: &str) -> Vec<u8> {
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let mut em = abc::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

fn class_locals(bytes: &[u8]) -> Vec<String> {
    let abc = decode_abc(bytes).expect("structured");
    abc.instances
        .iter()
        .map(|i| {
            let mn = &abc.pool.multinames[i.name as usize];
            let name_idx = match mn {
                abc::constant_pool::Multiname::QName { name, .. }
                | abc::constant_pool::Multiname::QNameA { name, .. }
                | abc::constant_pool::Multiname::Multiname { name, .. }
                | abc::constant_pool::Multiname::MultinameA { name, .. } => *name,
                other => panic!("unexpected class multiname {other:?}"),
            };
            String::from_utf8_lossy(&abc.pool.strings[name_idx as usize]).into_owned()
        })
        .collect()
}

fn assert_verifies(bytes: &[u8]) {
    let report = verify_abc(bytes).expect("decodes");
    assert!(report.is_ok(), "failures: {:?}", report.failures);
}

const USED_UNUSED: &str = "package pkg {\n\
public class Used {\n\
public function Used() {}\n\
public function hello():String { return \"hi\"; }\n\
}\n\
public class Unused {\n\
public function Unused() {}\n\
public function poke():void {}\n\
}\n\
}\n";

/// Stage 5b: the reported config API carries a root-set supply
/// and the report mirrors what was actually used.
#[test]
fn reported_with_closed_roots_removes_and_records_source() {
    let input = emit(USED_UNUSED);
    let cfg = abc::OptimizeConfig::only(OptimizePass::TreeShaking);
    let roots = abc::TreeShakeRoots::Closed(vec!["pkg.Used".to_string()]);
    let (out, report) = cfg
        .optimize_reported_with_roots(&input, &roots)
        .expect("reported");
    assert_eq!(report.outcome, abc::OptimizeOutcome::Applied);
    assert_eq!(report.classes_removed, 1);
    assert_eq!(report.tree_shaking_roots, roots);
    assert_eq!(report.applied_pass_names(), &["tree-shaking"]);
    assert_verifies(&out);
    assert_eq!(class_locals(&out), vec!["Used".to_string()]);
    // Loud form agrees.
    let loud = cfg.optimize_with_roots(&input, &roots).expect("loud");
    assert_eq!(loud, out);
}

#[test]
fn reported_not_closed_records_reason_and_keeps_bytes() {
    let input = emit(USED_UNUSED);
    let cfg = abc::OptimizeConfig::only(OptimizePass::TreeShaking);
    let roots = abc::TreeShakeRoots::NotClosed(abc::optimizer::reach::SKIP_NOT_CLOSED_LOADER);
    let (out, report) = cfg
        .optimize_reported_with_roots(&input, &roots)
        .expect("reported");
    assert_eq!(out, input);
    assert_eq!(report.classes_removed, 0);
    assert_eq!(report.tree_shaking_roots, roots);
    assert!(
        report
            .skipped
            .iter()
            .any(|s| s.to_string().contains("loader frame")),
        "skips: {:?}",
        report.skipped
    );
    assert_eq!(report.outcome, abc::OptimizeOutcome::RanUnchanged);
}

#[test]
fn reported_unknown_roots_keep_stage5_skip() {
    let input = emit(USED_UNUSED);
    let cfg = abc::OptimizeConfig::only(OptimizePass::TreeShaking);
    let (out, report) = cfg.optimize_reported(&input).expect("reported");
    assert_eq!(out, input);
    assert_eq!(report.tree_shaking_roots, abc::TreeShakeRoots::Unknown);
    assert!(
        report
            .skipped
            .iter()
            .any(|s| s.to_string().contains("closed-world roots")),
        "skips: {:?}",
        report.skipped
    );
    // Tree shaking not selected: report says NotSelected even
    // when roots are supplied, and nothing is removed.
    let cfg = abc::OptimizeConfig::only(OptimizePass::NopRemoval);
    let roots = abc::TreeShakeRoots::Closed(vec!["pkg.Used".to_string()]);
    let (out, report) = cfg
        .optimize_reported_with_roots(&input, &roots)
        .expect("reported");
    assert_eq!(out, input);
    assert_eq!(report.tree_shaking_roots, abc::TreeShakeRoots::NotSelected);
}

/// Stage 5b: a `Closed` supply is recorded even when a stage 5
/// hazard then blocks the whole file (roots passed, removal
/// declined — the two facts stay separate).
#[test]
fn reported_closed_roots_survive_hazard_block() {
    let src = "package pkg {\n\
import flash.utils.getDefinitionByName;\n\
public class Used { public function Used() { trace(getDefinitionByName(\"pkg.Unused\")); } }\n\
public class Unused { public function Unused() {} }\n\
}\n";
    let input = emit(src);
    let cfg = abc::OptimizeConfig::only(OptimizePass::TreeShaking);
    let roots = abc::TreeShakeRoots::Closed(vec!["pkg.Used".to_string()]);
    let (out, report) = cfg
        .optimize_reported_with_roots(&input, &roots)
        .expect("reported");
    assert_eq!(out, input);
    assert_eq!(report.classes_removed, 0);
    assert_eq!(report.tree_shaking_roots, roots);
    assert!(
        report
            .skipped
            .iter()
            .any(|s| s.to_string().contains("dynamic definition lookup")),
        "skips: {:?}",
        report.skipped
    );
}

/// Stage 5b: the movie pipeline PostLink-merges ABCs before
/// optimizing, and the merge fuses the script-init dance's
/// `findpropstrict`+`getproperty` into `getlex`. The dance
/// validation accepts that shape, so removal still fires on
/// the merged ABC (the shape the CLI/movie path actually feeds
/// the optimizer).
#[test]
fn merged_abc_removal_after_postlink_merge() {
    let input = emit(
        "package {\n\
import flash.display.Sprite;\n\
public class ShakeDoc extends Sprite {\n\
public function ShakeDoc() { var u:ShakeUsed = new ShakeUsed(); u.hello(); }\n\
}\n\
public class ShakeUsed extends Sprite {\n\
public function ShakeUsed() {}\n\
public function hello():void {}\n\
}\n\
public class ShakeUnused extends Sprite {\n\
public function ShakeUnused() {}\n\
}\n\
}\n",
    );
    let opts = abc::MergeOptions {
        debug: false,
        keep_metadata: std::collections::HashSet::default(),
        peephole: true,
        jobs: 1,
    };
    let merged = abc::merge_abcs(&[&input], &opts).expect("merge");
    let sel = PassSelection::only(OptimizePass::TreeShaking);
    let roots = vec!["ShakeDoc".to_string()];
    let (out, stats) = optimize_abc_with_roots(&merged, sel, Some(&roots)).expect("shake merged");
    assert_eq!(stats.classes_removed, 1, "stats: {stats:?}");
    assert_verifies(&out);
    let locals = class_locals(&out);
    assert!(
        locals.contains(&"ShakeDoc".to_string()),
        "locals: {locals:?}"
    );
    assert!(
        locals.contains(&"ShakeUsed".to_string()),
        "locals: {locals:?}"
    );
    assert!(
        !locals.contains(&"ShakeUnused".to_string()),
        "locals: {locals:?}"
    );
}

const CINIT_BLOCKED: &str = "package pkg {\n\
public class Used { public function Used() {} }\n\
public class Unused {\n\
public static var v:int = make();\n\
private static function make():int { return 3; }\n\
public function Unused() {}\n\
}\n\
}\n";

const STRING_BLOCKED: &str = "package pkg {\n\
public class Used { public function Used() { trace(\"pkg::Unused\"); } }\n\
public class Unused { public function Unused() {} }\n\
}\n";

/// Per-candidate blocks are reported (label + bounded reason),
/// not silent: a kept-by-block candidate names its reason in
/// both the file stats and the config report.
#[test]
fn blocked_candidates_are_reported_with_reasons() {
    use abc::optimizer::reach::{BLOCK_CINIT, BLOCK_NAME_STRING};
    let roots = abc::TreeShakeRoots::Closed(vec!["pkg.Used".to_string()]);
    let cfg = abc::OptimizeConfig::only(OptimizePass::TreeShaking);

    let input = emit(CINIT_BLOCKED);
    let sel = PassSelection::only(OptimizePass::TreeShaking);
    let owned = vec!["pkg.Used".to_string()];
    let (_out, stats) = optimize_abc_with_roots(&input, sel, Some(&owned)).expect("shake");
    assert_eq!(stats.classes_removed, 0, "stats: {stats:?}");
    assert!(
        stats
            .tree_shaking_blocked
            .iter()
            .any(|(label, reason)| label.ends_with("Unused") && *reason == BLOCK_CINIT),
        "blocked: {:?}",
        stats.tree_shaking_blocked
    );
    let (out, report) = cfg
        .optimize_reported_with_roots(&input, &roots)
        .expect("reported");
    assert_eq!(report.tree_shaking_blocked, stats.tree_shaking_blocked);
    assert!(class_locals(&out).contains(&"Unused".to_string()));

    let input = emit(STRING_BLOCKED);
    let (_out, report) = cfg
        .optimize_reported_with_roots(&input, &roots)
        .expect("reported");
    assert!(
        report
            .tree_shaking_blocked
            .iter()
            .any(|(label, reason)| { label.ends_with("Unused") && *reason == BLOCK_NAME_STRING }),
        "blocked: {:?}",
        report.tree_shaking_blocked
    );
}

/// Serial and parallel reachability must report identical
/// blocked sets (the plan is the same unique fixpoint).
#[test]
fn blocked_reporting_agrees_serial_and_parallel() {
    let input = emit(CINIT_BLOCKED);
    let roots = abc::TreeShakeRoots::Closed(vec!["pkg.Used".to_string()]);
    let mut serial = abc::OptimizeConfig::only(OptimizePass::TreeShaking);
    serial.jobs = 1;
    let (bytes1, report1) = serial
        .optimize_reported_with_roots(&input, &roots)
        .expect("serial");
    let mut parallel = abc::OptimizeConfig::only(OptimizePass::TreeShaking);
    parallel.jobs = 8;
    let (bytes8, report8) = parallel
        .optimize_reported_with_roots(&input, &roots)
        .expect("parallel");
    assert_eq!(bytes8, bytes1);
    assert!(!report1.tree_shaking_blocked.is_empty());
    assert_eq!(report8.tree_shaking_blocked, report1.tree_shaking_blocked);
}
