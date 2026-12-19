//! Facts-driven name censuses (FLEX-341, section 4):
//! `defined_classes_from_facts` and `Lowering::referenced` against
//! hand-derived expectations over packaged, outside-package,
//! duplicate, qualified, trace-call and closure shapes. The
//! census walk quirks replicated from the former `refs` module
//! (bare-trace statements contribute nothing, anonymous function
//! bodies and interface members are not descended, type heads
//! count in full and short form) are pinned per shape.

use abc_emit::emitter::defined_classes_from_facts;
use asc_parser::parser::parse;
use asc_semantics::semantics::Resolver;
use std::collections::HashSet;

fn check(src: &str, defined: &[&str], referenced: &[(&str, &str)]) {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let lowering = resolver.lowering(None, None);

    let defined_dotted: Vec<String> = defined_classes_from_facts(&lowering.classes)
        .iter()
        .map(|q| q.dotted().to_string())
        .collect();
    assert_eq!(defined_dotted, defined, "defined_classes for:\n{src}");

    let fact_set: HashSet<(String, String)> = lowering
        .referenced
        .iter()
        .map(|q| (q.package.as_str().to_string(), q.name.as_str().to_string()))
        .collect();
    let expected: HashSet<(String, String)> = referenced
        .iter()
        .map(|(pkg, name)| (pkg.to_string(), name.to_string()))
        .collect();
    assert_eq!(fact_set, expected, "referenced_names for:\n{src}");
}

#[test]
fn packaged_and_outside_definitions() {
    // Outside-package definitions never enter defined_classes;
    // interface members contribute only base types (no Gadget).
    check(
        "class Outside { public var w:Widget; }\n\
         package p.q {\n\
             public class T { public var w:acme.Widget; }\n\
             public interface I { function m():Gadget; }\n\
         }\n\
         package {\n\
             public class U {}\n\
         }",
        &["p.q.T", "p.q.I", "U"],
        &[("acme", "Widget"), ("", "Widget")],
    );
}

#[test]
fn duplicate_definitions_keep_duplicates() {
    check(
        "package p {\n\
             public class Dup {}\n\
             public class Dup { public var x:int; }\n\
             public interface Dup2 {}\n\
         }",
        &["p.Dup", "p.Dup", "p.Dup2"],
        &[("", "int")],
    );
}

#[test]
fn type_heads_qualified_and_trace_shapes() {
    check(
        "package p {\n\
             public class T {\n\
                 public var v:Vector.<acme.Gadget>;\n\
                 public function m():void {\n\
                     trace(Widget);\n\
                     var x = y is acme.Widget;\n\
                     var z = NS::thing;\n\
                     for (var k:Gadget in items) { touch(k); }\n\
                 }\n\
             }\n\
         }",
        &["p.T"],
        &[
            ("", "Vector"),
            ("acme", "Gadget"),
            ("", "Gadget"),
            ("", "y"),
            ("acme", "Widget"),
            ("", "Widget"),
            ("", "thing"),
            ("", "NS"),
            ("", "items"),
            ("", "touch"),
            ("", "k"),
            ("", "void"),
        ],
    );
}

#[test]
fn closure_bodies_and_interface_members_match_walk() {
    check(
        "package p {\n\
             public interface I extends acme.Base {\n\
                 function m():Hidden;\n\
             }\n\
             public class T {\n\
                 public function m():void {\n\
                     var f = function():void { var x:Widget; other(); };\n\
                     try { go(); } catch (e:acme.Err) { report(e); }\n\
                 }\n\
             }\n\
         }",
        &["p.I", "p.T"],
        &[
            ("acme", "Base"),
            ("", "Base"),
            ("", "void"),
            ("", "go"),
            ("acme", "Err"),
            ("", "Err"),
            ("", "report"),
            ("", "e"),
        ],
    );
}

#[test]
fn metadata_strings_never_reference() {
    check(
        "package p {\n\
             [Embed(source=\"Widget\")]\n\
             public class T {}\n\
         }",
        &["p.T"],
        &[],
    );
}
