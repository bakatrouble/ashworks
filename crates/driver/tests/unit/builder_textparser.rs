//! `TextParser.parseStringList` / `isBindingExpression` parity
//! (`TextParser.java:746-815,931-946`) through the builder checks:
//! bracketed lists, quote-aware splits, surviving empty elements,
//! and unescaped-token binding detection on state filters.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_resolve::{
    CompileConfig, CompileError, NoPreLink, Source, SubCompiler, SymbolTable, mime,
};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

/// MXML-adapter-only compile expecting rendered diagnostics.
fn compile_mxml(body: &str) -> (usize, String) {
    let mxml = MxmlAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&mxml as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let source = format!("{HEAD}{body}</s:Application>");
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = err else {
        panic!("expected pre-rendered diagnostics, got {err:?}");
    };
    (errors, body)
}

/// Full-pipeline compile expecting success.
fn compile_ok(body: &str) {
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
    let source = format!("{HEAD}{body}</s:Application>");
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("document must compile");
}

#[test]
fn bracketed_includein_resolves() {
    // `parseStringList` accepts the bracketed form
    // (`TextParser.java:746-759`): `[a, b]` is the list `a`, `b`.
    compile_ok(
        "<s:states><s:State name='a'/><s:State name='b'/></s:states>\
         <s:Group><s:Button label='x' includeIn='[a, b]'/></s:Group>",
    );
}

#[test]
fn quoted_comma_stays_one_state_name() {
    // Quote-aware split (`TextParser.java:781-808`): `'a,b'` is one
    // (undeclared) state name, quotes consumed.
    let (errors, body) = compile_mxml("<s:Button includeIn=\"'a,b'\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("State 'a,b' was referenced without being declared."),
        "{body}"
    );
}

#[test]
fn empty_element_survives_as_undeclared_state() {
    // The Java loop emits every element, empties included
    // (`TextParser.java:796-808`): `a,,b` names `''` between a and b.
    let (errors, body) = compile_mxml(
        "<s:states><s:State name='a'/><s:State name='b'/></s:states>\
         <s:Group><s:Button label='x' includeIn='a,,b'/></s:Group>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("State '' was referenced without being declared."),
        "{body}"
    );
}

#[test]
fn escaped_close_brace_is_not_a_binding() {
    // `findClosingToken` skips `\\}` (`StringUtils.java:250-271`),
    // so `{x\\}` has no closing token: no binding error, the text
    // flows to `parseStringList` as one undeclared state name.
    let (errors, body) = compile_mxml("<s:Button includeIn=\"{x\\}\"/>");
    assert!(
        !body.contains("data binding expression not allowed here"),
        "{body}"
    );
    assert!(
        body.contains("State '{x\\}' was referenced without being declared."),
        "{body}"
    );
    assert_eq!(errors, 1, "{body}");
}

#[test]
fn escaped_open_brace_is_not_a_binding() {
    // `findNthUnescaped` skips `\\{` (`StringUtils.java:151-168`):
    // `\\{x}` is literal state-filter text, not a binding.
    let (errors, body) = compile_mxml("<s:Button includeIn=\"\\{x}\"/>");
    assert!(
        !body.contains("data binding expression not allowed here"),
        "{body}"
    );
    assert!(
        body.contains("State '\\{x}' was referenced without being declared."),
        "{body}"
    );
    assert_eq!(errors, 1, "{body}");
}
