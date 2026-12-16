//! SWC library inputs: flex-swc catalog load + class-name resolution
//! for `toplevel.xml` type references, and malformed-SWC diagnostics.

use std::process::ExitCode;

use flex_swc::write::{CatalogScript, assemble_archive};

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = asdoc_cli::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

/// Write a small SWC whose catalog defines `mx.core.UIComponent`.
fn write_ui_component_swc(path: &std::path::Path) {
    let scripts = [CatalogScript {
        name: "scripts/__Packages".to_string(),
        modtime: 0,
        signature_checksum: None,
        defs: vec!["mx.core.UIComponent".to_string()],
        deps: Vec::new(),
    }];
    let bytes = assemble_archive(
        &scripts,
        &[],
        &[],
        &[],
        &["scripts/__Packages".to_string()],
        "scripts/__Packages",
        &[],
    );
    std::fs::write(path, bytes).unwrap();
}

fn write_source(dir: &std::path::Path) -> std::path::PathBuf {
    let src = dir.join("Main.as");
    std::fs::write(
        &src,
        "package p {\n    import mx.core.UIComponent;\n    /** Main. */\n    public class Main extends UIComponent {}\n}\n",
    )
    .unwrap();
    src
}

#[test]
fn swc_catalog_class_names_resolve_baseclass() {
    let dir = crate::scratch("swc-base");
    let swc = dir.join("lib.swc");
    write_ui_component_swc(&swc);
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    write_source(&src);
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-compiler.library-path",
        swc.to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(
        xml.contains("baseclass='mx.core:UIComponent'"),
        "xml: {xml}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swc_external_library_path_also_loads() {
    let dir = crate::scratch("swc-ext");
    let swc = dir.join("lib.swc");
    write_ui_component_swc(&swc);
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    write_source(&src);
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-compiler.external-library-path",
        swc.to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("baseclass='mx.core:UIComponent'"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swc_inputs_public_api_exposes_class_names_without_docs() {
    let dir = crate::scratch("swc-api");
    let swc = dir.join("lib.swc");
    write_ui_component_swc(&swc);
    let inputs = asdoc_cli::swcinput::load(&[swc.to_string_lossy().into_owned()]).unwrap();
    assert_eq!(inputs.loaded.len(), 1);
    assert!(inputs.class_names.contains("mx.core.UIComponent"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn malformed_swc_is_a_load_error() {
    let dir = crate::scratch("swc-bad");
    let swc = dir.join("bad.swc");
    std::fs::write(&swc, b"not a zip archive").unwrap();
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    write_source(&src);
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-compiler.library-path",
        swc.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        stderr.starts_with("Error: unable to load SWC bad.swc:"),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_library_path_entry_is_skipped() {
    let dir = crate::scratch("swc-missing");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    write_source(&src);
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-compiler.library-path",
        dir.join("nope.swc").to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    // The missing entry is skipped at load time (no load error),
    // but compilation then aborts: the base class resolves nowhere.
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Error: The definition of base class UIComponent was not found."),
        "stderr: {stderr}"
    );
    assert!(!out.join("toplevel.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
