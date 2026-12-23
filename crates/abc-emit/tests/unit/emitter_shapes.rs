//! Namespace/order/qualification shapes verified on synthetic input:
//! package-internal namespace fallback, iinit field-init order, dotted
//! conversion calls, and class-body namespace definitions.

use super::emitter_fixtures::{emit_src, prop_ops, qname_parts, ruffle_abc};
use ash_abc_core::UnifiedAbc;

/// Single-program emission (no sibling `namespace nsA;` unit indexed):
/// an unknown member attribute still resolves as that user namespace
/// (package-internal kind), matching the joint reference compile where
/// the defining unit is present (`NSHelp`/`nsA` shape).
#[test]
fn user_ns_attr_falls_back_when_unindexed() {
    use super::emitter_fixtures::emit_src;
    use ash_abc_core::constant_pool::{C_PACKAGE_INTERNAL_NS, Multiname};
    let src = "package {\npublic class NSHelp {\nnsA function getV():int { return 42; }\n}\n}\n";
    let (bytes, _) = emit_src(src);
    let file = UnifiedAbc::decode(&bytes).expect("decode");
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

/// Non-constant field initializers hoist before the implicit super call
/// in both iinit shapes — the synthetic constructor (no explicit ctor)
/// and an explicit ctor without `super()` — matching the reference
/// `doCtorSetup` order (the `[Bindable]` `_bindingEventDispatcher`
/// initializer relies on this). Both spellings pin the same order, so
/// they share one parameterized test.
#[test]
fn iinit_field_init_precedes_super() {
    for (ctor, src) in [
        (
            "implicit iinit",
            "package {\npublic class Main {\nprivate var f:Object = new Object();\npublic function getF():Object { return f; }\n}\n}\n",
        ),
        (
            "explicit iinit",
            "package {\npublic class Main {\nprivate var f:Object = new Object();\npublic function Main() { out = f; }\npublic var out:Object;\n}\n}\n",
        ),
    ] {
        let ops = iinit_op_names(src);
        assert!(
            position(&ops, "InitProperty(f)") < position(&ops, "ConstructSuper"),
            "field init must precede constructsuper in {ctor}: {ops:?}"
        );
    }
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

/// A dotted class reference folds even when its head name binds as a
/// class member (`spark` member + `new spark.layouts.VerticalLayout()`):
/// Java folds compound names at parse time (`NodeFactory.java:1328-1384`),
/// so the reference is the qualified class, never a member chain on the
/// `spark` member (which read `layouts` off it at runtime).
#[test]
fn dotted_class_name_folds_despite_bound_root() {
    use ash_abc_core::constant_pool::Multiname;
    let (bytes, _) = emit_src(
        "package {\nimport spark.layouts.VerticalLayout;\npublic class Main {\npublic var spark:Object;\npublic function make():Object { return new spark.layouts.VerticalLayout(); }\n}\n}\n",
    );
    let own = UnifiedAbc::decode(&bytes).expect("decode");
    let pool = &own.pool;
    let text =
        |idx: u32| -> String { String::from_utf8_lossy(&pool.strings[idx as usize]).into_owned() };
    let qualified = pool.multinames.iter().any(|mn| match mn {
        Multiname::QName { ns, name } => {
            text(*name) == "VerticalLayout"
                && pool
                    .namespaces
                    .get(*ns as usize)
                    .is_some_and(|(kind, uri)| {
                        *kind == ash_abc_core::constant_pool::C_PACKAGE_NS
                            && text(*uri) == "spark.layouts"
                    })
        }
        _ => false,
    });
    assert!(qualified, "dotted class name must resolve qualified");
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    assert!(
        !ops.iter()
            .any(|(_, _, _, n)| n == "spark" || n == "layouts"),
        "must not load the package chain off the spark member: {ops:?}"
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
    super::emitter_fixtures::has_op(&ops, "get", "PackageInternal", "Main/NS1", "nsv");
    super::emitter_fixtures::has_op(&ops, "set", "PackageInternal", "Main/NS1", "nsv");
}
