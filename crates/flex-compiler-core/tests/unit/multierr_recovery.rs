//! Multi-error recovery wiring (FLEX-7 slice 1): generated-code
//! (`<fx:Script>`) syntax collection, direct-`generate` `parse_all`
//! adoption, and `<fx:Script source="…">` fragment rendering — each
//! shape probed against the reference binary (see
//! `docs/workflow/multi-error-recovery.md`).

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CompileError, Driver, MxmlAdapter, NoPreLink,
    NullBenchmark, Source, SubCompiler, SymbolTable, mime,
};

/// Drive one inline root through a single adapter, returning the abort.
fn drive_inline(
    adapter: &dyn SubCompiler,
    name: &str,
    mime_type: &str,
    text: &str,
) -> Result<(), CompileError> {
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![adapter], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(name, mime_type, text)];
    driver.compile(roots, &mut symbols, &mut pre).map(|_| ())
}

/// Inline `<fx:Script>` syntax burst: the ASC pass over the generated
/// class collects every diagnostic (`parse_generated` recovery),
/// remapped to MXML lines in order — probed against the reference
/// (3 errors, exit 3).
#[test]
fn mxml_script_reports_every_syntax_error_in_reference_order() {
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
        <fx:Script><![CDATA[\n\
        public function f():void {\n\
        var x@ = ;\n\
        var y@ = ;\n\
        var z@ = ;\n\
        }\n\
        ]]></fx:Script>\n\
        </s:Application>";
    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 3, "{body}");
    assert_eq!(body.matches("Error:").count(), 3, "{body}");
    for line in [5_u32, 6, 7] {
        assert!(
            body.contains(&format!("Main.mxml({line}):  Error:")),
            "{body}"
        );
    }
    let x = body.find("var x@ = ;").expect("first excerpt");
    let y = body.find("var y@ = ;").expect("second excerpt");
    let z = body.find("var z@ = ;").expect("third excerpt");
    assert!(x < y && y < z, "{body}");
}

/// Unclosed Script brace: the semicolon error plus the EOF
/// rightbrace cascade, the cascade remapped to the Script embed end
/// line (the `]]></fx:Script>` line) — probed against the reference.
#[test]
fn mxml_script_unclosed_brace_reports_cascade_at_script_end() {
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
        <fx:Script><![CDATA[\n\
        public function f():void {\n\
        var x@ = ;\n\
        ]]></fx:Script>\n\
        </s:Application>";
    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    assert!(body.contains("Main.mxml(5):  Error:"), "{body}");
    assert!(
        body.contains(
            "Main.mxml(6):  Error: Syntax error: expecting rightbrace before end of program.\n\n]]></fx:Script>"
        ),
        "{body}"
    );
}

/// Unclosed Script brace with no other syntax error: the lone EOF
/// cascade still remaps to the embed end instead of the generic
/// stage-failure shape (probed against the reference).
#[test]
fn mxml_script_unclosed_only_reports_eof_at_script_end() {
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
        <fx:Script><![CDATA[\n\
        public function f():void {\n\
        trace(1);\n\
        ]]></fx:Script>\n\
        </s:Application>";
    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "Main.mxml(6):  Error: Syntax error: expecting rightbrace before end of program."
        ),
        "{body}"
    );
}

/// `<fx:Script source="…">` fragment with an unclosed brace: both
/// fragment diagnostics render with the fragment excerpt lookup, and
/// the EOF cascade clamps to the fragment end line (probed: the
/// reference reports lines 4 and 5, never the wrapper EOF line).
#[test]
fn mxml_script_source_reports_excerpt_and_fragment_end() {
    let dir = std::env::temp_dir().join(format!("flex-mxml-scriptsrc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(
        dir.join("frag.as"),
        "public function f():void {\nvar x@ = ;\n",
    )
    .expect("temp frag");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
        <fx:Script source=\"frag.as\"/>\n\
        </s:Application>",
    )
    .expect("temp mxml");
    let adapter = MxmlAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&adapter as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::file(main, mime::MXML)];
    let error = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    assert!(body.contains("frag.as(4):  Error:"), "{body}");
    assert!(
        body.contains(
            "frag.as(5):  Error: Syntax error: expecting rightbrace before end of program."
        ),
        "{body}"
    );
    assert!(
        !body.contains("frag.as(8):"),
        "wrapper EOF line leaked: {body}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Direct `AscAdapter::generate` on a broken unit reports every syntax
/// diagnostic (the shared `parse_all` wiring, not the old
/// single-error `parse_with_defines`).
#[test]
fn asc_generate_reports_every_syntax_error() {
    let text = "package {\n\
        public class Bad {\n\
        public function f():void {\n\
        var x@ = ;\n\
        var y@ = ;\n\
        var z@ = ;\n\
        }\n\
        }\n\
        }\n";
    let source = Source::inline("Bad.as", mime::AS, text);
    let adapter = AscAdapter::new();
    let mut unit = CompilationUnit::for_source(&source);
    let mut symbols = SymbolTable::default();
    let error = adapter
        .generate(&source, &mut unit, &mut symbols)
        .unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 3, "{body}");
    assert_eq!(body.matches("Error:").count(), 3, "{body}");
}

/// Direct `MxmlAdapter::generate` on a malformed document reports
/// every sibling parse error (the parse1 `parse_all_mxml` shape),
/// not just the first — and so does the full `Driver::compile`
/// path over the same document (FLEX-170: merged pair, both
/// entry points pinned).
#[test]
fn mxml_generate_reports_every_parse_error() {
    let text = "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
        xmlns:fx=\"http://ns.adobe.com/mxml/2009\"><fx:Declarations>\
        <fx:Vector id=\"a\"><fx:String>x</fx:String></fx:Vector>\
        <fx:Vector id=\"b\"><fx:String>y</fx:String></fx:Vector>\
        </fx:Declarations></s:Application>";
    let source = Source::inline("Main.mxml", mime::MXML, text);
    let adapter = MxmlAdapter::new();
    let mut unit = CompilationUnit::for_source(&source);
    let mut symbols = SymbolTable::default();
    let error = adapter
        .generate(&source, &mut unit, &mut symbols)
        .unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    assert_eq!(body.matches("Error:").count(), 2, "{body}");

    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    assert_eq!(body.matches("Error:").count(), 2, "{body}");
}
