//! Builder-phase attribute/context rule tests (public API only):
//! `@` directives, state filters, reparenting, Vector elements, and
//! binding-expression syntax — the checks that need no SWC type table.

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
fn vector_text_child_is_object_rvalue() {
    // Character data in a Vector is an `Object` rvalue: assignable
    // to `String` targets? No — `VectorBuilder` logs per element.
    let (errors, body) = compile_mxml(
        "<fx:Declarations><fx:Vector type='String' id='v'>hello</fx:Vector></fx:Declarations>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Elements of this Vector must be assignable to 'String'."),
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
fn reparent_across_basedon_states_allowed() {
    // Regression (v26-array-reparent): `basedOn` does not form a state
    // group (only explicit `stateGroups=` does), so a target in state
    // 'a' may reparent into 'b' even though 'b' is basedOn 'a'.
    use flex_compiler_core::{AscAdapter, CssAdapter, SwcAdapter};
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
    let source = format!(
        "{HEAD}<s:states><s:State name='a'/><s:State name='b' basedOn='a'/></s:states>\
         <s:Group id='g1'><s:Button id='moving' label='m' includeIn='a'/></s:Group>\
         <s:Group id='g2' includeIn='b'><fx:Reparent target='moving' includeIn='b'/></s:Group>\
         </s:Application>"
    );
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("basedOn reparent must compile");
}

#[test]
fn state_group_expands_for_reparent() {
    // `stateGroups='grp'` on state 'a' makes includeIn='grp' resolve
    // (to 'a') both as a filter and for reparent overlap.
    let (errors, body) = compile_mxml(
        "<s:states><s:State name='a' stateGroups='grp'/><s:State name='b'/></s:states>\
         <s:Group id='g1'><s:Button id='moving' label='m' includeIn='grp'/></s:Group>\
         <s:Group id='g2' includeIn='b'><fx:Reparent target='moving' includeIn='a'/></s:Group>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Cannot reparent target 'moving'.  It already exists in state ('a')."),
        "{body}"
    );
    assert!(
        !body.contains("was referenced without being declared"),
        "{body}"
    );
}

#[test]
fn square_bracket_binding_warns_and_xml_binding_exempt() {
    // v08/v06 shape: `[...]` in a binding warns once per access,
    // except inside an XML-typed chain (`UnableToDetectSquareBracketChanges`).
    use flex_compiler_core::{AscAdapter, CssAdapter, SwcAdapter};
    let compile = |body: &str| -> String {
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
        let input = driver
            .compile(roots, &mut symbols, &mut pre)
            .expect("warning-only compile must succeed");
        input
            .units
            .iter()
            .flat_map(|unit| unit.diagnostics.iter().cloned())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let warned = compile(
        "<fx:Declarations><fx:Array id='arr'><fx:String>a</fx:String></fx:Array></fx:Declarations>\
         <s:Button id='b1' label='{arr[0]}'/>",
    );
    assert_eq!(
        warned.matches("square bracket operator").count(),
        1,
        "{warned}"
    );
    let exempt = compile(
        "<fx:Declarations><fx:XMLList id='xlist'><i>one</i></fx:XMLList></fx:Declarations>\
         <s:Label id='l1' text='{xlist.i[1]}'/>",
    );
    assert!(!exempt.contains("square bracket operator"), "{exempt}");
    // An array literal is not a get-expression: no warning
    // (`DataBindingFirstPassEvaluator.java:538-551`); the reference
    // stays silent for `targets="{[b1, b2]}"` bindings.
    let literal = compile("<s:Button id='b1'/><s:Button id='b2'/><s:Label text='{[b1, b2]}'/>");
    assert!(!literal.contains("square bracket operator"), "{literal}");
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

#[test]
fn declarations_id_binding_resolves() {
    // Regression (spark-currencyformatter blessed case): an id declared
    // in <fx:Declarations> must resolve in bindings even when the only
    // Script is import-only (the id scope fragment parses standalone).
    use flex_compiler_core::{AscAdapter, CssAdapter, SwcAdapter};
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
    let source = format!(
        "{HEAD}<fx:Declarations><s:Button id=\"fmt\"/></fx:Declarations>\
         <fx:Script>import flash.globalization.NationalDigitsType;</fx:Script>\
         <s:Label id=\"lab\" text=\"{{fmt.label}}\"/></s:Application>"
    );
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("declarations id binding must compile");
}

#[test]
fn nested_cdata_opener_remaps_to_mxml_line() {
    // `mu-mxml-cdata-open` shape: a second `<![CDATA[` inside the Script
    // body breaks the generated class parse; the diagnostic remaps to
    // the body's MXML line in the `path(line):  Error:` shape.
    let (errors, body) = compile_mxml(
        "<fx:Script><![CDATA[\n<![CDATA[\npublic var title:String = \"hi\";\n]]></fx:Script>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Main.mxml(2):  Error: Syntax error."),
        "{body}"
    );
    assert!(body.contains("\n<![CDATA[\n"), "{body}");
}

#[test]
fn script_public_members_scope_bindings() {
    // `mu-bind-bind-attr-at` shape: the Script body uses top-level
    // `public var`/`public function` (copied into the generated class
    // by the reference), so binding validation must run against that
    // scope: `{title}` resolves, `{@a}` reports `a` undefined.
    let (errors, body) = compile_mxml(
        "<fx:Script><![CDATA[[Bindable]\npublic var title:String = \"hi\";\npublic function go():String { return title; }]]></fx:Script>\
         <s:Label text='{title}'/><s:Label text='{@a}'/>",
    );
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("Access of undefined property a."), "{body}");
    assert!(!body.contains("undefined property title"), "{body}");
}

#[test]
fn unresolved_root_suppresses_child_resolve_errors() {
    // Regression (gfx-tags-testscript blessed case): when the root
    // element itself cannot resolve, the reference reports only the
    // base-class rejection — never per-child resolve errors.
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
        "Main.mxml",
        mime::MXML,
        "<UnitTester xmlns=\"*\" xmlns:fx=\"http://ns.adobe.com/mxml/2009\"><TestCase/></UnitTester>",
    )];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let text = format!("{err:?}");
    assert!(
        text.contains("Unable to locate specified base class"),
        "{text}"
    );
    assert!(!text.contains("Could not resolve <TestCase>"), "{text}");
}

#[test]
fn event_handler_braces_are_not_bindings() {
    // `processEventText` skips binding detection: handler bodies are
    // ActionScript snippets and curly braces are part of the language
    // (`AbstractBuilder.java:616-621`), so an anonymous function in a
    // `click` handler must compile — the reference accepts it and the
    // generated handler carries the body verbatim. Spark child
    // (factory path), halo child (descriptor path), and an
    // `mx:Application` root handler (`creationComplete`) each exercise
    // a different dispatch site.
    use flex_compiler_core::{AscAdapter, CssAdapter, SwcAdapter};
    let compile_ok = |source: &str| {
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
        let roots = vec![Source::inline("Main.mxml", mime::MXML, source.to_string())];
        driver
            .compile(roots, &mut symbols, &mut pre)
            .expect("event handler with braces must compile");
    };
    let handler = "var f:Function = function():Boolean { return true; }; var ok:Boolean = f();";
    compile_ok(&format!(
        "{HEAD}<s:Button id=\"b\" label=\"x\" click=\"{handler}\"/></s:Application>"
    ));
    compile_ok(&format!(
        "<mx:VBox xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:Button id=\"b\" label=\"x\" click=\"{handler}\"/></mx:VBox>"
    ));
    compile_ok(&format!(
        "<mx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:mx=\"library://ns.adobe.com/flex/mx\" \
         creationComplete=\"{handler}\"><mx:Label text=\"hi\"/></mx:Application>"
    ));
}
