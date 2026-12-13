//! `I18nAdapter`: `.properties` parsing, bundle class codegen, and the
//! driver slot (public API only).

use flex_compiler_core::{
    CompilationUnit, CompileConfig, Driver, LinkInput, NullBenchmark, PreLink, Source, SubCompiler,
    SymbolTable,
    adapters::{
        I18nAdapter, bundle_class_name, bundle_package, bundle_short_name, emit_bundle_source,
        escape_as_string, parse_properties,
    },
};

#[test]
fn properties_parse_matches_reference_edges() {
    // Comments, continuations, escapes, separators (first wins).
    let pairs = parse_properties(
        "# comment\n! bang\ntitle=Hello\\u0020World\nkey : spaced value\nbare\ncont=one\\\n   two\n",
    );
    assert_eq!(
        pairs,
        vec![
            ("title".to_string(), "Hello World".to_string()),
            ("key".to_string(), "spaced value".to_string()),
            ("bare".to_string(), String::new()),
            ("cont".to_string(), "onetwo".to_string()),
        ]
    );
}

#[test]
fn bundle_naming_and_package() {
    assert_eq!(bundle_class_name("en_US", "core"), "en_US$core_properties");
    assert_eq!(bundle_short_name("locale/en_US/core.properties"), "core");
    // Locale segments drop out of the package.
    assert_eq!(bundle_package("locale/en_US/core.properties"), "");
    assert_eq!(bundle_package("assets/strings.properties"), "assets");
    // Absolute framework paths anchor at the `locale` segment too.
    assert_eq!(
        bundle_package("/sdk/frameworks/locale/en_US/metadata.properties"),
        ""
    );
}

#[test]
fn escape_matches_as3_literals() {
    assert_eq!(escape_as_string("a\"b\\c"), "a\\\"b\\\\c");
    assert_eq!(escape_as_string("x\ny"), "x\\ny");
}

#[test]
fn emit_matches_i18n_compiler_shape() {
    let code = emit_bundle_source(
        "",
        "core",
        &[(
            "en_US".to_string(),
            vec![("title".to_string(), "Hi".to_string())],
        )],
    );
    // Java `transform` landmarks, in order.
    for landmark in [
        "import mx.resources.ResourceBundle;",
        "[ExcludeClass]",
        "public class en_US$core_properties extends ResourceBundle",
        "super(\"en_US\", \"core\");",
        "override protected function getContent():Object",
        "\"title\": \"Hi\"",
        "return content;",
    ] {
        assert!(code.contains(landmark), "missing {landmark} in:\n{code}");
    }
    // The emitted unit parses with the real frontend.
    asc_frontend::parser::parse(&code).expect("bundle source must parse");
}

#[test]
fn adapter_compiles_bundle_to_real_abc() {
    let adapter = I18nAdapter::with_locales(vec!["en_US".to_string(), "ja_JP".to_string()]);
    assert!(adapter.is_supported(flex_compiler_core::mime::PROPERTIES));
    assert!(!adapter.is_supported(flex_compiler_core::mime::AS));
    let mut benchmark = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&adapter as &dyn SubCompiler],
        &mut benchmark,
    );
    let source = Source::inline(
        "core.properties",
        flex_compiler_core::mime::PROPERTIES,
        "title=Hello\n",
    );
    let mut symbols = SymbolTable::default();
    let mut pre_link = Noop;
    let LinkInput { units } = driver
        .compile(vec![source], &mut symbols, &mut pre_link)
        .expect("compile");
    assert_eq!(units.len(), 1);
    let unit = &units[0];
    assert!(
        unit.definitions
            .contains(&"en_US$core_properties".to_string())
    );
    assert!(
        unit.definitions
            .contains(&"ja_JP$core_properties".to_string())
    );
    assert!(unit.resource_bundle_history.contains(&"core".to_string()));
    let code = unit.generated_text.as_ref().expect("generated text");
    assert!(code.contains("en_US$core_properties"), "{code}");
    let bytes = unit.bytes.as_ref().expect("ABC bytes");
    assert_eq!(&bytes[..4], &[16, 0, 46, 0], "ABC header");
}

struct Noop;
impl PreLink for Noop {
    fn run(&mut self, _sources: &mut Vec<Source>, _units: &mut Vec<CompilationUnit>) -> bool {
        false
    }
    fn post_run(&mut self, _units: &mut Vec<CompilationUnit>) {}
}

#[test]
fn driver_dispatches_properties_to_i18n() {
    let adapter = I18nAdapter::new();
    let mut benchmark = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&adapter as &dyn SubCompiler],
        &mut benchmark,
    );
    let source = Source::inline(
        "msgs.properties",
        flex_compiler_core::mime::PROPERTIES,
        "k=v\n",
    );
    assert!(driver.compiler_for(&source).is_some());
    let mut symbols = SymbolTable::default();
    let mut pre_link = Noop;
    let LinkInput { units } = driver
        .compile(vec![source], &mut symbols, &mut pre_link)
        .expect("compile");
    assert_eq!(units.len(), 1);
    assert!(
        units[0]
            .definitions
            .contains(&"en_US$msgs_properties".to_string())
    );
}

/// Bundle key emission order is JDK `ConcurrentHashMap` iteration order
/// (modern `java.util.Properties` backing): pinned against JDK 27
/// output for the SDK `collections` bundle (30 keys, two resizes; the
/// `itemNotFound`/`invalidIndex` same-bucket pair flips at the first
/// transfer and keeps that order).
#[test]
fn bundle_content_order_matches_jdk_concurrent_hashmap() {
    let file_order = [
        "outOfBounds",
        "invalidIndex",
        "unknownProperty",
        "incorrectAddition",
        "itemNotFound",
        "bookmarkNotFound",
        "invalidInsert",
        "invalidRemove",
        "bookmarkInvalid",
        "invalidCursor",
        "addItemError",
        "addItemAtError",
        "itemUpdatedError",
        "removeAllError",
        "removeItemError",
        "removeItemAtError",
        "setItemAtError",
        "stepSizeError",
        "getItemAtError",
        "getItemIndexError",
        "lengthError",
        "toArrayError",
        "noItems",
        "findCondition",
        "findRestriction",
        "unknownMode",
        "nonUnique",
        "noComparator",
        "noComparatorSortField",
        "invalidType",
    ];
    let entries: Vec<(String, String)> = file_order
        .iter()
        .map(|k| (k.to_string(), "v".to_string()))
        .collect();
    let code = emit_bundle_source("", "collections", &[("en_US".to_string(), entries)]);
    let emitted: Vec<&str> = code
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let expected = [
        "invalidInsert",
        "lengthError",
        "noComparator",
        "addItemAtError",
        "findCondition",
        "unknownMode",
        "toArrayError",
        "stepSizeError",
        "removeItemAtError",
        "invalidCursor",
        "setItemAtError",
        "removeItemError",
        "findRestriction",
        "invalidType",
        "noComparatorSortField",
        "itemNotFound",
        "invalidIndex",
        "bookmarkInvalid",
        "addItemError",
        "noItems",
        "getItemIndexError",
        "invalidRemove",
        "unknownProperty",
        "incorrectAddition",
        "bookmarkNotFound",
        "itemUpdatedError",
        "outOfBounds",
        "removeAllError",
        "nonUnique",
        "getItemAtError",
    ];
    assert_eq!(emitted, expected);
}
