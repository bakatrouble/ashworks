//! Namespace/order/qualification shapes verified on synthetic input:
//! package-internal namespace fallback, iinit field-init order, dotted
//! conversion calls, and class-body namespace definitions.

use super::emitter_helpers::{emit_src, prop_ops, qname_parts, ruffle_abc};
use abc::AbcFile;

/// Single-program emission (no sibling `namespace nsA;` unit indexed):
/// an unknown member attribute still resolves as that user namespace
/// (package-internal kind), matching the joint reference compile where
/// the defining unit is present (`NSHelp`/`nsA` shape).
#[test]
fn user_ns_attr_falls_back_when_unindexed() {
    use super::emitter_helpers::emit_src;
    use abc::constant_pool::{C_PACKAGE_INTERNAL_NS, Multiname};
    let src = "package {\npublic class NSHelp {\nnsA function getV():int { return 42; }\n}\n}\n";
    let (bytes, _) = emit_src(src);
    let file = AbcFile::decode(&bytes).expect("decode");
    let pool = &file.pool;
    let text =
        |idx: u32| -> String { String::from_utf8_lossy(&pool.strings[idx as usize]).into_owned() };
    let ns_text = |raw: u32| -> (u8, String) {
        let (kind, name) = pool.namespaces[raw as usize];
        (kind, text(name))
    };
    let found = pool.multinames.iter().any(|mn| match mn {
        Multiname::QName { ns, name } if text(*name) == "getV" => {
            ns_text(*ns) == (C_PACKAGE_INTERNAL_NS, "nsA".to_string())
        }
        _ => false,
    });
    assert!(
        found,
        "getV trait must carry the nsA package-internal namespace: {:?} {:?}",
        pool.namespaces, pool.multinames
    );
}

/// Op names of the (single) class `iinit` body, with property targets
/// resolved (`InitProperty(f)`), for ctor-entry order assertions.
fn iinit_op_names(src: &str) -> Vec<String> {
    use swf::avm2::types::Op as Instruction;
    let (bytes, _) = emit_src(src);
    let file = ruffle_abc(&bytes);
    let mi = file.instances[0].init_method.0;
    let body = file
        .method_bodies
        .iter()
        .find(|b| b.method.0 == mi)
        .expect("iinit body present");
    let pool = &file.constant_pool;
    let mut names = Vec::new();
    let mut r = swf::avm2::read::Reader::new(&body.code);
    while let Ok(insn) = r.read_op() {
        names.push(match insn {
            Instruction::GetLocal { .. } => "GetLocal".to_string(),
            Instruction::PushScope => "PushScope".to_string(),
            Instruction::FindPropStrict { .. } => "FindPropertyStrict".to_string(),
            Instruction::Construct { .. } => "Construct".to_string(),
            Instruction::InitProperty { index } => {
                let local = qname_parts(pool, index).map_or_else(String::new, |(_, _, n)| n);
                format!("InitProperty({local})")
            }
            Instruction::GetProperty { .. } => "GetProperty".to_string(),
            Instruction::ConstructSuper { .. } => "ConstructSuper".to_string(),
            Instruction::ReturnVoid => "ReturnVoid".to_string(),
            _ => "Other".to_string(),
        });
    }
    names
}

fn position(ops: &[String], want: &str) -> usize {
    ops.iter()
        .position(|op| op == want)
        .unwrap_or_else(|| panic!("{want} in {ops:?}"))
}

/// Non-constant field initializers run before the implicit super call in
/// the synthetic (no explicit constructor) iinit, matching the reference
/// `doCtorSetup` order (the `[Bindable]` `_bindingEventDispatcher`
/// initializer relies on this).
#[test]
fn implicit_iinit_field_init_precedes_super() {
    let ops = iinit_op_names(
        "package {\npublic class Main {\nprivate var f:Object = new Object();\npublic function getF():Object { return f; }\n}\n}\n",
    );
    assert!(
        position(&ops, "InitProperty(f)") < position(&ops, "ConstructSuper"),
        "field init must precede constructsuper in implicit iinit: {ops:?}"
    );
}

/// Same order for an explicit constructor without `super()`: field
/// initializers hoist before the implicit super call, body follows.
#[test]
fn explicit_iinit_field_init_precedes_implicit_super() {
    let ops = iinit_op_names(
        "package {\npublic class Main {\nprivate var f:Object = new Object();\npublic function Main() { out = f; }\npublic var out:Object;\n}\n}\n",
    );
    assert!(
        position(&ops, "InitProperty(f)") < position(&ops, "ConstructSuper"),
        "field init must precede constructsuper in explicit iinit: {ops:?}"
    );
}

/// A dotted conversion call (`flash.events.IEventDispatcher(this)`, the
/// `[Bindable]` dispatcher initializer) resolves to the qualified
/// multiname (`findpropstrict` + `callproperty`), never a member call
/// on a loaded `flash.events` chain.
#[test]
fn dotted_conversion_call_resolves_qualified() {
    let (bytes, _) = emit_src(
        "package {\npublic class Main {\nprivate var d:Object = new flash.events.EventDispatcher(flash.events.IEventDispatcher(this));\npublic function getD():Object { return d; }\n}\n}\n",
    );
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    assert!(
        ops.iter().any(|(o, k, u, n)| o == "call"
            && k == "Package"
            && u == "flash.events"
            && n == "IEventDispatcher"),
        "dotted conversion call missing: {ops:?}"
    );
    assert!(
        !ops.iter().any(|(_, _, _, n)| n == "flash" || n == "events"),
        "dotted conversion call must not load the package chain: {ops:?}"
    );
}

/// Class-body namespace definitions resolve statically to their
/// namespace value: `NS1 var` traits land in
/// `PackageInternal("Main/NS1")` and `NS1::x` accesses (bare or on
/// any receiver) use that QName directly — never a bare
/// `PackageInternal("NS1")` or the public-name fallback.
#[test]
fn class_namespace_def_qualifies_traits_and_accesses() {
    let (bytes, _stats) = emit_src(
        r#"package {
            public class Main {
                public namespace NS1;
                NS1 var nsv:String = "q";
                public function f(o:Object):String {
                    o.NS1::nsv = "z";
                    return NS1::nsv;
                }
                public function Main() {}
            }
        }"#,
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let trait_parts: Vec<_> = file.instances[0]
        .traits
        .iter()
        .filter_map(|t| qname_parts(pool, t.name))
        .collect();
    assert!(
        trait_parts
            .iter()
            .any(|p| p == &("PackageInternal".into(), "Main/NS1".into(), "nsv".into())),
        "NS1 member trait lands in the definition namespace: {trait_parts:?}"
    );
    assert!(
        !trait_parts.iter().any(|p| p.1 == "NS1"),
        "no bare-shorthand namespace remains: {trait_parts:?}"
    );
    let ops = prop_ops(&file);
    super::emitter_helpers::has_op(&ops, "get", "PackageInternal", "Main/NS1", "nsv");
    super::emitter_helpers::has_op(&ops, "set", "PackageInternal", "Main/NS1", "nsv");
}
