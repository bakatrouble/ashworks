//! Bare-reference ancestry resolution: unqualified
//! calls/identifiers bind through parsed, builtin and loaded
//! SWC ABC ancestry (probed against the binary SDK 4.16.1;
//! see `docs/workflow/asdoc.md` §7). Typed SWC receivers stay
//! unchecked (see `body.rs`).

use std::process::ExitCode;

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = flex_sdk_cli::asdoc::run(&owned, &mut stdout, &mut stderr);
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

fn run_with(
    dir: &std::path::Path,
    file: &str,
    tag: &str,
    extra: &[String],
) -> (ExitCode, String, String) {
    let mut args = vec![
        "-doc-sources".to_string(),
        dir.join(file).to_str().unwrap().to_string(),
    ];
    args.extend(extra.iter().cloned());
    args.push("-output".to_string());
    args.push(dir.join(tag).to_str().unwrap().to_string());
    args.push("-skip-xsl=true".to_string());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_cli(&refs)
}

#[test]
fn parsed_and_own_param_default_rules() {
    let parsed_base = "package p\n{\n    /** ParsedBase. */\n    public class ParsedBase\n    {\n        public var count:int;\n        public function hello():String { return \"x\"; }\n        public static function statFn():void {}\n    }\n}\n";
    let sub = |name: &str, body: &str| {
        format!(
            "package p\n{{\n    /** Doc. */\n    public class {name} extends ParsedBase\n    {{\n{body}\n    }}\n}}\n"
        )
    };
    let dir = tree(
        "anc-parsed-param",
        &[
            ("src/p/ParsedBase.as", parsed_base),
            (
                "src/p/SubParsedParam.as",
                &sub(
                    "SubParsedParam",
                    "        public function m(a = hello()):void {}",
                ),
            ),
            (
                "src/p/SubParsedParamStatic.as",
                &sub(
                    "SubParsedParamStatic",
                    "        public function m(a = statFn()):void {}",
                ),
            ),
            (
                "src/p/PDOwnVoid.as",
                &cls(
                    "PDOwnVoid",
                    "        public function vf():void {}\n        public function m(a = vf()):void {}",
                ),
            ),
            (
                "src/p/PDOwnString.as",
                &cls(
                    "PDOwnString",
                    "        public function sf():String { return \"x\"; }\n        public function m(a = sf()):void {}",
                ),
            ),
            (
                "src/p/PDOwnField.as",
                &cls(
                    "PDOwnField",
                    "        public var f:String;\n        public function m(a = f):void {}",
                ),
            ),
        ],
    );
    let sp = vec![
        "-source-path".to_string(),
        dir.join("src").to_str().unwrap().to_string(),
    ];
    let check = |file: &str, tag: &str, expect: u8| {
        let (code, _stdout, stderr) = run_with(&dir, file, tag, &sp);
        assert_eq!(code, ExitCode::from(expect), "{file} stderr: {stderr}");
        stderr
    };
    let stderr = check("src/p/SubParsedParam.as", "o1", 1);
    assert!(stderr.contains("Parameter initializer unknown"));
    check("src/p/SubParsedParamStatic.as", "o2", 0);
    check("src/p/PDOwnVoid.as", "o3", 0);
    let stderr = check("src/p/PDOwnString.as", "o4", 1);
    assert!(stderr.contains("Parameter initializer unknown"));
    let stderr = check("src/p/PDOwnField.as", "o5", 1);
    assert!(stderr.contains("Parameter initializer unknown"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn builtin_error_base_and_dynamic_class_bare_refs() {
    let dir = tree(
        "anc-error-dynamic",
        &[
            (
                "src/p/SubErrorBase.as",
                "package p\n{\n    /** Doc. */\n    public class SubErrorBase extends Error\n    {\n        public function m():void { var s = getStackTrace(); var q = message; }\n    }\n}\n",
            ),
            (
                "src/p/SubErrorBogus.as",
                "package p\n{\n    /** Doc. */\n    public class SubErrorBogus extends Error\n    {\n        public function m():void { nosuchFn(); }\n    }\n}\n",
            ),
            (
                "src/p/DynamicBody.as",
                "package p\n{\n    /** Doc. */\n    dynamic public class DynamicBody\n    {\n        public function m():void { nosuchFn(); var q = nosuchVar; }\n    }\n}\n",
            ),
        ],
    );
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubErrorBase.as", "o1", &[]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubErrorBogus.as", "o2", &[]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("possibly undefined method nosuchFn"));
    // Dynamic classes still report bare undefined names.
    let (code, _stdout, stderr) = run_with(&dir, "src/p/DynamicBody.as", "o3", &[]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mxml_script_ancestry_via_framework_swcs() {
    let flex_home = std::env::var("FLEX_HOME")
        .unwrap_or_else(|_| "/home/user/Applications/apache-flex-sdk-4.16.1-bin".to_string());
    let libs = std::path::PathBuf::from(&flex_home).join("frameworks/libs");
    let swcs = [
        libs.join("framework.swc"),
        libs.join("spark.swc"),
        libs.join("player/27.0/playerglobal.swc"),
    ];
    if !swcs.iter().all(|p| p.is_file()) {
        eprintln!("SKIP mxml_script_ancestry_via_framework_swcs: SDK SWCs missing");
        return;
    }
    let lib_path = swcs
        .iter()
        .map(|p| p.to_str().unwrap().to_string())
        .collect::<Vec<_>>()
        .join(",");
    let lib = vec![format!("-compiler.library-path={lib_path}")];
    let mxml = |script: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n{script}        ]]>\n    </fx:Script>\n</s:Application>\n"
        )
    };
    let dir = tree(
        "anc-mxml",
        &[
            (
                "src/Inherit.mxml",
                &mxml("            public function handle():void { addChild(null); }\n"),
            ),
            (
                "src/Bogus.mxml",
                &mxml("            public function handle():void { nosuchFn(); }\n"),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_with(&dir, "src/Inherit.mxml", "o1", &lib);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_with(&dir, "src/Bogus.mxml", "o2", &lib);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("(5):  Error: Call to a possibly undefined method nosuchFn."));
    assert!(!stderr.contains("col:"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
