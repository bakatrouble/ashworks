//! Structured diagnostics: text-header parsing, typed conversions,
//! JSON/SARIF goldens, capture writer, and the per-target seam.

use std::fmt::Write as _;

use ash_asc_semantics::semantics::validate::{CheckDiagnostic, DiagKind};
use ash_driver::structdiag::{
    CaptureWriter, DiagnosticRecord, DiagnosticsFormat, Severity, group_by_target, render,
    render_json, render_sarif,
};

fn golden_records() -> Vec<DiagnosticRecord> {
    let mut records = vec![
        DiagnosticRecord {
            file: Some("/work/src/App.as".to_string()),
            line: Some(2),
            column: Some(9),
            severity: Severity::Error,
            message: "Definition a:B could not be found.".to_string(),
            code: None,
            target: None,
            byte_span: None,
        },
        DiagnosticRecord {
            file: Some("/work/src/App.as".to_string()),
            line: Some(3),
            column: Some(5),
            severity: Severity::Warning,
            message: "Something odd.".to_string(),
            code: None,
            target: None,
            byte_span: None,
        },
        DiagnosticRecord::new(Severity::Error, "Unsupported file type: /work/x.txt"),
    ];
    let asc = ash_asc_semantics::semantics::Diagnostic {
        path: "/work/src/B.as".to_string(),
        message: "Access of undefined property i.".to_string(),
        span: ash_asc_parser::lexer::Span {
            offset: 0,
            len: 1,
            line: 4,
            column: 7,
        },
        severity: ash_asc_semantics::semantics::Severity::Error,
        code: ash_asc_parser::AscCode::UnfoundProperty,
    };
    records.push(DiagnosticRecord::from_asc_diagnostic(&asc).with_target("B.as"));
    records
}

#[test]
fn json_golden() {
    let expected = r#"{
  "schema": "flex-diagnostics/1",
  "tool": {
    "name": "mxmlc",
    "version": "0.1.0"
  },
  "diagnostics": [
    {
      "severity": "error",
      "message": "Definition a:B could not be found.",
      "file": "/work/src/App.as",
      "line": 2,
      "column": 9,
      "code": null,
      "target": null
    },
    {
      "severity": "warning",
      "message": "Something odd.",
      "file": "/work/src/App.as",
      "line": 3,
      "column": 5,
      "code": null,
      "target": null
    },
    {
      "severity": "error",
      "message": "Unsupported file type: /work/x.txt",
      "file": null,
      "line": null,
      "column": null,
      "code": null,
      "target": null
    },
    {
      "severity": "error",
      "message": "Access of undefined property i.",
      "file": "/work/src/B.as",
      "line": 4,
      "column": 7,
      "code": "UnfoundProperty",
      "target": "B.as"
    }
  ]
}
"#;
    assert_eq!(render_json(&golden_records(), "mxmlc", "0.1.0"), expected);
}

#[test]
fn sarif_golden() {
    let expected = r#"{
  "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
  "version": "2.1.0",
  "runs": [
    {
      "tool": {
        "driver": {
          "name": "mxmlc",
          "version": "0.1.0",
          "rules": [
            {"id": "UnfoundProperty", "name": "UnfoundProperty"}
          ]
        }
      },
      "results": [
        {
          "level": "error",
          "message": {"text": "Definition a:B could not be found."},
          "locations": [
            {
              "physicalLocation": {
                "artifactLocation": {"uri": "/work/src/App.as"},
                "region": {"startLine": 2, "startColumn": 9}
              }
            }
          ]
        },
        {
          "level": "warning",
          "message": {"text": "Something odd."},
          "locations": [
            {
              "physicalLocation": {
                "artifactLocation": {"uri": "/work/src/App.as"},
                "region": {"startLine": 3, "startColumn": 5}
              }
            }
          ]
        },
        {
          "level": "error",
          "message": {"text": "Unsupported file type: /work/x.txt"}
        },
        {
          "ruleId": "UnfoundProperty",
          "level": "error",
          "message": {"text": "Access of undefined property i."},
          "locations": [
            {
              "physicalLocation": {
                "artifactLocation": {"uri": "/work/src/B.as"},
                "region": {"startLine": 4, "startColumn": 7}
              }
            }
          ]
        }
      ]
    }
  ]
}
"#;
    assert_eq!(render_sarif(&golden_records(), "mxmlc", "0.1.0"), expected);
}

#[test]
fn empty_and_text_rendering() {
    assert_eq!(render(&[], DiagnosticsFormat::Text, "mxmlc", "0.1.0"), None);
    let json = render_json(&[], "compc", "0.2.0");
    assert!(json.contains("\"diagnostics\": []"), "{json}");
    assert!(json.contains("\"name\": \"compc\""), "{json}");
    let sarif = render_sarif(&[], "compc", "0.2.0");
    assert!(sarif.contains("\"results\": []"), "{sarif}");
    assert!(!sarif.contains("rules"), "{sarif}");
    assert_eq!(
        DiagnosticsFormat::from_flag(Some("json")),
        DiagnosticsFormat::Json
    );
    assert_eq!(
        DiagnosticsFormat::from_flag(Some("bogus")),
        DiagnosticsFormat::Text
    );
    assert_eq!(DiagnosticsFormat::from_flag(None), DiagnosticsFormat::Text);
}

#[test]
fn json_escaping() {
    let record = DiagnosticRecord::new(Severity::Error, "say \"hi\" \\ path\nnext\tend");
    let json = render_json(&[record], "mxmlc", "0.1.0");
    assert!(
        json.contains(r#""message": "say \"hi\" \\ path\nnext\tend""#),
        "{json}"
    );
}

#[test]
fn typed_conversions_carry_only_what_the_type_has() {
    // ValidationError: line kept, line 0 = file-level, never a code.
    let positioned = ash_mxml::r#gen::ValidationError {
        line: 12,
        message: "bad attr".to_string(),
    };
    let record = DiagnosticRecord::from_validation_error("/w/A.mxml", &positioned);
    assert_eq!(record.line, Some(12));
    assert_eq!(record.column, None);
    assert_eq!(record.code, None);
    let file_level = ash_mxml::r#gen::ValidationError {
        line: 0,
        message: "file level".to_string(),
    };
    assert_eq!(
        DiagnosticRecord::from_validation_error("/w/A.mxml", &file_level).line,
        None
    );

    // CheckDiagnostic: severity from the typed DiagKind.
    let base = CheckDiagnostic {
        path: "/w/A.as".to_string(),
        line: 3,
        col: 4,
        body: "body".to_string(),
        excerpt: String::new(),
        kind: DiagKind::Error,
    };
    assert_eq!(
        DiagnosticRecord::from_check_diagnostic(&base).severity,
        Severity::Error
    );
    let warning = CheckDiagnostic {
        kind: DiagKind::LintWarning,
        ..base.clone()
    };
    let record = DiagnosticRecord::from_check_diagnostic(&warning);
    assert_eq!(record.severity, Severity::Warning);
    assert_eq!(record.line, Some(3));
    let file_error = CheckDiagnostic {
        kind: DiagKind::FileError,
        ..base
    };
    let record = DiagnosticRecord::from_check_diagnostic(&file_error);
    assert_eq!(record.severity, Severity::Error);
    assert_eq!(record.line, None);

    // ASC diagnostic: uncoded stays codeless, zero span is unpositioned.
    let uncoded = ash_asc_semantics::semantics::Diagnostic {
        path: "/w/A.as".to_string(),
        message: "plain".to_string(),
        span: ash_asc_parser::lexer::Span {
            offset: 0,
            len: 0,
            line: 0,
            column: 0,
        },
        severity: ash_asc_semantics::semantics::Severity::Warning,
        code: ash_asc_parser::AscCode::Uncoded,
    };
    let record = DiagnosticRecord::from_asc_diagnostic(&uncoded);
    assert_eq!(record.severity, Severity::Warning);
    assert_eq!(record.code, None);
    assert_eq!(record.line, None);
    assert_eq!(record.column, None);
}

#[test]
fn group_by_target_preserves_first_appearance_order() {
    let records = vec![
        DiagnosticRecord::new(Severity::Error, "a"),
        DiagnosticRecord::new(Severity::Error, "b").with_target("T.as"),
        DiagnosticRecord::new(Severity::Warning, "c"),
        DiagnosticRecord::new(Severity::Error, "d").with_target("T.as"),
        DiagnosticRecord::new(Severity::Error, "e").with_target("U.as"),
    ];
    let groups = group_by_target(&records);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].0, None);
    assert_eq!(groups[0].1.len(), 2);
    assert_eq!(groups[1].0, Some("T.as"));
    assert_eq!(groups[1].1.len(), 2);
    assert_eq!(groups[2].0, Some("U.as"));
    assert_eq!(groups[2].1.len(), 1);
}

#[test]
fn typed_conversions_thread_byte_spans() {
    // asc-semantics diagnostics carry a full byte span.
    let asc = ash_asc_semantics::semantics::Diagnostic {
        path: "/work/src/B.as".to_string(),
        message: "Access of undefined property i.".to_string(),
        span: ash_asc_parser::lexer::Span {
            offset: 40,
            len: 3,
            line: 4,
            column: 7,
        },
        severity: ash_asc_semantics::semantics::Severity::Warning,
        code: ash_asc_parser::AscCode::Uncoded,
    };
    let record = DiagnosticRecord::from_asc_diagnostic(&asc);
    assert_eq!(record.byte_span, Some((40, 43)));
    assert_eq!(record.severity, Severity::Warning);
    // Spanless (line 0) diagnostics carry no byte span.
    let unpositioned = ash_asc_semantics::semantics::Diagnostic {
        span: ash_asc_parser::lexer::Span::default(),
        ..asc.clone()
    };
    assert_eq!(
        DiagnosticRecord::from_asc_diagnostic(&unpositioned).byte_span,
        None
    );
    // Parse errors carry a byte point span + typed code.
    let error = ash_asc_parser::parser::ParseError {
        offset: 12,
        line: 2,
        column: 5,
        message: "Syntax error: expecting semicolon.".to_string(),
        code: ash_asc_parser::AscCode::Uncoded,
        found: None,
    };
    let record = DiagnosticRecord::from_parse_error("/work/T.as", &error);
    assert_eq!(record.byte_span, Some((12, 12)));
    assert_eq!(record.line, Some(2));
    assert_eq!(record.column, Some(5));
    assert_eq!(record.code, None);
    // Line/column-only records never carry byte spans, and the span
    // never leaks into the JSON schema.
    let line_only = DiagnosticRecord {
        file: Some("/work/T.as".to_string()),
        line: Some(2),
        column: Some(5),
        ..DiagnosticRecord::new(Severity::Error, "line only")
    };
    assert_eq!(line_only.byte_span, None);
    let json = render_json(&[record], "mxmlc", "0.1.0");
    assert!(!json.contains("byte_span"), "{json}");
    assert!(!json.contains("\"span\""), "{json}");
}

#[test]
fn capture_writer_tee_and_capture_only_modes() {
    let mut inner = String::new();
    {
        let mut capture = CaptureWriter::new(&mut inner, true);
        let _ = writeln!(capture, "Error: one");
        assert_eq!(capture.captured(), "Error: one\n");
    }
    assert_eq!(inner, "Error: one\n", "tee passes through");

    let mut inner2 = String::new();
    {
        let mut capture = CaptureWriter::new(&mut inner2, false);
        let _ = writeln!(capture, "Error: two");
        assert_eq!(capture.captured(), "Error: two\n");
    }
    assert_eq!(inner2, "", "capture-only suppresses");
}
