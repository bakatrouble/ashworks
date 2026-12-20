//! Parameter-default initializer diagnostics: one per
//! parameter at the initializer node's Java position
//! (`ConstantEvaluator.java:3230`), incl. the positionless
//! omitted-`trace` empty statement (`NodeFactory.java:
//! 274-283`, `SymbolTable.java:230`; SDK 4.16.1 reference).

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
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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

const INIT_MSG: &str = "Parameter initializer unknown or is not a compile-time constant.";
const AT_1_1: &str =
    "(1): col: 1 Error: Parameter initializer unknown or is not a compile-time constant.";

#[test]
fn trace_param_default_positions() {
    let dir = tree(
        "paramdef-trace",
        &[
            (
                "src/p/Direct.as",
                &cls(
                    "Direct",
                    "        public function m(a:int = trace(\"x\")):void {}",
                ),
            ),
            (
                "src/p/DirectUntyped.as",
                &cls(
                    "DirectUntyped",
                    "        public function m(a = trace(\"x\")):void {}",
                ),
            ),
            (
                "src/p/Paren.as",
                &cls(
                    "Paren",
                    "        public function m(a:int = (trace(\"x\"))):void {}",
                ),
            ),
            (
                "src/p/TracePlus.as",
                &cls(
                    "TracePlus",
                    "        public function m(a:int = trace(\"x\") + 1):void {}",
                ),
            ),
            (
                "src/p/TwoTracePlus.as",
                &cls(
                    "TwoTracePlus",
                    "        public function m(a:int = trace(\"x\") + trace(\"y\")):void {}",
                ),
            ),
            (
                "src/p/TwoDefaults.as",
                &cls(
                    "TwoDefaults",
                    "        public function m(a:int = trace(\"a\"), b:int = trace(\"b\")):void {}",
                ),
            ),
            (
                "src/p/Ctor.as",
                &cls(
                    "Ctor",
                    "        public function Ctor(a:int = trace(\"x\")) {}",
                ),
            ),
            (
                "src/p/NestedArgs.as",
                &cls(
                    "NestedArgs",
                    "        public function m(a:int = trace(\"x\", 1)):void {}",
                ),
            ),
        ],
    );
    for (file, tag, want) in [
        ("src/p/Direct.as", "o1", 1usize),
        ("src/p/DirectUntyped.as", "o2", 1),
        ("src/p/Paren.as", "o3", 1),
        ("src/p/TracePlus.as", "o4", 1),
        ("src/p/TwoTracePlus.as", "o5", 1),
        ("src/p/TwoDefaults.as", "o6", 2),
        ("src/p/Ctor.as", "o7", 1),
        ("src/p/NestedArgs.as", "o8", 1),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(
            code,
            ExitCode::from(u8::try_from(want).unwrap()),
            "{file} stderr: {stderr}"
        );
        assert_eq!(stderr.matches(AT_1_1).count(), want, "{file}: {stderr}");
        assert!(stderr.contains("\npackage p\n^"), "{file}: {stderr}");
        assert!(!stderr.contains("(6): col:"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nested_param_default_positions() {
    let dir = tree(
        "paramdef-nested",
        &[
            (
                "src/p/OnePlusTrace.as",
                &cls(
                    "OnePlusTrace",
                    "        public function m(a:int = 1 + trace(\"x\")):void {}",
                ),
            ),
            (
                "src/p/StrPlusTrace.as",
                &cls(
                    "StrPlusTrace",
                    "        public function m(a:String = \"v\" + trace(\"x\")):void {}",
                ),
            ),
            (
                "src/p/NegTrace.as",
                &cls(
                    "NegTrace",
                    "        public function m(a:int = -trace(\"x\")):void {}",
                ),
            ),
            (
                "src/p/SpacedNeg.as",
                &cls(
                    "SpacedNeg",
                    "        public function m(a:int = -trace(\"x\") ):void {}",
                ),
            ),
            (
                "src/p/CondTrace.as",
                &cls(
                    "CondTrace",
                    "        public function m(a:int = true ? trace(\"x\") : 0):void {}",
                ),
            ),
            (
                "src/p/TraceMember.as",
                &cls(
                    "TraceMember",
                    "        public function m(a:int = trace(\"x\").length):void {}",
                ),
            ),
            (
                "src/p/TraceArg.as",
                &cls(
                    "TraceArg",
                    "        public function m(a:String = String(trace(\"x\"))):void {}",
                ),
            ),
            (
                "src/p/MemberLength.as",
                &cls(
                    "MemberLength",
                    "        public var o:Object;\n        public function m(a:int = o.toString().length):void {}",
                ),
            ),
        ],
    );
    // (file, tag, exact "(line): col:" prefix of the init error)
    for (file, tag, at) in [
        ("src/p/OnePlusTrace.as", "o1", "(6): col: 35"),
        ("src/p/StrPlusTrace.as", "o2", "(6): col: 38"),
        ("src/p/NegTrace.as", "o3", "(6): col: 46"),
        ("src/p/SpacedNeg.as", "o4", "(6): col: 47"),
        ("src/p/CondTrace.as", "o5", "(6): col: 35"),
        ("src/p/TraceMember.as", "o6", "(6): col: 46"),
        ("src/p/TraceArg.as", "o7", "(6): col: 38"),
        ("src/p/MemberLength.as", "o8", "(7): col: 48"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert_eq!(stderr.matches(INIT_MSG).count(), 1, "{file}: {stderr}");
        assert!(
            stderr.contains(&format!("{at} Error: {INIT_MSG}")),
            "{file}: {stderr}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn param_default_multiplicity_and_controls() {
    let dir = tree(
        "paramdef-controls",
        &[
            (
                "src/p/TwoCalls.as",
                &cls(
                    "TwoCalls",
                    "        public function m(a:int = nosuchFn() + otherFn()):void {}",
                ),
            ),
            (
                "src/p/OnePlusNosuch.as",
                &cls(
                    "OnePlusNosuch",
                    "        public function m(a:int = 1 + nosuchFn()):void {}",
                ),
            ),
            (
                "src/p/UndefinedCallee.as",
                &cls(
                    "UndefinedCallee",
                    "        public function m(a:int = nosuchFn()):void {}",
                ),
            ),
            (
                "src/p/UserCallee.as",
                &cls(
                    "UserCallee",
                    "        public function take():int { return 1; }\n        public function m(a:int = take()):void {}",
                ),
            ),
            (
                "src/p/BuiltinCall.as",
                &cls(
                    "BuiltinCall",
                    "        public function m(a:int = int(\"3\")):void {}",
                ),
            ),
        ],
    );
    // Two undefined calls: both call errors, then ONE init
    // error at the binary (left-operand) position.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/TwoCalls.as", "o1");
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert_eq!(stderr.matches(INIT_MSG).count(), 1, "stderr: {stderr}");
    let init_at = stderr
        .find(&format!("(6): col: 35 Error: {INIT_MSG}"))
        .unwrap();
    let call2_at = stderr.find("otherFn").unwrap();
    assert!(init_at > call2_at, "stderr: {stderr}");
    // One undefined call nested under `1 +`: call error at the
    // callee, init error at the left operand.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/OnePlusNosuch.as", "o2");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("(6): col: 39 Error: Call to a possibly undefined method nosuchFn."));
    assert!(stderr.contains("(6): col: 35 Error:"));
    // Direct roots and clean controls.
    for (file, tag, want, needle) in [
        ("src/p/UndefinedCallee.as", "o3", 2u8, "(6): col: 35"),
        ("src/p/UserCallee.as", "o4", 1, "(7): col: 35"),
        ("src/p/BuiltinCall.as", "o5", 1, "(6): col: 35"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(want), "{file} stderr: {stderr}");
        assert_eq!(stderr.matches(INIT_MSG).count(), 1, "{file}: {stderr}");
        assert!(
            stderr.contains(&format!("{needle} Error: {INIT_MSG}")),
            "{file}: {stderr}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn param_default_literal_roots_and_clean_controls() {
    let dir = tree(
        "paramdef-litroots",
        &[
            (
                "src/p/ArrayLit.as",
                &cls(
                    "ArrayLit",
                    "        public function m(a:Array = [1, 2]):void {}",
                ),
            ),
            (
                "src/p/ArrayTrace.as",
                &cls(
                    "ArrayTrace",
                    "        public function m(a:Array = [trace(\"x\")]):void {}",
                ),
            ),
            (
                "src/p/ObjectLit.as",
                &cls(
                    "ObjectLit",
                    "        public function m(a:Object = {}):void {}",
                ),
            ),
            (
                "src/p/StringConcat.as",
                &cls(
                    "StringConcat",
                    "        public function m(a:String = \"x\" + \"y\"):void {}",
                ),
            ),
            (
                "src/p/VoidCallee.as",
                &cls(
                    "VoidCallee",
                    "        public function take():void {}\n        public function m(a:int = take()):void {}",
                ),
            ),
            (
                "src/p/TraceBody.as",
                &cls(
                    "TraceBody",
                    "        public function m():void { trace(\"x\"); }",
                ),
            ),
            (
                "src/p/TraceField.as",
                &cls("TraceField", "        public var f:int = trace(\"x\");"),
            ),
            (
                "src/p/IntPlus.as",
                &cls(
                    "IntPlus",
                    "        public function m(a:int = 1 + 2):void {}",
                ),
            ),
        ],
    );
    for (file, tag, want, needle) in [
        ("src/p/ArrayLit.as", "o1", 1u8, "(6): col: 37"),
        ("src/p/ArrayTrace.as", "o2", 1, "(6): col: 37"),
        ("src/p/ObjectLit.as", "o3", 1, "(6): col: 38"),
        ("src/p/StringConcat.as", "o4", 1, "(6): col: 38"),
        ("src/p/VoidCallee.as", "o5", 0, ""),
        ("src/p/TraceBody.as", "o6", 0, ""),
        ("src/p/TraceField.as", "o7", 0, ""),
        ("src/p/IntPlus.as", "o8", 0, ""),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(want), "{file} stderr: {stderr}");
        if want == 0 {
            assert!(!stderr.contains("Error:"), "{file}: {stderr}");
        } else {
            assert_eq!(stderr.matches(INIT_MSG).count(), 1, "{file}: {stderr}");
            assert!(
                stderr.contains(&format!("{needle} Error: {INIT_MSG}")),
                "{file}: {stderr}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mxml_script_trace_param_default() {
    let mxml = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n            public function m(a:int = trace(\"x\")):void {}\n        ]]>\n    </fx:Script>\n</s:Application>\n";
    let dir = tree("paramdef-mxml", &[("src/ScriptTrace.mxml", mxml)]);
    let (code, _stdout, stderr) = run_one(&dir, "src/ScriptTrace.mxml", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(stderr.matches(INIT_MSG).count(), 1, "stderr: {stderr}");
    // Positionless singleton: reference renders MXML line -1 (probed).
    assert!(
        stderr.contains("(-1):  Error: Parameter initializer unknown"),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("<?xml version=\"1.0\" encoding=\"utf-8\"?>"),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
