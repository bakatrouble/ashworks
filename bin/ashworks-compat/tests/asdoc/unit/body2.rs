//! Body-stage compilation fidelity (continued): labels, `with`,
//! expression-position `Vector` and dependency pulling through
//! body references. See `body.rs`.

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

fn cls(name: &str, body: &str) -> String {
    format!("package p\n{{\n    /** Doc. */\n    public class {name}\n    {{\n{body}\n    }}\n}}\n")
}

fn run_one(dir: &std::path::Path, file: &str, tag: &str) -> (ExitCode, String, String) {
    run_cli(&[
        "-doc-sources",
        dir.join(file).to_str().unwrap(),
        "-output",
        dir.join(tag).to_str().unwrap(),
        "-skip-xsl=true",
    ])
}

#[test]
fn labels_with_and_cast_to_vector_shapes() {
    let dir = tree(
        "body-misc",
        &[
            (
                "src/p/Breaks.as",
                &cls(
                    "Breaks",
                    "        public function m():void { out: for (var i:int = 0; i < 1; i++) { break out; } break nosuch; }",
                ),
            ),
            (
                "src/p/WithBody.as",
                &cls(
                    "WithBody",
                    "        public function m(o:Object):void { with (o) { nosuchFn(); var q:MissingType; } }",
                ),
            ),
            (
                "src/p/VecNew.as",
                &cls(
                    "VecNew",
                    "        public function m():void { var v = new Vector.<MissingElem>(); }",
                ),
            ),
            (
                "src/p/FieldCast.as",
                &cls("FieldCast", "        public var y = null as MissingCast;"),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Breaks.as", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Target of break statement was not found."),
        "stderr: {stderr}"
    );

    // `with` suppresses bare value references but not type refs.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/WithBody.as", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("MissingType"), "stderr: {stderr}");
    assert!(
        !stderr.contains("undefined method nosuchFn"),
        "stderr: {stderr}"
    );

    // Expression-position Vector arguments anchor at `Vector`.
    let vec_file = dir.join("src/p/VecNew.as");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/VecNew.as", "o3");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains(&format!(
            "{}(6): col: 48 Error: Access of undefined property MissingElem.",
            vec_file.display()
        )),
        "stderr: {stderr}"
    );

    // Field-initializer casts report Access twice (not Type).
    let (code, _stdout, stderr) = run_one(&dir, "src/p/FieldCast.as", "o4");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        stderr
            .matches("Access of undefined property MissingCast.")
            .count(),
        2
    );

    // Param defaults: a resolved `new` still reports the
    // parameter-initializer error; a known function call does not.
    let dir2 = tree(
        "body-paramdefaults",
        &[
            (
                "src/p/Known.as",
                "package p\n{\n    /** Known. */\n    public class Known {}\n}\n",
            ),
            (
                "src/p/PD.as",
                &cls("PD", "        public function m(y = new Known()):void {}"),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        format!(
            "{},{}",
            dir2.join("src/p/PD.as").display(),
            dir2.join("src/p/Known.as").display()
        )
        .as_str(),
        "-output",
        dir2.join("o1").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Parameter initializer unknown or is not a compile-time constant."),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("possibly undefined"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn body_references_pull_dependencies_into_the_closure() {
    let dir = tree(
        "body-deps",
        &[
            (
                "sp/p/Base.as",
                "package p\n{\n    /** Base. */\n    public class Base\n    {\n        public function go():void { var q:MissingInBase; }\n    }\n}\n",
            ),
            (
                "src/p/Sub.as",
                &cls(
                    "Sub",
                    "        public function m():void { var b = new Base(); }",
                ),
            ),
        ],
    );
    let base = dir.join("sp/p/Base.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/p/Sub.as").to_str().unwrap(),
        "-source-path",
        dir.join("sp").to_str().unwrap(),
        "-output",
        dir.join("out").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains(&format!(
            "{}(6): col: 43 Error: Type was not found or was not a compile-time constant: MissingInBase.",
            base.display()
        )),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
