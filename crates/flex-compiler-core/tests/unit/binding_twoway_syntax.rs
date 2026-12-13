//! Two-way binding fragment syntax: `@{expr}` generates the reversed
//! destination assignment and the two-way setter
//! (`ImplementationGenerator.java:806`, `:2279`), each parsed by
//! `AbstractSyntaxTreeUtil.parseExpression` (`:1302-1305`), so a broken
//! expression reports twice — at the document end and the binding line.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_compiler_core::{
    CompileConfig, CompileError, Driver, MxmlAdapter, NoPreLink, NullBenchmark, Source,
    SubCompiler, SymbolTable, mime,
};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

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

#[test]
fn twoway_ident_ident_reports_two_directive_errors() {
    let (errors, body) = compile_mxml("<s:TextInput text=\"@{x y}\"/>");
    assert_eq!(errors, 2, "{body}");
    assert_eq!(
        body.matches(
            "Syntax error: expected a definition keyword (such as function) after attribute x, not y."
        )
        .count(),
        2,
        "{body}"
    );
}

#[test]
fn twoway_assignment_reports_assign_and_eof() {
    let (errors, body) = compile_mxml("<s:Label text=\"@{x=}\"/>");
    assert_eq!(errors, 2, "{body}");
    assert!(
        body.contains("Syntax error: expecting identifier before assign."),
        "{body}"
    );
    assert!(
        body.contains("Syntax error: expecting identifier before end of program."),
        "{body}"
    );
}

#[test]
fn twoway_valid_ident_has_no_syntax_error() {
    let (_, body) = compile_mxml("<s:TextInput text=\"@{x}\"/>");
    assert!(
        !body.contains("Syntax error:"),
        "valid two-way expression must not report ASC syntax: {body}"
    );
}
