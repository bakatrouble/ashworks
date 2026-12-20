//! CLI shape tests: validation/setter errors, aliases, path-list
//! splitting, version/help triggers and warnings gates.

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

fn temp_file(tag: &str, name: &str) -> std::path::PathBuf {
    let dir = crate::scratch(tag);
    let path = dir.join(name);
    std::fs::write(&path, "x").unwrap();
    path
}

#[test]
fn setter_and_validate_error_shapes() {
    let src = crate::fixture("widget");
    let out = crate::scratch("shapes-out");
    let src_s = src.to_str().unwrap();
    let out_s = out.to_str().unwrap();
    // examples-path not a directory (commit-time, command line source).
    let (code, stdout, stderr) =
        run_cli(&["-doc-sources", src_s, "-examples-path", "/no/such/examples"]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("Apache Flex ASDoc"));
    assert!(
        stderr.starts_with("command line: Error: '/no/such/examples' is not a directory"),
        "stderr: {stderr}"
    );
    assert!(stderr.contains("Use 'asdoc -help'"));
    // package-description-file not a file.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src_s,
        "-package-description-file",
        "/no/such/desc.xml",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        stderr.starts_with("command line: Error: '/no/such/desc.xml' is not a file"),
        "stderr: {stderr}"
    );
    // explicit templates-path not a directory (validate-time, no source).
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src_s,
        "-output",
        out_s,
        "-templates-path",
        "/no/such/templates",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        stderr.starts_with("Error: '/no/such/templates' is not a directory\n\nUse 'asdoc -help'"),
        "stderr: {stderr}"
    );
    // output path points at an existing file.
    let file = temp_file("shapes-outfile", "notadir");
    let (code, _stdout, stderr) =
        run_cli(&["-doc-sources", src_s, "-output", file.to_str().unwrap()]);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        stderr.starts_with("Error: '")
            && stderr.contains("' is not a directory")
            && stderr.contains("Use 'asdoc -help'"),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(out);
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn version_presence_and_parse_error_precedence() {
    let (code, stdout, stderr) = run_cli(&["-version=false"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(stdout, "Version 4.16.1 build 20171115\n");
    assert!(stderr.is_empty());
    // Parse errors precede version/help triggers.
    let (code, stdout, stderr) = run_cli(&["-bogus", "-version"]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("Apache Flex ASDoc"));
    assert!(stderr.starts_with("command line: Error: unknown configuration variable 'bogus'"));
}

#[test]
fn aliases_and_path_list_colon_splitting() {
    let dir = crate::scratch("aliases");
    let a = dir.join("a");
    let b = dir.join("b");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(
        a.join("One.as"),
        "/** One. */ package p { public class One {} }",
    )
    .unwrap();
    std::fs::write(
        b.join("Two.as"),
        "/** Two. */ package q { public class Two {} }",
    )
    .unwrap();
    let out = dir.join("out");
    let sp = format!("-sp={}:{}", a.display(), b.display());
    let o = format!("-o={}", out.display());
    let (code, _stdout, stderr) = run_cli(&[&sp, &o, "-keep-xml=true", "-skip-xsl=true"]);
    // -sp alone is not an input set (no doc-sources/classes/namespaces).
    assert_eq!(code, ExitCode::from(1));
    assert!(stderr.contains("must specify doc-sources, doc-classes, or doc-namespaces."));
    // -ds path list splits on ':'; documents both files.
    let ds = format!("-ds={}:{}", a.display(), b.display());
    let (code, _stdout, stderr) = run_cli(&[&ds, &o, "-keep-xml=true", "-skip-xsl=true"]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("name='One'"));
    assert!(xml.contains("name='Two'"));
    // -dc via alias and -l/-el aliases parse (missing SWCs are skipped).
    let out2 = dir.join("out2");
    let o2 = format!("-o={}", out2.display());
    let sp_a = format!("-sp={}", a.display());
    let (code, _stdout, stderr) = run_cli(&[
        "-ds",
        a.to_str().unwrap(),
        &o2,
        "-l",
        dir.join("none.swc").to_str().unwrap(),
        "-el",
        dir.join("none2.swc").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let _ = sp_a;
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn help_keywords_filter_covered_variables() {
    let (code, stdout, _stderr) = run_cli(&["-help", "doc-sources"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("-doc-sources [path-element] [...]"));
    assert!(!stdout.contains("-footer"));
    let (code, stdout, _stderr) = run_cli(&["-help", "syntax"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("Usage: asdoc [configuration options]"));
    assert!(!stdout.contains("${token}"));
    let (code, stdout, _stderr) = run_cli(&["-help", "syntax", "advanced"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("${token}"));
    let (code, stdout, _stderr) = run_cli(&["-help", "boguskw"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("no keywords matched."));
    // Hidden variables never match.
    let (code, stdout, _stderr) = run_cli(&["-help", "skip-xsl"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("no keywords matched."), "stdout: {stdout}");
}

#[test]
fn boolean_never_consumes_space_value() {
    // A boolean option does not consume a following token; the token
    // becomes a bare positional and is rejected as unknown variable.
    let src = crate::fixture("widget");
    let out = crate::scratch("shapes-bool");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl",
        "true",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        stderr.contains("unknown configuration variable 'true'"),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&out);
}
