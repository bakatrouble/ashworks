//! Fixture smoke tests: every bench input must flow through the real
//! public pipeline APIs (this is what keeps the benches honest).

use std::collections::HashSet;

#[test]
fn asc_parse_and_lower_medium() {
    let parsed = ash_asc_parser::parser::parse(bench_suite::AS3_MEDIUM).expect("fixture parses");
    assert_eq!(parsed.packages.len(), 1);
    let lowered = ash_as3::lowering::lower_typed(&parsed, bench_suite::AS3_MEDIUM);
    let names: Vec<&str> = lowered.classes.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"Card"), "lowered classes: {names:?}");
    let tokens = ash_asc_parser::lexer::tokenize(bench_suite::AS3_MEDIUM).expect("lexes");
    assert!(tokens.len() > 100, "token count: {}", tokens.len());
}

#[test]
fn semantics_resolve_medium_without_errors() {
    let parsed = ash_asc_parser::parser::parse(bench_suite::AS3_MEDIUM).expect("fixture parses");
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.add_source("Bench.as", &parsed);
    let resolution = resolver.finish();
    assert!(!resolution.packages.is_empty(), "package tables missing");
    // `Resolver::new()` is non-strict (`-strict=false`), and the
    // reference gates strict-method / undefined-property errors on
    // static semantics (`useStaticSemantics()` = `compiler.strict()`,
    // `SymbolTable.java:224`; `ConstantEvaluator.java:548`). Without
    // a playerglobal catalog the resolver cannot see inherited
    // `Sprite` members, so the inherited `dispatchEvent` bare call
    // stays silent off-strict (dynamic lookup, reference-verified)
    // instead of erroring; the fixture only warns (untyped local
    // `add`, getter qualifier `get`). Under `strict=true` the old
    // single strict-method error for `dispatchEvent` returns.
    assert_eq!(
        resolution.errors().count(),
        0,
        "{:?}",
        resolution.diagnostics
    );
    assert!(
        resolution
            .diagnostics
            .iter()
            .all(|d| d.severity == ash_asc_semantics::semantics::Severity::Warning),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn abc_emit_and_merge_roundtrip() {
    let mut images = Vec::new();
    for src in [bench_suite::AS3_MEDIUM, bench_suite::AS3_SECOND] {
        let prog = ash_asc_parser::parser::parse(src).expect("fixture parses");
        let (bytes, _stats) = ash_abc_emit::emit_program(&prog).expect("fixture emits");
        ash_abc_core::UnifiedAbc::round_trip(&bytes).expect("emitted ABC must round-trip");
        images.push(bytes);
    }
    let refs: Vec<&[u8]> = images.iter().map(Vec::as_slice).collect();
    let merged = ash_abc_core::merge_abcs(&refs, &ash_abc_core::MergeOptions::default())
        .expect("merge works");
    ash_abc_core::UnifiedAbc::round_trip(&merged).expect("merged ABC must round-trip");
    let single =
        ash_abc_core::merge_abcs(&[&images[0][..]], &ash_abc_core::MergeOptions::default())
            .expect("single merge works");
    assert!(!single.is_empty());
}

#[test]
fn mxml_parse_and_generate_medium() {
    let opts = ash_mxml::GenOptions::new("", "BenchApp");
    let generated =
        ash_mxml::parse_and_generate(bench_suite::MXML_MEDIUM, &opts).expect("fixture generates");
    assert!(
        generated.code.contains("BenchApp"),
        "generated class missing:\n{}",
        generated.code
    );
    let doc = ash_mxml::parse(bench_suite::MXML_MEDIUM).expect("fixture parses alone");
    let again = ash_mxml::generate(&doc, &opts).expect("DOM generates alone");
    assert_eq!(again.code, generated.code);
}

#[test]
fn linker_link_small_units_produces_swf() {
    fn emit(class: &str) -> Vec<u8> {
        let src = format!("package pkg {{ public class {class} {{ }} }}");
        let prog = ash_asc_parser::parser::parse(&src).expect("link fixture parses");
        ash_abc_emit::emit_program(&prog)
            .expect("link fixture emits")
            .0
    }
    let base = ash_linker::LinkUnit::new("Base", &["pkg.Base"], emit("Base"), false);
    let main = ash_linker::LinkUnit::new("Main", &["pkg.Main"], emit("Main"), true);
    let units = vec![base, main];
    let config = ash_linker::LinkConfig {
        root_class: "pkg.Main".to_string(),
        ..ash_linker::LinkConfig::default()
    };
    let externs: HashSet<String> = HashSet::new();
    let swf = ash_linker::link(&units, &config, None, &externs, None).expect("link works");
    assert!(swf.len() > 64, "swf too small: {}", swf.len());
    assert!(
        swf.starts_with(b"CWS") || swf.starts_with(b"FWS"),
        "swf signature: {:?}",
        &swf[..3]
    );
    let abcs = ash_linker::link_console(&units).expect("console link works");
    assert_eq!(abcs.len(), 2);
}

#[test]
fn embedded_catalog_parses() {
    let catalog = ash_swc::parse_catalog_xml(bench_suite::CATALOG_XML).expect("catalog parses");
    assert!(catalog.libraries.contains_key(ash_swc::LIBRARY_SWF));
    assert!(catalog.script_count() >= 1);
}

#[test]
fn path_helpers_point_at_framework_swc() {
    assert!(bench_suite::default_swc().ends_with("framework.swc"));
    assert!(!bench_suite::flex_home().as_os_str().is_empty());
}
