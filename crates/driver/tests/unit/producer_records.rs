//! Producer-family record tests: each moved adapter family attaches
//! `ReportedRecord`s beside its legacy text, covering file/line/column,
//! severity, message and stable code.

use ash_as3::adapters::{CssAdapter, MxmlAdapter};
use ash_driver::adapters::I18nAdapter;
use ash_driver::{Driver, FxgAdapter, NullBenchmark};
use ash_resolve::{
    CompileConfig, CompileError, NoPreLink, ReportedRecord, ReportedSeverity, Source, SubCompiler,
    SymbolTable, mime,
};

fn drive(adapter: &dyn SubCompiler, source: Source) -> Result<ash_driver::LinkInput, CompileError> {
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![adapter], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    driver.compile(vec![source], &mut symbols, &mut pre)
}

fn reported(error: CompileError) -> (String, usize, Vec<ReportedRecord>) {
    let CompileError::ReportedDiagnostics {
        body,
        errors,
        records,
        ..
    } = error
    else {
        panic!("expected ReportedDiagnostics, got {error:?}");
    };
    (body, errors, records)
}

#[test]
fn mxml_parse_diagnostics_carry_typed_records() {
    let junk = "junk before the root";
    let text = format!("{junk}\n<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>\n");
    let error = drive(
        &MxmlAdapter::new(),
        Source::inline("Main.mxml", mime::MXML, text),
    )
    .expect_err("prolog rejection");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 1, "{body}");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.code.as_deref(), Some("mxml-parse"));
    assert_eq!(record.severity, ReportedSeverity::Error);
    assert_eq!(record.file.as_deref(), Some("Main.mxml"));
    assert_eq!((record.line, record.column), (Some(1), Some(1)));
    assert_eq!(record.message, "Content is not allowed in prolog.");
    // Text stays the reference shape, now rendered from the record.
    assert_eq!(
        body,
        format!("Main.mxml(1): col: 1 Error: Content is not allowed in prolog.\n\n{junk}\n^\n")
    );
}

#[test]
fn mxml_validation_diagnostics_carry_typed_records() {
    let text = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\
        <s:Button label=\"@Nope('x')\"/></s:Application>";
    let error = drive(
        &MxmlAdapter::new(),
        Source::inline("Main.mxml", mime::MXML, text),
    )
    .expect_err("unknown directive");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 1, "{body}");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].code.as_deref(), Some("mxml-validation"));
    assert!(
        records[0]
            .message
            .contains("unrecognized compile-time directive"),
        "{:?}",
        records[0]
    );
    assert!(body.contains(&records[0].message), "{body}");
}

#[test]
fn mxml_script_source_errors_carry_typed_records() {
    let dir = std::env::temp_dir().join(format!("flex-prodrec-script-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <fx:Script source=\"nope.as\"/>\n</s:Application>",
    )
    .expect("temp mxml");
    let error = drive(&MxmlAdapter::new(), Source::file(main, mime::MXML))
        .expect_err("missing script source");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 1, "{body}");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.code.as_deref(), Some("mxml-script-source"));
    assert_eq!(record.line, Some(3));
    assert_eq!(record.message, "Problem finding external file: nope.as");
    assert!(
        record
            .file
            .as_deref()
            .is_some_and(|f| f.ends_with("Main.mxml"))
    );
    assert!(body.contains("Main.mxml(3): Error: Problem finding external file: nope.as"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn embed_errors_carry_typed_records() {
    let dir = std::env::temp_dir().join(format!("flex-prodrec-embed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <s:BitmapImage id=\"img\" source=\"@Embed(source='ghost.png')\"/>\n\
         </s:Application>",
    )
    .expect("temp mxml");
    let error =
        drive(&MxmlAdapter::new(), Source::file(main, mime::MXML)).expect_err("missing embed");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 2, "{body}");
    assert_eq!(records.len(), 2);
    assert!(
        records
            .iter()
            .all(|record| record.code.as_deref() == Some("embed")),
        "{records:?}"
    );
    assert!(
        records
            .iter()
            .all(|record| record.severity == ReportedSeverity::Error),
        "{records:?}"
    );
    assert!(body.contains(&records[0].message), "{body}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn css_errors_carry_typed_records() {
    let dir = std::env::temp_dir().join(format!("flex-prodrec-css-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Main.css");
    std::fs::write(
        &path,
        "@font-face {\n  fontFamily: \"NoSrcFace\";\n}\nglobal { color: red; }\n",
    )
    .expect("temp css");
    let error = drive(&CssAdapter::new(), Source::file(path.clone(), mime::CSS))
        .expect_err("font-face without source aborts");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 2, "{body}");
    assert_eq!(
        records
            .iter()
            .filter(|record| record.severity == ReportedSeverity::Error)
            .count(),
        errors
    );
    assert!(
        records
            .iter()
            .all(|record| record.code.as_deref() == Some("css")),
        "{records:?}"
    );
    assert!(
        records
            .iter()
            .any(|record| record.severity == ReportedSeverity::Warning),
        "{records:?}"
    );
    let error_record = records
        .iter()
        .find(|record| record.severity == ReportedSeverity::Error)
        .expect("error record");
    assert!(
        error_record
            .file
            .as_deref()
            .is_some_and(|f| f.ends_with("Main.css"))
    );
    assert!(error_record.line.is_some());
    assert!(body.contains(&error_record.message), "{body}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn fxg_parse_and_warning_carry_typed_records() {
    let bad = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect bogusAttr=\"1\"/></Graphic>";
    let error = drive(
        &FxgAdapter::new(),
        Source::inline("fxg/views/bad3.fxg", mime::FXG, bad),
    )
    .expect_err("bad attribute");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 1, "{body}");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.code.as_deref(), Some("fxg"));
    assert_eq!(record.severity, ReportedSeverity::Error);
    assert_eq!(record.file.as_deref(), Some("fxg/views/bad3.fxg"));
    assert_eq!((record.line, record.column), (Some(1), Some(82)));
    assert!(record.message.starts_with("FXG parse exception: "));
    assert!(body.contains(&record.message), "{body}");

    let drift = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"9.9\"><Rect/></Graphic>";
    let link = drive(
        &FxgAdapter::new(),
        Source::inline("fxg/views/drift.fxg", mime::FXG, drift),
    )
    .expect("drift warns");
    let diags = &link.units[0].diags.list;
    assert_eq!(diags.len(), 1);
    let warning = diags[0].record().expect("typed warning record");
    assert_eq!(warning.code.as_deref(), Some("fxg"));
    assert_eq!(warning.severity, ReportedSeverity::Warning);
    assert_eq!(warning.file.as_deref(), Some("fxg/views/drift.fxg"));
    assert!(
        diags[0].text.contains(&warning.message),
        "{}",
        diags[0].text
    );
}

#[test]
fn i18n_properties_diagnostics_carry_typed_records() {
    let error = drive(
        &I18nAdapter::new(),
        Source::inline("core.properties", mime::PROPERTIES, "a=Bad \\u12G4 end\n"),
    )
    .expect_err("malformed encoding");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 1, "{body}");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.code.as_deref(), Some("i18n"));
    assert_eq!(record.severity, ReportedSeverity::Error);
    assert_eq!(record.file, None);
    assert!(
        record
            .message
            .contains("The encoding for the given string is malformed"),
        "{record:?}"
    );
    assert_eq!(body, format!("Error: {}\n", record.message));
}

#[test]
fn binding_diagnostics_carry_typed_records() {
    let text = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\
        <s:Button label=\"{nope}\"/></s:Application>";
    let error = drive(
        &MxmlAdapter::new(),
        Source::inline("Main.mxml", mime::MXML, text),
    )
    .expect_err("undefined binding");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 1, "{body}");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.code.as_deref(), Some("unfound-property"));
    assert_eq!(record.message, "Access of undefined property nope.");
    assert!(
        record
            .file
            .as_deref()
            .is_some_and(|f| f.ends_with("Main.mxml"))
    );
    assert_eq!(record.line, Some(1));
    assert!(
        body.contains("Access of undefined property nope."),
        "{body}"
    );
}

#[test]
fn generated_code_diagnostics_carry_typed_records() {
    let text = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\
        <fx:Script><![CDATA[var s:Boolean;\npublic function Main() { s = true; }]]></fx:Script>\
        </s:Application>";
    let error = drive(
        &MxmlAdapter::new(),
        Source::inline("Main.mxml", mime::MXML, text),
    )
    .expect_err("multiple constructor");
    let (body, errors, records) = reported(error);
    assert_eq!(errors, 1, "{body}");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.code.as_deref(), Some("generated-code"));
    assert_eq!(
        record.message,
        "Multiple constructor definitions found. Constructor may not be defined in <Script/> code."
    );
    assert!(
        record
            .file
            .as_deref()
            .is_some_and(|f| f.ends_with("Main.mxml"))
    );
    assert!(
        body.contains("Multiple constructor definitions found."),
        "{body}"
    );
}
