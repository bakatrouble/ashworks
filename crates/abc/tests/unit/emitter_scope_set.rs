//! Scope namespace sets: `use namespace` user namespaces enter the
//! set (segmented, URI-sorted), and `super` member accesses on an
//! `Object` superclass use the scope multiname with
//! `Protected("Object")`. Probe-verified against the reference.

use super::emitter_helpers::ruffle_abc;
use abc::Emitter;

fn emit_debug(src: &str) -> Vec<u8> {
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// All ns-set entries as `(kind_name, uri)` strings.
fn ns_set_entries(bytes: &[u8]) -> Vec<Vec<(String, String)>> {
    use swf::avm2::types::Namespace;
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let uri_of = |i: &swf::avm2::types::Index<String>| -> String {
        let idx = i.0;
        if idx == 0 {
            "<null>".to_string()
        } else {
            String::from_utf8_lossy(&pool.strings[idx as usize - 1]).to_string()
        }
    };
    let describe = |ns: &Namespace| -> (String, String) {
        match ns {
            Namespace::Namespace(i) => ("Namespace".into(), uri_of(i)),
            Namespace::Package(i) => ("Package".into(), uri_of(i)),
            Namespace::PackageInternal(i) => ("PackageInternal".into(), uri_of(i)),
            Namespace::Protected(i) => ("Protected".into(), uri_of(i)),
            Namespace::Explicit(i) => ("Explicit".into(), uri_of(i)),
            Namespace::StaticProtected(i) => ("StaticProtected".into(), uri_of(i)),
            Namespace::Private(i) => ("Private".into(), uri_of(i)),
        }
    };
    pool.namespace_sets
        .iter()
        .filter(|set| !set.is_empty())
        .map(|set| {
            set.iter()
                .map(|i| describe(&pool.namespaces[i.0 as usize - 1]))
                .collect()
        })
        .collect()
}

#[test]
fn user_namespace_enters_scope_set_sorted() {
    let bytes = emit_debug(
        "package {\npublic class Main {\npublic namespace NS2;\npublic namespace NS1;\n\
public function f(o:Object):Object { use namespace NS2; use namespace NS1; return o.x; }\n\
public function Main() {}\n}\n}\n",
    );
    let sets = ns_set_entries(&bytes);
    let seg3: Vec<String> = sets
        .iter()
        .flatten()
        .filter(|(kind, uri)| {
            kind.contains("PackageInternal")
                && (uri.is_empty() || uri == "Main/NS1" || uri == "Main/NS2")
        })
        .map(|(_, uri)| uri.clone())
        .collect();
    assert!(
        seg3.windows(2).any(|w| w == ["", "Main/NS1"]),
        "package-internal segment sorted with user namespaces: {sets:?}"
    );
    assert!(
        seg3.windows(2).any(|w| w == ["Main/NS1", "Main/NS2"]),
        "user namespaces URI-sorted: {sets:?}"
    );
}

#[test]
fn scope_set_interns_file_private_before_builtin() {
    // Reference encounter order at first scope-set build: file-private
    // namespace, then the PackageInternal segment, then builtin.
    let bytes = emit_debug(
        "package {\npublic class Main {\npublic function f(o:Object):Object { return o.x; }\n\
public function Main() {}\n}\n}\n",
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let kinds: Vec<String> = pool.namespaces.iter().map(|ns| format!("{ns:?}")).collect();
    let pos = |needle: &str| kinds.iter().position(|k| k.contains(needle)).unwrap();
    let privates: Vec<usize> = kinds
        .iter()
        .enumerate()
        .filter(|(_, k)| k.starts_with("Private"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(privates.len(), 2, "two private entries: {kinds:?}");
    let builtin = kinds
        .iter()
        .position(|k| k.starts_with("Namespace("))
        .unwrap_or_else(|| panic!("builtin namespace present: {kinds:?}"));
    assert!(
        privates[1] < builtin,
        "file-private ({}) before builtin ({builtin}): {kinds:?}",
        privates[1]
    );
    let _ = pos;
}

/// ASC `makeNamespaceSet` uses a `TreeSet`: stored ns_sets are
/// ascending namespace index, deduped.
#[test]
fn ns_sets_stored_ascending_by_index() {
    let bytes = emit_debug(
        "package {\npublic class Main {\n\
public function f(o:Object):Object { return o.x; }\n\
public function Main() {}\n}\n}\n",
    );
    let file = ruffle_abc(&bytes);
    let mut checked = 0;
    for set in &file.constant_pool.namespace_sets {
        if set.len() < 2 {
            continue;
        }
        checked += 1;
        let raw: Vec<u32> = set.iter().map(|i| i.0).collect();
        let mut sorted = raw.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(raw, sorted, "ns_set stored ascending deduped");
    }
    assert!(checked > 0, "fixture builds a multi-element scope set");
}

/// Inside nested closures the reference types `this` untyped:
/// this-member loads and stores take the scope-set multiname.
#[test]
fn nested_closure_this_uses_scope_set() {
    let bytes = emit_debug(
        "package {\npublic class Main {\n\
public var fld:String;\n\
public function f():String {\n\
var g = function():String { var x:String = this.fld; this.fld = x; return x; };\n\
return g();\n\
}\n\
public function Main() {}\n}\n}\n",
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let fld_pos = pool
        .strings
        .iter()
        .position(|b| b.as_slice() == b"fld")
        .expect("fld string");
    let fld_name = u32::try_from(fld_pos + 1).expect("small pool");
    let scope_mn = pool
        .multinames
        .iter()
        .position(|m| matches!(m, swf::avm2::types::Multiname::Multiname { name, .. } if name.0 == fld_name))
        .expect("scope multiname for fld");
    let mn_byte = u8::try_from(scope_mn + 1).expect("small pool");
    let closure_uses = file.method_bodies.iter().any(|b| {
        b.code.windows(2).any(|w| w == [0x66, mn_byte])
            && b.code.windows(2).any(|w| w == [0x61, mn_byte])
    });
    assert!(
        closure_uses,
        "closure body get/setproperty via scope multiname"
    );
}

/// File-private ticket: an Object-only class materializes the
/// namespace before any superclass-chain loads (`$1`); deeper chains
/// keep the `$30` size class. Generated-unit kinds seed before the
/// chain rule: FlexInit/Styles sources take `$0`, the SystemManager
/// loader wrapper `$1`, the FlexModuleFactory subclass `$2`.
#[test]
fn file_private_ticket_by_chain() {
    use abc::Emitter;
    let emit = |src: &str, source: &str| -> Vec<String> {
        let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
        let mut em = Emitter::new();
        em.set_debug(true);
        em.set_source_name(Some(source.to_string()));
        em.emit_program(&prog).expect("fixture must emit");
        let file = ruffle_abc(&em.finish());
        let pool = &file.constant_pool;
        pool.namespaces
            .iter()
            .filter_map(|ns| match ns {
                swf::avm2::types::Namespace::Private(i) => Some(
                    String::from_utf8_lossy(&pool.strings[(i.0 as usize).saturating_sub(1)])
                        .into_owned(),
                ),
                _ => None,
            })
            .collect()
    };
    let plain_src = "package {\npublic class Main {\n\
public function f(o:Object):Object { return o.x; }\n\
public function Main() {}\n}\n}\n";
    let plain = emit(plain_src, "Main.as");
    assert!(
        plain.iter().any(|u| u == "Main.as$1"),
        "Object-only ticket $1: {plain:?}"
    );
    let deep_src = "package {\nimport flash.display.Sprite;\npublic class Main extends Sprite {\n\
public function f(o:Object):Object { return o.x; }\n\
public function Main() {}\n}\n}\n";
    let deep = emit(deep_src, "Main.as");
    assert!(
        deep.iter().any(|u| u == "Main.as$30"),
        "Sprite-chain ticket $30: {deep:?}"
    );
    // Generated kinds win over the chain rule in both directions.
    let flexinit = emit(plain_src, "_App_FlexInit-generated.as");
    assert!(
        flexinit.iter().any(|u| u == "_App_FlexInit-generated.as$0"),
        "FlexInit ticket $0: {flexinit:?}"
    );
    let sm = emit(deep_src, "_App_mx_managers_SystemManager.as");
    assert!(
        sm.iter()
            .any(|u| u == "_App_mx_managers_SystemManager.as$1"),
        "SystemManager ticket $1: {sm:?}"
    );
    let styles = emit(deep_src, "_App_Styles.as");
    assert!(
        styles.iter().any(|u| u == "_App_Styles.as$0"),
        "Styles ticket $0: {styles:?}"
    );
    let fm = emit(deep_src, "Main_mx_core_FlexModuleFactory.as");
    assert!(
        fm.iter()
            .any(|u| u == "Main_mx_core_FlexModuleFactory.as$2"),
        "FlexModuleFactory ticket $2: {fm:?}"
    );
}

/// Bare member names inside nested closures resolve through the
/// captured scope chain (`findpropstrict` load/store), not `this`;
/// method-level bare access stays on `this`.
#[test]
fn bare_member_in_closure_uses_scope_search() {
    let bytes = emit_debug(
        "package {\npublic class Main {\n\
public var fld:String;\n\
public function f():String {\n\
var g = function():String { fld = \"z\"; return fld; };\n\
return g();\n\
}\n\
public function Main() {}\n}\n}\n",
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let fld_name = pool
        .strings
        .iter()
        .position(|b| b.as_slice() == b"fld")
        .expect("fld string");
    let fld_mn = pool
        .multinames
        .iter()
        .position(|m| {
            matches!(m, swf::avm2::types::Multiname::QName { name, .. } if (name.0 as usize) == fld_name + 1)
        })
        .expect("fld qname");
    let mn_byte = u8::try_from(fld_mn + 1).expect("small pool");
    let closure_searches = file.method_bodies.iter().any(|b| {
        b.code.windows(2).any(|w| w == [0x5e, mn_byte])
            && b.code.windows(2).any(|w| w == [0x68, mn_byte])
    });
    assert!(
        closure_searches,
        "closure bare store findpropstrict+initproperty on fld qname"
    );
}

/// Wildcard-import packages join the scope set (`Package(pkg)`);
/// explicit imports do not.
#[test]
fn wildcard_imports_join_scope_set() {
    let wild = emit_debug(
        "package {\nimport flash.utils.*;\nimport flash.system.*;\npublic class Main {\n\
public function f(o:Object):Object { return o.x; }\n\
public function Main() {}\n}\n}\n",
    );
    let sets = ns_set_entries(&wild);
    assert!(
        sets.iter().any(|set| {
            set.contains(&("Package".into(), "flash.utils".into()))
                && set.contains(&("Package".into(), "flash.system".into()))
        }),
        "wildcard packages in scope set: {sets:?}"
    );
    let expl = emit_debug(
        "package {\nimport flash.utils.Dictionary;\npublic class Main {\n\
public function f(o:Object):Object { return o.x; }\n\
public function Main() {}\n}\n}\n",
    );
    let sets = ns_set_entries(&expl);
    assert!(
        !sets
            .iter()
            .any(|set| set.contains(&("Package".into(), "flash.utils".into()))),
        "explicit import not in scope set: {sets:?}"
    );
}

/// Runtime-namespace loads unfold to the
/// `findpropstrict`+`getproperty` pair inside `[Mixin]` classes and
/// for imported (foreign) namespaces in any class; locally defined
/// namespaces keep the single `getlex` (probe-pinned).
#[test]
fn mixin_ns_load_unfolds_pair() {
    let emit = |mixin: bool| -> Vec<u8> {
        let attr = if mixin { "[Mixin]\n" } else { "" };
        emit_debug(&format!(
            "package {{\nimport mx.effects.EffectManager;\nimport mx.core.mx_internal;\n\
{attr}public class Main {{\n\
public static function init():void {{ EffectManager.mx_internal::registerEffectTrigger(\"a\", \"b\"); }}\n\
public function Main() {{}}\n}}\n}}\n"
        ))
    };
    let mn_of = |bytes: &[u8]| -> u32 {
        let file = ruffle_abc(bytes);
        let pool = &file.constant_pool;
        let name_pos = pool
            .strings
            .iter()
            .position(|b| b.as_slice() == b"mx_internal")
            .expect("mx_internal string");
        let idx = pool
            .multinames
            .iter()
            .position(|m| {
                matches!(m, swf::avm2::types::Multiname::QName { name, .. } if (name.0 as usize) == name_pos + 1)
            })
            .expect("mx_internal qname");
        u32::try_from(idx + 1).expect("small pool")
    };
    let has_pair = |bytes: &[u8]| -> bool {
        let file = ruffle_abc(bytes);
        let mn = mn_of(bytes);
        let byte = u8::try_from(mn).unwrap_or(0xff);
        file.method_bodies
            .iter()
            .any(|b| b.code.windows(4).any(|w| w == [0x5d, byte, 0x66, byte]))
    };
    let has_single = |bytes: &[u8]| -> bool {
        let file = ruffle_abc(bytes);
        let mn = mn_of(bytes);
        let byte = u8::try_from(mn).unwrap_or(0xff);
        file.method_bodies
            .iter()
            .any(|b| b.code.windows(2).any(|w| w == [0x60, byte]))
    };
    let mixin_bytes = emit(true);
    assert!(has_pair(&mixin_bytes), "[Mixin] ns load unfolds to pair");
    // Foreign (imported) namespace in a regular class: pair as well.
    let regular_bytes = emit(false);
    assert!(
        has_pair(&regular_bytes),
        "foreign ns load unfolds to pair in regular class"
    );
    // Locally defined namespace in a regular class: single getlex.
    let local_bytes = emit_debug(
        "package {\npublic class Main {\npublic namespace ns;\nns var x:int;\n\
public function f():int { return ns::x; }\npublic function Main() {}\n}\n}\n",
    );
    let file = ruffle_abc(&local_bytes);
    let pool = &file.constant_pool;
    let name_pos = pool
        .strings
        .iter()
        .position(|b| b.as_slice() == b"ns")
        .expect("ns string");
    let ns_mn = pool
        .multinames
        .iter()
        .position(|m| {
            matches!(m, swf::avm2::types::Multiname::QName { name, .. } if (name.0 as usize) == name_pos + 1)
        })
        .expect("ns qname");
    let mn_byte = u8::try_from(ns_mn + 1).expect("small pool");
    let has_pair = file.method_bodies.iter().any(|b| {
        b.code
            .windows(4)
            .any(|w| w == [0x5d, mn_byte, 0x66, mn_byte])
    });
    assert!(!has_pair, "local ns load keeps single getlex (no pair)");
}

#[test]
fn super_call_on_object_uses_protected_object_set() {
    let bytes = emit_debug(
        "package {\npublic class Main {\n\
public function f():String { return super.toString(); }\n\
public function Main() {}\n}\n}\n",
    );
    let sets = ns_set_entries(&bytes);
    assert!(
        sets.iter().any(|set| {
            set.iter()
                .any(|(kind, uri)| kind.contains("Protected") && uri == "Object")
        }),
        "super scope set carries Protected(Object): {sets:?}"
    );
}
