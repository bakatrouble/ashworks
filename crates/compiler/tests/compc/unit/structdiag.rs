//! Structured diagnostics for `compc` (shared `--diagnostics-format`
//! seam with `mxmlc`): records, exit code and text parity.

use ash_compiler::compc::args::CompcInvocation;
use std::process::ExitCode;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

fn run(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = ash_compiler::compc::run(args, &mut out, &mut err);
    (code, out, err)
}

fn scratch(name: &str) -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("compc-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[test]
fn missing_output_error_is_structured_with_same_exit_code() {
    let dir = scratch("structdiag");
    let flexlib = dir.join("frameworks");
    std::fs::create_dir_all(&flexlib).expect("flexlib dir");
    let base: Vec<String> = vec![
        format!("--flexlib={}", flexlib.display()),
        "-include-classes=com.acme.Foo".to_string(),
    ];

    // Text mode (default): one `Error:` line, exit 1.
    let (code, _, err) = run(&base);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        err.contains("Error: configuration variable 'output' was not set"),
        "stderr was: {err}"
    );

    // Structured mode: same exit code, no text on stderr, one record.
    let out_path = dir.join("diag.json");
    let mut args = base.clone();
    args.push("--diagnostics-format=json".to_string());
    args.push(format!("--diagnostics-output={}", out_path.display()));
    let (code, _, err) = run(&args);
    assert_eq!(code, ExitCode::from(1));
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read diag.json");
    assert!(doc.contains("\"schema\": \"flex-diagnostics/1\""), "{doc}");
    assert!(doc.contains("\"name\": \"compc\""), "{doc}");
    assert_eq!(doc.matches("\"severity\": \"error\"").count(), 1, "{doc}");
    assert!(
        doc.contains("\"message\": \"configuration variable 'output' was not set\""),
        "{doc}"
    );
    assert!(doc.contains("\"file\": null"), "{doc}");
}

#[test]
fn diagnostics_flags_parse() {
    let parsed = CompcInvocation::parse(&[
        "-diagnostics-format=sarif".to_string(),
        "-diagnostics-output=out.sarif".to_string(),
        "-output=out.swc".to_string(),
    ])
    .expect("parse diagnostics flags");
    assert_eq!(parsed.diagnostics_format.as_deref(), Some("sarif"));
    assert_eq!(parsed.diagnostics_output.as_deref(), Some("out.sarif"));
}
