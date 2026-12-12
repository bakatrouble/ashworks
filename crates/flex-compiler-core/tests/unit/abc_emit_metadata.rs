//! `abc_emit` boundary rules (Flex `BytecodeEmitter`): `[Embed]`
//! stripped at attach, other annotations kept; Bindable pass
//! metadata shaping through the whole driver.

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink, NullBenchmark, Source,
    SubCompiler, SwcAdapter, SymbolTable, mime,
};

fn pool_strings(bytes: &[u8]) -> Vec<String> {
    let file = abc::AbcFile::decode(bytes).expect("decode");
    file.pool
        .strings
        .iter()
        .skip(1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect()
}

fn meta_table(bytes: &[u8]) -> Vec<(String, Vec<String>, Vec<String>)> {
    let abc = abc::structured::decode_abc(bytes).expect("structured decode");
    let text = |idx: u32| {
        abc.pool
            .strings
            .get(idx as usize)
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    };
    abc.metadata
        .iter()
        .map(|e| {
            (
                text(e.name),
                e.keys.iter().map(|&k| text(k)).collect(),
                e.values.iter().map(|&v| text(v)).collect(),
            )
        })
        .collect()
}

#[test]
fn abc_emit_strips_embed_but_keeps_swf() {
    let embedded = flex_compiler_core::abc_emit::emit_source_abc(
        r#"package { public class C { [Embed(source="zzembed")] public var pic:Class; } }"#,
    )
    .expect("emit");
    assert!(meta_table(&embedded).is_empty(), "Embed entry stripped");
    let strings = pool_strings(&embedded);
    for banned in ["Embed", "zzembed", "source"] {
        assert!(
            !strings.iter().any(|s| s == banned),
            "stripped Embed string {banned} leaked: {strings:?}"
        );
    }

    let swf = flex_compiler_core::abc_emit::emit_source_abc(
        r#"package { [SWF(width="100")] public class C { public function C() {} } }"#,
    )
    .expect("emit");
    let table = meta_table(&swf);
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].0, "SWF");
    assert_eq!(table[0].1, vec!["width".to_string()]);
    assert_eq!(table[0].2, vec!["100".to_string()]);
}

/// Compile one inline AS3 source through the ASC adapter; return bytes.
fn compile_bytes(source: &str) -> Vec<u8> {
    let asc = AscAdapter::new();
    let mxml = MxmlAdapter::new();
    let css = CssAdapter::new();
    let swc = SwcAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("com/example/T.as", mime::AS, source)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    link.units[0].bytes.clone().expect("ABC bytes")
}

fn meta_names_for(bytes: &[u8], trait_name: &str) -> Vec<String> {
    let abc = abc::structured::decode_abc(bytes).expect("structured decode");
    let text = |idx: u32| {
        abc.pool
            .strings
            .get(idx as usize)
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    };
    let name_of = |mn: u32| match abc.pool.multinames.get(mn as usize) {
        Some(abc::Multiname::QName { name, .. } | abc::Multiname::QNameA { name, .. }) => {
            text(*name)
        }
        _ => String::new(),
    };
    let mut found = Vec::new();
    for traits in [
        &abc.instances[0].traits,
        &abc.classes[0].traits,
        &abc.scripts[0].traits,
    ] {
        for t in traits {
            if name_of(t.name) == trait_name
                && let Some(list) = &t.metadata
            {
                found.extend(list.iter().map(|&i| text(abc.metadata[i as usize].name)));
            }
        }
    }
    found
}

#[test]
fn bindable_var_becomes_getter_with_synthesized_event() {
    // Member-level [Bindable]: backing slot carries nothing, the
    // generated getter carries Bindable(event="propertyChange").
    let bytes = compile_bytes(
        "package { public class T { [Bindable] public var title:String; public function T() {} } }",
    );
    let table = meta_table(&bytes);
    assert_eq!(table.len(), 1, "one synthesized entry: {table:?}");
    assert_eq!(table[0].0, "Bindable");
    assert_eq!(table[0].1, vec!["event".to_string()]);
    assert_eq!(table[0].2, vec!["propertyChange".to_string()]);
    assert_eq!(
        meta_names_for(&bytes, "title"),
        vec!["Bindable".to_string()],
        "getter carries it exactly once across all trait lists"
    );
    assert!(
        meta_names_for(&bytes, "_110371416title").is_empty(),
        "backing field carries no Bindable"
    );
}

#[test]
fn class_level_bindable_is_consumed_by_the_pass() {
    let bytes = compile_bytes(
        "package { [Bindable] public class T { public var title:String; public function T() {} } }",
    );
    // Script trait for T carries no Bindable (prepClassDef strip);
    // the only Bindable metadata is the getter's synthesized event.
    assert!(meta_names_for(&bytes, "T").is_empty());
    let table = meta_table(&bytes);
    assert_eq!(table.len(), 1, "{table:?}");
    assert_eq!(table[0].2, vec!["propertyChange".to_string()]);
}

#[test]
fn user_managed_bindable_event_is_stripped() {
    // Reference probe (mxmlc 4.16.1): `[Bindable(event="change")]`
    // on a var never reaches ABC — only the synthesized
    // `event="propertyChange"` on generated accessors does.
    let bytes = compile_bytes(
        "package { public class T { [Bindable(event=\"change\")] public var title:String; public function T() {} } }",
    );
    let table = meta_table(&bytes);
    assert!(
        table.is_empty(),
        "user-managed Bindable stripped: {table:?}"
    );
    assert!(meta_names_for(&bytes, "title").is_empty());
}

/// Namespace kind byte for the first trait named `trait_name` with
/// the given tag (0 slot, 2 getter, 3 setter) in instance 0.
fn trait_ns_kind(bytes: &[u8], trait_name: &str, tag: u8) -> Option<u8> {
    let abc = abc::structured::decode_abc(bytes).expect("structured decode");
    let name_of = |mn: u32| match abc.pool.multinames.get(mn as usize) {
        Some(abc::Multiname::QName { name, .. } | abc::Multiname::QNameA { name, .. }) => {
            String::from_utf8_lossy(
                abc.pool
                    .strings
                    .get(*name as usize)
                    .map_or(&[][..], Vec::as_slice),
            )
            .into_owned()
        }
        _ => String::new(),
    };
    let kind_of = |mn: u32| match abc.pool.multinames.get(mn as usize) {
        Some(abc::Multiname::QName { ns, .. } | abc::Multiname::QNameA { ns, .. }) => {
            abc.pool.namespaces.get(*ns as usize).map_or(0, |(k, _)| *k)
        }
        _ => 0,
    };
    abc.instances[0]
        .traits
        .iter()
        .filter(|t| t.tag() == tag && name_of(t.name) == trait_name)
        .map(|t| kind_of(t.name))
        .next()
}

#[test]
fn bindable_nonpublic_vars_keep_visibility_in_traits() {
    // Reference probes (mxmlc 4.16.1): member-level [Bindable] on a
    // protected var generates protected get/set over a private
    // backing; on a private var, private get/set.
    let prot = compile_bytes(
        "package { public class T { [Bindable] protected var title:String; public function T() {} } }",
    );
    assert_eq!(
        trait_ns_kind(&prot, "title", 2),
        Some(abc::constant_pool::C_PROTECTED_NS)
    );
    assert_eq!(
        trait_ns_kind(&prot, "title", 3),
        Some(abc::constant_pool::C_PROTECTED_NS)
    );
    assert_eq!(
        trait_ns_kind(&prot, "_110371416title", 0),
        Some(abc::constant_pool::C_PROTECTED_NS)
    );
    let prv = compile_bytes(
        "package { public class T { [Bindable] private var title:String; public function T() {} } }",
    );
    assert_eq!(
        trait_ns_kind(&prv, "title", 2),
        Some(abc::constant_pool::C_PRIVATE_NS)
    );
    assert_eq!(
        trait_ns_kind(&prv, "title", 3),
        Some(abc::constant_pool::C_PRIVATE_NS)
    );
}

#[test]
fn class_level_bindable_skips_nonpublic_vars() {
    // Class-level sweep is public-only for vars (quiet in Java):
    // a protected var stays a plain protected slot, no accessors.
    let bytes = compile_bytes(
        "package { [Bindable] public class T { protected var title:String; public var name:String; public function T() {} } }",
    );
    assert_eq!(trait_ns_kind(&bytes, "title", 2), None);
    assert_eq!(trait_ns_kind(&bytes, "title", 3), None);
    assert_eq!(
        trait_ns_kind(&bytes, "title", 0),
        Some(abc::constant_pool::C_PROTECTED_NS)
    );
    // Public var in the same class still wraps (public ns).
    assert_eq!(
        trait_ns_kind(&bytes, "name", 2),
        Some(abc::constant_pool::C_PACKAGE_NS)
    );
}

#[test]
fn getter_setter_pair_binds_getter_event() {
    // Empty [Bindable] on the user getter: the generated setter
    // carries the synthesized event="propertyChange" (template
    // step 2 precedes the generated setter for pairs), and the
    // setter trait named `w` is the only `w` trait carrying it.
    let bytes = compile_bytes(
        "package { public class T { private var _w:int; [Bindable] public function get w():int { return _w; } public function set w(v:int):void { _w = v; } public function T() {} } }",
    );
    let table = meta_table(&bytes);
    assert_eq!(table.len(), 1, "{table:?}");
    assert_eq!(table[0].2, vec!["propertyChange".to_string()]);
    assert_eq!(meta_names_for(&bytes, "w"), vec!["Bindable".to_string()]);
}

/// Compile one inline AS3 source through a caller-configured ASC adapter.
fn compile_with_adapter(asc: &AscAdapter, source: &str) -> Vec<u8> {
    let mxml = MxmlAdapter::new();
    let css = CssAdapter::new();
    let swc = SwcAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("com/example/T.as", mime::AS, source)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    link.units[0].bytes.clone().expect("ABC bytes")
}

#[test]
fn emit_opts_debug_fires_go_to_and_keep_embed_keeps_entry() {
    let src = "package { public class C { [Embed(source=\"zz\")] public var pic:Class; public var x:int; public function C() {} } }";
    let program = asc_frontend::parser::parse(src).expect("fixture must parse");
    let debug_bytes = flex_compiler_core::abc_emit::emit_program_abc_with_opts(
        &program,
        None,
        &flex_compiler_core::abc_emit::EmitOptions {
            debug: true,
            keep_embed_metadata: false,
            ..Default::default()
        },
    )
    .expect("emit");
    let table = meta_table(&debug_bytes);
    assert!(
        table
            .iter()
            .any(|(name, _, _)| name == "__go_to_definition_help"),
        "debug emission synthesizes go-to entries: {table:?}"
    );
    assert!(
        !table.iter().any(|(name, _, _)| name == "Embed"),
        "Embed still stripped in debug mode: {table:?}"
    );

    let kept = flex_compiler_core::abc_emit::emit_program_abc_with_opts(
        &program,
        None,
        &flex_compiler_core::abc_emit::EmitOptions {
            debug: false,
            keep_embed_metadata: true,
            ..Default::default()
        },
    )
    .expect("emit");
    let table = meta_table(&kept);
    assert!(
        table.iter().any(|(name, _, _)| name == "Embed"),
        "keep_embed_metadata keeps the entry: {table:?}"
    );
    assert!(
        !table
            .iter()
            .any(|(name, _, _)| name == "__go_to_definition_help"),
        "no go-to entries without debug: {table:?}"
    );

    // The placeholders path (production generate tail) strips Embed
    // by default too.
    let placed = flex_compiler_core::abc_emit::emit_program_abc_with_placeholders(
        &program,
        std::collections::HashSet::new(),
    )
    .expect("emit");
    assert!(
        meta_table(&placed)
            .iter()
            .all(|(name, _, _)| name != "Embed"),
        "placeholders path must strip Embed like every abc_emit path"
    );
}

#[test]
fn asc_adapter_debug_and_keep_embed_reach_the_unit() {
    let src = "package { public class T { [Embed(source=\"assets/icon.png\")] public var pic:Class; public function m(zqxparam:int):void {} public function T() {} } }";
    let plain = compile_bytes(src);
    assert!(
        meta_table(&plain)
            .iter()
            .all(|(name, _, _)| name != "Embed"),
        "default adapter strips Embed: {:?}",
        meta_table(&plain)
    );
    assert!(
        !pool_strings(&plain).iter().any(|s| s == "zqxparam"),
        "stripped mode carries no parameter names"
    );

    let mut debug_adapter = AscAdapter::new();
    debug_adapter.debug = true;
    let debugged = compile_with_adapter(&debug_adapter, src);
    assert!(
        meta_table(&debugged)
            .iter()
            .any(|(name, _, _)| name == "__go_to_definition_help"),
        "AscAdapter.debug fires go-to entries in production units"
    );
    assert!(
        pool_strings(&debugged).iter().any(|s| s == "zqxparam"),
        "debug mode keeps parameter names"
    );

    let mut keep_adapter = AscAdapter::new();
    keep_adapter.keep_embed_metadata = true;
    let kept = compile_with_adapter(&keep_adapter, src);
    assert!(
        meta_table(&kept).iter().any(|(name, _, _)| name == "Embed"),
        "AscAdapter.keep_embed_metadata keeps the Embed entry: {:?}",
        meta_table(&kept)
    );
}
