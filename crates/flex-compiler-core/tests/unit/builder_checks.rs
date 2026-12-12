//! Builder-phase attribute/context rule tests (public API only):
//! `@` directives, state filters, reparenting, Vector elements, and
//! binding-expression syntax — the checks that need no SWC type table.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_compiler_core::{
    mime, CompileConfig, CompileError, Driver, MxmlAdapter, NoPreLink, NullBenchmark, Source,
    SubCompiler, SymbolTable,
};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

/// Compile one inline MXML document through the MXML adapter only and
/// return `(errors, body)` from the rendered diagnostics.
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
fn unknown_at_directive_rejected() {
    let (errors, body) = compile_mxml("<s:Button label=\"@Nope('x')\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Initializer for 'label': unrecognized compile-time directive."),
        "{body}"
    );
}

#[test]
fn resource_without_params_rejected() {
    let (errors, body) = compile_mxml("<s:Button label=\"@Resource()\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("No parameters provided for @Resource()."),
        "{body}"
    );
}

#[test]
fn clear_on_plain_property_rejected() {
    let (errors, body) = compile_mxml("<s:Button label=\"@Clear()\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("@Clear may only be used with state-specific properties."),
        "{body}"
    );
}

#[test]
fn binding_on_vector_fixed_rejected() {
    let (errors, body) = compile_mxml(
        "<fx:Declarations><fx:Vector type='String' id='v' fixed='{true}'/></fx:Declarations>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Data binding expression not allowed here."),
        "{body}"
    );
}

#[test]
fn vector_wrong_primitive_children_rejected() {
    let (errors, body) = compile_mxml(
        "<fx:Declarations><fx:Vector type='int' id='v'><fx:String>a</fx:String><fx:String>b</fx:String></fx:Vector></fx:Declarations>",
    );
    assert_eq!(errors, 2, "{body}");
    assert_eq!(
        body.matches("Elements of this Vector must be assignable to 'int'.")
            .count(),
        2,
        "{body}"
    );
}

#[test]
fn unknown_state_reference_rejected() {
    let (errors, body) = compile_mxml("<s:Button includeIn='ghost'/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("State 'ghost' was referenced without being declared."),
        "{body}"
    );
}

#[test]
fn binding_in_includein_reports_both_rules() {
    let (errors, body) = compile_mxml("<s:Button includeIn='{which}'/>");
    assert_eq!(errors, 2, "{body}");
    assert!(
        body.contains("Initializer for 'includeIn': data binding expression not allowed here."),
        "{body}"
    );
    assert!(
        body.contains("State '{which}' was referenced without being declared."),
        "{body}"
    );
}

#[test]
fn reparent_of_unstateful_target_rejected() {
    let (errors, body) = compile_mxml(
        "<s:states><s:State name='a'/><s:State name='b' basedOn='a'/></s:states>\
         <s:Group id='g1'><s:Button id='moving'/></s:Group>\
         <s:Group id='g2' includeIn='b'><fx:Reparent target='moving' includeIn='b'/></s:Group>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Cannot reparent target 'moving'.  It already exists in state ('b')."),
        "{body}"
    );
}

#[test]
fn bad_binding_syntax_reports_asc_pair() {
    let (errors, body) = compile_mxml("<s:Button label='{a + }'/>");
    assert_eq!(errors, 2, "{body}");
    assert!(
        body.contains("Syntax error: expecting identifier before rightparen."),
        "{body}"
    );
    assert!(
        body.contains("Syntax error: expecting rightparen before end of program."),
        "{body}"
    );
}
