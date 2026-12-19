//! Dual-run proof for facts-driven name censuses (FLEX-341,
//! section 4): `defined_classes_from_facts` vs the AST-walk
//! `refs::defined_classes`, and `Lowering::referenced` vs the AST
//! walk `refs::referenced_names`, over packaged, outside-package,
//! duplicate, qualified, trace-call and closure shapes.

use abc_emit::emitter::defined_classes_from_facts;
use asc_parser::parser::parse;
use asc_semantics::semantics::Resolver;
use std::collections::HashSet;

fn dual_run(src: &str) {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let lowering = resolver.lowering(None, None);

    let from_facts = defined_classes_from_facts(&lowering.classes);
    let from_walk = abc_emit::emitter::refs::defined_classes(&program);
    assert_eq!(
        from_facts, from_walk,
        "defined_classes diverges for:\n{src}"
    );

    let fact_set: HashSet<_> = lowering.referenced.iter().copied().collect();
    assert_eq!(fact_set.len(), lowering.referenced.len(), "deduped");
    let ref_walk = abc_emit::emitter::refs::referenced_names(&program);
    assert_eq!(fact_set, ref_walk, "referenced_names diverges for:\n{src}");
}

#[test]
fn packaged_and_outside_definitions() {
    dual_run(
        "class Outside { public var w:Widget; }\n\
         package p.q {\n\
             public class T { public var w:acme.Widget; }\n\
             public interface I { function m():Gadget; }\n\
         }\n\
         package {\n\
             public class U {}\n\
         }",
    );
}

#[test]
fn duplicate_definitions_keep_duplicates() {
    dual_run(
        "package p {\n\
             public class Dup {}\n\
             public class Dup { public var x:int; }\n\
             public interface Dup2 {}\n\
         }",
    );
}

#[test]
fn type_heads_qualified_and_trace_shapes() {
    dual_run(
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
    );
}

#[test]
fn closure_bodies_and_interface_members_match_walk() {
    dual_run(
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
    );
}

#[test]
fn metadata_strings_never_reference() {
    dual_run(
        "package p {\n\
             [Embed(source=\"Widget\")]\n\
             public class T {}\n\
         }",
    );
}
