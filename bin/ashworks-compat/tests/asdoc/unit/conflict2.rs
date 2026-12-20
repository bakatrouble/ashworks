//! Definition-conflict errors: function-local conflicts,
//! rest-parameter ambiguity, stage interplay, field-init
//! `this` typing, and MXML script equivalents (binary SDK
//! 4.16.1 reference; see `conflict` module docs).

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

fn cls(name: &str, body: &str, extends: &str) -> String {
    format!(
        "package p\n{{\n    /** Doc. */\n    public class {name}{extends}\n    {{\n{body}\n    }}\n}}\n"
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

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn local_conflict_errors() {
    let dir = tree(
        "conflict-locals",
        &[
            (
                "src/p/DiffType.as",
                &cls(
                    "DiffType",
                    "        public function m():void { var x:int; var x:String; }",
                    "",
                ),
            ),
            (
                "src/p/ParamDiff.as",
                &cls(
                    "ParamDiff",
                    "        public function m(x:String):void { var x:int; }",
                    "",
                ),
            ),
            (
                "src/p/ParamSame.as",
                &cls(
                    "ParamSame",
                    "        public function m(x:int):void { var x:int; }",
                    "",
                ),
            ),
            (
                "src/p/ConstFirst.as",
                &cls(
                    "ConstFirst",
                    "        public function m():void { const x:int = 1; var x:int; }",
                    "",
                ),
            ),
            (
                "src/p/CatchDiff.as",
                &cls(
                    "CatchDiff",
                    "        public function m():void { try {} catch(e:Error) { var e:int; } }",
                    "",
                ),
            ),
            (
                "src/p/NestedDiff.as",
                &cls(
                    "NestedDiff",
                    "        public function m():void { var f:Function = function():void { var y:int; var y:String; }; }",
                    "",
                ),
            ),
        ],
    );
    for (file, tag) in [
        ("src/p/DiffType.as", "o1"),
        ("src/p/ParamDiff.as", "o2"),
        ("src/p/ConstFirst.as", "o4"),
        ("src/p/NestedDiff.as", "o6"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert_eq!(
            occurrences(&stderr, "A conflict exists with definition"),
            1,
            "{file}: {stderr}"
        );
    }
    for (file, tag) in [("src/p/ParamSame.as", "o3"), ("src/p/CatchDiff.as", "o5")] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(!stderr.contains("A conflict exists"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rest_collision_errors() {
    let dir = tree(
        "conflict-rest",
        &[
            (
                "src/p/NoUse.as",
                &cls(
                    "NoUse",
                    "        public function m(a:int, ...a):void {}",
                    "",
                ),
            ),
            (
                "src/p/OneUse.as",
                &cls(
                    "OneUse",
                    "        public function m(a:int, ...a):void { var q:Object = a; }",
                    "",
                ),
            ),
            (
                "src/p/TwoUses.as",
                &cls(
                    "TwoUses",
                    "        public function m(a:int, ...a):void { var q:Object = a; var r:Object = a; }",
                    "",
                ),
            ),
            (
                "src/p/MemberUse.as",
                &cls(
                    "MemberUse",
                    "        public function m(a:int, ...a):void { var q:int = a.length; }",
                    "",
                ),
            ),
            (
                "src/p/NestedUse.as",
                &cls(
                    "NestedUse",
                    "        public function m(a:int, ...a):void { var f:Function = function():Object { return a; }; }",
                    "",
                ),
            ),
            (
                "src/p/Clean.as",
                &cls(
                    "Clean",
                    "        public function m(a:int, b:int):void { var q:int = a; }",
                    "",
                ),
            ),
        ],
    );
    let amb = "Ambiguous reference to a.";
    let (code, _stdout, stderr) = run_one(&dir, "src/p/NoUse.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, amb), 2);
    for (file, tag, want) in [
        ("src/p/OneUse.as", "o2", 1),
        ("src/p/TwoUses.as", "o3", 2),
        ("src/p/MemberUse.as", "o4", 1),
        ("src/p/NestedUse.as", "o5", 1),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(
            code,
            ExitCode::from(u8::try_from(want).unwrap()),
            "{file}: {stderr}"
        );
        assert_eq!(occurrences(&stderr, amb), want, "{file}: {stderr}");
    }
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Clean.as", "o6");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(!stderr.contains(amb), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn conflict_stage_interplay() {
    let dir = tree(
        "conflict-stages",
        &[
            (
                "src/p/HeaderConf.as",
                &cls(
                    "HeaderConf",
                    "        public var x:int;\n        public var x:int;",
                    " extends MissingBase",
                ),
            ),
            (
                "src/p/SigConf.as",
                &cls(
                    "SigConf",
                    "        public var x:int;\n        public var x:int;\n        public function m(a:MissingType):void {}",
                    "",
                ),
            ),
            (
                "src/p/ConflictFile.as",
                &cls(
                    "ConflictFile",
                    "        public var x:int;\n        public var x:int;",
                    "",
                ),
            ),
            (
                "src/p/SigFile.as",
                &cls(
                    "SigFile",
                    "        public function m(a:MissingType):void {}",
                    "",
                ),
            ),
            (
                "src/p/BodyFile.as",
                &cls(
                    "BodyFile",
                    "        public function m():void { var q:MissingType; }",
                    "",
                ),
            ),
            (
                "src/p/CleanConst.as",
                &cls("CleanConst", "        public const c:int;", ""),
            ),
        ],
    );
    // Header + conflict in one unit: both report, exit sums.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/HeaderConf.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    let header_at = stderr.find("base class MissingBase").unwrap();
    let conflict_at = stderr.find("A conflict exists").unwrap();
    assert!(header_at < conflict_at, "stderr: {stderr}");
    // Conflict suppresses signature errors in the same unit.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/SigConf.as", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("MissingType"), "stderr: {stderr}");
    // Conflict in one unit suppresses sig/body errors in others.
    for other in ["src/p/SigFile.as", "src/p/BodyFile.as"] {
        let (code, _stdout, stderr) = run_cli(&[
            "-doc-sources",
            dir.join("src/p/ConflictFile.as").to_str().unwrap(),
            "-doc-sources",
            dir.join(other).to_str().unwrap(),
            "-output",
            dir.join("ox").to_str().unwrap(),
            "-skip-xsl=true",
        ]);
        assert_eq!(code, ExitCode::from(1), "{other} stderr: {stderr}");
        assert!(stderr.contains("A conflict exists"), "{other}: {stderr}");
        assert!(!stderr.contains("MissingType"), "{other}: {stderr}");
    }
    // Conflict abort emits no lint for clean units either.
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/p/ConflictFile.as").to_str().unwrap(),
        "-doc-sources",
        dir.join("src/p/CleanConst.as").to_str().unwrap(),
        "-output",
        dir.join("oy").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    let _ = stdout;
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("Warning:"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn field_init_this_and_mxml_conflicts() {
    let mxml = |script: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n{script}        ]]>\n    </fx:Script>\n</s:Application>\n"
        )
    };
    let dir = tree(
        "conflict-fieldinit",
        &[
            (
                "src/p/ThisCall.as",
                &cls(
                    "ThisCall",
                    "        public var f:int = this.take();\n        public function take():int { return 1; }",
                    "",
                ),
            ),
            (
                "src/p/ThisField.as",
                &cls(
                    "ThisField",
                    "        public var g:int;\n        public var f:int = this.g;",
                    "",
                ),
            ),
            (
                "src/p/ThisStatic.as",
                &cls(
                    "ThisStatic",
                    "        public static function ts():int { return 1; }\n        public var f:int = this.ts();",
                    "",
                ),
            ),
            (
                "src/Dup.mxml",
                &mxml(
                    "            public function handle():void {}\n            public function handle():void {}\n",
                ),
            ),
            (
                "src/This.mxml",
                &mxml(
                    "            public function take():int { return 1; }\n            public var f:int = this.take();\n",
                ),
            ),
        ],
    );
    let call_msg =
        "Call to a possibly undefined method take through a reference with static type Class.";
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ThisCall.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, call_msg), 2);
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ThisField.as", "o2");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        occurrences(
            &stderr,
            "Access of possibly undefined property g through a reference with static type Class."
        ),
        2
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ThisStatic.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    // MXML script conflicts use the line-only error shape.
    let (code, _stdout, stderr) = run_one(&dir, "src/Dup.mxml", "o4");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("(6):  Error: Duplicate function definition."));
    assert!(!stderr.contains("col:"), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/This.mxml", "o5");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains(call_msg), "stderr: {stderr}");
    assert!(!stderr.contains("col:"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
