//! Inherited definition-conflict errors: member declarations
//! checked against parsed-document bases and loaded SWC
//! tables, dangling `override` against unresolved bases,
//! framework (`mx.core.UIComponent`) collisions, and the
//! catch-name `const` reuse error (binary SDK 4.16.1
//! reference; see `inheritconflict` module docs).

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

const PARSED_BASE: &str = "package p
{
    /** Base. */
    public class ParsedBase
    {
        public var v:int;
        public function m():void {}
        public const c:int = 1;
    }
}
";

fn run_files(
    dir: &std::path::Path,
    files: &[&str],
    tag: &str,
    extra: &[String],
) -> (ExitCode, String, String) {
    let mut args: Vec<String> = Vec::new();
    for file in files {
        args.push("-doc-sources".to_string());
        args.push(dir.join(file).to_str().unwrap().to_string());
    }
    args.push("-output".to_string());
    args.push(dir.join(tag).to_str().unwrap().to_string());
    args.push("-skip-xsl=true".to_string());
    args.extend(extra.iter().cloned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_cli(&refs)
}

#[test]
fn parsed_base_inherited_conflicts() {
    let dir = tree(
        "conflict3-parsed",
        &[
            ("src/p/ParsedBase.as", PARSED_BASE),
            (
                "src/p/VarVsMethod.as",
                &cls(
                    "VarVsMethod",
                    "        public var m:int;",
                    " extends ParsedBase",
                ),
            ),
            (
                "src/p/VarVsConst.as",
                &cls(
                    "VarVsConst",
                    "        public var c:int;",
                    " extends ParsedBase",
                ),
            ),
            (
                "src/p/MethodVsVar.as",
                &cls(
                    "MethodVsVar",
                    "        public function v():void {}",
                    " extends ParsedBase",
                ),
            ),
            (
                "src/p/OverrideNoKw.as",
                &cls(
                    "OverrideNoKw",
                    "        public function m():void {}",
                    " extends ParsedBase",
                ),
            ),
            (
                "src/p/OverrideKw.as",
                &cls(
                    "OverrideKw",
                    "        public override function m():void {}",
                    " extends ParsedBase",
                ),
            ),
            (
                "src/p/Clean.as",
                &cls(
                    "Clean",
                    "        public var fresh:int;",
                    " extends ParsedBase",
                ),
            ),
        ],
    );
    let base = "src/p/ParsedBase.as";
    for (file, tag, want_code, needle) in [
        (
            "src/p/VarVsMethod.as",
            "o1",
            1u8,
            "A conflict exists with inherited definition p:ParsedBase.m in namespace public.",
        ),
        (
            "src/p/VarVsConst.as",
            "o2",
            1,
            "A conflict exists with inherited definition p:ParsedBase.c in namespace public.",
        ),
    ] {
        let (code, _stdout, stderr) = run_files(&dir, &[base, file], tag, &[]);
        assert_eq!(code, ExitCode::from(want_code), "{file} stderr: {stderr}");
        assert!(stderr.contains(needle), "{file}: {stderr}");
    }
    let (code, _stdout, stderr) = run_files(&dir, &[base, "src/p/MethodVsVar.as"], "o3", &[]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("Incompatible override."), "{stderr}");
    assert!(
        stderr.contains("Overriding a function that is not marked for override."),
        "{stderr}"
    );
    let (code, _stdout, stderr) = run_files(&dir, &[base, "src/p/OverrideNoKw.as"], "o4", &[]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Overriding a function that is not marked for override."),
        "{stderr}"
    );
    for (file, tag) in [("src/p/OverrideKw.as", "o5"), ("src/p/Clean.as", "o6")] {
        let (code, _stdout, stderr) = run_files(&dir, &[base, file], tag, &[]);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert!(!stderr.contains("Error:"), "{file}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unresolved_base_dangling_override_still_errors() {
    let dir = tree(
        "conflict3-open",
        &[
            (
                "src/p/Dangling.as",
                &cls(
                    "Dangling",
                    "        public override function nosuch():void {}",
                    " extends MissingBase",
                ),
            ),
            (
                "src/p/Silent.as",
                &cls(
                    "Silent",
                    "        public var x:int;",
                    " extends MissingBase",
                ),
            ),
        ],
    );
    // Header error + dangling-override error: the override
    // marker is checked even when the base chain is open.
    let (code, _stdout, stderr) = run_files(&dir, &["src/p/Dangling.as"], "o1", &[]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Method marked override must override another method."),
        "{stderr}"
    );
    // A plain declaration against an unresolved base stays
    // silent beyond the header error.
    let (code, _stdout, stderr) = run_files(&dir, &["src/p/Silent.as"], "o2", &[]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("inherited definition"), "{stderr}");
    assert!(!stderr.contains("must override"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn framework_inherited_conflicts() {
    let flex_home = std::env::var("FLEX_HOME")
        .unwrap_or_else(|_| "/home/user/Applications/apache-flex-sdk-4.16.1-bin".to_string());
    let libs = std::path::PathBuf::from(&flex_home).join("frameworks/libs");
    let swcs = [
        libs.join("framework.swc"),
        libs.join("spark.swc"),
        libs.join("player/27.0/playerglobal.swc"),
    ];
    if !swcs.iter().all(|p| p.is_file()) {
        eprintln!("SKIP framework_inherited_conflicts: SDK SWCs missing");
        return;
    }
    let lib_path = swcs
        .iter()
        .map(|p| p.to_str().unwrap().to_string())
        .collect::<Vec<_>>()
        .join(",");
    let extra = vec![format!("-library-path={lib_path}")];
    let mxml = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n            public var x:Number;\n        ]]>\n    </fx:Script>\n</s:Application>\n";
    let sub_var_x = cls(
        "SubVarX",
        "        public var x:Number;",
        " extends UIComponent",
    )
    .replace(
        "package p\n{\n",
        "package p\n{\n    import mx.core.UIComponent;\n",
    );
    let dir = tree(
        "conflict3-framework",
        &[
            ("src/p/SubVarX.as", sub_var_x.as_str()),
            ("src/ScriptVarX.mxml", mxml),
        ],
    );
    let needle = "A conflict exists with inherited definition mx.core:UIComponent.x in namespace \
                  public mx.core:IFlexDisplayObject mx.core:IVisualElement public.";
    let (code, _stdout, stderr) = run_files(&dir, &["src/p/SubVarX.as"], "o1", &extra);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains(needle), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_files(&dir, &["src/ScriptVarX.mxml"], "o2", &extra);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains(needle), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn catch_const_reuse_errors() {
    let dir = tree(
        "conflict3-catch",
        &[
            (
                "src/p/CatchConstInit.as",
                &cls(
                    "CatchConstInit",
                    "        public function m():void { try {} catch(e:Error) { const e:int = 1; } }",
                    "",
                ),
            ),
            (
                "src/p/CatchConstNoInit.as",
                &cls(
                    "CatchConstNoInit",
                    "        public function m():void { try {} catch(e) { const e:int; } }",
                    "",
                ),
            ),
            (
                "src/p/CatchConstSig.as",
                &cls(
                    "CatchConstSig",
                    "        public function m(a:MissingType):void { try {} catch(e:Error) { const e:int = 1; } }",
                    "",
                ),
            ),
            (
                "src/p/CatchVarInit.as",
                &cls(
                    "CatchVarInit",
                    "        public function m():void { try {} catch(e:Error) { var e:int = 1; } }",
                    "",
                ),
            ),
        ],
    );
    let illegal = "Illegal assignment to a variable specified as constant.";
    let (code, _stdout, stderr) = run_files(&dir, &["src/p/CatchConstInit.as"], "o1", &[]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(stderr.matches(illegal).count(), 1, "stderr: {stderr}");
    // Without an initializer the catch-const reuse is clean
    // (and no const-not-initialized warning fires for it).
    let (code, _stdout, stderr) = run_files(&dir, &["src/p/CatchConstNoInit.as"], "o2", &[]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(!stderr.contains(illegal), "stderr: {stderr}");
    assert!(!stderr.contains("not initialized"), "stderr: {stderr}");
    // A signature barrier suppresses the body-stage error.
    let (code, _stdout, stderr) = run_files(&dir, &["src/p/CatchConstSig.as"], "o3", &[]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("MissingType"), "stderr: {stderr}");
    assert!(!stderr.contains(illegal), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_files(&dir, &["src/p/CatchVarInit.as"], "o4", &[]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
