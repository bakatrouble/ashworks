//! `<fx:Private>` subtree behavior at the driver level (public API
//! only): skipped script bodies never reach the generated class
//! (`MxmlScanner.java:300-313`, `Grammar.jj:932-942`), and the Private
//! tag's own attributes go through the `SyntaxAnalyzer`
//! extra-attribute pass (`SyntaxAnalyzer.java:403-405,532-587` with
//! `PrivateNode.attributes = {}`, `PrivateNode.java:38-41`).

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

fn compile(body: &str) -> Result<(), (usize, String)> {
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
    match driver.compile(roots, &mut symbols, &mut pre) {
        Ok(_) => Ok(()),
        Err(CompileError::ReportedDiagnostics { body, errors, .. }) => Err((errors, body)),
        Err(other) => panic!("expected diagnostics or success, got {other:?}"),
    }
}

fn err(body: &str) -> (usize, String) {
    compile(body).expect_err("document must be rejected")
}

fn ok(body: &str) {
    if let Err((errors, body)) = compile(body) {
        panic!("document must compile ({errors} errors):\n{body}");
    }
}

#[test]
fn syntax_invalid_private_script_compiles() {
    // The reference `mxmlc` exits 0: the Private script body is
    // skipped by the scanner and never becomes part of the generated
    // class the ASC parse later checks (probe-verified).
    ok(
        "<fx:Private><fx:Script><![CDATA[public var x: ;;; not valid !!!]]>\
        </fx:Script></fx:Private>",
    );
}

#[test]
fn valid_private_script_compiles() {
    ok("<fx:Script><![CDATA[public var okv:int = 2;]]></fx:Script>\
        <fx:Private><fx:Script><![CDATA[public var secret:int = 1;]]></fx:Script></fx:Private>");
}

#[test]
fn private_unknown_attribute_rejected() {
    let (errors, body) = err("<fx:Private foo=\"bar\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Unknown attribute: foo on <fx:Private>"),
        "{body}"
    );
}

#[test]
fn private_language_namespace_attribute_rejected_expanded() {
    // Language-namespace attributes must be understood
    // (`SyntaxAnalyzer.java:563-576`); the message carries the
    // expanded QName (`http://ns.adobe.com/mxml/2009:foo`).
    let (errors, body) = err("<fx:Private fx:foo=\"1\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Unknown attribute: http://ns.adobe.com/mxml/2009:foo on <fx:Private>"),
        "{body}"
    );
}

#[test]
fn private_foreign_namespace_attribute_ignored() {
    // Document-version-4 rule (`SyntaxAnalyzer.java:563-576`):
    // attributes in neither the node namespace nor the language
    // namespace are design-time metadata and are ignored.
    ok("<fx:Private mx:foo=\"1\"/>");
}

#[test]
fn private_includein_attribute_rejected() {
    let (errors, body) = err("<fx:Private includeIn=\"s1\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "The includeIn and excludeFrom attributes are not allowed on \
             MXML language tag 'Private'."
        ),
        "{body}"
    );
}

#[test]
fn private_scoped_attribute_reports_base_name() {
    // Scoped names are analyzed to their base before the unknown
    // check (`SyntaxAnalyzer.java:539-544`).
    let (errors, body) = err("<fx:Private foo.bar=\"1\"/>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Unknown attribute: foo on <fx:Private>"),
        "{body}"
    );
}
