//! Implicit-coercion diagnostics from constant evaluation
//! (`Context.coerce`, `Context.java:765-791`): arithmetic
//! operands coerced to `Number`, incompatible comparisons
//! (`ConstantEvaluator.java:1598-1651`), and field-initializer
//! wrong-type literals (incompatible-default +
//! field-type coercion, two-pass interleaving; binary SDK
//! 4.16.1 reference).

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

fn param(name: &str, params: &str) -> String {
    cls(
        name,
        &format!("        public function m({params}):void {{}}"),
    )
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
const STR_TO_NUM: &str = "Implicit coercion of a value of type String to an unrelated type Number.";

#[test]
fn param_operand_coercions() {
    let dir = tree(
        "coe-param",
        &[
            ("src/p/StrMul.as", &param("StrMul", "a:int = \"x\" * 2")),
            ("src/p/BoolMul.as", &param("BoolMul", "a:int = true * 2")),
            ("src/p/ArrMul.as", &param("ArrMul", "a:int = [1] * 2")),
            ("src/p/ObjMul.as", &param("ObjMul", "a:int = {} * 2")),
            ("src/p/NullMul.as", &param("NullMul", "a:int = null * 2")),
            (
                "src/p/IdentMul.as",
                &param("IdentMul", "s:String, a:int = s * 2"),
            ),
            (
                "src/p/FieldMul.as",
                &cls(
                    "FieldMul",
                    "        public var s:String;\n        public function m(a:int = s * 2):void {}",
                ),
            ),
            (
                "src/p/BothStrMul.as",
                &param("BothStrMul", "a:int = \"x\" * \"y\""),
            ),
            ("src/p/NegStr.as", &param("NegStr", "a:int = -\"x\"")),
            (
                "src/p/NestedPlus.as",
                &param("NestedPlus", "a:int = (1 + \"x\") * 2"),
            ),
        ],
    );
    for (file, tag, want, needle) in [
        ("src/p/StrMul.as", "o1", 2u8, STR_TO_NUM),
        (
            "src/p/BoolMul.as",
            "o2",
            2,
            "Implicit coercion of a value of type Boolean to an unrelated type Number.",
        ),
        (
            "src/p/ArrMul.as",
            "o3",
            2,
            "Implicit coercion of a value of type Array to an unrelated type Number.",
        ),
        (
            "src/p/ObjMul.as",
            "o4",
            2,
            "Implicit coercion of a value with static type Object to a possibly unrelated type Number.",
        ),
        ("src/p/IdentMul.as", "o5", 2, STR_TO_NUM),
        ("src/p/FieldMul.as", "o6", 2, STR_TO_NUM),
        ("src/p/NegStr.as", "o7", 2, STR_TO_NUM),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(want), "{file} stderr: {stderr}");
        assert!(stderr.contains(needle), "{file}: {stderr}");
        assert_eq!(stderr.matches(INIT_MSG).count(), 1, "{file}: {stderr}");
        // Operand coercion precedes the initializer diagnostic.
        assert!(
            stderr.find(needle).unwrap() < stderr.find(INIT_MSG).unwrap(),
            "{file}: {stderr}"
        );
    }
    // Both operands coerce (lhs then rhs), then the init error.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/BothStrMul.as", "o8");
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert_eq!(stderr.matches(STR_TO_NUM).count(), 2, "stderr: {stderr}");
    // Null operands never coerce-error; nested non-folded
    // operands do not either (unknown static type).
    for (file, tag) in [("src/p/NullMul.as", "o9"), ("src/p/NestedPlus.as", "o10")] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert_eq!(stderr.matches(INIT_MSG).count(), 1, "{file}: {stderr}");
        assert!(!stderr.contains("Implicit coercion"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn comparison_diagnostics() {
    let dir = tree(
        "coe-cmp",
        &[
            (
                "src/p/StrLtInt.as",
                &param("StrLtInt", "a:Boolean = \"x\" < 1"),
            ),
            (
                "src/p/IntLtStr.as",
                &param("IntLtStr", "a:Boolean = 1 < \"x\""),
            ),
            (
                "src/p/NullLtInt.as",
                &param("NullLtInt", "a:Boolean = null < 1"),
            ),
            (
                "src/p/BoolLtInt.as",
                &param("BoolLtInt", "a:Boolean = true < 1"),
            ),
            (
                "src/p/NullLtStr.as",
                &param("NullLtStr", "a:Boolean = null < \"x\""),
            ),
            (
                "src/p/ObjLtInt.as",
                &param("ObjLtInt", "a:Boolean = {} < 1"),
            ),
        ],
    );
    for (file, tag, want, needle) in [
        (
            "src/p/StrLtInt.as",
            "o1",
            2u8,
            "Comparison between a value with static type String and a possibly unrelated type int.",
        ),
        (
            "src/p/IntLtStr.as",
            "o2",
            2,
            "Comparison between a value with static type int and a possibly unrelated type String.",
        ),
        (
            "src/p/NullLtInt.as",
            "o3",
            2,
            "Comparison between a value with static type Null and a possibly unrelated type int.",
        ),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(want), "{file} stderr: {stderr}");
        assert!(stderr.contains(needle), "{file}: {stderr}");
        assert!(
            stderr.find(needle).unwrap() < stderr.find(INIT_MSG).unwrap(),
            "{file}: {stderr}"
        );
    }
    // Boolean-involving, null-vs-string, and Object-including
    // comparisons are silent apart from the constant error.
    for (file, tag) in [
        ("src/p/BoolLtInt.as", "o4"),
        ("src/p/NullLtStr.as", "o5"),
        ("src/p/ObjLtInt.as", "o6"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert_eq!(stderr.matches(INIT_MSG).count(), 1, "{file}: {stderr}");
        assert!(!stderr.contains("Comparison between"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn field_wrong_type_literals() {
    let dir = tree(
        "coe-fields",
        &[
            (
                "src/p/IntStr.as",
                &cls("IntStrF", "        public var f:int = \"x\";"),
            ),
            (
                "src/p/IntNull.as",
                &cls("IntNullF", "        public var f:int = null;"),
            ),
            (
                "src/p/BoolStr.as",
                &cls("BoolStrF", "        public var f:Boolean = \"x\";"),
            ),
            (
                "src/p/ErrorStr.as",
                &cls("ErrorStrF", "        public var f:Error = \"x\";"),
            ),
            (
                "src/p/IntArr.as",
                &cls("IntArrF", "        public var f:int = [1];"),
            ),
            (
                "src/p/IntObj.as",
                &cls("IntObjF", "        public var f:int = {};"),
            ),
            (
                "src/p/StaticIntStr.as",
                &cls("StaticIntStrF", "        public static var f:int = \"x\";"),
            ),
            (
                "src/p/StrMulNosuch.as",
                &cls(
                    "StrMulNosuchF",
                    "        public var f:int = \"x\" * nosuchFn();",
                ),
            ),
        ],
    );
    let incomp =
        "(6): col: 28 Error: Incompatible default value of type String where int is expected.";
    let (code, _stdout, stderr) = run_one(&dir, "src/p/IntStr.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains(incomp), "stderr: {stderr}");
    assert!(
        stderr.contains("Implicit coercion of a value of type String to an unrelated type int."),
        "stderr: {stderr}"
    );
    assert!(stderr.find(incomp).unwrap() < stderr.find("Implicit coercion").unwrap());
    for (file, tag, want, needle) in [
        (
            "src/p/IntNull.as",
            "o2",
            1u8,
            "type Null where int is expected",
        ),
        (
            "src/p/BoolStr.as",
            "o3",
            1,
            "type String where Boolean is expected",
        ),
        (
            "src/p/ErrorStr.as",
            "o4",
            1,
            "type String to an unrelated type Error",
        ),
        (
            "src/p/IntArr.as",
            "o5",
            1,
            "type Array to an unrelated type int",
        ),
        (
            "src/p/IntObj.as",
            "o6",
            1,
            "static type Object to a possibly unrelated type int",
        ),
        (
            "src/p/StaticIntStr.as",
            "o7",
            2,
            "type String to an unrelated type int",
        ),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(want), "{file} stderr: {stderr}");
        assert!(stderr.contains(needle), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn field_two_pass_interleave() {
    let dir = tree(
        "coe-field-twopass",
        &[
            (
                "src/p/StrMulNosuch.as",
                &cls(
                    "StrMulNosuchF",
                    "        public var f:int = \"x\" * nosuchFn();",
                ),
            ),
            (
                "src/p/IntStrMul.as",
                &cls("IntStrMulF", "        public var f:int = \"x\" * 2;"),
            ),
            (
                "src/p/ArrayLit.as",
                &cls("ArrayLitF", "        public var f:Array = [1];"),
            ),
        ],
    );
    // Two-pass interleave: undefined call, operand coercion,
    // undefined call, operand coercion.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/StrMulNosuch.as", "o1");
    assert_eq!(code, ExitCode::from(4), "stderr: {stderr}");
    let call = "Call to a possibly undefined method nosuchFn.";
    assert_eq!(stderr.matches(call).count(), 2, "stderr: {stderr}");
    assert_eq!(stderr.matches(STR_TO_NUM).count(), 2, "stderr: {stderr}");
    let mut positions: Vec<usize> = stderr
        .match_indices(call)
        .map(|(i, _)| i)
        .chain(stderr.match_indices(STR_TO_NUM).map(|(i, _)| i))
        .collect();
    positions.sort_unstable();
    let order: Vec<bool> = positions
        .iter()
        .map(|&i| stderr[i..].starts_with(call))
        .collect();
    assert_eq!(order, vec![true, false, true, false], "stderr: {stderr}");
    // Operand coercions repeat per evaluation pass.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/IntStrMul.as", "o2");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(stderr.matches(STR_TO_NUM).count(), 2, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ArrayLit.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mxml_script_field_wrong_type() {
    let mxml = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n            public var f:int = \"x\";\n        ]]>\n    </fx:Script>\n</s:Application>\n";
    let dir = tree("coe-mxml-field", &[("src/ScriptField.mxml", mxml)]);
    let (code, _stdout, stderr) = run_one(&dir, "src/ScriptField.mxml", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains(
            "(5):  Error: Incompatible default value of type String where int is expected."
        ),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains(
            "(5):  Error: Implicit coercion of a value of type String to an unrelated type int."
        ),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
