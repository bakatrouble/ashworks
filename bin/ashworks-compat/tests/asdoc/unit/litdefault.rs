//! Literal-default constness: folded constant initializers
//! go through the reference's default-value type check
//! (`checkDefaultValue`, `ConstantEvaluator.java:3041`):
//! incompatible constant types report `Incompatible default
//! value of type … where … is expected.` at the initializer
//! node; non-folded operations and function literals report
//! the parameter-initializer constant error (binary SDK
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

fn param(name: &str, ty: &str, val: &str) -> String {
    cls(
        name,
        &format!("        public function m(a:{ty} = {val}):void {{}}"),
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

#[test]
fn incompatible_literal_defaults() {
    let dir = tree(
        "litdef-incompat",
        &[
            ("src/p/IntStr.as", &param("IntStr", "int", "\"x\"")),
            ("src/p/IntBool.as", &param("IntBool", "int", "true")),
            ("src/p/IntNull.as", &param("IntNull", "int", "null")),
            ("src/p/StringInt.as", &param("StringInt", "String", "1")),
            (
                "src/p/StringFloat.as",
                &param("StringFloat", "String", "1.5"),
            ),
            ("src/p/UintStr.as", &param("UintStr", "uint", "\"x\"")),
            (
                "src/p/NumberBool.as",
                &param("NumberBool", "Number", "true"),
            ),
            ("src/p/BoolInt.as", &param("BoolInt", "Boolean", "1")),
            ("src/p/BoolNull.as", &param("BoolNull", "Boolean", "null")),
            ("src/p/ArrayStr.as", &param("ArrayStr", "Array", "\"x\"")),
            (
                "src/p/IntNullableNull.as",
                &param("IntNullableNull", "int?", "null"),
            ),
            (
                "src/p/StringOnePlusTwo.as",
                &param("StringOnePlusTwo", "String", "1 + 2"),
            ),
            (
                "src/p/StringNegInt.as",
                &param("StringNegInt", "String", "-1"),
            ),
        ],
    );
    for (file, tag, col, from_ty, to_ty) in [
        ("src/p/IntStr.as", "o1", 35, "String", "int"),
        ("src/p/IntBool.as", "o2", 35, "Boolean", "int"),
        ("src/p/IntNull.as", "o3", 35, "Null", "int"),
        ("src/p/StringInt.as", "o4", 38, "int", "String"),
        ("src/p/StringFloat.as", "o5", 38, "Number", "String"),
        ("src/p/UintStr.as", "o6", 36, "String", "uint"),
        ("src/p/NumberBool.as", "o7", 38, "Boolean", "Number"),
        ("src/p/BoolInt.as", "o8", 39, "int", "Boolean"),
        ("src/p/BoolNull.as", "o9", 39, "Null", "Boolean"),
        ("src/p/ArrayStr.as", "o10", 37, "String", "Array"),
        ("src/p/IntNullableNull.as", "o11", 36, "Null", "int"),
        ("src/p/StringOnePlusTwo.as", "o12", 38, "Number", "String"),
        ("src/p/StringNegInt.as", "o13", 39, "int", "String"),
    ] {
        let at = format!(
            "(6): col: {col} Error: Incompatible default value of type {from_ty} where {to_ty} is expected."
        );
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert!(stderr.contains(&at), "{file}: {stderr}");
        assert!(!stderr.contains(INIT_MSG), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compatible_literal_defaults_clean() {
    let dir = tree(
        "litdef-clean",
        &[
            ("src/p/IntFloat.as", &param("IntFloat", "int", "1.5")),
            ("src/p/IntNeg.as", &param("IntNeg", "int", "-1")),
            ("src/p/UintNeg.as", &param("UintNeg", "uint", "-1")),
            ("src/p/UintFloat.as", &param("UintFloat", "uint", "1.5")),
            ("src/p/NumberInt.as", &param("NumberInt", "Number", "1")),
            ("src/p/ObjectInt.as", &param("ObjectInt", "Object", "1")),
            ("src/p/ErrorNull.as", &param("ErrorNull", "Error", "null")),
            (
                "src/p/StringNull.as",
                &param("StringNull", "String", "null"),
            ),
            ("src/p/ArrayNull.as", &param("ArrayNull", "Array", "null")),
            (
                "src/p/FunctionNull.as",
                &param("FunctionNull", "Function", "null"),
            ),
            (
                "src/p/FieldIntFloat.as",
                &cls("FieldIntFloat", "        public var f:int = 1.5;"),
            ),
            (
                "src/p/FieldUintNeg.as",
                &cls("FieldUintNeg", "        public var f:uint = -1;"),
            ),
        ],
    );
    for (file, tag) in [
        ("src/p/IntFloat.as", "o1"),
        ("src/p/IntNeg.as", "o2"),
        ("src/p/UintNeg.as", "o3"),
        ("src/p/UintFloat.as", "o4"),
        ("src/p/NumberInt.as", "o5"),
        ("src/p/ObjectInt.as", "o6"),
        ("src/p/ErrorNull.as", "o7"),
        ("src/p/StringNull.as", "o8"),
        ("src/p/ArrayNull.as", "o9"),
        ("src/p/FunctionNull.as", "o10"),
        ("src/p/FieldIntFloat.as", "o11"),
        ("src/p/FieldUintNeg.as", "o12"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(!stderr.contains("Error:"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nonconstant_const_expressions() {
    let dir = tree(
        "litdef-nonconst",
        &[
            (
                "src/p/BoolLessThan.as",
                &param("BoolLessThan", "Boolean", "1 < 2"),
            ),
            ("src/p/IntBitAnd.as", &param("IntBitAnd", "int", "1 & 2")),
            (
                "src/p/StringNegParenLit.as",
                &param("StringNegParenLit", "String", "-(1)"),
            ),
            (
                "src/p/NegParenExpr.as",
                &param("NegParenExpr", "String", "-(1 + 2)"),
            ),
            (
                "src/p/UnaryNotInt.as",
                &param("UnaryNotInt", "Boolean", "!1"),
            ),
        ],
    );
    for (file, tag, at) in [
        ("src/p/BoolLessThan.as", "o1", "(6): col: 39"),
        ("src/p/IntBitAnd.as", "o2", "(6): col: 35"),
        ("src/p/StringNegParenLit.as", "o3", "(6): col: 42"),
        ("src/p/NegParenExpr.as", "o4", "(6): col: 46"),
        ("src/p/UnaryNotInt.as", "o5", "(6): col: 41"),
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
fn function_literal_default_positions() {
    let dir = tree(
        "litdef-fnlit",
        &[
            (
                "src/p/FnLitVoid.as",
                &param("FnLitVoid", "Function", "function():void {}"),
            ),
            (
                "src/p/FnLitNoRet.as",
                &param("FnLitNoRet", "Function", "function() {}"),
            ),
            (
                "src/p/FnLitRetInt.as",
                &param("FnLitRetInt", "Function", "function():int { return 1; }"),
            ),
            (
                "src/p/FnLitNamed.as",
                &param("FnLitNamed", "Function", "function foo():void {}"),
            ),
            (
                "src/p/FnLitIntParam.as",
                &param("FnLitIntParam", "int", "function():void {}"),
            ),
            (
                "src/p/FnLitInnerDefault.as",
                &param(
                    "FnLitInnerDefault",
                    "Function",
                    "function(x:int = nosuchFn()):void {}",
                ),
            ),
        ],
    );
    for (file, tag, at) in [
        ("src/p/FnLitVoid.as", "o1", "(6): col: 51"),
        ("src/p/FnLitNoRet.as", "o2", "(6): col: 51"),
        ("src/p/FnLitRetInt.as", "o3", "(6): col: 55"),
        ("src/p/FnLitNamed.as", "o4", "(6): col: 49"),
        ("src/p/FnLitIntParam.as", "o5", "(6): col: 46"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert_eq!(stderr.matches(INIT_MSG).count(), 1, "{file}: {stderr}");
        assert!(
            stderr.contains(&format!("{at} Error: {INIT_MSG}")),
            "{file}: {stderr}"
        );
    }
    // Inner defaults report separately from the outer
    // function-literal initializer (probed).
    let (code, _stdout, stderr) = run_one(&dir, "src/p/FnLitInnerDefault.as", "o6");
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert_eq!(stderr.matches(INIT_MSG).count(), 2, "stderr: {stderr}");
    assert!(stderr.contains("(6): col: 57 Error: Call to a possibly undefined method nosuchFn."));
    assert!(stderr.contains(&format!("(6): col: 57 Error: {INIT_MSG}")));
    assert!(stderr.contains(&format!("(6): col: 69 Error: {INIT_MSG}")));
    let _ = std::fs::remove_dir_all(&dir);
}
