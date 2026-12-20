//! Dual-run proof for receiver ident facts (
//! evidence only): every traced emitter receiver lookup
//! (`receiver_declared_type`, `receiver_is_function`,
//! `branch_type_name` ident arm) must equal the semantics
//! `IdentUse` fact for the same node — declared type (normalized:
//! `*` reads as unknown), branch head, and function-receiver
//! verdict derived from the fact's site/binding.

use super::instr_ir::manifest_dir;
use ash_abc_emit::emitter::{Emitter, RecvKind, RecvLookup};
use ash_asc_parser::ast as A;
use ash_asc_semantics::semantics::Resolver;
use ash_asc_semantics::typed::{IdentSite, IdentUse};
use std::collections::HashMap;
use std::path::PathBuf;

/// Member node id → emitter `member_is_fn` verdict (method/getter
/// members, or `Function`-typed slots), from the program AST.
fn member_fn_map(prog: &A::Program) -> HashMap<ash_asc_parser::NodeId, bool> {
    struct Scan {
        map: HashMap<ash_asc_parser::NodeId, bool>,
    }
    impl<'ast> ash_asc_parser::visit::Visit<'ast> for Scan {
        fn visit_class_def(&mut self, c: &'ast A::ClassDef) {
            for m in &c.members {
                match &m.kind {
                    A::StmtKind::Var(v) => {
                        for b in &v.bindings {
                            self.map
                                .insert(b.id, b.ty.as_ref().is_some_and(|t| t.is_name("Function")));
                        }
                    }
                    A::StmtKind::Function(f) => {
                        self.map.insert(f.id, f.is_getter || !f.is_setter);
                    }
                    A::StmtKind::Class(k) => {
                        self.map.insert(k.id, false);
                    }
                    A::StmtKind::Interface(k) => {
                        self.map.insert(k.id, false);
                    }
                    _ => {}
                }
            }
            ash_asc_parser::visit::walk_class_def(self, c);
        }
        fn visit_interface_def(&mut self, i: &'ast A::InterfaceDef) {
            let _ = i;
        }
    }
    let mut scan = Scan {
        map: HashMap::new(),
    };
    ash_asc_parser::visit::Visit::visit_program(&mut scan, prog);
    scan.map
}

fn normalized_declared(fact: &IdentUse) -> Option<String> {
    fact.declared
        .as_ref()
        .filter(|t| !t.is_star())
        .map(A::TypeRef::qualified)
}

fn fact_is_function(fact: &IdentUse, member_fns: &HashMap<ash_asc_parser::NodeId, bool>) -> bool {
    match fact.site {
        IdentSite::Local | IdentSite::Param | IdentSite::Catch | IdentSite::Activation => fact
            .declared
            .as_ref()
            .is_some_and(|t| t.is_name("Function")),
        IdentSite::Member => fact
            .binding
            .and_then(|id| member_fns.get(&id))
            .copied()
            .unwrap_or(false),
        IdentSite::Captured | IdentSite::None => false,
    }
}

fn check_lookup(
    rec: &RecvLookup,
    facts: &HashMap<ash_asc_parser::NodeId, &IdentUse>,
    member_fns: &HashMap<ash_asc_parser::NodeId, bool>,
) -> Option<String> {
    let Some(fact) = facts.get(&rec.node) else {
        return Some(format!(
            "no fact for node {:?} name {:?} kind {:?}",
            rec.node, rec.name, rec.kind
        ));
    };
    let ok = match rec.kind {
        RecvKind::Declared => normalized_declared(fact) == rec.declared,
        RecvKind::Branch => {
            let expected = match fact.site {
                IdentSite::Local | IdentSite::Param | IdentSite::Catch | IdentSite::Activation => {
                    fact.declared.as_ref().map(A::TypeRef::head)
                }
                _ => None,
            };
            expected == rec.declared
        }
        RecvKind::IsFunction => fact_is_function(fact, member_fns) == rec.is_function,
    };
    if ok {
        None
    } else {
        Some(format!(
            "line {}: {} {:?} fact={:?} site={:?} emitter declared={:?} is_function={}",
            fact.span.line,
            rec.name,
            rec.kind,
            normalized_declared(fact),
            fact.site,
            rec.declared,
            rec.is_function,
        ))
    }
}

fn dual_run(src: &str) -> Vec<RecvLookup> {
    let program = ash_asc_parser::parser::parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let lowering = resolver.lowering(None, None);
    let facts: HashMap<ash_asc_parser::NodeId, &IdentUse> =
        lowering.ident_uses.iter().map(|u| (u.id, u)).collect();
    let member_fns = member_fn_map(&program);

    let mut emitter = Emitter::new();
    emitter.set_trace_lookups(true);
    emitter.emit_program(&program).expect("fixture emits");
    let log = emitter.take_lookup_log();
    let divergences: Vec<String> = log
        .iter()
        .filter_map(|rec| check_lookup(rec, &facts, &member_fns))
        .collect();
    assert!(
        divergences.is_empty(),
        "divergences:\n{}",
        divergences.join("\n")
    );
    log
}

#[test]
fn typed_untyped_and_function_receivers() {
    let log = dual_run(
        "package p { public class T { public function m():void {\n\
             var w:Widget; w.paint();\n\
             var u = new Widget(); u.paint();\n\
             var f:Function; f.call(null);\n\
             u.apply(null, []);\n\
         } } }",
    );
    assert!(!log.is_empty());
}

#[test]
fn param_then_redeclare() {
    dual_run(
        "package p { public class T { public function m(w:Widget):void {\n\
             w.paint();\n\
             var w:String; w.toUpperCase();\n\
         } } }",
    );
}

#[test]
fn use_before_decl() {
    dual_run(
        "package p { public class T { public function m():void {\n\
             w.paint();\n\
             var w:Widget;\n\
         } } }",
    );
}

#[test]
fn untyped_redeclare() {
    dual_run(
        "package p { public class T { public function m():void {\n\
             var w:Widget;\n\
             var w;\n\
             w.paint();\n\
         } } }",
    );
}

#[test]
fn untyped_first_redeclare() {
    // uses before/between the declarations read the
    // slot-global final typeref in facts and derivation alike.
    dual_run(
        "package p { public class T { public function m():void {\n\
             w.paint(); var w; w.paint(); var w:Widget; w.paint();\n\
         } } }",
    );
}

#[test]
fn untyped_first_redeclare_captured() {
    dual_run(
        "package p { public class T { public function m():void {\n\
             var g = function():void { w.paint(); };\n\
             var w; var w:Widget; w.paint(); g();\n\
         } } }",
    );
}

#[test]
fn untyped_param_typed_var() {
    dual_run(
        "package p { public class T { public function m(w):void {\n\
             w.paint(); var w:Widget; w.paint();\n\
         } } }",
    );
}

#[test]
fn bare_member_receivers() {
    dual_run(
        "package p { public class T {\n\
             public var field:Widget;\n\
             public function get g():Gadget { return null; }\n\
             public function m():void { field.go(); g.go(); helper(); }\n\
             public function helper():void {}\n\
         } }",
    );
}

#[test]
fn captured_receiver() {
    dual_run(
        "package p { public class T { public function m():void {\n\
             var cap:Widget;\n\
             var f = function():void { cap.go(); };\n\
         } } }",
    );
}

#[test]
fn activation_frame_receiver() {
    dual_run(
        "package p { public class T { public function m():void {\n\
             var f = function():void {};\n\
             var v:Widget;\n\
             v.go();\n\
         } } }",
    );
}

#[test]
fn catch_receiver() {
    dual_run(
        "package p { public class T { public function m():void {\n\
             try { go(); } catch (e:Err) { e.go(); }\n\
         } } }",
    );
}

#[test]
fn catch_shadow_receiver() {
    // an untyped catch parameter shadows the same-name
    // local's type inside the handler (both layers agree).
    dual_run(
        "package p { public class T { public function m():void {\n\
             var e:String;\n\
             try { go(); } catch (e) { e.paint(); }\n\
             e.toUpperCase();\n\
         } } }",
    );
}

#[test]
fn catch_capture_receiver() {
    // A closure defined in a typed catch handler resolves the
    // catch receiver as captured-typed in both layers.
    dual_run(
        "package p { public class T { public function m():void {\n\
             try { go(); } catch (e:Err) { var g = function():void { e.go(); }; g(); }\n\
         } } }",
    );
}

#[test]
fn ternary_branch_heads() {
    dual_run(
        "package p { public class T { public function m():void {\n\
             var w:Widget;\n\
             var x = true ? w : null;\n\
             var y = w;\n\
         } } }",
    );
}

#[test]
fn script_level_receiver() {
    dual_run("var top:Widget;\ntop.go();");
}

#[test]
fn script_untyped_first_redeclare() {
    dual_run("var top; top.go(); var top:Widget; top.go();");
}

pub(super) fn collect_as_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(std::result::Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::path);
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            collect_as_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "as") {
            out.push(p);
        }
    }
}

/// Fabricated-corpus dual-run sweep: every traced receiver lookup
/// over `tests/fabricated/**/*.as` must equal its `IdentUse` fact.
#[test]
fn dual_run_fabricated_corpus() {
    let root = manifest_dir()
        .parent()
        .expect("crate dir parent")
        .parent()
        .expect("workspace root")
        .join("tests/fabricated");
    let mut files = Vec::new();
    collect_as_files(&root, &mut files);
    assert!(!files.is_empty(), "fabricated corpus empty");

    let (mut compared_files, mut lookups) = (0usize, 0usize);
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
            let mut resolver = Resolver::new();
            resolver.add_source("", &program);
            let lowering = resolver.lowering(None, None);
            let facts: HashMap<ash_asc_parser::NodeId, &IdentUse> =
                lowering.ident_uses.iter().map(|u| (u.id, u)).collect();
            let member_fns = member_fn_map(&program);
            let mut emitter = Emitter::new();
            emitter.set_trace_lookups(true);
            emitter.emit_program(&program).ok()?;
            let log = emitter.take_lookup_log();
            let divs: Vec<String> = log
                .iter()
                .filter_map(|rec| check_lookup(rec, &facts, &member_fns))
                .map(|d| format!("{rel}: {d}"))
                .collect();
            Some((log.len(), divs))
        }));
        if let Ok(Some((n, divs))) = outcome {
            compared_files += 1;
            lookups += n;
            divergences.extend(divs);
        }
    }
    assert!(
        compared_files > 300,
        "corpus sweep compared only {compared_files} files"
    );
    assert!(
        divergences.is_empty(),
        "{} divergences over {lookups} lookups in {compared_files} files:\n{}",
        divergences.len(),
        divergences
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
