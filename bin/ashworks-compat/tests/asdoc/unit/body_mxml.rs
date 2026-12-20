//! MXML `<fx:Script>` compile-surface checks: script signatures,
//! fields, bodies and casts report in the reference line-only
//! shape (`{path}({line}): Error: …`, no column/caret), probed
//! against the binary SDK.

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

fn mxml(script: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n{script}        ]]>\n    </fx:Script>\n    <s:Group id=\"grp\"/>\n</s:Application>\n"
    )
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

#[test]
fn script_signature_and_body_errors_use_line_only_shape() {
    let sig =
        mxml("            public function handle(a:MissingParam):MissingResult { return null; }\n");
    let body = mxml(
        "            public function handle():void { var q:MissingType = new MissingType(); }\n",
    );
    let dir = tree(
        "mxml-script",
        &[("src/Sig.mxml", &sig), ("src/Body.mxml", &body)],
    );

    let sig_file = dir.join("src/Sig.mxml");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        sig_file.to_str().unwrap(),
        "-output",
        dir.join("o1").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{}(5):  Error: Type was not found or was not a compile-time constant: MissingParam.\n\n            public function handle(a:MissingParam):MissingResult {{ return null; }}\n\n\
             {0}(5):  Error: Type was not found or was not a compile-time constant: MissingResult.\n\n            public function handle(a:MissingParam):MissingResult {{ return null; }}\n\n",
            sig_file.display()
        )
    );

    let body_file = dir.join("src/Body.mxml");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        body_file.to_str().unwrap(),
        "-output",
        dir.join("o2").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Type was not found or was not a compile-time constant: MissingType."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Call to a possibly undefined method MissingType."),
        "stderr: {stderr}"
    );
    assert!(!dir.join("o1/toplevel.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn script_fields_casts_literals_and_syntax_errors() {
    let fields = mxml(
        "            public var field:MissingField;\n            private var priv:MissingPriv;\n",
    );
    let cast =
        mxml("            public function handle(o:Object):void { var q = o as MissingCast; }\n");
    let lit = mxml(
        "            public function handle():void { var g = function(a:MissingParam):void {}; }\n",
    );
    let syntax = mxml("            public function broken(:void {}\n");
    let dir = tree(
        "mxml-script2",
        &[
            ("src/Fields.mxml", &fields),
            ("src/Cast.mxml", &cast),
            ("src/Lit.mxml", &lit),
            ("src/Syntax.mxml", &syntax),
        ],
    );
    let run = |file: &str, tag: &str| {
        run_cli(&[
            "-doc-sources",
            dir.join(file).to_str().unwrap(),
            "-output",
            dir.join(tag).to_str().unwrap(),
            "-skip-xsl=true",
        ])
    };
    let (code, _stdout, stderr) = run("src/Fields.mxml", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("MissingField"), "stderr: {stderr}");
    assert!(stderr.contains("MissingPriv"), "stderr: {stderr}");

    let (code, _stdout, stderr) = run("src/Cast.mxml", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Access of undefined property MissingCast."),
        "stderr: {stderr}"
    );

    let (code, _stdout, stderr) = run("src/Lit.mxml", "o3");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("MissingParam"), "stderr: {stderr}");

    // Script syntax errors: every diagnostic, line-only shape.
    let (code, _stdout, stderr) = run("src/Syntax.mxml", "o4");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Syntax error: expecting identifier before colon."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Syntax error: expecting rightparen before leftbrace."),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn script_scope_binds_ids_and_script_members() {
    let ok = mxml(
        "            public function helper():void {}\n            public function handle():void { helper(); var q:String = grp.id; }\n",
    );
    let dir = tree("mxml-script3", &[("src/Ok.mxml", &ok)]);
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        dir.join("src/Ok.mxml").to_str().unwrap(),
        "-output",
        dir.join("out").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(dir.join("out/toplevel.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
