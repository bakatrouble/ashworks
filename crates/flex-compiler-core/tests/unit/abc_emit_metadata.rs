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
