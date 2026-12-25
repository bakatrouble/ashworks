//! Structured diagnostics: text-header parsing, typed conversions,
//! JSON/SARIF goldens, capture writer, and the per-target seam.

use std::fmt::Write as _;

use ash_asc_semantics::semantics::validate::{CheckDiagnostic, DiagKind};
use ash_driver::structdiag::{
    CaptureWriter, DiagnosticRecord, DiagnosticsFormat, Severity, group_by_target,
    parse_text_diagnostics, render, render_json, render_sarif,
};

/// Representative captured stderr: one positioned error block, one
/// colon warning block, one bare error, plus non-diagnostic lines.
const SAMPLE_TEXT: &str = "/work/src/App.as(2): col: 9 Error: Definition a:B could not be found.\n\nimport a.B;\n        ^\n\n/work/src/App.as(3): col: 5: Warning: Something odd.\n\nlet x;\n    ^\nError: Unsupported file type: /work/x.txt\n\nUse 'mxmlc -help' for information about using the command line.\n";

fn golden_records() -> Vec<DiagnosticRecord> {
    let mut records = parse_text_diagnostics(SAMPLE_TEXT);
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
fn parse_covers_reference_header_shapes() {
    let records = parse_text_diagnostics(SAMPLE_TEXT);
    assert_eq!(records.len(), 3, "{records:?}");
    assert_eq!(
        records[0],
        DiagnosticRecord {
            file: Some("/work/src/App.as".to_string()),
            line: Some(2),
            column: Some(9),
            severity: Severity::Error,
            message: "Definition a:B could not be found.".to_string(),
            code: None,
            target: None,
            byte_span: None,
        }
    );
    assert_eq!(records[1].severity, Severity::Warning);
    assert_eq!(records[1].line, Some(3));
    assert_eq!(records[1].column, Some(5));
    assert_eq!(records[1].message, "Something odd.");
    assert_eq!(records[2].file, None);
    assert_eq!(records[2].line, None);
    assert_eq!(records[2].message, "Unsupported file type: /work/x.txt");
}

#[test]
fn parse_handles_file_and_line_only_shapes() {
    let text = "/work/a.mxml(7):  Error: Type was not found.\n\n<Widget/>\n/work/a.mxml: Error: file level.\ncommand line: Error: unknown variable.\nDefaults: Warning: careful.\n";
    let records = parse_text_diagnostics(text);
    assert_eq!(records.len(), 4, "{records:?}");
    assert_eq!(records[0].file.as_deref(), Some("/work/a.mxml"));
    assert_eq!(records[0].line, Some(7));
    assert_eq!(records[0].column, None);
    assert_eq!(records[1].file.as_deref(), Some("/work/a.mxml"));
    assert_eq!(records[1].line, None);
    // Pseudo-sources pass through verbatim as the file token.
    assert_eq!(records[2].file.as_deref(), Some("command line"));
    assert_eq!(records[3].severity, Severity::Warning);
    assert_eq!(records[3].file.as_deref(), Some("Defaults"));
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
    // Text-parsed and line-only sources never invent spans,
    // and the span never leaks into the JSON schema.
    for record in parse_text_diagnostics(SAMPLE_TEXT) {
        assert_eq!(record.byte_span, None);
    }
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
