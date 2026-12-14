//! `SyntaxAnalyzer` checks (public API only): Binding source/destination,
//! Reparent target/states, Library/Private root position, and
//! inline-component/definition child counts
//! (`SyntaxAnalyzer.java:295-482`, messages in `compiler_en.properties`).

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
fn invalid_component_name_rejected_in_preprocess() {
    // `InterfaceCompiler.preprocess` (`InterfaceCompiler.java:223-232`):
    // the file stem must be a legal AS class name, checked before any
    // parse-stage diagnostics.
    let mxml = MxmlAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&mxml as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(
        "9bad.mxml",
        mime::MXML,
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>".to_string(),
    )];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = err else {
        panic!("expected pre-rendered diagnostics, got {err:?}");
    };
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "Invalid component name '9bad': component name must be legal ActionScript class name."
        ),
        "{body}"
    );
}

#[test]
fn binding_without_source_or_destination_reports_both() {
    let (errors, body) = compile_mxml("<fx:Binding/>");
    assert_eq!(errors, 2, "{body}");
    assert!(body.contains("Binding must have a valid source."), "{body}");
    assert!(
        body.contains("Binding must have a valid destination."),
        "{body}"
    );
}

#[test]
fn binding_source_equals_destination_rejected() {
    let (errors, body) = compile_mxml("<fx:Binding source='a' destination='a'/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Binding source and destination can not be the same."),
        "{body}"
    );
}

#[test]
fn binding_twoway_expression_rejected() {
    let (errors, body) = compile_mxml("<fx:Binding source='a' destination='b' twoWay='{true}'/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "Data binding expressions not supported with attributes processed at compile time."
        ),
        "{body}"
    );
}

#[test]
fn reparent_without_target_rejected() {
    let (errors, body) = compile_mxml("<fx:Reparent includeIn='s1'/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Reparent must have a target attribute defined."),
        "{body}"
    );
}

#[test]
fn bare_reparent_reports_target_and_states() {
    let (errors, body) = compile_mxml("<fx:Reparent/>");
    assert_eq!(errors, 2, "{body}");
    assert!(
        body.contains("Reparent must have a target attribute defined."),
        "{body}"
    );
    assert!(
        body.contains("Reparent must have either includeIn or excludeFrom defined."),
        "{body}"
    );
}

#[test]
fn library_not_first_child_rejected() {
    let (errors, body) = compile_mxml(
        "<s:Button id='b'/><fx:Library><fx:Definition name='d'><s:Label/></fx:Definition></fx:Library>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Library tag must be the first child of a document's root tag."),
        "{body}"
    );
}

#[test]
fn private_not_last_child_rejected() {
    let (errors, body) = compile_mxml("<fx:Private><s:Button/></fx:Private><s:Button id='b'/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Private tag must be the last child of a document's root tag."),
        "{body}"
    );
}

#[test]
fn empty_inline_component_rejected() {
    let (errors, body) =
        compile_mxml("<fx:Declarations><fx:Component className='R'/></fx:Declarations>");
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("Must define an inline component."), "{body}");
}

#[test]
fn empty_definition_rejected() {
    let (errors, body) = compile_mxml("<fx:Library><fx:Definition name='d'/></fx:Library>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Definition 'd' must have exactly one child element."),
        "{body}"
    );
}
