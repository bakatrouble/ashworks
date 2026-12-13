//! Receiver static typing: inherited/external member receivers
//! resolve through the base-chain harvest (GA operand shapes).

use super::emitter_helpers::{has_op, prop_ops, ruffle_abc};
use abc::Emitter;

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
