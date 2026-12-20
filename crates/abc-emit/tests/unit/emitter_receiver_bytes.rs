//! S2 byte-identity dual-run for ident facts (split from
//! `emitter_receiver_facts` for the layout cap): facts-supplied
//! emission must be byte-identical to derivation-only emission.

use super::emitter_receiver_facts::collect_as_files;
use super::instr_ir::manifest_dir;
use ash_abc_emit::emitter::Emitter;
use ash_asc_parser::ast as A;
use ash_asc_semantics::semantics::Resolver;

/// S2 byte dual-run: emission with ident facts supplied must be
/// byte-identical to the derivation-only emission.
pub(super) fn emit_bytes(program: &A::Program, facts: bool) -> Option<Vec<u8>> {
    let mut emitter = Emitter::new();
    if facts {
        let mut resolver = Resolver::new();
        resolver.add_source("test.as", program);
        emitter.set_ident_facts(resolver.lowering(None, None).ident_uses);
    }
    emitter.emit_program(program).ok()?;
    Some(emitter.finish())
}

fn dual_run_bytes(src: &str) {
    let program = ash_asc_parser::parser::parse(src).expect("fixture parses");
    let scan = emit_bytes(&program, false).expect("scan emits");
    let facts = emit_bytes(&program, true).expect("facts emit");
    assert_eq!(scan, facts, "facts emission diverges from scan for:\n{src}");
}

#[test]
fn facts_bytes_match_derivation_on_shapes() {
    for src in [
        "package p { public class T { public function m():void {\n\
             var w:Widget; w.paint();\n\
             var u = new Widget(); u.paint();\n\
             var f:Function; f.call(null);\n\
             u.apply(null, []);\n\
         } } }",
        "package p { public class T { public function m(w:Widget):void {\n\
             w.paint(); var w:String; w.toUpperCase();\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             w.paint(); var w:Widget;\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             var w:Widget; var w; w.paint();\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             w.paint(); var w; w.paint(); var w:Widget; w.paint();\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             var g = function():void { w.paint(); };\n\
             var w; var w:Widget; w.paint(); g();\n\
         } } }",
        "package p { public class T { public function m(w):void {\n\
             w.paint(); var w:Widget; w.paint();\n\
         } } }",
        "package p { public class T {\n\
             public var field:Widget;\n\
             public function get g():Gadget { return null; }\n\
             public function m():void { field.go(); g.go(); helper(); }\n\
             public function helper():void {}\n\
         } }",
        "package p { public class T { public function m():void {\n\
             var cap:Widget;\n\
             var f = function():void { cap.go(); };\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             var f = function():void {};\n\
             var v:Widget; v.go();\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             try { go(); } catch (e:Err) { e.go(); }\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             var e:String; try { go(); } catch (e) { e.paint(); } e.toUpperCase();\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             try { go(); } catch (e:Err) { var g = function():void { e.go(); }; g(); }\n\
         } } }",
        "package p { public class T { public function m():void {\n\
             var w:Widget;\n\
             var x = true ? w : null;\n\
         } } }",
        "var top:Widget;\ntop.go();",
        "var top; top.go(); var top:Widget; top.go();",
    ] {
        dual_run_bytes(src);
    }
}

/// S2 fabricated-corpus byte sweep: facts-supplied emission must
/// be byte-identical to derivation-only emission on every
/// emit-ok fabricated source.
#[test]
fn facts_bytes_match_over_fabricated_corpus() {
    let root = manifest_dir()
        .parent()
        .expect("crate dir parent")
        .parent()
        .expect("workspace root")
        .join("tests/fabricated");
    let mut files = Vec::new();
    collect_as_files(&root, &mut files);
    assert!(!files.is_empty(), "fabricated corpus empty");

    let mut compared = 0usize;
    let mut divergences: Vec<String> = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let Ok(program) = ash_asc_parser::parser::parse(&text) else {
            continue;
        };
        let rel = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .display()
            .to_string();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (emit_bytes(&program, false), emit_bytes(&program, true))
        }));
        if let Ok((Some(scan), Some(facts))) = outcome {
            compared += 1;
            if scan != facts {
                divergences.push(rel);
            }
        }
    }
    assert!(
        compared > 300,
        "corpus sweep compared only {compared} files"
    );
    assert!(
        divergences.is_empty(),
        "{} byte divergences:\n{}",
        divergences.len(),
        divergences
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
