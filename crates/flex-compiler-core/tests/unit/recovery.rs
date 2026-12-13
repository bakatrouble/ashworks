//! Driver recovery and exit-rule regression tests (public API only).
//!
//! Covers the FLEX-41 contract: the driver surfaces every syntax
//! diagnostic per file in reference order (`parse_all` wiring, not just
//! the first error), MXML element-level recovery reports all sibling
//! errors, binding/embed/include validations abort with pre-rendered
//! blocks, and every abort carries the `Error:` count for the exit code.

use flex_compiler_core::{
    AscAdapter, CompileConfig, CompileError, Driver, MxmlAdapter, NoPreLink, NullBenchmark, Source,
    SubCompiler, SymbolTable, mime,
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

/// `mu-as-inject-squote` shape: one string-recovery error plus the two
/// missing-brace cascades, in reference order (not just the first).
#[test]
fn asc_reports_every_syntax_error_in_reference_order() {
    let text = "package {\n\
        public class MuAsInjectSquote {\n\
        \x20   public function MuAsInjectSquote() {}\n\
        \x20   public function run():String { return \"hi\"; }\n\
        \x20   private v'ar count:int = 0;\n\
        }";
    let error = drive_inline(&AscAdapter::new(), "Bad.as", mime::AS, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 3, "{body}");
    assert_eq!(body.matches("Error:").count(), 3, "{body}");
    let string = body
        .find("must be terminated before the line break")
        .expect("lex error");
    let first_brace = body
        .find("expecting rightbrace before end of program")
        .expect("cascade");
    assert!(string < first_brace, "{body}");
    assert!(body.contains("Bad.as(5): col: 14 Error:"), "{body}");
}

/// The error count rides the diagnostic for the exit rule (300 errors →
/// exit 44 = 300 mod 256 on the CLI side).
#[test]
fn asc_error_count_covers_burst_inputs() {
    let mut text = "package {\npublic class Burst {\npublic function f():void {\n".to_string();
    for index in 0..300 {
        use std::fmt::Write as _;
        let _ = writeln!(text, "var x{index}@ = ;");
    }
    text.push_str("}\n}\n}\n");
    let error = drive_inline(&AscAdapter::new(), "Burst.as", mime::AS, &text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(
        errors,
        300,
        "first blocks: {}",
        &body[..body.len().min(400)]
    );
    assert_eq!(body.matches("Error:").count(), 300);
}

/// `e13`-adjacent shape: two broken siblings report two diagnostics in
/// document order (element-level recovery, exit 2 on the CLI side).
#[test]
fn mxml_reports_every_sibling_parse_error() {
    let text = "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
        xmlns:fx=\"http://ns.adobe.com/mxml/2009\"><fx:Declarations>\
        <fx:Vector id=\"a\"><fx:String>x</fx:String></fx:Vector>\
        <fx:Vector id=\"b\"><fx:String>y</fx:String></fx:Vector>\
        </fx:Declarations></s:Application>";
    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    assert_eq!(body.matches("Error:").count(), 2, "{body}");
}

/// `e56-undefined-bindings` shape: one block per undefined name in file
/// order, with the binding line as excerpt.
#[test]
fn mxml_bindings_report_undefined_names_in_file_order() {
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\" \
        xmlns:mx=\"library://ns.adobe.com/flex/mx\">\n\
        \x20   <s:Button id=\"b1\" label=\"{noSuchVar}\"/>\n\
        \x20   <s:Label id=\"l1\" text=\"{alsoMissing.foo(1)}\"/>\n\
        </s:Application>";
    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    let first = body
        .find("Access of undefined property noSuchVar.")
        .expect("first binding");
    let second = body
        .find("Access of undefined property alsoMissing.")
        .expect("second binding");
    assert!(first < second, "{body}");
    assert!(body.contains("Main.mxml(3):  Error:"), "{body}");
    assert!(body.contains("Main.mxml(4):  Error:"), "{body}");
}

/// `mu-bind-bind-twoway-bad` shape: a two-way `@{x y}` generates the
/// expression twice as a statement-position assignment target, so ASC
/// reports the attribute/directive diagnostic once at the binding line
/// and once at the generated program's EOF line.
#[test]
fn mxml_twoway_binding_reports_attribute_error_twice() {
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\" \
        xmlns:mx=\"library://ns.adobe.com/flex/mx\">\n\
        <s:TextInput text=\"@{x y}\"/>\n\
        </s:Application>";
    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    assert_eq!(body.matches("Error:").count(), 2, "{body}");
    let message = "Syntax error: expected a definition keyword (such as function) after attribute x, not y.";
    assert_eq!(body.matches(message).count(), 2, "{body}");
    assert!(body.contains("Main.mxml(3):  Error:"), "{body}");
    assert!(body.contains("Main.mxml(4):  Error:"), "{body}");
    // The EOF-line fragment diagnostic is reported first.
    assert!(
        body.find("Main.mxml(4):  Error:")
            < body.find("Main.mxml(3):  Error:")
    );
}

/// Bindings over document scope (Script vars, component ids) stay silent.
#[test]
fn mxml_bindings_resolve_document_scope() {
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\" \
        xmlns:mx=\"library://ns.adobe.com/flex/mx\">\n\
        <fx:Script><![CDATA[\n\
        \x20       [Bindable]\n\
        \x20       public var title:String = \"hi\";\n\
        \x20   ]]></fx:Script>\n\
        \x20   <s:Button id=\"b1\" label=\"{title}\"/>\n\
        \x20   <s:Label id=\"l1\" text=\"{b1.label}\"/>\n\
        </s:Application>";
    drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, text)
        .expect("document-scope bindings resolve");
}

/// `e26-embed-missing` shape: an unresolvable MXML `@Embed` aborts with
/// the two file-level transcoding blocks.
#[test]
fn mxml_missing_embed_reports_both_transcoding_errors() {
    let dir = std::env::temp_dir().join(format!("flex-mxml-embed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\" \
        xmlns:mx=\"library://ns.adobe.com/flex/mx\">\n\
        \x20   <s:BitmapImage id=\"img\" source=\"@Embed(source='ghost.png')\"/>\n\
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
    assert!(
        body.contains("unable to resolve 'ghost.png' for transcoding"),
        "{body}"
    );
    assert!(body.contains("Unable to transcode ghost.png."), "{body}");
    std::fs::remove_dir_all(&dir).ok();
}

/// `mu-as-bom2` shape: the file stem must match the class defined
/// inside (reported file-wide without a line).
#[test]
fn asc_class_filename_mismatch_reports_source_path_error() {
    let dir = std::env::temp_dir().join(format!("flex-asc-filename-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let main = dir.join("Main.as");
    std::fs::write(
        &main,
        "package {\npublic class Other {\npublic function Other() {}\n}\n}\n",
    )
    .expect("temp as");
    let adapter = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&adapter as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::file(main, mime::AS)];
    let error = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "A file found in a source-path 'Main' must have the same name \
             as the class definition inside the file 'Other'."
        ),
        "{body}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
/// `as3-x-include-missing-00` shape: a missing include reports the open
/// error plus the follow-on cascade when another statement follows.
#[test]
fn asc_missing_include_reports_open_error_and_cascade() {
    let dir = std::env::temp_dir().join(format!("flex-asc-include-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let main = dir.join("Main.as");
    std::fs::write(
        &main,
        "package {\n\
        import flash.display.Sprite;\n\
        public class Main extends Sprite {\n\
        public function Main() {\n\
        include \"nope-missing-200.as\"\n\
        trace(1);\n\
        }\n\
        }\n\
        }\n",
    )
    .expect("temp as");
    let adapter = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&adapter as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::file(main, mime::AS)];
    let error = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    assert!(body.contains("Unable to open included file:"), "{body}");
    assert!(body.contains("nope-missing-200.as"), "{body}");
    assert!(
        body.contains("expecting rightbrace before trace."),
        "{body}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
