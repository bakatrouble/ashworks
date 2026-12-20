//! `Array(x)` / `Date(x)` call-conversion lint warnings
//! (`kWarning_BadArrayCast` / `kWarning_BadDateCast`, binary SDK
//! 4.16.1 `ASDoc` reference: `LintEvaluator.java:317-326`,
//! `WarningConstants.java:741,1181`).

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

const ARRAY_MSG: &str = "Array(x) behaves the same as new Array(x).  To cast a value to type \
                         Array use the expression x as Array instead of Array(x).";
const DATE_MSG: &str = "Date(x) behaves the same as new Date().toString(). To cast a value to \
                        type Date use \"x as Date\" instead of Date(x).";

/// Line and column (1-based) of the `nth` occurrence of `needle`.
fn locate(src: &str, needle: &str, nth: usize) -> (usize, usize) {
    let mut from = 0;
    let mut pos = 0;
    for _ in 0..=nth {
        let rel = src[from..].find(needle).unwrap();
        pos = from + rel;
        from = pos + needle.len();
    }
    let line_start = src[..pos].rfind('\n').map_or(0, |i| i + 1);
    let line = src[..pos].matches('\n').count() + 1;
    (line, pos - line_start + 1)
}

fn assert_warning(stderr: &str, src: &str, needle: &str, nth: usize, msg: &str, count: usize) {
    let (line, col) = locate(src, needle, nth);
    let hit = format!("({line}): col: {col} Warning: {msg}");
    assert_eq!(
        stderr.matches(&format!("Warning: {msg}")).count(),
        count,
        "stderr: {stderr}"
    );
    assert!(stderr.contains(&hit), "missing {hit:?} in {stderr}");
}

const SURFACE_CASES: &[(&str, &str, &str, usize)] = &[
    (
        "BodyArrayCast",
        "        public function m(x:Object):void { var a:Array = Array(x); }",
        "Array(",
        0,
    ),
    (
        "BodyDateCast",
        "        public function m(x:Object):void { var d:Date = Date(x); }",
        "Date(",
        0,
    ),
    (
        "FieldArrayCast",
        "        public var o:Object;\n        public var f:Array = Array(o);",
        "Array(",
        0,
    ),
    (
        "FieldDateCast",
        "        public var o:Object;\n        public var f:Date = Date(o);",
        "Date(",
        0,
    ),
    (
        "StaticArrayCast",
        "        public static var o:Object;\n        public static var f:Array = Array(o);",
        "Array(",
        0,
    ),
    (
        "ArrayInStaticMethod",
        "        public static function m(o:Object):void { var a:Array = Array(o); }",
        "Array(",
        0,
    ),
    (
        "CtorCast",
        "        public function CtorCast(x:Object) { var a:Array = Array(x); }",
        "Array(",
        0,
    ),
    (
        "GetterCast",
        "        public function get g():Array { return Array(1); }",
        "Array(",
        0,
    ),
    (
        "SetterCast",
        "        public function set g(v:Array):void { var a:Array = Array(v); }",
        "Array(",
        0,
    ),
    (
        "ArrayReturn",
        "        public function m(x:Object):Array { return Array(x); }",
        "Array(",
        0,
    ),
    (
        "ArrayInLambda",
        "        public function m(x:Object):void { var f:Function = function():Array { return Array(x); }; }",
        "Array(",
        0,
    ),
    (
        "BodyForEachArray",
        "        public function m(x:Object):void { for each (var v:* in Array(x)) {} }",
        "Array(",
        0,
    ),
    (
        "ArrayExprStmt",
        "        public function m(x:Object):void { Array(x); }",
        "Array(",
        0,
    ),
    (
        "ArrayInIf",
        "        public function m(x:Object):void { if (Array(x).length > 0) {} }",
        "Array(",
        0,
    ),
    (
        "DefaultArgCast",
        "        public function m(x:Object, y:int = 1):void { var a:Array = Array(x); var b:int = y; }",
        "Array(",
        0,
    ),
    (
        "ArrayMember",
        "        public var o:Object;\n        public function m(x:Object):void { var a:Array = o.Array(x); }",
        "Array(",
        0,
    ),
    (
        "OwnMethodArrayCall",
        "        public function Array(x:Object):Object { return x; }\n        public function m(x:Object):void { var r:Object = this.Array(x); }",
        "Array(",
        1,
    ),
    (
        "LocalArrayFn",
        "        public function m():void {\n            var Array:Function = function(x:Object):void {};\n            Array(1);\n        }",
        "Array(",
        0,
    ),
    (
        "ParamArrayNamed",
        "        public function m(Array:Function):void { Array(1); }",
        "Array(",
        0,
    ),
    (
        "FieldArrayType",
        "        public var Array:Function;\n        public function m():void { this.Array(1); }",
        "Array(",
        0,
    ),
];

fn msg_for(needle: &str) -> &'static str {
    if needle == "Date(" {
        DATE_MSG
    } else {
        ARRAY_MSG
    }
}

#[test]
fn cast_call_warnings_cover_walked_surfaces() {
    let files: Vec<(String, String)> = SURFACE_CASES
        .iter()
        .map(|(name, body, ..)| (format!("src/p/{name}.as"), cls(name, body)))
        .collect();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(rel, text)| (rel.as_str(), text.as_str()))
        .collect();
    let dir = tree("castwarn-surfaces", &refs);
    for (idx, (name, body, needle, nth)) in SURFACE_CASES.iter().enumerate() {
        let file = format!("src/p/{name}.as");
        let (code, _stdout, stderr) = run_one(&dir, &file, &format!("o{idx}"));
        assert_eq!(code, ExitCode::SUCCESS, "{name}: {stderr}");
        let src = cls(name, body);
        assert_warning(&stderr, &src, needle, *nth, msg_for(needle), 1);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cast_call_warnings_nested_shapes() {
    let nested = cls(
        "NestedCast",
        "        public function m(x:Object):void { var a:Array = Array(Date(x)); }",
    );
    let double = cls(
        "DoubleCast",
        "        public function m(x:Object):void { var a:Array = Array(Array(x)); }",
    );
    let dir = tree(
        "castwarn-nested",
        &[
            ("src/p/NestedCast.as", &nested),
            ("src/p/DoubleCast.as", &double),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/NestedCast.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_warning(&stderr, &nested, "Array(", 0, ARRAY_MSG, 1);
    assert_warning(&stderr, &nested, "Date(", 0, DATE_MSG, 1);
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DoubleCast.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_warning(&stderr, &double, "Array(", 0, ARRAY_MSG, 2);
    assert_warning(&stderr, &double, "Array(", 1, ARRAY_MSG, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cast_call_warning_controls_are_clean() {
    let clean: &[(&str, &str)] = &[
        (
            "ArrayNew",
            "        public function m(x:Object):void { var a:Array = new Array(x); }",
        ),
        (
            "DateNew",
            "        public function m(x:Object):void { var d:Date = new Date(x); }",
        ),
        (
            "BodyAsCast",
            "        public function m(x:Object):void { var s:String = x as String; }",
        ),
        (
            "CastParenCallee",
            "        public function m(x:Object):void { var a:Array = (Array)(x); }",
        ),
        (
            "CastComputedCallee",
            "        public var o:Object;\n        public function m(x:Object):void { var a:Object = o[\"Array\"](x); }",
        ),
        (
            "BodyXmlCast",
            "        public function m(x:Object):void { var v:XML = XML(x); }",
        ),
        (
            "BodyNumberCall",
            "        public function m():void { var n:Number = Number(\"x\"); }",
        ),
        (
            "BoolNewNoArgs",
            "        public function m():void { var b:Boolean = new Boolean(); }",
        ),
        (
            "XmlNewDisabled",
            "        public function m():XML { return new XML(\"<a/>\"); }",
        ),
        (
            "ArrayAsCastField",
            "        public var o:Object;\n        public var f:Array = o as Array;",
        ),
        (
            "TraceOmitted",
            "        public function m(x:Object):void { trace(Array(x)); }",
        ),
    ];
    let files: Vec<(String, String)> = clean
        .iter()
        .map(|(name, body)| (format!("src/p/{name}.as"), cls(name, body)))
        .collect();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(rel, text)| (rel.as_str(), text.as_str()))
        .collect();
    let dir = tree("castwarn-controls", &refs);
    for (idx, (name, _body)) in clean.iter().enumerate() {
        let file = format!("src/p/{name}.as");
        let (code, _stdout, stderr) = run_one(&dir, &file, &format!("o{idx}"));
        assert_eq!(code, ExitCode::SUCCESS, "{name}: {stderr}");
        assert!(!stderr.contains("Warning:"), "{name}: {stderr}");
        assert!(!stderr.contains("Error:"), "{name}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cast_warnings_disabled_and_error_suppressed() {
    let cast = cls(
        "CastBody",
        "        public function m(x:Object):void { var a:Array = Array(x); }",
    );
    let broken = cls(
        "CastWithErr",
        "        public var f:Array = Array(1);\n        public var g:int = \"x\";",
    );
    let dir = tree(
        "castwarn-flags",
        &[
            ("src/p/CastBody.as", &cast),
            ("src/p/CastWithErr.as", &broken),
        ],
    );
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/p/CastBody.as").to_str().unwrap(),
        "-warnings=false",
        "-output",
        dir.join("o1").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/CastWithErr.as", "o2");
    assert_ne!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("Error:"), "stderr: {stderr}");
    assert!(!stderr.contains(ARRAY_MSG), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cast_warnings_package_function_and_mxml() {
    let pkg = "package p\n{\n    /** Doc. */\n    public function pkgCast(x:Object):void { var a:Array = Array(x); }\n}\n";
    let mxml_fn = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n            public function m(x:Object):void { var a:Array = Array(x); }\n        ]]>\n    </fx:Script>\n</s:Application>\n";
    let mxml_field = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n            public var o:Object;\n            public var f:Array = Array(o);\n        ]]>\n    </fx:Script>\n</s:Application>\n";
    let dir = tree(
        "castwarn-pkgs",
        &[
            ("src/p/PkgCast.as", pkg),
            ("src/p/ScriptFn.mxml", mxml_fn),
            ("src/p/ScriptField.mxml", mxml_field),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/PkgCast.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_warning(&stderr, pkg, "Array(", 0, ARRAY_MSG, 1);
    for (file, tag, line) in [
        ("src/p/ScriptFn.mxml", "o2", 5usize),
        ("src/p/ScriptField.mxml", "o3", 6usize),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file}: {stderr}");
        assert_eq!(
            stderr.matches(&format!("Warning: {ARRAY_MSG}")).count(),
            1,
            "{file}: {stderr}"
        );
        assert!(
            stderr.contains(&format!("({line}): Warning: {ARRAY_MSG}")),
            "{file}: {stderr}"
        );
        assert!(!stderr.contains("col:"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
