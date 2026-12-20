//! Compilation fidelity (continued): missing references in
//! dependencies and `new` initializers, builtin resolution, and
//! doc-source IO aborts. See `compile.rs`.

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
fn missing_type_in_dependency_aborts_even_when_excluded_from_docs() {
    let dir = tree(
        "compile-dep-missing",
        &[
            (
                "sp/p/Base.as",
                "package p\n{\n    /** Base. */\n    public class Base\n    {\n        public var f:MissingFieldType;\n    }\n}\n",
            ),
            (
                "sp/p/Sub.as",
                "package p\n{\n    /** Sub. */\n    public class Sub extends Base {}\n}\n",
            ),
        ],
    );
    let base = dir.join("sp/p/Base.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-classes=p.Sub",
        "-source-path",
        dir.join("sp").to_str().unwrap(),
        "-exclude-dependencies=true",
        "-output",
        dir.join("out").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains(&format!(
            "{}(6): col: 22 Error: Type was not found or was not a compile-time constant: MissingFieldType.",
            base.display()
        )),
        "stderr: {stderr}"
    );
    assert!(!dir.join("out/toplevel.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_new_initializers_match_reference_shapes() {
    let dir = tree(
        "compile-new",
        &[
            (
                "src/p/NewOnly.as",
                "package p\n{\n    /** Doc. */\n    public class NewOnly\n    {\n        public var made = new MissingMade();\n    }\n}\n",
            ),
            (
                "src/p/ParamDefault.as",
                "package p\n{\n    /** Doc. */\n    public class ParamDefault\n    {\n        public function m(y = new MissingDefault()):void {}\n    }\n}\n",
            ),
            (
                "src/p/QualNew.as",
                "package p\n{\n    /** Doc. */\n    public class QualNew\n    {\n        public var t = new other.Thing();\n    }\n}\n",
            ),
            (
                "src/p/Vec.as",
                "package p\n{\n    /** Doc. */\n    public class Vec\n    {\n        public var v:Vector.<MissingElem>;\n    }\n}\n",
            ),
        ],
    );
    let new_only = dir.join("src/p/NewOnly.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        new_only.to_str().unwrap(),
        "-output",
        dir.join("o1").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        stderr
            .matches("Call to a possibly undefined method MissingMade.")
            .count(),
        2
    );

    let param_default = dir.join("src/p/ParamDefault.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        param_default.to_str().unwrap(),
        "-output",
        dir.join("o2").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Call to a possibly undefined method MissingDefault."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Parameter initializer unknown or is not a compile-time constant."),
        "stderr: {stderr}"
    );

    let qual_new = dir.join("src/p/QualNew.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        qual_new.to_str().unwrap(),
        "-output",
        dir.join("o3").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        stderr
            .matches("Access of undefined property other.")
            .count(),
        2
    );

    // Generic argument errors anchor at the outer type.
    let vec_file = dir.join("src/p/Vec.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        vec_file.to_str().unwrap(),
        "-output",
        dir.join("o4").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains(&format!(
            "{}(6): col: 22 Error: Type was not found or was not a compile-time constant: MissingElem.",
            vec_file.display()
        )),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn builtin_types_resolve_without_source() {
    let dir = tree(
        "compile-builtins",
        &[(
            "src/p/Builtins.as",
            "package p\n{\n    /** Doc. */\n    public class Builtins\n    {\n        public var a:String;\n        public var b:Array;\n        public var c:Vector.<String>;\n        public var d:Date;\n        public function m(o:Object):int { return 0; }\n    }\n}\n",
        )],
    );
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/p/Builtins.as").to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(out.join("toplevel.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_and_unsupported_doc_sources_abort() {
    let dir = crate::scratch("compile-io");
    let missing = dir.join("Nope.as");
    let out = dir.join("out");
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        missing.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stdout.contains("Apache Flex ASDoc"), "stdout: {stdout}");
    assert_eq!(
        stderr,
        format!(
            "Error: unable to open '{}'\n\nUse 'asdoc -help' for information about using the command line.\n",
            missing.display()
        )
    );

    let txt = dir.join("readme.txt");
    std::fs::write(&txt, "hello").unwrap();
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        txt.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stdout.contains("Apache Flex ASDoc"), "stdout: {stdout}");
    assert_eq!(
        stderr,
        format!("Error: Unsupported file type: {}\n\n", txt.display())
    );
    let _ = std::fs::remove_dir_all(&dir);
}
