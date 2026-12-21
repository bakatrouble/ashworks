//! `I18nAdapter`: `.properties` parsing, bundle class codegen, and the
//! driver slot (public API only).

use ash_driver::{
    Driver, LinkInput, NullBenchmark,
    adapters::{
        I18nAdapter, PropValue, bundle_class_name, bundle_package, bundle_short_name,
        emit_bundle_source, emit_bundle_source_typed, escape_as_string, parse_properties,
        parse_properties_detailed,
    },
};
use ash_resolve::{CompilationUnit, CompileConfig, PreLink, Source, SubCompiler, SymbolTable};

#[test]
fn properties_parse_matches_reference_edges() {
    // Comments, continuations, escapes, separators (first wins).
    // A bare key (no separator) is dropped: Java `loadProperty`
    // returns null when the separator probe hits end-of-line
    // (`OrderedProperties.java:466-482`). `greeting=` keeps `""`.
    let pairs = parse_properties(
        "# comment\n! bang\ntitle=Hello\\u0020World\nkey : spaced value\nbare\ngreeting=\ncont=one\\\n   two\n",
    );
    assert_eq!(
        pairs,
        vec![
            ("title".to_string(), "Hello World".to_string()),
            ("key".to_string(), "spaced value".to_string()),
            ("greeting".to_string(), String::new()),
            ("cont".to_string(), "onetwo".to_string()),
        ]
    );
}

#[test]
fn properties_classref_and_embed_classify_like_propertytext() {
    let parsed = parse_properties_detailed(
        "a=ClassReference(\"mx.controls.Button\")\nb=ClassReference(null)\nc=plain\n",
        false,
    );
    assert!(parsed.diags.is_empty(), "{:?}", parsed.diags);
    assert_eq!(
        parsed.entries[0].value,
        PropValue::ClassRef(Some("mx.controls.Button".to_string()))
    );
    assert_eq!(parsed.entries[1].value, PropValue::ClassRef(None));
    assert_eq!(
        parsed.entries[2].value,
        PropValue::Text("plain".to_string())
    );
    let code = emit_bundle_source_typed(
        "",
        "core",
        &[("en_US".to_string(), parsed.entries.clone())],
        false,
        false,
    );
    assert!(code.contains("import mx.controls.Button;"), "{code}");
    assert!(code.contains("\"a\": mx.controls.Button"), "{code}");
    assert!(code.contains("\"b\": null"), "{code}");
}

#[test]
fn properties_invalid_classref_and_malformed_unicode() {
    let bad = parse_properties_detailed("a=ClassReference(mx.controls.Button)\n", false);
    assert_eq!(bad.diags.len(), 1, "{:?}", bad.diags);
    let malformed = parse_properties_detailed("a=Bad \\u12G4 end\n", false);
    assert_eq!(malformed.diags.len(), 1, "{:?}", malformed.diags);
    let truncated = parse_properties_detailed("a=Bad \\u12\n", false);
    assert_eq!(truncated.diags.len(), 1, "{:?}", truncated.diags);
}

#[test]
fn properties_empty_key_and_bom() {
    // Java keeps the empty key (`=orphan`) and skips a UTF-8 BOM.
    let pairs = parse_properties("\u{FEFF}=orphan\ngreeting=Hello\n");
    assert_eq!(
        pairs,
        vec![
            (String::new(), "orphan".to_string()),
            ("greeting".to_string(), "Hello".to_string()),
        ]
    );
}

#[test]
fn escape_preserves_observable_string_values() {
    assert_eq!(escape_as_string("a\tb\x0Cc\u{0008}d"), "a\\tb\\fc\\bd");
    // Java formatString emits `\x<N>X` and a lone backslash before
    // `u`; both change the value in the generated AS (`x1X`, `A`).
    // Intentional deviation: preserve the original property value.
    assert_eq!(escape_as_string("x\u{0001}y"), "x\\u0001y");
    assert_eq!(escape_as_string("\\u0041"), "\\\\u0041");
}

#[test]
fn resource_hack_super_is_empty() {
    let entries = parse_properties_detailed("a=1\n", false).entries;
    let code = emit_bundle_source_typed("", "core", &[("en_US".to_string(), entries)], true, false);
    assert!(code.contains("super();"), "{code}");
    assert!(!code.contains("super(\"en_US\""), "{code}");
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

/// Decoded ABC string-pool membership (content, not byte layout).
fn pool_contains(bytes: &[u8], want: &str) -> bool {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("structured decode");
    abc.pool
        .strings
        .iter()
        .any(|b| b.as_slice() == want.as_bytes())
}

#[test]
fn emit_bundle_source_carries_content_and_parses() {
    let code = emit_bundle_source(
        "",
        "core",
        &[(
            "en_US".to_string(),
            vec![("title".to_string(), "Hi".to_string())],
        )],
    );
    // Content membership, not layout: the bundle class, its
    // ResourceBundle base/exclusion, locale+bundle identity and the
    // key/value pair are carried (spacing/order are not pinned).
    for want in [
        "en_US$core_properties",
        "ResourceBundle",
        "ExcludeClass",
        "\"en_US\"",
        "\"core\"",
        "\"title\"",
        "\"Hi\"",
        "getContent",
    ] {
        assert!(code.contains(want), "missing {want} in:\n{code}");
    }
    // The emitted unit parses with the real frontend.
    ash_asc_parser::parser::parse(&code).expect("bundle source must parse");
    // Negative: a different bundle name changes the carried identity.
    let other = emit_bundle_source(
        "",
        "msgs",
        &[(
            "en_US".to_string(),
            vec![("title".to_string(), "Hi".to_string())],
        )],
    );
    assert!(other.contains("\"msgs\""), "{other}");
    assert!(!other.contains("\"core\""), "{other}");
}

#[test]
fn adapter_compiles_bundle_to_real_abc() {
    let adapter = I18nAdapter::with_locales(vec!["en_US".to_string(), "ja_JP".to_string()]);
    assert!(adapter.is_supported(ash_resolve::mime::PROPERTIES));
    assert!(!adapter.is_supported(ash_resolve::mime::AS));
    let mut benchmark = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&adapter as &dyn SubCompiler],
        &mut benchmark,
    );
    let source = Source::inline(
        "core.properties",
        ash_resolve::mime::PROPERTIES,
        "title=Hello\n",
    );
    let mut symbols = SymbolTable::default();
    let mut pre_link = Noop;
    let LinkInput { units, .. } = driver
        .compile(vec![source], &mut symbols, &mut pre_link)
        .expect("compile");
    assert_eq!(units.len(), 1);
    let unit = &units[0];
    assert!(
        unit.defs
            .definitions()
            .any(|q| q == ash_ids::QName::parse_any("en_US$core_properties"))
    );
    assert!(
        unit.defs
            .definitions()
            .any(|q| q == ash_ids::QName::parse_any("ja_JP$core_properties"))
    );
    assert!(
        unit.assets
            .resource_bundle_history
            .contains(&ash_ids::QName::from_parts("", "core"))
    );
    let code = unit.generated.text().expect("generated text");
    ash_asc_parser::parser::parse(code).expect("generated parses");
    // ABC wire header retained (format); bundle content checked in
    // the decoded pool (key and value strings).
    let bytes = unit.generated.bytes().expect("ABC bytes");
    assert_eq!(&bytes[..4], &[16, 0, 46, 0], "ABC header");
    ash_abc_core::UnifiedAbc::round_trip(bytes).expect("ABC round-trips");
    for want in ["title", "Hello"] {
        assert!(pool_contains(bytes, want), "{want} in pool");
    }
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
    let source = Source::inline("msgs.properties", ash_resolve::mime::PROPERTIES, "k=v\n");
    assert!(driver.compiler_for(&source).is_some());
    let mut symbols = SymbolTable::default();
    let mut pre_link = Noop;
    let LinkInput { units, .. } = driver
        .compile(vec![source], &mut symbols, &mut pre_link)
        .expect("compile");
    assert_eq!(units.len(), 1);
    assert!(
        units[0]
            .defs
            .definitions()
            .any(|q| q == ash_ids::QName::parse_any("en_US$msgs_properties"))
    );
}

/// Bundle key emission order is file (insertion) order: the
/// generated `getContent` object literal binds keys by name, so
/// order is not behavioral. This replaces the reference
/// `Properties`/`ConcurrentHashMap` bucket walk (formerly pinned
/// against JDK 27 output for the SDK `collections` bundle).
#[test]
fn bundle_content_order_is_file_order() {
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
    // Keys are read from the parsed `getContent()` object (the AST
    // printer packs fields per line, so line-prefix scraping no
    // longer denotes emission order; the order assertion itself is
    // unchanged).
    let emitted_keys = |entries: Vec<(String, String)>| -> Vec<String> {
        let code = emit_bundle_source("", "collections", &[("en_US".to_string(), entries)]);
        let program = ash_asc_parser::parser::parse(&code).expect("bundle source must parse");
        let mut keys = Vec::new();
        for pkg in &program.packages {
            for item in &pkg.items {
                let ash_asc_parser::ast::PackageItem::Stmt(stmt) = item else {
                    continue;
                };
                let ash_asc_parser::ast::StmtKind::Class(class) = &stmt.kind else {
                    continue;
                };
                for member in &class.members {
                    let ash_asc_parser::ast::StmtKind::Function(func) = &member.kind else {
                        continue;
                    };
                    if func.name.is_some_and(|n| n == "getContent")
                        && let Some(body) = &func.body
                    {
                        for stmt in body {
                            let ash_asc_parser::ast::StmtKind::Var(var) = &stmt.kind else {
                                continue;
                            };
                            for binding in &var.bindings {
                                if let Some(ash_asc_parser::ast::ExprKind::Object(fields)) =
                                    binding.init.as_ref().map(|e| &e.kind)
                                {
                                    keys.extend(
                                        fields.iter().map(|(key, _)| key.name().to_string()),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        keys
    };
    let entries: Vec<(String, String)> = file_order
        .iter()
        .map(|k| (k.to_string(), "v".to_string()))
        .collect();
    let emitted = emitted_keys(entries.clone());
    assert_eq!(emitted, file_order);

    // Negative controls: order follows the input (reversed input
    // reverses emission, same membership), and dropping a key
    // drops exactly that key from the emitted content.
    let mut reversed = entries;
    reversed.reverse();
    let reversed_emitted = emitted_keys(reversed);
    let mut expected_reversed: Vec<String> = file_order.iter().map(ToString::to_string).collect();
    expected_reversed.reverse();
    assert_eq!(reversed_emitted, expected_reversed);
    let mut sorted_emitted = emitted.clone();
    let mut sorted_expected: Vec<String> = file_order.iter().map(ToString::to_string).collect();
    sorted_emitted.sort();
    sorted_expected.sort();
    assert_eq!(sorted_emitted, sorted_expected);
    let dropped: Vec<(String, String)> = file_order
        .iter()
        .filter(|k| **k != "invalidIndex")
        .map(|k| (k.to_string(), "v".to_string()))
        .collect();
    let dropped_emitted = emitted_keys(dropped);
    assert_eq!(dropped_emitted.len(), file_order.len() - 1);
    assert!(!dropped_emitted.iter().any(|k| k == "invalidIndex"));
}
