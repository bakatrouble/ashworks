//! Typed-call test conversion: `this.`/typed-local/library-interface
//! Boolean-returning calls branch without a redundant `convertb`.

use super::emitter_helpers::ruffle_abc;
use abc::{AbcFile, Emitter};

/// `if (this.check())` with `check():Boolean` declared: the call result
/// is typed Boolean, so the test branches without a redundant
/// `convertb` (the synthesized `[Bindable]` setter shape; the extra
/// byte inflated raw unit ABCs by one).
#[test]
fn this_boolean_call_test_has_no_convertb() {
    use swf::avm2::types::Op as Instruction;
    let prog = asc_frontend::parser::parse(
        "package {\npublic class Main {\npublic function check(s:String):Boolean { return s != null; }\npublic function run():void { if (this.check(\"x\")) { trace(1); } }\npublic function Main() {}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "Main/run"
        })
        .expect("run body present");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut saw_convertb = false;
    while let Ok(insn) = r.read_op() {
        if matches!(insn, Instruction::ConvertB) {
            saw_convertb = true;
        }
    }
    assert!(
        !saw_convertb,
        "Boolean-typed this-call test must not emit convertb"
    );
}

/// `if (c.ok())` / `if (h.ok())` on interface-/class-typed fields whose
/// methods declare `:Boolean`: no `convertb`; the `:String` call test
/// keeps it (typed non-Boolean result).
#[test]
fn typed_local_boolean_call_test_has_no_convertb() {
    use swf::avm2::types::Op as Instruction;
    let prog = asc_frontend::parser::parse(
        "package {\npublic interface IC { function ok():Boolean; function str():String; }\npublic class Helper { public function ok():Boolean { return true; } }\npublic class Main {\nprivate var c:IC;\nprivate var h:Helper;\npublic function Main() {\nif (c.ok()) { trace(1); }\nif (h.ok()) { trace(2); }\nif (c.str()) { trace(3); }\n}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "Main/Main"
        })
        .expect("ctor body present");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut convertb = 0;
    while let Ok(insn) = r.read_op() {
        if matches!(insn, Instruction::ConvertB) {
            convertb += 1;
        }
    }
    assert_eq!(
        convertb, 1,
        "only the String-returning call test may emit convertb"
    );
}

/// Library-interface typed field (`IEventDispatcher.hasEventListener`)
/// with the chain source reporting a `Boolean` return: no `convertb`
/// (the static `[Bindable]` setter shape).
#[test]
fn library_interface_boolean_call_test_has_no_convertb() {
    use swf::avm2::types::Op as Instruction;
    struct StubChains;
    impl abc::emitter::ClassChainSource for StubChains {
        fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
            None
        }
        fn library_member_return(&self, dotted: &str, member: &str) -> Option<String> {
            if dotted == "flash.events.IEventDispatcher" && member == "hasEventListener" {
                Some("Boolean".to_string())
            } else {
                None
            }
        }
    }
    let prog = asc_frontend::parser::parse(
        "package {\nimport flash.events.IEventDispatcher;\npublic class Main {\nprivate var d:IEventDispatcher;\npublic function Main() { if (d.hasEventListener(\"x\")) { trace(1); } }\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program_with(
        &prog,
        Some(&StubChains as &dyn abc::emitter::ClassChainSource),
    )
    .expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "Main/Main"
        })
        .expect("ctor body present");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut saw_convertb = false;
    while let Ok(insn) = r.read_op() {
        if matches!(insn, Instruction::ConvertB) {
            saw_convertb = true;
        }
    }
    assert!(
        !saw_convertb,
        "library-interface Boolean call test must not emit convertb"
    );
}

/// Library-class typed field (`EventDispatcher.hasEventListener`, the
/// method declared on the class / its `IEventDispatcher` interface):
/// harvested `Boolean` return via the chain source, no `convertb`.
#[test]
fn library_class_boolean_call_test_has_no_convertb() {
    use swf::avm2::types::Op as Instruction;
    struct StubChains;
    impl abc::emitter::ClassChainSource for StubChains {
        fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
            None
        }
        fn library_member_return(&self, dotted: &str, member: &str) -> Option<String> {
            if dotted == "flash.events.EventDispatcher" && member == "hasEventListener" {
                Some("Boolean".to_string())
            } else {
                None
            }
        }
    }
    let prog = asc_frontend::parser::parse(
        "package {\nimport flash.events.EventDispatcher;\npublic class Main {\nprivate var d:EventDispatcher;\npublic function Main() { if (d.hasEventListener(\"x\")) { trace(1); } }\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program_with(
        &prog,
        Some(&StubChains as &dyn abc::emitter::ClassChainSource),
    )
    .expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "Main/Main"
        })
        .expect("ctor body present");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut saw_convertb = false;
    while let Ok(insn) = r.read_op() {
        if matches!(insn, Instruction::ConvertB) {
            saw_convertb = true;
        }
    }
    assert!(
        !saw_convertb,
        "library-class Boolean call test must not emit convertb"
    );
}

/// Class-body namespace definitions are static const traits with
/// namespace defaults (`<class>/<name>`, private →
/// `<class>/private:<name>`, literal → `Namespace("urn:x")`), not
/// instance slots initialized in the ctor.
#[test]
fn class_namespace_defs_are_const_traits_with_ns_defaults() {
    let prog = asc_frontend::parser::parse(
        "package {\npublic class Main {\npublic namespace A;\nprivate namespace C;\npublic namespace B = \"urn:x\";\npublic function Main() {}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let abc = abc::structured::decode_abc(&bytes).expect("structured decode");
    let text = |idx: u32| -> String {
        String::from_utf8_lossy(&abc.pool.strings[idx as usize]).into_owned()
    };
    let local_of = |mn_idx: u32| -> String {
        match &abc.pool.multinames[mn_idx as usize] {
            abc::constant_pool::Multiname::QName { name, .. }
            | abc::constant_pool::Multiname::QNameA { name, .. }
            | abc::constant_pool::Multiname::Multiname { name, .. }
            | abc::constant_pool::Multiname::MultinameA { name, .. } => text(*name),
            _ => String::new(),
        }
    };
    let ns_of = |idx: u32| -> (u8, String) {
        let (kind, name) = abc.pool.namespaces[idx as usize];
        (kind, text(name))
    };
    let mut found: Vec<(String, u8, u8, (u8, String))> = Vec::new();
    for t in &abc.classes[0].traits {
        let local = local_of(t.name);
        if ["A", "B", "C"].contains(&local.as_str()) {
            found.push((local, t.tag(), t.value_kind, ns_of(t.value)));
        }
    }
    // Const tag 6, namespace value kind 8.
    assert_eq!(
        found,
        vec![
            ("A".to_string(), 6, 8, (0x17, "Main/A".to_string())),
            ("C".to_string(), 6, 8, (0x17, "Main/private:C".to_string())),
            ("B".to_string(), 6, 8, (0x08, "urn:x".to_string())),
        ],
        "class namespace defs must be const traits with ns defaults"
    );
    assert!(
        abc.instances[0]
            .traits
            .iter()
            .all(|t| !["A", "B", "C"].contains(&local_of(t.name).as_str())),
        "namespace defs must not appear as instance traits"
    );
}

/// Debug-format op sequence of method `name` (`Main/f`) in `bytes`.
fn op_sequence(bytes: &[u8], name: &str) -> Vec<String> {
    use swf::avm2::types::Op as Instruction;
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == name
        })
        .unwrap_or_else(|| panic!("method {name} present"));
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(insn) = r.read_op() {
        match insn {
            Instruction::PushByte { value } => ops.push(format!("pushbyte {value}")),
            Instruction::CoerceA => ops.push("coerce_a".to_string()),
            Instruction::SetLocal { index } => ops.push(format!("setlocal {index}")),
            Instruction::GetLocal { index } => ops.push(format!("getlocal {index}")),
            Instruction::Kill { index } => ops.push(format!("kill {index}")),
            Instruction::Jump { offset } => ops.push(format!("jump {offset}")),
            Instruction::Label => ops.push("label".to_string()),
            Instruction::Pop => ops.push("pop".to_string()),
            Instruction::PopScope => ops.push("popscope".to_string()),
            Instruction::ReturnValue => ops.push("returnvalue".to_string()),
            Instruction::ReturnVoid => ops.push("returnvoid".to_string()),
            Instruction::LookupSwitch { .. } => ops.push("lookupswitch".to_string()),
            other => ops.push(format!("{other:?}")),
        }
    }
    ops
}

/// Assert `seq` appears as a consecutive subsequence of `ops`.
fn assert_subsequence(ops: &[String], seq: &[&str], what: &str) {
    let found = ops
        .windows(seq.len())
        .any(|w| w.iter().map(String::as_str).eq(seq.iter().copied()));
    assert!(found, "{what}: expected {seq:?} in {ops:?}");
}

/// Emit a one-method fixture and return the ABC bytes for `Main/f`.
fn emit_f_body(body: &str) -> Vec<u8> {
    let src = format!(
        "package {{\npublic class Main {{\npublic function g():void {{}}\n{body}\npublic function Main() {{}}\n}}\n}}\n"
    );
    let prog = asc_frontend::parser::parse(&src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// `return v` inside `try/finally`: spill (`coerce_a; setlocal`),
/// marker 0, jump to the finally body, `label; pop; label`, reload,
/// kill, `returnvalue` (reference finally-dispatch shape).
#[test]
fn return_in_try_finally_spills_through_finally_dispatch() {
    let bytes =
        emit_f_body("public function f():int { try { return 1; } finally { g(); } return 0; }");
    let ops = op_sequence(&bytes, "Main/f");
    assert_subsequence(
        &ops,
        &["coerce_a", "setlocal 2", "pushbyte 0"],
        "return spill + marker",
    );
    assert_subsequence(
        &ops,
        &["pop", "label", "getlocal 2", "kill 2", "returnvalue"],
        "dispatch resume",
    );
    assert!(
        ops.iter().any(|o| o == "lookupswitch"),
        "finally dispatch present: {ops:?}"
    );
}

/// `return v` inside a catch with `finally`: the handler scope pops
/// and its temp dies before the spill.
#[test]
fn return_in_catch_finally_pops_handler_scope_before_spill() {
    let bytes = emit_f_body(
        "public function f():int { try { g(); } catch (e:Error) { return 2; } finally { g(); } return 0; }",
    );
    let ops = op_sequence(&bytes, "Main/f");
    assert_subsequence(
        &ops,
        &["popscope", "kill 2", "coerce_a"],
        "handler teardown before spill",
    );
}

/// `break` out of a `try/finally` in a loop: marker + jump to the
/// finally body, stub, then the loop-exit jump (no spill temp).
#[test]
fn break_in_try_finally_dispatches_through_finally() {
    let bytes = emit_f_body(
        "public function f():void { while (true) { try { break; } finally { g(); } } }",
    );
    let ops = op_sequence(&bytes, "Main/f");
    let at = ops
        .iter()
        .position(|o| o == "pushbyte 0")
        .expect("break marker present");
    assert_eq!(
        ops[at..at + 5],
        ["pushbyte 0", ops[at + 1].as_str(), "label", "pop", "label"]
    );
    assert!(
        ops[at + 1].starts_with("jump"),
        "break jumps to finally body: {ops:?}"
    );
}

/// `return` in a plain `try/catch` (no `finally`) stays a direct
/// `returnvalue` — no marker dispatch at all.
#[test]
fn return_in_plain_try_catch_has_no_finally_dispatch() {
    let bytes = emit_f_body(
        "public function f():int { try { return 1; } catch (e:Error) { return 2; } return 0; }",
    );
    let ops = op_sequence(&bytes, "Main/f");
    assert!(
        !ops.iter().any(|o| o == "lookupswitch" || o == "coerce_a"),
        "plain try/catch must not dispatch through a finally: {ops:?}"
    );
}
