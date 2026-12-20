//! Pipeline behavior: selection, dependency closure, namespaces,
//! package descriptions, warnings, token/config layering.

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

#[test]
fn doc_classes_missing_errors_match_reference_shapes() {
    let out = crate::scratch("miss-out");
    let src = crate::fixture("inherit");
    let (code, stdout, stderr) = run_cli(&[
        "-doc-classes",
        "com.example.Missing",
        "-source-path",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(!stdout.contains("Apache Flex ASDoc"));
    assert_eq!(
        stderr,
        "Error: could not find source for class com.example.Missing.\n\n"
    );
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-classes",
        "com/example/Missing.as",
        "-source-path",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert_eq!(
        stderr,
        "Error: could not find source for class com/example/Missing.as.  A class name should be given and not the file location.\n\n"
    );
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn doc_classes_and_doc_sources_pull_dependencies_from_source_path() {
    let out = crate::scratch("deps-out");
    let root = crate::fixture("inherit");
    let sub = root.join("com/example/Sub.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        sub.to_str().unwrap(),
        "-source-path",
        root.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("<classRec name='Sub'"));
    assert!(xml.contains("<classRec name='Base'"));
    let _ = std::fs::remove_dir_all(&out);

    // Without source-path the base class resolves nowhere: the
    // reference aborts compilation (no output), exit = error
    // count. The header error reports alongside the dangling
    // `override` errors (unresolved base chain, still checked).
    let out2 = crate::scratch("deps-out2");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        sub.to_str().unwrap(),
        "-output",
        out2.to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(4), "stderr: {stderr}");
    let p = sub.display();
    assert_eq!(
        stderr,
        format!(
            "{p}(7): col: 30 Error: The definition of base class Base was not found.\n\n    public class Sub extends Base\n                             ^\n\n{p}(13): col: 34 Error: Method marked override must override another method.\n\n        override public function m(x:int):String {{ return \"\"; }}\n                                 ^\n\n{p}(16): col: 38 Error: Method marked override must override another method.\n\n        override public function get g():String {{ return \"\"; }}\n                                     ^\n\n{p}(19): col: 38 Error: Method marked override must override another method.\n\n        override public function set g(v:String):void {{}}\n                                     ^\n\n"
        )
    );
    assert!(!out2.join("toplevel.xml").exists());
    let _ = std::fs::remove_dir_all(&out2);

    // -document-classes selection with exclude-dependencies keeps only
    // the selected class file.
    let out3 = crate::scratch("deps-out3");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-classes=com.example.Sub",
        "-source-path",
        root.to_str().unwrap(),
        "-output",
        out3.to_str().unwrap(),
        "-exclude-dependencies=true",
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out3.join("toplevel.xml")).unwrap();
    assert!(xml.contains("<classRec name='Sub'"));
    assert!(!xml.contains("<classRec name='Base'"));
    let _ = std::fs::remove_dir_all(&out3);
}

#[test]
fn namespace_manifest_selects_classes_and_reports_errors() {
    let dir = crate::scratch("ns-run");
    let manifest = dir.join("manifest.xml");
    std::fs::write(
        &manifest,
        "<componentPackage><component id=\"Base\" class=\"com.example.Base\"/></componentPackage>",
    )
    .unwrap();
    let root = crate::fixture("inherit");
    let out = dir.join("out");
    let ns_arg = format!("-namespace=http://ns,{}", manifest.display());
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-namespaces",
        "http://ns",
        &ns_arg,
        "-source-path",
        root.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("<classRec name='Base'"));
    assert!(!xml.contains("<classRec name='Sub'"));

    // Unknown namespace: configuration-shaped error.
    let (code, stdout, stderr) = run_cli(&["-doc-namespaces=p", "-output", out.to_str().unwrap()]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("Apache Flex ASDoc"));
    assert!(stderr.starts_with("Error: unknown namespace 'p'\n"));
    assert!(stderr.contains("Use 'asdoc -help'"));
    // Missing manifest file: commit-time configuration error.
    let missing = dir.join("nope.xml");
    let ns_missing = format!("-namespace=p,{}", missing.display());
    let (code, stdout, stderr) = run_cli(&[
        "-doc-namespaces",
        "p",
        &ns_missing,
        "-source-path",
        root.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("Apache Flex ASDoc"));
    assert!(stderr.starts_with("command line: Error: unable to open '/"));
    // Manifest class without a source.
    std::fs::write(
        &manifest,
        "<componentPackage><component id=\"Nope\" class=\"com.example.Nope\"/></componentPackage>",
    )
    .unwrap();
    let ns_arg = format!("-namespace=http://ns,{}", manifest.display());
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-namespaces",
        "http://ns",
        &ns_arg,
        "-source-path",
        root.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert_eq!(
        stderr,
        "Error: could not find source for class com.example:Nope in namespace http://ns.\n\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn package_description_overrides_html_and_warnings_for_unused_names() {
    let out = crate::scratch("pkg-desc");
    let src = crate::fixture("widget");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-packages.package=com.example,Custom package blurb",
        "-packages.package=nope.pkg,Unknown",
        "-exclude-classes=com.example.NotThere",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let html = std::fs::read_to_string(out.join("com/example/package-detail.html")).unwrap();
    assert!(html.contains("Custom package blurb"));
    assert!(html.contains("<h1>Package com.example</h1>"));
    assert!(html.contains("Widget"));
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("Package-level description for the example package."));
    assert!(stderr.contains(
        "Warning: The following exclude-classes could not be found:  com.example.NotThere"
    ));
    assert!(stderr.contains("Warning: The following packages could not be found:  nope.pkg"));
    let _ = std::fs::remove_dir_all(&out);

    // -warnings=false suppresses NotFound warnings.
    let out2 = crate::scratch("pkg-desc2");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out2.to_str().unwrap(),
        "-exclude-classes=com.example.NotThere",
        "-warnings=false",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(!stderr.contains("Warning:"));
    let _ = std::fs::remove_dir_all(&out2);
}

#[test]
fn exclude_class_removes_type_and_exclude_class_metadata() {
    let dir = crate::scratch("exclude-meta");
    std::fs::write(
        dir.join("Hidden.as"),
        "package q { [ExcludeClass] public class Hidden {} /** Shown. */ public class Shown {} }",
    )
    .unwrap();
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.to_str().unwrap(),
        "-exclude-sources",
        dir.join("out").to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(!xml.contains("name='Hidden'"));
    assert!(xml.contains("name='Shown'"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn token_and_load_config_errors_and_layering() {
    let dir = crate::scratch("cfg-run");
    let out = dir.join("out");
    // Missing +token value.
    let (code, stdout, stderr) = run_cli(&["+bogus", "-doc-sources=x"]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("Apache Flex ASDoc"));
    assert!(stderr.starts_with("command line: Error: no value provided for token 'bogus'"));
    // Explicit missing -load-config file.
    let missing_cfg = dir.join("none.xml");
    let cfg_arg = format!("-load-config={}", missing_cfg.display());
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        crate::fixture("widget").to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        &cfg_arg,
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("Apache Flex ASDoc"));
    assert!(stderr.starts_with("command line: Error: unable to open '"));

    // Config file supplies compiler.library-path: the SWC class name
    // resolves the source's baseclass.
    let scripts = [ash_swc::write::CatalogScript {
        name: "scripts/__Packages".to_string(),
        modtime: 0,
        signature_checksum: None,
        defs: vec!["mx.core.UIComponent".to_string()],
        deps: Vec::new(),
    }];
    let swc_bytes = ash_swc::write::assemble_archive(
        &scripts,
        &[],
        &[],
        &[],
        &["scripts/__Packages".to_string()],
        "scripts/__Packages",
        &[],
    );
    let swc = dir.join("lib.swc");
    std::fs::write(&swc, swc_bytes).unwrap();
    let cfg = dir.join("my-config.xml");
    std::fs::write(
        &cfg,
        format!(
            "<flex-config><compiler><library-path><path-element>{}</path-element></library-path></compiler></flex-config>",
            swc.display()
        ),
    )
    .unwrap();
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("Main.as"),
        "package p { import mx.core.UIComponent; /** Main. */ public class Main extends UIComponent {} }",
    )
    .unwrap();
    let cfg_arg = format!("-load-config={}", cfg.display());
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        &cfg_arg,
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stdout.contains("Loading configuration file "));
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("baseclass='mx.core:UIComponent'"));
    let _ = std::fs::remove_dir_all(&dir);
}
