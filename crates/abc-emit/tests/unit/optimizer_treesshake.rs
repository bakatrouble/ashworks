//! Stage 5 tree-shaking tests: reachability roots, hazard blocks,
//! positive removal only under explicit closed-world roots, and
//! whole-file fallback. See.

use ash_abc_core::optimizer::file::{OptimizeStats, optimize_abc_with, optimize_abc_with_roots};
use ash_abc_core::structured::decode_abc;
use ash_abc_core::verify::verify_abc;
use ash_abc_core::{OptimizePass, PassSelection};

fn emit(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

fn shake(src: &str, roots: &[&str]) -> (Vec<u8>, Vec<u8>, OptimizeStats) {
    let input = emit(src);
    let owned: Vec<String> = roots.iter().map(|r| (*r).to_string()).collect();
    let sel = PassSelection::only(OptimizePass::TreeShaking);
    let (out, stats) = optimize_abc_with_roots(&input, sel, Some(&owned)).expect("shake");
    (input, out, stats)
}

fn shake2(src: &str, roots: &[&str]) -> (Vec<u8>, Vec<u8>, OptimizeStats) {
    let (input, out, stats) = shake(src, roots);
    (input, out, stats)
}

fn class_locals(bytes: &[u8]) -> Vec<String> {
    let abc = decode_abc(bytes).expect("structured");
    abc.instances
        .iter()
        .map(|i| {
            let mn = &abc.pool.multinames[i.name as usize];
            let name_idx = match mn {
                ash_abc_core::constant_pool::Multiname::QName { name, .. }
                | ash_abc_core::constant_pool::Multiname::QNameA { name, .. }
                | ash_abc_core::constant_pool::Multiname::Multiname { name, .. }
                | ash_abc_core::constant_pool::Multiname::MultinameA { name, .. } => *name,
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

#[test]
fn selection_parses_tree_shaking_but_all_excludes_it() {
    let sel = PassSelection::from_names(&["tree-shaking"]).expect("parses");
    assert!(sel.contains(OptimizePass::TreeShaking));
    assert_eq!(sel.names(), vec!["tree-shaking"]);
    assert!(
        !PassSelection::ALL.contains(OptimizePass::TreeShaking),
        "ALL must stay the stage 3 set"
    );
    assert_eq!(
        PassSelection::ALL.names(),
        vec!["nop-removal", "jump-simplification", "dead-code"]
    );
    assert_eq!(
        OptimizePass::parse("tree-shaking").expect("parse"),
        OptimizePass::TreeShaking
    );
    assert!(OptimizePass::parse("bogus").is_err());
}

#[test]
fn positive_removal_under_closed_roots() {
    let (input, out, stats) = shake2(USED_UNUSED, &["pkg.Used"]);
    assert_eq!(stats.classes_removed, 1, "stats: {stats:?}");
    assert!(stats.methods_removed >= 2, "cascade: {stats:?}");
    assert!(stats.ran_passes.contains(OptimizePass::TreeShaking));
    assert!(stats.any_change());
    assert_verifies(&out);
    assert_eq!(class_locals(&out), vec!["Used".to_string()]);
    assert!(out.len() < input.len(), "output should shrink");
    // `::` root spelling matches identically.
    let (_, out2, stats2) = shake2(USED_UNUSED, &["pkg::Used"]);
    assert_eq!(stats2.classes_removed, 1);
    assert_eq!(class_locals(&out2), vec!["Used".to_string()]);
}

#[test]
fn positive_removal_is_idempotent() {
    let sel = PassSelection::only(OptimizePass::TreeShaking);
    let roots = vec!["pkg.Used".to_string()];
    let input = emit(USED_UNUSED);
    let (out, stats) = optimize_abc_with_roots(&input, sel, Some(&roots)).expect("first");
    assert_eq!(stats.classes_removed, 1);
    let (out2, stats2) = optimize_abc_with_roots(&out, sel, Some(&roots)).expect("second");
    assert_eq!(stats2.classes_removed, 0, "second run: {stats2:?}");
    assert_eq!(out2, out, "canonical bytes stable");
}

#[test]
fn no_roots_never_removes() {
    let sel = PassSelection::only(OptimizePass::TreeShaking);
    let input = emit(USED_UNUSED);
    let (out, stats) = optimize_abc_with(&input, sel).expect("no roots");
    assert_eq!(stats.classes_removed, 0);
    assert!(
        stats
            .skips
            .iter()
            .any(|s| s.to_string().contains("closed-world roots")),
        "skips: {:?}",
        stats.skips
    );
    assert_eq!(class_locals(&out).len(), 2);
    // Config path (what the CLI uses): same skip, bytes untouched.
    let cfg = ash_abc_core::OptimizeConfig::only(OptimizePass::TreeShaking);
    let (bytes, report) = cfg.optimize_reported(&input).expect("reported");
    assert_eq!(bytes, input);
    assert_eq!(report.outcome, ash_abc_core::OptimizeOutcome::RanUnchanged);
    assert_eq!(report.classes_removed, 0);
    assert!(
        report
            .skipped
            .iter()
            .any(|s| s.to_string().contains("closed-world roots")),
        "report skips: {:?}",
        report.skipped
    );
    assert!(report.applied_pass_names().is_empty());
}

#[test]
fn document_class_rooted_by_name() {
    let src = "package {\n\
import flash.display.Sprite;\n\
public class Doc extends Sprite {\n\
public function Doc() { trace(\"start\"); }\n\
}\n\
}\n";
    let (_, out, stats) = shake2(src, &["Doc"]);
    assert_eq!(stats.classes_removed, 0, "rooted document class kept");
    assert_eq!(class_locals(&out), vec!["Doc".to_string()]);
}

macro_rules! blocked {
    ($name:ident, $src:expr, $roots:expr) => {
        #[test]
        fn $name() {
            let (_, out, stats) = shake2($src, $roots);
            assert_eq!(stats.classes_removed, 0, "must not remove: {stats:?}");
            assert_verifies(&out);
        }
    };
}

#[test]
fn hazard_get_definition_by_name_blocks() {
    let src = "package pkg {\n\
import flash.utils.getDefinitionByName;\n\
public class Used { public function Used() { trace(getDefinitionByName(\"pkg.Unused\")); } }\n\
public class Unused { public function Unused() {} }\n\
}\n";
    let (_, out, stats) = shake2(src, &["pkg.Used"]);
    assert_eq!(stats.classes_removed, 0, "must not remove: {stats:?}");
    assert!(
        stats
            .skips
            .iter()
            .any(|s| s.to_string().contains("dynamic definition lookup")),
        "expected lookup skip: {:?}",
        stats.skips
    );
    assert_verifies(&out);
}

blocked!(
    hazard_describe_type_blocks,
    "package pkg {\n\
import flash.utils.describeType;\n\
public class Used { public function Used() { trace(describeType(Used)); } }\n\
public class Unused { public function Unused() {} }\n\
}\n",
    &["pkg.Used"]
);

blocked!(
    hazard_application_domain_blocks,
    "package pkg {\n\
import flash.system.ApplicationDomain;\n\
public class Used { public function Used() { trace(ApplicationDomain.currentDomain.hasDefinition(\"pkg.Unused\")); } }\n\
public class Unused { public function Unused() {} }\n\
}\n",
    &["pkg.Used"]
);

#[test]
fn hazard_loader_blocks() {
    let src = "package pkg {\n\
import flash.display.Loader;\n\
public class Used { public function Used() { var l:Loader = new Loader(); trace(l); } }\n\
public class Unused { public function Unused() {} }\n\
}\n";
    let (_, out, stats) = shake2(src, &["pkg.Used"]);
    assert_eq!(stats.classes_removed, 0, "must not remove: {stats:?}");
    assert!(
        stats
            .skips
            .iter()
            .any(|s| s.to_string().contains("externally loaded code")),
        "expected loader skip: {:?}",
        stats.skips
    );
    assert_verifies(&out);
}

#[test]
fn hazard_runtime_name_blocks() {
    let src = "package pkg {\n\
public class Used { public function Used() { var d:Object = new Object(); var k:String = \"x\"; d[k] = 1; trace(d[k]); } }\n\
public class Unused { public function Unused() {} }\n\
}\n";
    let (_, out, stats) = shake2(src, &["pkg.Used"]);
    assert_eq!(stats.classes_removed, 0, "must not remove: {stats:?}");
    assert!(
        stats
            .skips
            .iter()
            .any(|s| s.to_string().contains("runtime-named")),
        "expected runtime-name skip: {:?}",
        stats.skips
    );
    assert_verifies(&out);
}

blocked!(
    hazard_string_reference_blocks,
    "package pkg {\n\
public class Used { public function Used() { trace(\"pkg::Unused\"); } }\n\
public class Unused { public function Unused() {} }\n\
}\n",
    &["pkg.Used"]
);

blocked!(
    hazard_metadata_value_blocks,
    "package pkg {\n\
public class Used {\n\
[Note(value=\"pkg.Unused\")]\n\
public function tag():void {}\n\
public function Used() {}\n\
}\n\
public class Unused { public function Unused() {} }\n\
}\n",
    &["pkg.Used"]
);

blocked!(
    hazard_nontrivial_cinit_blocks,
    "package pkg {\n\
public class Used { public function Used() {} }\n\
public class Unused {\n\
public static var v:int = make();\n\
private static function make():int { return 3; }\n\
public function Unused() {}\n\
}\n\
}\n",
    &["pkg.Used"]
);

blocked!(
    hazard_exception_type_keeps,
    "package pkg {\n\
public class Used {\n\
public function Used() { try { throw new Error(\"x\"); } catch (e:Unused) { trace(\"caught\"); } }\n\
}\n\
public class Unused extends Error { public function Unused() { super(); } }\n\
}\n",
    &["pkg.Used"]
);

blocked!(
    hazard_signature_type_keeps,
    "package pkg {\n\
public class Used {\n\
public function take(u:Unused):void {}\n\
public function Used() {}\n\
}\n\
public class Unused { public function Unused() {} }\n\
}\n",
    &["pkg.Used"]
);

blocked!(
    hazard_slot_type_keeps,
    "package pkg {\n\
public class Used {\n\
public var held:Unused;\n\
public function Used() {}\n\
}\n\
public class Unused { public function Unused() {} }\n\
}\n",
    &["pkg.Used"]
);

blocked!(
    hazard_nested_definition_keeps,
    "package pkg {\n\
public class Used {\n\
public function Used() { class Inner { public function Inner() {} } var i:Inner = new Inner(); trace(i); }\n\
}\n\
}\n",
    &["pkg.Used"]
);

#[test]
fn superclass_of_rooted_class_is_kept() {
    let src = "package pkg {\n\
public class Base { public function Base() {} }\n\
public class Used extends Base { public function Used() {} }\n\
public class Unused { public function Unused() {} }\n\
}\n";
    let (_, out, stats) = shake2(src, &["pkg.Used"]);
    assert_eq!(stats.classes_removed, 1, "only Unused goes: {stats:?}");
    let names = class_locals(&out);
    assert!(names.contains(&"Base".to_string()), "names: {names:?}");
    assert!(names.contains(&"Used".to_string()));
    assert!(!names.contains(&"Unused".to_string()));
    assert_verifies(&out);
}

#[test]
fn script_traits_and_init_survive_removal() {
    let src = "package pkg {\n\
public var boot:int = bootFn();\n\
public function bootFn():int { trace(\"boot\"); return 1; }\n\
public class Used { public function Used() {} }\n\
public class Unused { public function Unused() {} }\n\
}\n";
    let (_, out, stats) = shake2(src, &["pkg.Used"]);
    assert_eq!(stats.classes_removed, 1, "stats: {stats:?}");
    let abc = decode_abc(&out).expect("structured");
    assert_eq!(abc.scripts.len(), 1, "script itself never removed");
    assert!(
        abc.scripts[0].traits.iter().any(|t| t.tag() == 0),
        "top-level slot trait survives: {:?}",
        abc.scripts[0].traits
    );
    assert!(
        abc.scripts[0]
            .traits
            .iter()
            .all(|t| t.tag() != 4 || t.type_or_target == 0),
        "only the rooted class trait remains: {:?}",
        abc.scripts[0].traits
    );
    assert_verifies(&out);
}

#[test]
fn malformed_input_is_bounded_error() {
    let sel = PassSelection::only(OptimizePass::TreeShaking);
    let roots = vec!["pkg.Used".to_string()];
    assert!(optimize_abc_with_roots(&[1, 2, 3], sel, Some(&roots)).is_err());
    assert!(optimize_abc_with_roots(&[], sel, Some(&roots)).is_err());
    let input = emit(USED_UNUSED);
    for n in [0, 1, 7, input.len() / 2] {
        let _ = optimize_abc_with_roots(&input[..n], sel, Some(&roots));
    }
}

#[test]
fn applied_names_include_tree_shaking_when_counted() {
    let cfg = ash_abc_core::OptimizeConfig::default();
    let input = emit(USED_UNUSED);
    let (_, mut report) = cfg.optimize_reported(&input).expect("disabled");
    report.classes_removed = 1;
    assert_eq!(report.applied_pass_names(), &["tree-shaking"]);
}
