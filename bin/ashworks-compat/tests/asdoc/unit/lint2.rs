//! Remaining probed ASC lint categories: `ConstNotInitialized`,
//! `DuplicateVariableDef` / `DuplicateArgumentNames`,
//! `AssignmentWithinConditional`, and `NegativeUintLiteral`
//! (binary SDK 4.16.1 reference; see `lint` module docs for
//! Java citations). Warnings never affect exit code and obey
//! the same per-unit/barrier suppression as the first slice.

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

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

const DUP_MSG: &str = "Duplicate variable definition.";

#[test]
fn const_not_initialized_warnings() {
    let dir = tree(
        "lint2-const",
        &[
            (
                "src/p/Field.as",
                &cls("Field", "        public const c:int;"),
            ),
            (
                "src/p/Local.as",
                &cls(
                    "Local",
                    "        public function m():void { const c:int; const d:int = 1; }",
                ),
            ),
            (
                "src/p/Multi.as",
                &cls(
                    "Multi",
                    "        public static const s:int;\n        public const a:int, b:int = 1, c:int;",
                ),
            ),
            (
                "src/p/Untyped.as",
                &cls("Untyped", "        public const c;"),
            ),
            (
                "src/p/Clean.as",
                &cls(
                    "Clean",
                    "        public const c:int = 1;\n        public var v:int;",
                ),
            ),
        ],
    );
    // Exact block shape: warned at the binding name.
    let file = dir.join("src/p/Field.as");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Field.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let caret = format!("{}^", " ".repeat(21));
    assert_eq!(
        stderr,
        format!(
            "{}(6): col: 22 Warning: The constant was not initialized.\n\n        public const c:int;\n{caret}\n\n",
            file.display()
        )
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Local.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, "The constant was not initialized."), 1);
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Multi.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, "The constant was not initialized."), 3);
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Untyped.as", "o4");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.contains("variable 'c' has no type declaration."));
    assert!(stderr.contains("The constant was not initialized."));
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Clean.as", "o5");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_variable_warnings() {
    let dir = tree(
        "lint2-dupvar",
        &[
            (
                "src/p/Same.as",
                &cls(
                    "Same",
                    "        public function m():void { var x:int; var x:int; var x:int; }",
                ),
            ),
            (
                "src/p/Scopes.as",
                &cls(
                    "Scopes",
                    "        public function m():void { var x:int; { var x:int; } }",
                ),
            ),
            (
                "src/p/ForAfter.as",
                &cls(
                    "ForAfter",
                    "        public function m():void { for (var i:int = 0; i < 1; i++) {} var i:int; }",
                ),
            ),
            (
                "src/p/ForInTwice.as",
                &cls(
                    "ForInTwice",
                    "        public function m(o:Object):void { for (var k in o) {} for (var k in o) {} }",
                ),
            ),
            (
                "src/p/ParamLocal.as",
                &cls(
                    "ParamLocal",
                    "        public function m(x:int):void { var x:int; }",
                ),
            ),
            (
                "src/p/CatchLocal.as",
                &cls(
                    "CatchLocal",
                    "        public function m():void { try {} catch(e) { var e:int; } }",
                ),
            ),
            (
                "src/p/NestedLit.as",
                &cls(
                    "NestedLit",
                    "        public function m():void { var x:int; var f:Function = function():void { var x:int; var x:int; }; }",
                ),
            ),
            (
                "src/p/Conflicts.as",
                &cls(
                    "Conflicts",
                    "        public function c():void { var z:int; const z:int = 1; }",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Same.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, DUP_MSG), 2);
    for (file, tag) in [
        ("src/p/Scopes.as", "o2"),
        ("src/p/ForAfter.as", "o3"),
        ("src/p/ForInTwice.as", "o4"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::SUCCESS, "{file} stderr: {stderr}");
        assert_eq!(occurrences(&stderr, DUP_MSG), 1, "{file} stderr: {stderr}");
    }
    // Parameters and catch parameters do not seed the
    // declared set (probed): no duplicate warning there.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ParamLocal.as", "o5");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(!stderr.contains(DUP_MSG), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/CatchLocal.as", "o6");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(!stderr.contains(DUP_MSG), "stderr: {stderr}");
    // The nested literal has its own scope: the outer/inner
    // same-name pair is clean, the inner repeat warns once.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/NestedLit.as", "o7");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, DUP_MSG), 1);
    // A var-then-const repeat of the same type warns (lint).
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Conflicts.as", "o8");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, DUP_MSG), 1, "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_variable_conflicts_error() {
    // Conflicting redeclarations (concrete type mismatch or
    // const-first) are definition-conflict errors (see the
    // conflict test slice): no duplicate warning, exit = 2.
    let dir = tree(
        "lint2-duperr",
        &[(
            "src/p/ErrConflicts.as",
            &cls(
                "ErrConflicts",
                "        public function a():void { var x:int; var x:String; }\n        public function b():void { const y:int = 1; var y:int; }",
            ),
        )],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ErrConflicts.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        occurrences(&stderr, "A conflict exists with definition"),
        2,
        "stderr: {stderr}"
    );
    assert!(!stderr.contains(DUP_MSG), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_argument_warnings() {
    let dir = tree(
        "lint2-duparg",
        &[
            (
                "src/p/Typed.as",
                &cls("Typed", "        public function m(a:int, a:int):void {}"),
            ),
            (
                "src/p/Triple.as",
                &cls(
                    "Triple",
                    "        public function m(a:int, a:int, a:int):void {}",
                ),
            ),
            (
                "src/p/Untyped.as",
                &cls("Untyped", "        public function m(a, a):void {}"),
            ),
            (
                "src/p/Rest.as",
                &cls("Rest", "        public function m(a:int, ...a):void {}"),
            ),
            (
                "src/p/Iface.as",
                "package p\n{\n    /** Doc. */\n    public interface Iface\n    {\n        function im(a:int, a:int):void;\n    }\n}\n",
            ),
        ],
    );
    let dup_text = "More than one argument named 'a' specified.";
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Typed.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, dup_text), 1);
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Triple.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, dup_text), 2);
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Untyped.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, dup_text), 1);
    assert_eq!(
        occurrences(&stderr, "parameter 'a' has no type declaration."),
        2
    );
    // Rest-name collisions are ambiguous-reference errors at
    // both parameters (no uses) — exit 2, no duplicate-arg
    // warning (see the conflict test slice).
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Rest.as", "o4");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, "Ambiguous reference to a."), 2);
    assert!(!stderr.contains(dup_text), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Iface.as", "o5");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, dup_text), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn assignment_within_conditional_warnings() {
    let dir = tree(
        "lint2-assigncond",
        &[
            (
                "src/p/If.as",
                &cls(
                    "If",
                    "        public function m():void { var x:int = 0; if (x = 1) {} }",
                ),
            ),
            (
                "src/p/Forms.as",
                &cls(
                    "Forms",
                    "        public var f:int;\n        public function m():void { var x:int = 0; if (x += 1) {} else if (x = 2) {} if (this.f = 1) {} }",
                ),
            ),
            (
                "src/p/Clean.as",
                &cls(
                    "Clean",
                    "        public function m():void { var x:int = 0; if ((x = 1)) {} while (x = 1) {} if (x == 1) {} }",
                ),
            ),
        ],
    );
    let file = dir.join("src/p/If.as");
    let line = "        public function m():void { var x:int = 0; if (x = 1) {} }";
    let (code, _stdout, stderr) = run_one(&dir, "src/p/If.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let caret = format!("{}^", " ".repeat(54));
    assert_eq!(
        stderr,
        format!(
            "{}(6): col: 55 Warning: Assignment within conditional.  Did you mean == instead of =?\n\n{line}\n{caret}\n\n",
            file.display()
        )
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Forms.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert_eq!(
        occurrences(&stderr, "Assignment within conditional."),
        3,
        "stderr: {stderr}"
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Clean.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(
        !stderr.contains("Assignment within conditional."),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
