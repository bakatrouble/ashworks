//! Inline `<fx:Component>` binding scope tests (split from
//! `builder_checks` for the 400-line layout cap).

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
fn inline_component_bindings_do_not_see_host_members() {
    use flex_compiler_core::{AscAdapter, CssAdapter, SwcAdapter};
    // Forward-reference binding probe (FLEX-35): an inline
    // `<fx:Component>` is a separate unit
    // (`InterfaceCompiler.createInlineComponentUnit`,
    // `InterfaceCompiler.java:1418-1473`), so its bindings resolve
    // against the inline document only — unqualified host `id`s and
    // script vars are undefined there in either declaration order,
    // while explicit `outerDocument.…` (`DocumentInfo.java:80-84`)
    // and inline-local ids resolve.
    let renderer = |expr: &str| {
        format!(
            "<s:List id=\"lst\"><s:itemRenderer><fx:Component>\
             <s:ItemRenderer><s:Label text=\"{{{expr}}}\"/></s:ItemRenderer>\
             </fx:Component></s:itemRenderer></s:List>"
        )
    };
    let (errors, body) = compile_mxml(&format!(
        "<s:TextInput id=\"outerLater\" text=\"hi\"/>{}",
        renderer("outerLater.text")
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Access of undefined property outerLater."),
        "{body}"
    );
    let (errors, body) = compile_mxml(&format!(
        "<fx:Script><![CDATA[[Bindable] public var scriptVar:String = \"x\";]]></fx:Script>{}",
        renderer("scriptVar")
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Access of undefined property scriptVar."),
        "{body}"
    );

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
            .expect("inline binding in scope must compile");
    };
    compile_ok(&format!(
        "{HEAD}<s:TextInput id=\"outerLater\" text=\"hi\"/>{}</s:Application>",
        renderer("outerDocument.outerLater.text")
    ));
    compile_ok(&format!(
        "{HEAD}<s:List id=\"lst\"><s:itemRenderer><fx:Component>\
         <s:ItemRenderer><s:TextInput id=\"innerInput\"/>\
         <s:Label text=\"{{innerInput.text}}\"/></s:ItemRenderer>\
         </fx:Component></s:itemRenderer></s:List></s:Application>"
    ));
}

fn compile_doc(source: &str) -> Result<(), CompileError> {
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
    let roots = vec![Source::inline("T.mxml", mime::MXML, source.to_string())];
    driver.compile(roots, &mut symbols, &mut pre).map(|_| ())
}

const SKIN_HEAD: &str = "<s:Skin xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\">";

#[test]
fn script_close_tag_in_comment_does_not_truncate_script_region() {
    // FLEX-35 PanelBorderSkin: doc prose inside a Script comment
    // carries `</code>`; the bindings text scrapes must end the
    // Script region at the matching `</fx:Script>`, not the first
    // `</` — truncating there leaked the remaining script braces
    // into the binding scan as a bogus `{…}` binding and cascaded
    // ASC syntax errors over the following members.
    let source = format!(
        "{SKIN_HEAD}<fx:Script><![CDATA[\n\
         /* the parent's size and <code>viewMetrics</code> property */\n\
         public function get backgroundImageBounds():Rectangle\n\
         {{\n    return null;\n}}\n\
         ]]></fx:Script><s:Rect id=\"r\" width=\"10\" height=\"10\"/></s:Skin>"
    );
    compile_doc(&source).expect("script with </code> in comment must compile");
}

#[test]
fn mask_binding_script_scope_gap() {
    // Known gap (FLEX-35 PanelBorderSkin layer 2, pre-existing):
    // with a `{…}` binding present, script-member loads in the
    // generated-Script resolver report undefined (own var +
    // inherited `width`/`parent`) instead of resolving. Minimized
    // from cobalt PanelBorderSkin (`mask="{contentMask}"`); the
    // same document without the binding compiles. Update this
    // test when the bindings-validation scope defect is fixed.
    let source = format!(
        "{SKIN_HEAD}<fx:Script><![CDATA[\n\
         override protected function updateDisplayList(uW:Number, uH:Number):void\n\
         {{\n    if (cornerRadius != width) {{ cornerRadius = width; }}\n}}\n\
         private var cornerRadius:Number;\n\
         ]]></fx:Script>\
         <s:Group id=\"contentMask\"/><s:Group id=\"contents\" mask=\"{{contentMask}}\"/>\
         </s:Skin>"
    );
    let err = compile_doc(&source).expect_err("known gap: mask binding loses script scope");
    let CompileError::ReportedDiagnostics { body, .. } = err else {
        panic!("expected pre-rendered diagnostics, got {err:?}");
    };
    assert!(
        body.contains("Access of undefined property cornerRadius."),
        "{body}"
    );
}
