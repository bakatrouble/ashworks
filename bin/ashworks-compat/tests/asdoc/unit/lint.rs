//! ASC lint warnings under the reference default config:
//! `NoTypeDecl` (untyped variables/parameters/returns) and
//! `MissingNamespaceDecl` (members/classes without access
//! qualifiers), probed against the binary SDK 4.16.1
//! (`LintEvaluator.java`, `As3Compiler.java:792-811`).
//! Warnings never affect exit code and are suppressed by any
//! error in their own unit or by a barrier-stage abort.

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
fn untyped_declarations_warn_without_affecting_exit() {
    let dir = tree(
        "lint-notype",
        &[
            (
                "src/p/LocalVar.as",
                &cls(
                    "LocalVar",
                    "        public function m():void { var y = 1; var z:int = 2; }",
                ),
            ),
            (
                "src/p/Param.as",
                &cls("Param", "        public function m(a, b:int):void {}"),
            ),
            (
                "src/p/Return.as",
                &cls("Return", "        public function m() {}"),
            ),
            (
                "src/p/Field.as",
                &cls("Field", "        public var f;\n        public var g:int;"),
            ),
            (
                "src/p/Catch.as",
                &cls(
                    "Catch",
                    "        public function m():void { try {} catch(e) {} }",
                ),
            ),
            (
                "src/p/ForIn.as",
                &cls(
                    "ForIn",
                    "        public function m(o:Object):void { for (var k in o) {} }",
                ),
            ),
        ],
    );
    // Exact block shape for the plain local-variable warning.
    let file = dir.join("src/p/LocalVar.as");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/LocalVar.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{}(6): col: 40 Warning: variable 'y' has no type declaration.\n\n        public function m():void {{ var y = 1; var z:int = 2; }}\n                                       ^\n\n",
            file.display()
        )
    );
    for (file, tag, needle) in [
        (
            "src/p/Param.as",
            "o2",
            "parameter 'a' has no type declaration.",
        ),
        (
            "src/p/Return.as",
            "o3",
            "return value for function 'm' has no type declaration.",
        ),
        (
            "src/p/Field.as",
            "o4",
            "variable 'f' has no type declaration.",
        ),
        (
            "src/p/Catch.as",
            "o5",
            "parameter 'e' has no type declaration.",
        ),
        (
            "src/p/ForIn.as",
            "o6",
            "variable 'k' has no type declaration.",
        ),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(stderr.contains(needle), "{file} stderr: {stderr}");
        assert!(dir.join(tag).join("toplevel.xml").exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn untyped_exemptions_and_literals() {
    let dir = tree(
        "lint-notype2",
        &[
            (
                "src/p/Rest.as",
                &cls("Rest", "        public function m(...rest):void {}"),
            ),
            (
                "src/p/Ctor.as",
                &cls("Ctor", "        public function Ctor(a) {}"),
            ),
            (
                "src/p/NestedLit.as",
                &cls(
                    "NestedLit",
                    "        public function m():void { var f:Function = function(a) {}; }",
                ),
            ),
            (
                "src/p/GetterNoType.as",
                &cls(
                    "GetterNoType",
                    "        public function get g() { return 1; }",
                ),
            ),
        ],
    );
    // Rest parameters are exempt; constructors warn for
    // parameters but not for the missing return annotation.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Rest.as", "o7");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Ctor.as", "o8");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("parameter 'a' has no type declaration."));
    assert!(!stderr.contains("return value"), "stderr: {stderr}");

    let (code, _stdout, stderr) = run_one(&dir, "src/p/NestedLit.as", "o9");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("parameter 'a' has no type declaration."));
    assert!(stderr.contains("return value for function 'anonymous'"));

    let (code, _stdout, stderr) = run_one(&dir, "src/p/GetterNoType.as", "o10");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("return value for function 'g'"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_namespace_decl_warnings() {
    let dir = tree(
        "lint-namespace",
        &[
            (
                "src/p/MemberVarNoMod.as",
                &cls("MemberVarNoMod", "        var f:int;"),
            ),
            (
                "src/p/MemberFnNoMod.as",
                &cls("MemberFnNoMod", "        function m():void {}"),
            ),
            (
                "src/p/CtorNoMod.as",
                &cls("CtorNoMod", "        function CtorNoMod() {}"),
            ),
            (
                "src/p/PrivateControl.as",
                &cls(
                    "PrivateControl",
                    "        private var f:int;\n        private function m():void {}",
                ),
            ),
            (
                "src/p/InternalClass.as",
                "package p\n{\n    /** Doc. */\n    public class InternalClass\n    {\n        public function m():void { var h:int = 1; }\n    }\n    class Helper\n    {\n        public var hf:int;\n    }\n}\n",
            ),
            (
                "src/p/IfaceNoMod.as",
                "package p\n{\n    /** Doc. */\n    interface IfaceNoMod\n    {\n        function im():void;\n    }\n}\n",
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/MemberVarNoMod.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains(
        "var 'f' will be scoped to the default namespace: MemberVarNoMod: internal.  \
         It will not be visible outside of this package."
    ));
    let (code, _stdout, stderr) = run_one(&dir, "src/p/MemberFnNoMod.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains(
        "function 'm' will be scoped to the default namespace: MemberFnNoMod: internal."
    ));
    // Constructors and qualified members are exempt.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/CtorNoMod.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/PrivateControl.as", "o4");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");

    let (code, _stdout, stderr) = run_one(&dir, "src/p/InternalClass.as", "o5");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("class 'Helper' will be scoped to the default namespace: p internal."));
    let (code, _stdout, stderr) = run_one(&dir, "src/p/IfaceNoMod.as", "o6");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(
        stderr.contains("class 'IfaceNoMod' will be scoped to the default namespace: p internal.")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_stage_suppression_and_ordering() {
    let dir = tree(
        "lint-stages",
        &[
            (
                "src/p/Clean.as",
                &cls("Clean", "        public function m():void { var y = 1; }"),
            ),
            (
                "src/p/WarnAndBodyError.as",
                &cls(
                    "WarnAndBodyError",
                    "        public function m():void { var y = 1; var q:MissingType; }",
                ),
            ),
            (
                "src/p/WarnHeaderError.as",
                "package p\n{\n    /** Doc. */\n    public class WarnHeaderError extends MissingBase\n    {\n        public function m():void { var y = 1; }\n    }\n}\n",
            ),
        ],
    );
    // Any error in the unit suppresses its lint warnings.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/WarnAndBodyError.as", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("Warning:"), "stderr: {stderr}");

    // Cross-unit: the clean unit's warning follows the error
    // block; exit counts errors only.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        format!(
            "{},{}",
            dir.join("src/p/Clean.as").display(),
            dir.join("src/p/WarnAndBodyError.as").display()
        )
        .as_str(),
        "-output",
        dir.join("o2").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    let error_at = stderr.find("Error:").unwrap();
    let warning_at = stderr.find("Warning:").unwrap();
    assert!(error_at < warning_at, "stderr: {stderr}");

    // Barrier-stage abort: no lint anywhere.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        format!(
            "{},{}",
            dir.join("src/p/Clean.as").display(),
            dir.join("src/p/WarnHeaderError.as").display()
        )
        .as_str(),
        "-output",
        dir.join("o3").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("Warning:"), "stderr: {stderr}");

    // `-warnings=false` disables lint entirely.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/p/Clean.as").to_str().unwrap(),
        "-warnings=false",
        "-output",
        dir.join("o4").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mxml_script_lint_warnings_line_only() {
    let mxml = |script: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n{script}        ]]>\n    </fx:Script>\n</s:Application>\n"
        )
    };
    let dir = tree(
        "lint-mxml",
        &[
            ("src/Field.mxml", &mxml("            public var f;\n")),
            (
                "src/Member.mxml",
                &mxml("            var f:int;\n            function handle():void {}\n"),
            ),
        ],
    );
    let field_file = dir.join("src/Field.mxml");
    let (code, _stdout, stderr) = run_one(&dir, "src/Field.mxml", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{}(5): Warning: variable 'f' has no type declaration.\n\n            public var f;\n\n",
            field_file.display()
        )
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/Member.mxml", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("var 'f' will be scoped to the default namespace: Member: internal."));
    assert!(
        stderr.contains(
            "function 'handle' will be scoped to the default namespace: Member: internal."
        )
    );
    assert!(!stderr.contains("col:"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
