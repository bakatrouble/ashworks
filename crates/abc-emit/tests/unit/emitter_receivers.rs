//! Receiver static typing: inherited/external member receivers
//! resolve through the base-chain harvest (GA operand shapes).

use super::emitter_fixtures::{has_op, prop_ops, qname_parts, ruffle_abc};
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;

/// Inherited external getter receiver (`styleManager`-shaped): the
/// harvested return on the base chain types bare/`this.` receivers,
/// so calls resolve in the declaring interface's namespace. The stub
/// harvest returns short base names, like the real SWC harvest.
#[test]
fn inherited_library_getter_receiver_uses_declaring_namespace() {
    struct StubChains;
    impl ash_abc_emit::emitter::ClassChainSource for StubChains {
        fn chain_for(&self, _p: &str, _c: &str) -> Option<Vec<String>> {
            None
        }
        fn chain_from_base(&self, b: &str) -> Option<Vec<String>> {
            (b == "demo.lib.App").then(|| vec!["demo.lib.Root".into(), b.into()])
        }
        fn is_library_interface(&self, d: &str) -> bool {
            matches!(d, "demo.iface.IBase" | "demo.iface.IBase2")
        }
        fn library_interface_declares(&self, d: &str, m: &str) -> bool {
            d == "demo.iface.IBase" && m == "init"
        }
        fn library_interface_bases(&self, d: &str) -> Vec<String> {
            if d == "demo.iface.IBase2" {
                vec!["demo.iface.IBase".into()]
            } else {
                Vec::new()
            }
        }
        fn library_type_candidates(&self, s: &str) -> Vec<String> {
            if s == "IBase2" {
                vec!["demo.iface.IBase2".into()]
            } else {
                Vec::new()
            }
        }
        fn library_member_return(&self, d: &str, m: &str) -> Option<String> {
            (d == "demo.lib.App" && m == "sm").then(|| "IBase2".to_string())
        }
    }
    let prog = ash_asc_parser::parser::parse(
        "package {\nimport demo.lib.App;\npublic class Main extends App {\npublic function run():void {\nsm.init();\nthis.sm.init();\n}\npublic function Main() {}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program_with(
        &prog,
        Some(&StubChains as &dyn ash_abc_emit::emitter::ClassChainSource),
    )
    .expect("fixture must emit");
    let bytes = em.finish();
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    has_op(&ops, "call", "Namespace", "demo.iface:IBase", "init");
}

/// `this.<method>()` where the method is declared only on a
/// compiled-library base (`hasEventListener():Boolean` inherited
/// through the base chain, the synthesized `[Bindable]` setter
/// shape): the harvested declared return types the call, so the
/// Boolean test branches without `convertb`; a `:String`-returning
/// inherited call keeps it.
#[test]
fn this_library_base_boolean_call_test_has_no_convertb() {
    use swf::avm2::types::Op as Instruction;
    struct StubChains;
    impl ash_abc_emit::emitter::ClassChainSource for StubChains {
        fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
            None
        }
        fn chain_from_base(&self, b: &str) -> Option<Vec<String>> {
            (b == "demo.lib.App").then(|| vec!["demo.lib.Root".into(), b.into()])
        }
        fn library_member_return(&self, dotted: &str, member: &str) -> Option<String> {
            if dotted == "demo.lib.App" && member == "hasEventListener" {
                Some("Boolean".to_string())
            } else if dotted == "demo.lib.App" && member == "title" {
                Some("String".to_string())
            } else {
                None
            }
        }
    }
    let prog = ash_asc_parser::parser::parse(
        "package {\nimport demo.lib.App;\npublic class Main extends App {\npublic function run():void { if (this.hasEventListener(\"x\")) { trace(1); } }\npublic function runStr():void { if (this.title()) { trace(2); } }\npublic function Main() {}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program_with(
        &prog,
        Some(&StubChains as &dyn ash_abc_emit::emitter::ClassChainSource),
    )
    .expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("UnifiedAbc must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let convertb_count = |name: &str| -> usize {
        let body = file
            .method_bodies
            .iter()
            .find(|body| {
                let idx = file.methods[body.method.0 as usize].name.0;
                idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == name
            })
            .unwrap_or_else(|| panic!("{name} body present"));
        let mut r = swf::avm2::read::Reader::new(&body.code);
        let mut count = 0;
        while let Ok(insn) = r.read_op() {
            if matches!(insn, Instruction::ConvertB) {
                count += 1;
            }
        }
        count
    };
    assert_eq!(
        convertb_count("Main/run"),
        0,
        "inherited Boolean this-call test must not emit convertb"
    );
    assert_eq!(
        convertb_count("Main/runStr"),
        1,
        "inherited String this-call test keeps convertb"
    );
}

/// Bare call to an own instance method: directly in the method body
/// the receiver is `this` (`LoadThis`, `CodeGenerator.java:534-544`),
/// but inside a nested closure the instance scope is no longer the
/// enclosing scope (`base_index == scope_depth - 1` fails), so the
/// reference scope-searches (`findpropstrict` + `callproperty`)
/// instead of loading the closure's own `this`.
#[test]
fn bare_instance_call_in_nested_closure_scope_searches() {
    use swf::avm2::types::Op as Instruction;
    let prog = ash_asc_parser::parser::parse(
        "package {\npublic class Main {\n\
         public function helper():String { return \"x\"; }\n\
         public function run():String {\n\
         var inner:Function = function():String { return helper(); };\n\
         return helper() + inner();\n\
         }\n\
         public function Main() {}\n\
         }\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("UnifiedAbc must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    // Preceding-op kind for every `callproperty helper` in every body:
    // "this" (getlocal 0) vs "scope" (findpropstrict on the same name).
    let mut receivers = Vec::new();
    for body in &file.method_bodies {
        let mut r = swf::avm2::read::Reader::new(&body.code);
        let mut prev: Option<Instruction> = None;
        while let Ok(insn) = r.read_op() {
            if let Instruction::CallProperty { index, .. } = &insn
                && qname_parts(&file.constant_pool, *index).is_some_and(|(_, _, n)| n == "helper")
            {
                receivers.push(match &prev {
                    Some(Instruction::GetLocal { index: 0 }) => "this",
                    Some(Instruction::FindPropStrict { index: prev_idx }) => {
                        assert_eq!(
                            qname_parts(&file.constant_pool, *prev_idx)
                                .map(|(_, _, n)| n)
                                .as_deref(),
                            Some("helper"),
                            "scope receiver must search the callee name"
                        );
                        "scope"
                    }
                    other => panic!("unexpected receiver op before callproperty helper: {other:?}"),
                });
            }
            prev = Some(insn);
        }
    }
    assert!(
        receivers.contains(&"this"),
        "direct bare call must keep the this receiver: {receivers:?}"
    );
    assert!(
        receivers.contains(&"scope"),
        "nested-closure bare call must scope-search: {receivers:?}"
    );
    assert_eq!(
        receivers.len(),
        2,
        "exactly the direct and the closure helper calls: {receivers:?}"
    );
}
