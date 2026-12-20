//! End-to-end output assertions: files emitted, HTML contents derived
//! from parsed sources, ordering, and success/cleanup rules.

use std::process::ExitCode;

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ashworks_compat::asdoc::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

fn run_inherit_e2e(tag: &str) -> (std::path::PathBuf, String) {
    let out = crate::scratch(tag);
    let src = crate::fixture("inherit");
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-main-title",
        "Inherit Docs",
        "-footer",
        "Footer text",
        "-keep-xml=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    (out, stdout)
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "end-to-end assertion list over one generated HTML tree"
)]
fn end_to_end_html_pages_from_sources() {
    let (out, stdout) = run_inherit_e2e("e2e-html");
    let expected = stdout
        .trim()
        .strip_prefix("Documentation was created in ")
        .unwrap()
        .trim_end_matches('/');
    assert_eq!(
        std::fs::canonicalize(expected).unwrap(),
        std::fs::canonicalize(&out).unwrap()
    );
    for file in [
        "index.html",
        "class-summary.html",
        "package-summary.html",
        "com/example/package-detail.html",
        "com/example/Base.html",
        "com/example/Sub.html",
    ] {
        assert!(out.join(file).is_file(), "missing {file}");
    }
    let sub = std::fs::read_to_string(out.join("com/example/Sub.html")).unwrap();
    assert!(sub.contains("Sub class doc. Base class doc."));
    assert!(sub.contains("Sub method. Base method."));
    assert!(sub.contains("Base getter."));
    assert!(sub.contains("Own doc."));
    assert!(sub.contains("Footer text"));
    assert!(!sub.contains("Hidden base."));
    let base = std::fs::read_to_string(out.join("com/example/Base.html")).unwrap();
    assert!(base.contains("Base class doc."));
    // @private members are omitted from HTML but kept in XML.
    assert!(!base.contains("Hidden base."));
    assert!(base.contains("Base field."));
    let index = std::fs::read_to_string(out.join("index.html")).unwrap();
    assert!(index.contains("com.example.Base"));
    assert!(index.contains("com.example.Sub"));
    assert!(index.contains("Footer text"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn end_to_end_toplevel_xml_from_sources() {
    let (out, _stdout) = run_inherit_e2e("e2e-xml");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("<classRec name='Base' fullname='com.example:Base'"));
    assert!(xml.contains("sourcefile='"));
    assert!(xml.contains("<method name='m' fullname='com.example:Base/m'"));
    assert!(xml.contains("<param><![CDATA[x the x]]></param>"));
    assert!(xml.contains("<return><![CDATA[base result]]></return>"));
    // XML keeps @private members with the reference private tag.
    assert!(xml.contains("<private><![CDATA[]]></private>"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn skip_xsl_suppresses_html_and_success_message() {
    let out = crate::scratch("e2e-skip");
    let src = crate::fixture("inherit");
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stdout.contains("Loading configuration file") || stdout.is_empty());
    assert!(!stdout.contains("Documentation was created in"));
    assert!(out.join("toplevel.xml").is_file());
    assert!(out.join("asdoc-model.json").is_file());
    assert!(!out.join("index.html").exists());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn explicit_templates_path_without_keep_xml_removes_toplevel_xml() {
    let dir = crate::scratch("e2e-cleanup");
    let templates = dir.join("templates");
    std::fs::create_dir_all(&templates).unwrap();
    let out = dir.join("out");
    let src = crate::fixture("widget");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-templates-path",
        templates.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(!out.join("toplevel.xml").exists());
    assert!(out.join("asdoc-model.json").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mxml_component_is_documented_with_resolved_base() {
    let out = crate::scratch("e2e-mxml");
    let src = crate::fixture("mxml");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-keep-xml=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("<classRec name='Comp' fullname='Comp'"));
    assert!(xml.contains("baseclass='spark.components:Group'"));
    assert!(xml.contains("<method name='handle' fullname='Comp/handle'"));
    assert!(xml.contains("<field name='val' fullname='Comp/val' type='int'"));
    assert!(out.join("Comp.html").is_file());
    let html = std::fs::read_to_string(out.join("Comp.html")).unwrap();
    assert!(html.contains("Comp"));
    assert!(html.contains("handle"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn custom_tokens_expand_in_paths() {
    let dir = crate::scratch("e2e-tokens");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("Tok.as"),
        "/** Token class. */ package t { public class Tok {} }",
    )
    .unwrap();
    let out = dir.join("out");
    let output_arg = format!("-output={}", out.display());
    let sources_arg = "-doc-sources=${srcroot}".to_string();
    // `+srcroot=...` token definition is expanded at commit.
    let token = format!("+srcroot={}", src.display());
    let (code, _stdout, stderr) = run_cli(&[
        &token,
        &sources_arg,
        &output_arg,
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("name='Tok'"));
    let _ = std::fs::remove_dir_all(&dir);
}
