//! `NegativeUintLiteral` argument/binding forms and the
//! stage interplay of the second lint slice (binary SDK
//! 4.16.1 reference; see `lint` module docs for citations).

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

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

const NEG_MSG: &str = "Negative value used where a uint (non-negative) value is expected.";
const DUP_MSG: &str = "Duplicate variable definition.";

#[test]
fn neg_uint_binding_return_and_assign_warnings() {
    let dir = tree(
        "lint2-neg1",
        &[
            (
                "src/p/Local.as",
                &cls(
                    "Local",
                    "        public function m():void { var u:uint = -1; }",
                ),
            ),
            (
                "src/p/Variants.as",
                &cls(
                    "Variants",
                    "        public function m():void {\n            var a:uint = -0x10;\n            var b:uint = -1.5;\n            var c:uint = -0;\n            var d:uint = -(1);\n            var e:uint = - 1;\n            var f:uint = -1 + 2;\n            var g:int = -1;\n        }",
                ),
            ),
            (
                "src/p/Field.as",
                &cls(
                    "Field",
                    "        public var u:uint = -1;\n        public static var s:uint = -2;\n        public const k:uint = -3;",
                ),
            ),
            (
                "src/p/Return.as",
                &cls(
                    "Return",
                    "        public function m():uint { return -1; }\n        public function n():uint { return (-2); }\n        public function o():int { return -1; }",
                ),
            ),
            (
                "src/p/Assign.as",
                &cls(
                    "Assign",
                    "        public var fu:uint;\n        public function m():void { var u:uint; u = -1; fu = -1; this.fu = -1; var i:int; i = -1; u += -1; }",
                ),
            ),
            (
                "src/p/ForInit.as",
                &cls(
                    "ForInit",
                    "        public function m():void { for (var u:uint = -1; u < 3; u++) {} }",
                ),
            ),
        ],
    );
    let file = dir.join("src/p/Local.as");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Local.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let caret = format!("{}^", " ".repeat(39));
    assert_eq!(
        stderr,
        format!(
            "{}(6): col: 40 Warning: {NEG_MSG}\n\n        public function m():void {{ var u:uint = -1; }}\n{caret}\n\n",
            file.display()
        )
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Variants.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, NEG_MSG), 3, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Field.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, NEG_MSG), 3, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Return.as", "o4");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, NEG_MSG), 2, "stderr: {stderr}");
    // Bare and this.-field assignments to uint fields warn;
    // int targets and compound assignment do not (probed).
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Assign.as", "o5");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, NEG_MSG), 3, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ForInit.as", "o6");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, NEG_MSG), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn neg_uint_argument_warnings() {
    let dir = tree(
        "lint2-neg2",
        &[
            (
                "src/p/Methods.as",
                &cls(
                    "Methods",
                    "        public function take(a:uint):void {}\n        public function m():void { take(-1); this.take(-2); }",
                ),
            ),
            (
                "src/p/Other.as",
                "package p\n{\n    /** Doc. */\n    public class Other\n    {\n        public function m():void { var h:Helper = new Helper(); h.take(-1); h.u = -1; }\n    }\n    class Helper\n    {\n        public var u:uint;\n        public function take(a:uint):void {}\n    }\n}\n",
            ),
            (
                "src/p/CtorSame.as",
                "package p\n{\n    /** Doc. */\n    public class CtorSame\n    {\n        public function m():void { var h:Object = new Helper(-1); }\n    }\n    class Helper\n    {\n        public function Helper(a:uint) {}\n    }\n}\n",
            ),
            (
                "src/p/XA.as",
                &cls("XA", "        public function take(a:uint):void {}"),
            ),
            (
                "src/p/XHelper.as",
                &cls("XHelper", "        public function XHelper(a:uint) {}"),
            ),
            (
                "src/p/XB.as",
                &cls(
                    "XB",
                    "        public function m():void { var a:XA = new XA(); a.take(-1); var h:XHelper = new XHelper(-1); }",
                ),
            ),
            (
                "src/p/Clean.as",
                &cls(
                    "Clean",
                    "        public function takeI(a:int):void {}\n        public function m():void { var u:Object = uint(-1); takeI(-1); var i:int = -1; var v:uint = i; var s:String = \"abc\"; var c:String = s.charAt(-1); }",
                ),
            ),
            (
                "src/p/ParamDefault.as",
                &cls(
                    "ParamDefault",
                    "        public function m(a:uint = -1):void {}",
                ),
            ),
        ],
    );
    for (file, tag) in [("src/p/Methods.as", "o1"), ("src/p/Other.as", "o2")] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert_eq!(occurrences(&stderr, NEG_MSG), 2, "{file} stderr: {stderr}");
    }
    let (code, _stdout, stderr) = run_one(&dir, "src/p/CtorSame.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, NEG_MSG), 1, "stderr: {stderr}");
    // Cross-file callees resolve through the parsed documents.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/p/XA.as").to_str().unwrap(),
        "-doc-sources",
        dir.join("src/p/XHelper.as").to_str().unwrap(),
        "-doc-sources",
        dir.join("src/p/XB.as").to_str().unwrap(),
        "-output",
        dir.join("o4").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, NEG_MSG), 2, "stderr: {stderr}");
    // Conversion calls, int parameters, non-literal values,
    // builtin methods, and parameter defaults stay silent.
    for (file, tag) in [("src/p/Clean.as", "o5"), ("src/p/ParamDefault.as", "o6")] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(!stderr.contains(NEG_MSG), "{file} stderr: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint2_stage_suppression_and_mxml() {
    let mxml = |script: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n{script}        ]]>\n    </fx:Script>\n</s:Application>\n"
        )
    };
    let dir = tree(
        "lint2-stages",
        &[
            (
                "src/p/Clean.as",
                &cls("Clean", "        public const c:int;"),
            ),
            (
                "src/p/Bad.as",
                &cls(
                    "Bad",
                    "        public function m():void { var x:int; var x:int; var q:MissingType; }",
                ),
            ),
            (
                "src/All.mxml",
                &mxml(
                    "            public const c:int;\n            public function handle(a:int, a:int):void { var x:int; var x:int; var u:uint = -1; if (x = 1) {} }\n",
                ),
            ),
        ],
    );
    // Own-unit error suppresses the new categories too.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Bad.as", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("Warning:"), "stderr: {stderr}");
    // Cross-unit: the clean unit's warning follows the error.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        format!(
            "{},{}",
            dir.join("src/p/Clean.as").display(),
            dir.join("src/p/Bad.as").display()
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
    assert!(stderr.contains("The constant was not initialized."));
    // MXML script: every category in line-only shape.
    let (code, _stdout, stderr) = run_one(&dir, "src/All.mxml", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("The constant was not initialized."));
    assert!(stderr.contains("More than one argument named 'a' specified."));
    assert!(stderr.contains(DUP_MSG));
    assert!(stderr.contains(NEG_MSG));
    assert!(stderr.contains("Assignment within conditional."));
    assert!(!stderr.contains("col:"), "stderr: {stderr}");
    // `-warnings=false` disables the new categories too.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/All.mxml").to_str().unwrap(),
        "-warnings=false",
        "-output",
        dir.join("o4").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
