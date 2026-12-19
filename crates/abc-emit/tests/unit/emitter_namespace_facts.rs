//! Dual-run proof for facts-driven namespace side tables
//! (FLEX-341 S0): emission with the semantics lowering's class +
//! namespace facts must be byte-identical to the AST-scan fallback,
//! across top-level literal/no-init definitions, class-body
//! defaults, duplicate definitions and non-literal shapes.

use abc_emit::Emitter;
use asc_parser::parser::parse;
use asc_semantics::semantics::Resolver;

fn emit(src: &str, facts: bool) -> Vec<u8> {
    let program = parse(src).expect("fixture parses");
    let mut emitter = Emitter::new();
    if facts {
        let mut resolver = Resolver::new();
        resolver.add_source("test.as", &program);
        let lowering = resolver.lowering(None, None);
        emitter.set_class_facts(lowering.classes);
        emitter.set_namespace_facts(lowering.namespaces);
    }
    emitter.emit_program(&program).expect("fixture emits");
    emitter.finish()
}

fn dual_run(src: &str) {
    let scan = emit(src, false);
    let facts = emit(src, true);
    assert_eq!(scan, facts, "facts emission diverges from scan for:\n{src}");
}

#[test]
fn literal_top_level_namespace_qualifies_member() {
    dual_run(
        "package p {\n\
             namespace NS = \"urn:ns\";\n\
             public class C {\n\
                 NS var v:int;\n\
                 public function C() {}\n\
             }\n\
         }",
    );
}

#[test]
fn no_init_top_level_namespace_qualifies_member() {
    dual_run(
        "package {\n\
             public namespace NS;\n\
             public class C {\n\
                 NS var v:int;\n\
                 public function C() {}\n\
             }\n\
         }",
    );
}

#[test]
fn statement_definition_wins_duplicate_uri() {
    dual_run(
        "namespace NS = \"urn:stmt\";\n\
         package p {\n\
             namespace NS = \"urn:pkg\";\n\
             public class C {\n\
                 NS var v:int;\n\
                 public function C() {}\n\
             }\n\
         }",
    );
}

#[test]
fn class_body_defaults_qualify_members() {
    dual_run(
        "package {\n\
             public class Main {\n\
                 public namespace A;\n\
                 private namespace C;\n\
                 public namespace B = \"urn:x\";\n\
                 A var a:int;\n\
                 B var b:int;\n\
                 public function Main() {}\n\
             }\n\
         }",
    );
}

#[test]
fn packaged_class_body_defaults_qualify_members() {
    dual_run(
        "package p.q {\n\
             public class Main {\n\
                 internal namespace A;\n\
                 public namespace B = \"urn:x\";\n\
                 A var a:int;\n\
                 B var b:int;\n\
                 public function Main() {}\n\
             }\n\
         }",
    );
}

#[test]
fn non_literal_class_namespace_stays_slot_shaped() {
    dual_run(
        "package {\n\
             public class Main {\n\
                 public namespace A = compute();\n\
                 A var a:int;\n\
                 public function Main() {}\n\
             }\n\
         }",
    );
}

#[test]
fn duplicate_class_definitions_first_ns_defs_win() {
    dual_run(
        "package {\n\
             public class Dup { public namespace A = \"urn:1\"; }\n\
             public class Dup {\n\
                 public namespace A = \"urn:2\";\n\
                 public namespace B = \"urn:3\";\n\
             }\n\
         }",
    );
}
