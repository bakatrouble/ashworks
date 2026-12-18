//! Body-stage compilation fidelity: variable declarations, casts,
//! `new`, static/root/dynamic member access, nested literals and
//! labels inside method bodies, probed against the reference
//! binary (see `docs/workflow/asdoc.md` §7). Shapes that the
//! reference does not check (member access on `super`, on
//! `Object`/`*` receivers, bare idents inside `with`) are pinned
//! as successes here.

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
fn body_declarations_casts_and_new_match_reference() {
    let dir = tree(
        "body-basic",
        &[
            (
                "src/p/VarDeclNew.as",
                &cls(
                    "VarDeclNew",
                    "        public function m():void { var x:MissingType = new MissingType(); }",
                ),
            ),
            (
                "src/p/CastAs.as",
                &cls(
                    "CastAs",
                    "        public function m(o:Object):void { var y = o as MissingCast; }",
                ),
            ),
            (
                "src/p/StaticAccess.as",
                &cls(
                    "StaticAccess",
                    "        public function m():void { var y = MissingType.someProp; }",
                ),
            ),
        ],
    );
    let file = dir.join("src/p/VarDeclNew.as");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/VarDeclNew.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        stderr,
        format!(
            "{}(6): col: 42 Error: Type was not found or was not a compile-time constant: MissingType.\n\n        public function m():void {{ var x:MissingType = new MissingType(); }}\n                                         ^\n\n\
             {0}(6): col: 60 Error: Call to a possibly undefined method MissingType.\n\n        public function m():void {{ var x:MissingType = new MissingType(); }}\n                                                           ^\n\n",
            file.display()
        )
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/CastAs.as", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Error: Access of undefined property MissingCast."),
        "stderr: {stderr}"
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/StaticAccess.as", "o3");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Error: Access of undefined property MissingType."),
        "stderr: {stderr}"
    );
    assert!(!dir.join("o1/toplevel.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn body_root_references_and_scope_rules() {
    let dir = tree(
        "body-roots",
        &[
            (
                "src/p/Roots.as",
                &cls(
                    "Roots",
                    "        public function m():void { nosuchFn(); var q = nosuchVar; }",
                ),
            ),
            (
                "src/p/Scoped.as",
                &cls(
                    "Scoped",
                    "        public function helper():void {}\n        public function m(cb:Function):void { helper(); cb(); trace(\"x\"); var f = function():void {}; f(); }",
                ),
            ),
            (
                "src/p/CatchScope.as",
                &cls(
                    "CatchScope",
                    "        public function m():void { try {} catch (e:MissingError) {} var q = e; }",
                ),
            ),
            (
                "src/p/Locals.as",
                &cls(
                    "Locals",
                    "        public function m():void { var Missing = null; var y = new Missing(); }",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Roots.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Call to a possibly undefined method nosuchFn."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Access of undefined property nosuchVar."),
        "stderr: {stderr}"
    );

    // Own methods, params, locals and builtins bind.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Scoped.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");

    // Catch type is a body type reference; the catch variable is
    // not bound outside the catch block.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/CatchScope.as", "o3");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Type was not found or was not a compile-time constant: MissingError."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Access of undefined property e."),
        "stderr: {stderr}"
    );

    // A local declaration shadows the type name for `new`.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Locals.as", "o4");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn body_stage_ordering_and_literal_signatures() {
    let dir = tree(
        "body-order",
        &[
            (
                "src/p/RevOrder.as",
                &cls(
                    "RevOrder",
                    "        public function m():void { var b:MissingBody; }\n        public var f:MissingField;",
                ),
            ),
            (
                "src/p/SigSuppress.as",
                &cls(
                    "SigSuppress",
                    "        public function m(a:MissingParam):void {}\n        public function n():void { var b:MissingBody; }",
                ),
            ),
            (
                "src/p/Nested.as",
                &cls(
                    "Nested",
                    "        public function m():void { var g = function(a:MissingParam):MissingResult { var z = new MissingNew(); return null; }; }",
                ),
            ),
            (
                "src/p/NestedBody.as",
                &cls(
                    "NestedBody",
                    "        public function m():void { var g = function():void { var z = new MissingNew(); }; }",
                ),
            ),
        ],
    );
    // Field errors report before body errors (source-reversed here)
    // and do not suppress them.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/RevOrder.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    let field_at = stderr.find("MissingField").unwrap();
    let body_at = stderr.find("MissingBody").unwrap();
    assert!(field_at < body_at, "stderr: {stderr}");

    // A named-signature error suppresses body errors in the unit.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/SigSuppress.as", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("MissingBody"), "stderr: {stderr}");

    // Literal signature: param once, result twice; the literal's
    // own body errors are suppressed.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Nested.as", "o3");
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert_eq!(
        stderr
            .matches("Error: Type was not found or was not a compile-time constant: MissingParam.")
            .count(),
        1,
        "stderr: {stderr}"
    );
    assert_eq!(
        stderr
            .matches("Error: Type was not found or was not a compile-time constant: MissingResult.")
            .count(),
        2,
        "stderr: {stderr}"
    );
    assert!(
        !stderr.contains("undefined method MissingNew"),
        "stderr: {stderr}"
    );

    // With a clean literal signature the nested body is checked.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/NestedBody.as", "o4");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Call to a possibly undefined method MissingNew."),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn member_checks_against_static_types() {
    let known = "package p\n{\n    /** Known. */\n    public class Known\n    {\n        public var knownMember:int;\n        public var child:Known2;\n        public static const K:int = 1;\n        public function knownMethod():void {}\n    }\n}\n";
    let known2 = "package p\n{\n    /** Known2. */\n    public class Known2 { public var knownMember:int; }\n}\n";
    let dir = tree(
        "body-members",
        &[
            ("src/p/Known.as", known),
            ("src/p/Known2.as", known2),
            (
                "src/p/Uses.as",
                &cls(
                    "Uses",
                    "        public function m(k:Known):void { var a = this.nosuchProp; var b = k.nosuch; k.nosuchFn(); var c = Known.nosuchConst; var d = k.child.nosuch; var e = k.knownMember; var f = Known.K; }",
                ),
            ),
            (
                "src/p/DynamicUses.as",
                "package p\n{\n    /** Doc. */\n    dynamic public class DynamicUses\n    {\n        public function m():void { var y = this.nosuchProp; }\n    }\n}\n",
            ),
        ],
    );
    let uses = dir.join("src/p/Uses.as");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        format!(
            "{},{}",
            uses.display(),
            dir.join("src/p/Known.as").display()
        )
        .as_str(),
        "-source-path",
        dir.join("src").to_str().unwrap(),
        "-output",
        dir.join("o1").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    // Known2 is pulled through the closure (Known.child field).
    assert_eq!(code, ExitCode::from(5), "stderr: {stderr}");
    assert!(
        stderr.contains("Access of possibly undefined property nosuch through a reference with static type p:Known2."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Access of possibly undefined property nosuchProp through a reference with static type p:Uses."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Access of possibly undefined property nosuch through a reference with static type p:Known."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Call to a possibly undefined method nosuchFn through a reference with static type p:Known."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("Access of possibly undefined property nosuchConst through a reference with static type Class."),
        "stderr: {stderr}"
    );

    // Dynamic classes skip member checks on `this`.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DynamicUses.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
