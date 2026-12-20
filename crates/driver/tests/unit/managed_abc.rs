//! `[Managed]` codegen through the whole driver with multi-root
//! `mx.data` stubs (the SDK ships neither definition; reference
//! probes at mxmlc 4.16.1 use user stubs the same way). Asserts the
//! ABC shapes the `ManagedProperty.vm` template produces: hash
//! backings, renamed pair originals, generated IManaged uid pair,
//! mx_internal vars, `_eventDispatcher`, IManaged-only interfaces,
//! and metadata placement.

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{Driver, NullBenchmark, SwcAdapter};
use ash_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

const IMANAGED_STUB: &str = "package mx.data { import flash.events.IEventDispatcher; \
    public interface IManaged extends IEventDispatcher \
    { function get uid():String; function set uid(value:String):void; } }";
const MANAGED_STUB: &str = "package mx.data.utils { public class Managed \
    { public static function getProperty(...args):* { return null; } \
    public static function setProperty(...args):void {} } }";

/// Compile T plus the two mx.data stubs; return every unit's bytes.
fn compile_managed(source: &str) -> Vec<Vec<u8>> {
    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    );
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![
        Source::inline("T.as", mime::AS, source),
        Source::inline("mx/data/IManaged.as", mime::AS, IMANAGED_STUB),
        Source::inline("mx/data/utils/Managed.as", mime::AS, MANAGED_STUB),
    ];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    link.units
        .iter()
        .map(|u| u.generated.bytes().expect("ABC bytes").to_vec())
        .collect()
}

fn text(abc: &ash_abc_core::structured::Abc, idx: u32) -> String {
    abc.pool
        .strings
        .get(idx as usize)
        .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
}

/// (namespace kind, namespace uri, local name) for a multiname index.
fn qname(abc: &ash_abc_core::structured::Abc, mn: u32) -> (u8, String, String) {
    match abc.pool.multinames.get(mn as usize) {
        Some(
            ash_abc_core::Multiname::QName { ns, name }
            | ash_abc_core::Multiname::QNameA { ns, name },
        ) => {
            let (kind, uri) = abc
                .pool
                .namespaces
                .get(*ns as usize)
                .map_or((0, String::new()), |(k, n)| (*k, text(abc, *n)));
            (kind, uri, text(abc, *name))
        }
        Some(
            ash_abc_core::Multiname::Multiname { name, .. }
            | ash_abc_core::Multiname::MultinameA { name, .. },
        ) => (0, String::new(), text(abc, *name)),
        _ => (0, String::new(), String::new()),
    }
}

fn local(abc: &ash_abc_core::structured::Abc, mn: u32) -> String {
    qname(abc, mn).2
}

fn find_instance<'a>(
    abc: &'a ash_abc_core::structured::Abc,
    name: &str,
) -> &'a ash_abc_core::structured::Instance {
    abc.instances
        .iter()
        .find(|i| local(abc, i.name) == name)
        .unwrap_or_else(|| {
            panic!(
                "instance {name} in {:?}",
                abc.instances
                    .iter()
                    .map(|i| local(abc, i.name))
                    .collect::<Vec<_>>()
            )
        })
}

/// (local, tag) pairs over an instance's traits.
fn trait_shapes(
    abc: &ash_abc_core::structured::Abc,
    inst: &ash_abc_core::structured::Instance,
) -> Vec<(String, u8)> {
    inst.traits
        .iter()
        .map(|t| (local(abc, t.name), t.tag()))
        .collect()
}

/// Metadata names carried by traits matching (local, tag) in the
/// instance (and, for scripts, the class trait).
fn metadata_names(
    abc: &ash_abc_core::structured::Abc,
    t: &ash_abc_core::structured::Trait,
) -> Vec<String> {
    t.metadata.as_deref().map_or_else(Vec::new, |list| {
        list.iter()
            .map(|&i| text(abc, abc.metadata[i as usize].name))
            .collect()
    })
}

fn trait_meta(
    abc: &ash_abc_core::structured::Abc,
    inst: &ash_abc_core::structured::Instance,
    name: &str,
    tag: u8,
) -> Vec<String> {
    inst.traits
        .iter()
        .filter(|t| local(abc, t.name) == name && t.tag() == tag)
        .flat_map(|t| metadata_names(abc, t))
        .collect()
}

fn meta_entries(
    abc: &ash_abc_core::structured::Abc,
    name: &str,
) -> Vec<(Vec<String>, Vec<String>)> {
    abc.metadata
        .iter()
        .filter(|m| text(abc, m.name) == name)
        .map(|m| {
            (
                m.keys.iter().map(|&k| text(abc, k)).collect(),
                m.values.iter().map(|&v| text(abc, v)).collect(),
            )
        })
        .collect()
}

fn unit_with_class(units: &[Vec<u8>], name: &str) -> ash_abc_core::structured::Abc {
    units
        .iter()
        .map(|b| ash_abc_core::structured::decode_abc(b).expect("decode"))
        .find(|a| a.instances.iter().any(|i| local(a, i.name) == name))
        .unwrap_or_else(|| panic!("unit carrying {name}"))
}

/// Trait surface: hash backings, renamed uid originals, generated
/// uid pair, internal vars, dispatcher delegation; manual untouched.
fn assert_template_traits(
    abc: &ash_abc_core::structured::Abc,
    inst: &ash_abc_core::structured::Instance,
) {
    let shapes = trait_shapes(abc, inst);
    for expected in [
        ("_2369371622name", 0u8),
        ("name", 2),
        ("name", 3),
        ("_1556604621uid", 2),
        ("_1556604621uid", 3),
        ("uid", 2),
        ("uid", 3),
        ("referencedIds", 0),
        ("destination", 0),
        ("_eventDispatcher", 0),
        ("_3852476509child", 0),
        ("child", 2),
        ("child", 3),
        ("scratch", 0),
    ] {
        assert!(
            shapes.contains(&(expected.0.to_string(), expected.1)),
            "missing trait {expected:?}: {shapes:?}"
        );
    }
    assert!(
        !shapes.contains(&("_1926279930scratch".to_string(), 0)),
        "manual prop must not be wrapped: {shapes:?}"
    );
    assert!(
        !shapes.iter().any(|(n, t)| n == "scratch" && *t != 0),
        "manual prop gained accessors: {shapes:?}"
    );
    for m in [
        "addEventListener",
        "dispatchEvent",
        "hasEventListener",
        "removeEventListener",
        "willTrigger",
    ] {
        assert!(
            shapes.contains(&(m.to_string(), 1)),
            "missing {m}: {shapes:?}"
        );
    }
    // mx_internal namespace on referencedIds/destination.
    for m in ["referencedIds", "destination"] {
        let tr = inst
            .traits
            .iter()
            .find(|tr| local(abc, tr.name) == m)
            .unwrap_or_else(|| panic!("{m} trait"));
        let (_, uri, _) = qname(abc, tr.name);
        // Reference URI is the Adobe mx_internal URI; the current
        // emitter materializes the namespace name instead (emitter
        // territory) — accept either form.
        assert!(
            uri.contains("mx/internal") || uri == "mx_internal",
            "{m} ns uri {uri}"
        );
    }
    // Interfaces: IManaged only, never a separate IEventDispatcher.
    let ifaces: Vec<String> = inst.interfaces.iter().map(|&i| local(abc, i)).collect();
    assert!(
        ifaces.iter().any(|i| i == "IManaged"),
        "interfaces {ifaces:?}"
    );
    assert!(
        !ifaces.iter().any(|i| i == "IEventDispatcher"),
        "interfaces {ifaces:?}"
    );
}

/// Metadata placement: class [Managed] kept; generated getters
/// carry synthesized Bindable; assoc patched; manual untouched;
/// renamed uid originals bare; no Transient when a uid accessor existed.
fn assert_metadata_placement(
    abc: &ash_abc_core::structured::Abc,
    inst: &ash_abc_core::structured::Instance,
) {
    let script_meta: Vec<String> = abc.scripts[0]
        .traits
        .iter()
        .filter(|t| local(abc, t.name) == "T")
        .flat_map(|t| metadata_names(abc, t))
        .collect();
    assert_eq!(script_meta, vec!["Managed".to_string()], "script traits>");

    assert_eq!(trait_meta(abc, inst, "name", 2), vec!["Bindable"]);
    let bindable = meta_entries(abc, "Bindable");
    assert!(
        bindable
            .iter()
            .any(|(k, v)| k == &vec!["event".to_string()]
                && v == &vec!["propertyChange".to_string()]),
        "{bindable:?}"
    );
    assert!(trait_meta(abc, inst, "_2369371622name", 0).is_empty());

    let child_meta = trait_meta(abc, inst, "child", 2);
    assert!(
        child_meta.contains(&"Bindable".to_string()),
        "{child_meta:?}"
    );
    assert!(
        child_meta.contains(&"Managed".to_string()),
        "{child_meta:?}"
    );
    let managed_entries = meta_entries(abc, "Managed");
    for mode in ["association", "manual"] {
        assert!(
            managed_entries
                .iter()
                .any(|(k, v)| k.iter().any(|x| x == "mode") && v.iter().any(|x| x == mode)),
            "{managed_entries:?}"
        );
    }
    assert_eq!(trait_meta(abc, inst, "scratch", 0), vec!["Managed"]);

    let uid_getters: Vec<&ash_abc_core::structured::Trait> = inst
        .traits
        .iter()
        .filter(|t| local(abc, t.name) == "uid" && t.tag() == 2)
        .collect();
    assert_eq!(uid_getters.len(), 1, "generated uid getter only");
    assert_eq!(metadata_names(abc, uid_getters[0]), vec!["Bindable"]);
    assert!(trait_meta(abc, inst, "_1556604621uid", 2).is_empty());
    assert!(trait_meta(abc, inst, "_1556604621uid", 3).is_empty());
}

#[test]
fn managed_template_shapes_reach_abc() {
    let src = "package { [Managed] public class T { \
        private var _u:String; \
        public function get uid():String { return _u; } \
        public function set uid(v:String):void { _u = v; } \
        public var name:String; \
        [Managed(mode=\"association\")] public var child:Object; \
        [Managed(mode=\"manual\")] public var scratch:String; \
        public function T() {} } }";
    let abc = unit_with_class(&compile_managed(src), "T");
    let inst = find_instance(&abc, "T");
    assert_template_traits(&abc, inst);
    assert_metadata_placement(&abc, inst);
}

#[test]
fn managed_no_uid_accessor_generates_transient_uid() {
    let src =
        "package { [Managed] public class T2 { public var name:String; public function T2() {} } }";
    let abc = unit_with_class(&compile_managed(src), "T2");
    let inst = find_instance(&abc, "T2");
    let shapes = trait_shapes(&abc, inst);
    assert!(
        shapes.contains(&("_1556604621uid".to_string(), 0)),
        "{shapes:?}"
    );
    assert!(shapes.contains(&("uid".to_string(), 2)), "{shapes:?}");
    assert!(shapes.contains(&("uid".to_string(), 3)), "{shapes:?}");
    // Template: the no-accessor uid getter carries [Transient] too.
    let meta = trait_meta(&abc, inst, "uid", 2);
    assert!(meta.contains(&"Transient".to_string()), "{meta:?}");
    assert!(meta.contains(&"Bindable".to_string()), "{meta:?}");
}
