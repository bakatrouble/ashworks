//! Receiver static typing: inherited/external member receivers
//! resolve through the base-chain harvest (GA operand shapes).

use super::emitter_helpers::{has_op, prop_ops, ruffle_abc};
use abc::{AbcFile, Emitter};

/// Inherited external getter receiver (`styleManager`-shaped): the
/// harvested return on the base chain types bare/`this.` receivers,
/// so calls resolve in the declaring interface's namespace. The stub
/// harvest returns short base names, like the real SWC harvest.
#[test]
fn inherited_library_getter_receiver_uses_declaring_namespace() {
    struct StubChains;
    impl abc::emitter::ClassChainSource for StubChains {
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
    let prog = asc_frontend::parser::parse(
        "package {\nimport demo.lib.App;\npublic class Main extends App {\npublic function run():void {\nsm.init();\nthis.sm.init();\n}\npublic function Main() {}\n}\n}\n",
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
    impl abc::emitter::ClassChainSource for StubChains {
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
    let prog = asc_frontend::parser::parse(
        "package {\nimport demo.lib.App;\npublic class Main extends App {\npublic function run():void { if (this.hasEventListener(\"x\")) { trace(1); } }\npublic function runStr():void { if (this.title()) { trace(2); } }\npublic function Main() {}\n}\n}\n",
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
