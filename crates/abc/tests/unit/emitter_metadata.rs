//! Emitter metadata table + trait attachment (mirrors
//! `ActionBlockEmitter.addMetadataInfo`): entry shapes, reverse
//! source order, dedup, Flex `Embed` stripping, debug go-to entries.

use super::emitter_helpers::emit_src;
use abc::structured::{Abc, Trait, decode_abc};
use abc::{Emitter, emit_program};
use asc_frontend::parser::parse;

fn decoded(src: &str) -> (Vec<u8>, Abc) {
    let (bytes, _stats) = emit_src(src);
    let abc = decode_abc(&bytes).expect("structured decode");
    (bytes, abc)
}

pub(super) fn pool_str(abc: &Abc, idx: u32) -> String {
    abc.pool
        .strings
        .get(idx as usize)
        .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
}

fn trait_name_str(abc: &Abc, t: &Trait) -> String {
    match abc.pool.multinames.get(t.name as usize) {
        Some(abc::Multiname::QName { name, .. } | abc::Multiname::QNameA { name, .. }) => {
            pool_str(abc, *name)
        }
        other => panic!("trait name mn must be a QName, got {other:?}"),
    }
}

pub(super) fn find_trait<'a>(abc: &'a Abc, traits: &'a [Trait], name: &str) -> &'a Trait {
    traits
        .iter()
        .find(|t| trait_name_str(abc, t) == name)
        .unwrap_or_else(|| panic!("trait {name} not found"))
}

/// Metadata entry names attached to one trait, in trait order.
fn meta_names(abc: &Abc, t: &Trait) -> Vec<String> {
    let Some(list) = &t.metadata else {
        return Vec::new();
    };
    list.iter()
        .map(|&i| pool_str(abc, abc.metadata[i as usize].name))
        .collect()
}

fn entry_strings(abc: &Abc, idx: usize) -> (String, Vec<String>, Vec<String>) {
    let e = &abc.metadata[idx];
    (
        pool_str(abc, e.name),
        e.keys.iter().map(|&k| pool_str(abc, k)).collect(),
        e.values.iter().map(|&v| pool_str(abc, v)).collect(),
    )
}

#[test]
fn swf_class_metadata_entry_and_script_trait() {
    let src =
        r#"package { [SWF(width="100", height="200")] public class C { public function C() {} } }"#;
    let (_bytes, stats) = emit_src(src);
    assert_eq!(stats.metadata, 1);
    let (_b, abc) = decoded(src);
    assert_eq!(abc.metadata.len(), 1);
    let (name, keys, values) = entry_strings(&abc, 0);
    assert_eq!(name, "SWF");
    assert_eq!(keys, vec!["width", "height"]);
    assert_eq!(values, vec!["100", "200"]);
    let t = find_trait(&abc, &abc.scripts[0].traits, "C");
    assert!(t.has_metadata(), "class script trait must carry the flag");
    assert_eq!(t.metadata, Some(vec![0]));
}

#[test]
fn user_metadata_attaches_in_reverse_source_order() {
    let src = r#"package {
[A1]
[A2]
public class C {
[M1]
[M2(k="v")]
[M3]
public var x:int;
}
}"#;
    let (_b, abc) = decoded(src);
    // Table order follows trait emission: itraits before the script
    // trait, each list reversed from source order.
    let table: Vec<String> = abc
        .metadata
        .iter()
        .map(|e| pool_str(&abc, e.name))
        .collect();
    assert_eq!(table, vec!["M3", "M2", "M1", "A2", "A1"]);
    let x = find_trait(&abc, &abc.instances[0].traits, "x");
    assert_eq!(meta_names(&abc, x), vec!["M3", "M2", "M1"]);
    let c = find_trait(&abc, &abc.scripts[0].traits, "C");
    assert_eq!(meta_names(&abc, c), vec!["A2", "A1"]);
    let (name, keys, values) = entry_strings(&abc, 1);
    assert_eq!(name, "M2");
    assert_eq!(keys, vec!["k".to_string()]);
    assert_eq!(values, vec!["v".to_string()]);
}

#[test]
fn identical_entries_dedup_across_traits() {
    let src = r#"package { public class C {
[Bindable(event="change")]
public var a:int;
[Bindable(event="change")]
public var b:int;
[Bindable(event="other")]
public var c:int;
} }"#;
    let (_b, abc) = decoded(src);
    assert_eq!(abc.metadata.len(), 2, "identical entries share one slot");
    let traits = &abc.instances[0].traits;
    let a = find_trait(&abc, traits, "a");
    let b = find_trait(&abc, traits, "b");
    let c = find_trait(&abc, traits, "c");
    assert_eq!(a.metadata, Some(vec![0]));
    assert_eq!(b.metadata, Some(vec![0]));
    assert_eq!(c.metadata, Some(vec![1]));
}

#[test]
fn keyless_items_use_zero_key_index() {
    let src = r#"package { public class C { [Foo("pos", 42)] public var x:int; } }"#;
    let (_b, abc) = decoded(src);
    let e = &abc.metadata[0];
    assert_eq!(e.keys, vec![0, 0]);
    assert_eq!(pool_str(&abc, e.values[0]), "pos");
    assert_eq!(pool_str(&abc, e.values[1]), "42");
}

#[test]
fn method_static_and_accessor_attachment() {
    let src = "package { public class C {
private var _g:int;
[Foo]
public static function sf():void {}
[Bar]
public function m():void {}
[Baz]
public function get g():int { return _g; }
public function set g(v:int):void { _g = v; }
} }";
    let (_b, abc) = decoded(src);
    let sf = find_trait(&abc, &abc.classes[0].traits, "sf");
    assert_eq!(meta_names(&abc, sf), vec!["Foo"]);
    let traits = &abc.instances[0].traits;
    assert_eq!(meta_names(&abc, find_trait(&abc, traits, "m")), vec!["Bar"]);
    assert_eq!(meta_names(&abc, find_trait(&abc, traits, "g")), vec!["Baz"]);
    let setter = find_trait(&abc, traits, "g");
    let setter = traits
        .iter()
        .filter(|t| trait_name_str(&abc, t) == "g")
        .nth(1)
        .unwrap_or(setter);
    assert_eq!(setter.tag(), 3, "second g trait is the setter");
    assert_eq!(setter.metadata, None);
    assert!(!setter.has_metadata());
}

#[test]
fn interface_metadata_attaches_to_members_and_script_trait() {
    let src = "package {
[FooIface]
public interface I {
[FooM]
function m():void;
[FooG]
function get g():int;
}
}";
    let (_b, abc) = decoded(src);
    let table: Vec<String> = abc
        .metadata
        .iter()
        .map(|e| pool_str(&abc, e.name))
        .collect();
    assert_eq!(table, vec!["FooM", "FooG", "FooIface"]);
    let traits = &abc.instances[0].traits;
    assert_eq!(
        meta_names(&abc, find_trait(&abc, traits, "m")),
        vec!["FooM"]
    );
    assert_eq!(
        meta_names(&abc, find_trait(&abc, traits, "g")),
        vec!["FooG"]
    );
    let i = find_trait(&abc, &abc.scripts[0].traits, "I");
    assert_eq!(meta_names(&abc, i), vec!["FooIface"]);
}

#[test]
fn ctor_namespace_and_nested_body_metadata_are_dropped() {
    let src = "package { public class C {
[FooNs]
public namespace nsx;
[FooCtor]
public function C() {}
public function m():void {
[FooInner]
function inner():void {}
inner();
}
} }";
    let (_b, abc) = decoded(src);
    assert!(
        abc.metadata.is_empty(),
        "ctor/namespace/nested annotations must not emit: {:?}",
        abc.metadata
            .iter()
            .map(|e| pool_str(&abc, e.name))
            .collect::<Vec<_>>()
    );
}

#[test]
fn multi_binding_var_carries_metadata_on_both_traits() {
    let src = "package { public class C { [Bar] public var b:int, c:int; } }";
    let (_b, abc) = decoded(src);
    assert_eq!(abc.metadata.len(), 1);
    let traits = &abc.instances[0].traits;
    assert_eq!(find_trait(&abc, traits, "b").metadata, Some(vec![0]));
    assert_eq!(find_trait(&abc, traits, "c").metadata, Some(vec![0]));
}

#[test]
fn strip_embed_filters_entry_but_keeps_empty_flag() {
    let annotated =
        r#"package { public class C { [Embed(source="zzembed")] public var pic:Class; } }"#;
    let plain = "package { public class C { public var pic:Class; } }";
    let prog = parse(annotated).expect("fixture must parse");
    let (kept, _stats) = emit_program(&prog).expect("fixture must emit");
    let kept_abc = decode_abc(&kept).expect("decode");
    assert_eq!(kept_abc.metadata.len(), 1, "pure-ASC emission keeps Embed");
    assert_eq!(pool_str(&kept_abc, kept_abc.metadata[0].name), "Embed");

    let mut em = Emitter::new();
    em.set_strip_embed_metadata(true);
    em.emit_program(&prog).expect("fixture must emit");
    let stripped = em.finish();
    let stripped_abc = decode_abc(&stripped).expect("decode");
    assert!(stripped_abc.metadata.is_empty(), "Embed entry filtered");
    let pic = find_trait(&stripped_abc, &stripped_abc.instances[0].traits, "pic");
    assert!(
        pic.has_metadata(),
        "empty-but-non-null list keeps the metadata flag"
    );
    assert_eq!(pic.metadata, None, "empty flag list decodes to None");
    let (plain_bytes, _s) = emit_src(plain);
    assert_eq!(
        stripped.len(),
        plain_bytes.len() + 1,
        "only the zero metadata count byte is added"
    );
    let strings: Vec<String> = stripped_abc
        .pool
        .strings
        .iter()
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect();
    for banned in ["Embed", "zzembed", "source"] {
        assert!(
            !strings.iter().any(|s| s == banned),
            "filtered metadata string {banned} leaked into pool: {strings:?}"
        );
    }
}

#[test]
fn debug_mode_synthesizes_go_to_help_entries() {
    let src =
        "package {\n[A1]\npublic class C {\n[M1]\npublic var x:int;\npublic function C() {}\n}\n}";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let abc = decode_abc(&bytes).expect("decode");
    let x = find_trait(&abc, &abc.instances[0].traits, "x");
    assert_eq!(meta_names(&abc, x), vec!["M1", "__go_to_definition_help"]);
    let x_go = &abc.metadata[x.metadata.as_ref().expect("list")[1] as usize];
    assert_eq!(pool_str(&abc, x_go.keys[0]), "pos");
    let x_pos = src.find("x:int").expect("x name offset");
    assert_eq!(pool_str(&abc, x_go.values[0]), x_pos.to_string());

    let c = find_trait(&abc, &abc.scripts[0].traits, "C");
    assert_eq!(
        meta_names(&abc, c),
        vec![
            "A1",
            "__go_to_ctor_definition_help",
            "__go_to_definition_help"
        ]
    );
    let ctor_pos = src.find("function C").expect("ctor offset") + "function ".len();
    let ctor_go = &abc.metadata[c.metadata.as_ref().expect("list")[1] as usize];
    assert_eq!(pool_str(&abc, ctor_go.values[0]), ctor_pos.to_string());
}

/// AST-generated units (Java MXML documents under the default
/// `generateAbstractSyntaxTree`, `CompilerConfiguration.java:3132`)
/// carry definition position 0, so every synthesized go-to entry
/// records `pos="0"` and dedups to one shared entry per kind.
#[test]
fn go_to_pos_zero_for_ast_generated_units() {
    let src = "package {\npublic class C {\npublic var x:int;\npublic function C() {}\n}\n}";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_go_to_pos_zero(true);
    em.emit_program(&prog).expect("fixture must emit");
    let abc = decode_abc(&em.finish()).expect("decode");
    let go: Vec<&abc::structured::Metadata> = abc
        .metadata
        .iter()
        .filter(|m| {
            let n = pool_str(&abc, m.name);
            n == "__go_to_definition_help" || n == "__go_to_ctor_definition_help"
        })
        .collect();
    assert_eq!(go.len(), 2, "expected one deduped entry per kind: {go:?}");
    for m in go {
        assert_eq!(pool_str(&abc, m.values[0]), "0");
    }
}

#[test]
fn debug_mode_without_ctor_has_no_ctor_help() {
    let src = "package { public class C { public var x:int; } }";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let abc = decode_abc(&em.finish()).expect("decode");
    let c = find_trait(&abc, &abc.scripts[0].traits, "C");
    assert_eq!(meta_names(&abc, c), vec!["__go_to_definition_help"]);
}
