//! Compilation fidelity: parse errors abort before output with the
//! error count as exit code; the externally-visible-definition
//! count rule for source-path files; unresolved surface references
//! abort in header/signature/field stage order. Shapes probed
//! against the reference binary (see `docs/workflow/asdoc.md` §7).

use std::process::ExitCode;

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = flex_sdk_cli::asdoc::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

/// Write `files` (`relative path -> contents`) under a fresh
/// scratch dir named `tag`; returns the dir.
fn tree(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = crate::scratch(tag);
    for (rel, contents) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, contents).unwrap();
    }
    dir
}

#[test]
fn parse_errors_abort_with_error_count_and_no_output() {
    let dir = tree(
        "compile-parse",
        &[
            (
                "src/p/Good.as",
                "package p\n{\n    /** Good. */\n    public class Good {}\n}\n",
            ),
            (
                "src/p/Bad.as",
                "package p\n{\n    public class Bad\n    {\n        public function broken(:void {}\n    }\n}\n",
            ),
            (
                "src/p/Bad2.as",
                "package p\n{\n    public class Bad2 {\n        public function m( { return; }\n    }\n}\n",
            ),
        ],
    );
    let out = dir.join("out");
    let bad = dir.join("src/p/Bad.as");
    let bad2 = dir.join("src/p/Bad2.as");
    let good = dir.join("src/p/Good.as");
    let docs =
        format!("{},{} ,{}", bad.display(), bad2.display(), good.display()).replace(" ,", ",");
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        &docs,
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(4), "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{bad}(5): col: 32 Error: Syntax error: expecting identifier before colon.\n\n        public function broken(:void {{}}\n                               ^\n\n\
             {bad}(5): col: 38 Error: Syntax error: expecting rightparen before leftbrace.\n\n        public function broken(:void {{}}\n                                     ^\n\n\
             {bad2}(4): col: 28 Error: Syntax error: expecting identifier before leftbrace.\n\n        public function m( {{ return; }}\n                           ^\n\n\
             {bad2}(4): col: 28 Error: Syntax error: expecting rightparen before leftbrace.\n\n        public function m( {{ return; }}\n                           ^\n\n",
            bad = bad.display(),
            bad2 = bad2.display()
        )
    );
    assert!(!out.join("toplevel.xml").exists());
    assert!(!stdout.contains("Documentation was created in"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multiple_definitions_rejected_only_for_source_path_files() {
    let multi = "package q\n{\n    /** First. */\n    public class First {}\n    /** Second. */\n    public class Second {}\n}\n";
    let dir = tree(
        "compile-multi",
        &[("sp/q/Multi.as", multi), ("src/q/Multi.as", multi)],
    );
    let sp_file = dir.join("sp/q/Multi.as");
    let sp = dir.join("sp");
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        sp_file.to_str().unwrap(),
        "-source-path",
        sp.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{}: Error: A file found in a source-path can not have more than one externally visible definition. q:First;q:Second\n\n",
            sp_file.display()
        )
    );
    assert!(!out.join("toplevel.xml").exists());

    // The same file outside every source-path root is a FileSpec
    // unit: multiple definitions are documented (reference probe).
    let src_file = dir.join("src/q/Multi.as");
    let out2 = dir.join("out2");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src_file.to_str().unwrap(),
        "-source-path",
        sp.to_str().unwrap(),
        "-output",
        out2.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out2.join("toplevel.xml")).unwrap();
    assert!(xml.contains("<classRec name='First'"));
    assert!(xml.contains("<classRec name='Second'"));

    // Zero externally visible definitions in a source-path file.
    std::fs::write(sp.join("q/Blank.as"), "package q\n{\n}\n").unwrap();
    let blank = sp.join("q/Blank.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        blank.to_str().unwrap(),
        "-source-path",
        sp.to_str().unwrap(),
        "-output",
        dir.join("out3").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{}: Error: A file found in a source-path must have an externally visible definition. If a definition in the file is meant to be externally visible, please put the definition in a package.\n\n",
            blank.display()
        )
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn definition_list_includes_package_level_definitions_in_source_order() {
    let dir = tree(
        "compile-deflist",
        &[(
            "sp/q/Mixed.as",
            "package q\n{\n    /** Main. */\n    public class Mixed {}\n    /** pkg var */\n    public var pkgVar:int;\n    /** pkg ns */\n    public namespace myNs = \"urn:my\";\n}\n",
        )],
    );
    let file = dir.join("sp/q/Mixed.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        file.to_str().unwrap(),
        "-source-path",
        dir.join("sp").to_str().unwrap(),
        "-output",
        dir.join("out").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("q:Mixed;q:pkgVar;q:myNs"),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_base_interface_and_field_types_match_reference() {
    let dir = tree(
        "compile-missing",
        &[
            (
                "src/p/OnlyExtends.as",
                "package p\n{\n    /** Doc. */\n    public class OnlyExtends extends MissingBase {}\n}\n",
            ),
            (
                "src/p/Impl.as",
                "package p\n{\n    /** Doc. */\n    public class Impl implements MissingIface {}\n}\n",
            ),
            (
                "src/p/Field.as",
                "package p\n{\n    /** Doc. */\n    public class Field\n    {\n        public var field:other.MissingThing;\n    }\n}\n",
            ),
        ],
    );
    let extends = dir.join("src/p/OnlyExtends.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        extends.to_str().unwrap(),
        "-output",
        dir.join("o1").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{}(4): col: 38 Error: The definition of base class MissingBase was not found.\n\n    public class OnlyExtends extends MissingBase {{}}\n                                     ^\n\n",
            extends.display()
        )
    );
    let impl_file = dir.join("src/p/Impl.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        impl_file.to_str().unwrap(),
        "-output",
        dir.join("o2").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Error: Interface MissingIface was not found."),
        "stderr: {stderr}"
    );
    let field = dir.join("src/p/Field.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        field.to_str().unwrap(),
        "-output",
        dir.join("o3").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    // Qualified type: message leaf only, column at the leaf.
    assert!(
        stderr.contains(&format!(
            "{}(6): col: 32 Error: Type was not found or was not a compile-time constant: MissingThing.",
            field.display()
        )),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_reference_stages_suppress_later_stages() {
    let dir = tree(
        "compile-stages",
        &[
            (
                "src/p/All.as",
                "package p\n{\n    /** Doc. */\n    public class All extends MissingBase\n    {\n        public var f:MissingField;\n        public function m(a:MissingParam):MissingResult { return null; }\n    }\n}\n",
            ),
            (
                "src/p/Sigs.as",
                "package p\n{\n    /** Doc. */\n    public class Sigs\n    {\n        public var f:MissingField;\n        public function m(a:MissingParam):MissingResult { return null; }\n    }\n}\n",
            ),
        ],
    );
    // Header stage wins over signature and field stages.
    let all = dir.join("src/p/All.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        all.to_str().unwrap(),
        "-output",
        dir.join("o1").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("base class MissingBase"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("MissingParam"), "stderr: {stderr}");
    assert!(!stderr.contains("MissingField"), "stderr: {stderr}");

    // Signature stage wins over the field stage (both signature
    // errors reported, field error suppressed).
    let sigs = dir.join("src/p/Sigs.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        sigs.to_str().unwrap(),
        "-output",
        dir.join("o2").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("MissingParam"), "stderr: {stderr}");
    assert!(stderr.contains("MissingResult"), "stderr: {stderr}");
    assert!(!stderr.contains("MissingField"), "stderr: {stderr}");

    // Cross-file: a header error in one file suppresses a field
    // error in another.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        format!("{},{}", sigs.display(), all.display()).as_str(),
        "-output",
        dir.join("o3").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("base class MissingBase"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("MissingParam"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
