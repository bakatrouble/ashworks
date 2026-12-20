//! For-in / for-each loop-variable diagnostics: `for (k in …)`
//! keys are `String` (`[[NextName]]` assignment,
//! `NodeFactory.java:610-616`) coerced to the loop variable's
//! declared/existing type (`Context.java:765-791`), `for each`
//! values are untyped `*` (silent), and the Boolean key is a
//! lint warning (`LintEvaluator.java:902,1323,1651`) — probed
//! against the binary SDK 4.16.1 reference.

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

#[test]
fn for_in_key_coercion_matrix() {
    let bodies = [
        (
            "InIntObj",
            "public function m(o:Object):void { for (var k:int in o) {} }",
        ),
        (
            "InStringObj",
            "public function m(o:Object):void { for (var k:String in o) {} }",
        ),
        (
            "InObjectObj",
            "public function m(o:Object):void { for (var k:Object in o) {} }",
        ),
        (
            "InUntypedObj",
            "public function m(o:Object):void { for (var k in o) {} }",
        ),
        (
            "InIntArr",
            "public function m(a:Array):void { for (var k:int in a) {} }",
        ),
        (
            "InNumberObj",
            "public function m(o:Object):void { for (var k:Number in o) {} }",
        ),
        (
            "InUintObj",
            "public function m(o:Object):void { for (var k:uint in o) {} }",
        ),
        (
            "InErrorObj",
            "public function m(o:Object):void { for (var k:Error in o) {} }",
        ),
        (
            "InIntVec",
            "public function m(v:Vector.<int>):void { for (var k:int in v) {} }",
        ),
        (
            "InIntUntyped",
            "public function m(o):void { for (var k:int in o) {} }",
        ),
    ];
    let files: Vec<(String, String)> = bodies
        .iter()
        .map(|(name, body)| {
            (
                format!("src/p/{name}.as"),
                cls(name, &format!("        {body}")),
            )
        })
        .collect();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(f, c)| (f.as_str(), c.as_str()))
        .collect();
    let dir = tree("forin-key", &refs);
    // (file, tag, exact "(line): col: N" of the coercion error)
    for (file, tag, at) in [
        ("src/p/InIntObj.as", "o1", "(6): col: 53"),
        ("src/p/InIntArr.as", "o2", "(6): col: 52"),
        ("src/p/InNumberObj.as", "o3", "(6): col: 53"),
        ("src/p/InUintObj.as", "o4", "(6): col: 53"),
        ("src/p/InErrorObj.as", "o5", "(6): col: 53"),
        ("src/p/InIntVec.as", "o6", "(6): col: 59"),
        ("src/p/InIntUntyped.as", "o7", "(6): col: 46"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert_eq!(
            stderr.matches("Implicit coercion").count(),
            1,
            "{file}: {stderr}"
        );
        assert!(
            stderr.contains(&format!(
                "{at} Error: Implicit coercion of a value of type String"
            )),
            "{file}: {stderr}"
        );
    }
    // String / Object / untyped loop variables stay clean.
    for (file, tag) in [
        ("src/p/InStringObj.as", "o8"),
        ("src/p/InObjectObj.as", "o9"),
        ("src/p/InUntypedObj.as", "o10"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(!stderr.contains("Error:"), "{file}: {stderr}");
        assert!(!stderr.contains("Implicit coercion"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn for_each_values_clean() {
    let dir = tree(
        "forin-each",
        &[
            (
                "src/p/EachIntArr.as",
                &cls(
                    "EachIntArr",
                    "        public function m(a:Array):void { for each (var v:int in a) {} }",
                ),
            ),
            (
                "src/p/EachStringXml.as",
                &cls(
                    "EachStringXml",
                    "        public function m(x:XML):void { for each (var v:String in x) {} }",
                ),
            ),
            (
                "src/p/EachErrorArr.as",
                &cls(
                    "EachErrorArr",
                    "        public function m(a:Array):void { for each (var v:Error in a) {} }",
                ),
            ),
            (
                "src/p/EachBoolVec.as",
                &cls(
                    "EachBoolVec",
                    "        public function m(v:Vector.<int>):void { for each (var x:Boolean in v) {} }",
                ),
            ),
        ],
    );
    for (file, tag) in [
        ("src/p/EachIntArr.as", "o1"),
        ("src/p/EachStringXml.as", "o2"),
        ("src/p/EachErrorArr.as", "o3"),
        ("src/p/EachBoolVec.as", "o4"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(!stderr.contains("Error:"), "{file}: {stderr}");
        assert!(!stderr.contains("Boolean value"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn for_in_existing_targets_and_bool_warning() {
    let dir = tree(
        "forin-targets",
        &[
            (
                "src/p/AssignExisting.as",
                &cls(
                    "AssignExisting",
                    "        public function m(o:Object):void { var k:int; for (k in o) {} }",
                ),
            ),
            (
                "src/p/AssignString.as",
                &cls(
                    "AssignString",
                    "        public function m(o:Object):void { var k:String; for (k in o) {} }",
                ),
            ),
            (
                "src/p/MemberLoopVar.as",
                &cls(
                    "MemberLoopVar",
                    "        public var k:int;\n        public function m(o:Object):void { for (this.k in o) {} }",
                ),
            ),
            (
                "src/p/InBoolObj.as",
                &cls(
                    "InBoolObj",
                    "        public function m(o:Object):void { for (var k:Boolean in o) {} }",
                ),
            ),
            (
                "src/p/AssignBool.as",
                &cls(
                    "AssignBool",
                    "        public function m(o:Object):void { var k:Boolean; for (k in o) {} }",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/AssignExisting.as", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("(6): col: 60 Error: Implicit coercion of a value of type String"),
        "stderr: {stderr}"
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/AssignString.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/MemberLoopVar.as", "o3");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("(7): col: 54 Error: Implicit coercion of a value of type String"),
        "stderr: {stderr}"
    );
    let warning = "Warning: String used where a Boolean value was expected.  The expression will be type coerced to Boolean.";
    for (file, tag) in [("src/p/InBoolObj.as", "o4"), ("src/p/AssignBool.as", "o5")] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(stderr.contains(warning), "{file}: {stderr}");
        assert!(!stderr.contains("Implicit coercion"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn for_in_redeclaration_conflicts_and_mxml() {
    let dir = tree(
        "forin-conflict",
        &[
            (
                "src/p/NestedDiff.as",
                &cls(
                    "NestedDiff",
                    "        public function m(o:Object):void { for (var k:String in o) { for (var k:int in o) {} } }",
                ),
            ),
            (
                "src/p/ShadowParam.as",
                &cls(
                    "ShadowParam",
                    "        public function m(s:String, o:Object):void { for (var s:int in o) {} }",
                ),
            ),
        ],
    );
    // Redeclared loop variables report the definition conflict
    // (Conflict-stage abort suppresses the Body coercion error).
    for (file, tag, at) in [
        ("src/p/NestedDiff.as", "o1", "(6): col: 79"),
        ("src/p/ShadowParam.as", "o2", "(6): col: 63"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert!(
            stderr.contains(&format!("{at} Error: A conflict exists with definition")),
            "{file}: {stderr}"
        );
        assert!(!stderr.contains("Implicit coercion"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);

    let mxml = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n            public function m(o:Object):void { for (var k:int in o) {} }\n        ]]>\n    </fx:Script>\n</s:Application>\n";
    let dir = tree("forin-mxml", &[("src/ScriptInInt.mxml", mxml)]);
    let (code, _stdout, stderr) = run_one(&dir, "src/ScriptInInt.mxml", "o3");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains(
            "(5):  Error: Implicit coercion of a value of type String to an unrelated type int."
        ),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
