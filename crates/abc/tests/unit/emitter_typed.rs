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
