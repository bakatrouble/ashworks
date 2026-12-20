//! Definition-conflict errors: duplicate members/top-level
//! definitions, accessor mismatches, ctor-name misuse, and
//! interface var declarations (binary SDK 4.16.1 reference;
//! `FlowAnalyzer.java` definition binding, texts in
//! `ErrorConstants.java`). Emitted at the `Conflict` stage.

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

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

const CONFLICT_X: &str = "A conflict exists with definition x in namespace internal.";
const DUP_FN: &str = "Duplicate function definition.";

#[test]
fn member_duplicate_errors() {
    let dir = tree(
        "conflict-members",
        &[
            (
                "src/p/DupFields.as",
                &cls(
                    "DupFields",
                    "        public var x:int;\n        public var x:int;",
                ),
            ),
            (
                "src/p/DupMethods.as",
                &cls(
                    "DupMethods",
                    "        public function m():void {}\n        public function m(a:int):void {}",
                ),
            ),
            (
                "src/p/DupFieldMethod.as",
                &cls(
                    "DupFieldMethod",
                    "        public var x:int;\n        public function x():void {}",
                ),
            ),
            (
                "src/p/DupStatics.as",
                &cls(
                    "DupStatics",
                    "        public static var x:int;\n        public static var x:int;",
                ),
            ),
            (
                "src/p/MixedFrames.as",
                &cls(
                    "MixedFrames",
                    "        public static var x:int;\n        public var x:int;\n        public static function m():void {}\n        public function m():void {}",
                ),
            ),
        ],
    );
    let file = dir.join("src/p/DupFields.as");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DupFields.as", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    let caret = format!("{}^", " ".repeat(19));
    assert_eq!(
        stderr,
        format!(
            "{}(7): col: 20 Error: {CONFLICT_X}\n\n        public var x:int;\n{caret}\n\n",
            file.display()
        )
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DupMethods.as", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, DUP_FN), 1, "stderr: {stderr}");
    // Field then plain method: incompatible + duplicate, in order.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DupFieldMethod.as", "o3");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    let inc = stderr.find("Incompatible override.").unwrap();
    let dup = stderr.find(DUP_FN).unwrap();
    assert!(inc < dup, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DupStatics.as", "o4");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, CONFLICT_X), 1);
    // Static and instance frames are separate: same names clean.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/MixedFrames.as", "o5");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn accessor_kind_matrix() {
    let dir = tree(
        "conflict-accessors",
        &[
            (
                "src/p/MethodGetter.as",
                &cls(
                    "MethodGetter",
                    "        public function m():void {}\n        public function get m():int { return 1; }",
                ),
            ),
            (
                "src/p/GetterMethod.as",
                &cls(
                    "GetterMethod",
                    "        public function get m():int { return 1; }\n        public function m():void {}",
                ),
            ),
            (
                "src/p/MethodSetter.as",
                &cls(
                    "MethodSetter",
                    "        public function p():void {}\n        public function set p(v:int):void {}",
                ),
            ),
            (
                "src/p/SetterMethod.as",
                &cls(
                    "SetterMethod",
                    "        public function set p(v:int):void {}\n        public function p():void {}",
                ),
            ),
            (
                "src/p/GetterSetter.as",
                &cls(
                    "GetterSetter",
                    "        public function get g():int { return 1; }\n        public function set g(v:int):void {}",
                ),
            ),
            (
                "src/p/FieldGetter.as",
                &cls(
                    "FieldGetter",
                    "        public var g:int;\n        public function get g():int { return 1; }",
                ),
            ),
        ],
    );
    for (file, tag) in [
        ("src/p/MethodGetter.as", "o1"),
        ("src/p/GetterMethod.as", "o2"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(2), "{file} stderr: {stderr}");
        assert!(
            stderr.contains("Incompatible override."),
            "{file}: {stderr}"
        );
        assert_eq!(occurrences(&stderr, DUP_FN), 1, "{file}: {stderr}");
    }
    for (file, tag) in [
        ("src/p/MethodSetter.as", "o3"),
        ("src/p/SetterMethod.as", "o4"),
    ] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert_eq!(
            occurrences(&stderr, "Accessor types must match."),
            1,
            "{file}: {stderr}"
        );
        assert!(!stderr.contains(DUP_FN), "{file}: {stderr}");
    }
    let (code, _stdout, stderr) = run_one(&dir, "src/p/GetterSetter.as", "o5");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/FieldGetter.as", "o6");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert_eq!(occurrences(&stderr, DUP_FN), 1);
    assert!(
        !stderr.contains("Incompatible override."),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ctor_name_rules() {
    let dir = tree(
        "conflict-ctor",
        &[
            (
                "src/p/Named.as",
                &cls("Named", "        public var Named:int;"),
            ),
            (
                "src/p/NamedStatic.as",
                &cls("NamedStatic", "        public static var NamedStatic:int;"),
            ),
            (
                "src/p/NamedStaticFn.as",
                &cls(
                    "NamedStaticFn",
                    "        public static function NamedStaticFn():void {}",
                ),
            ),
            (
                "src/p/NamedGetter.as",
                &cls(
                    "NamedGetter",
                    "        public function get NamedGetter():int { return 1; }",
                ),
            ),
            (
                "src/p/TwoCtors.as",
                &cls(
                    "TwoCtors",
                    "        public function TwoCtors() {}\n        public function TwoCtors(a:int) {}",
                ),
            ),
        ],
    );
    for (file, tag) in [("src/p/Named.as", "o1"), ("src/p/NamedStaticFn.as", "o3")] {
        let (code, _stdout, stderr) = run_one(&dir, file, tag);
        assert_eq!(code, ExitCode::from(1), "{file} stderr: {stderr}");
        assert!(
            stderr.contains("Constructor functions must be instance methods."),
            "{file}: {stderr}"
        );
    }
    let (code, _stdout, stderr) = run_one(&dir, "src/p/NamedStatic.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/NamedGetter.as", "o4");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("A constructor cannot be a getter or setter method."));
    assert!(stderr.contains("A constructor cannot specify a return type."));
    let file = dir.join("src/p/TwoCtors.as");
    let (code, _stdout, stderr) = run_one(&dir, "src/p/TwoCtors.as", "o5");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.starts_with(&format!(
            "{}(7): col: 25: Error: Multiple constructor definitions found.",
            file.display()
        )),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn interface_and_top_level_errors() {
    let dir = tree(
        "conflict-top",
        &[
            (
                "src/p/Iface.as",
                "package p\n{\n    /** Doc. */\n    public interface Iface\n    {\n        var v:int;\n        const c:int = 1;\n        function im():void;\n        function im():void;\n    }\n}\n",
            ),
            (
                "src/p/DupTop.as",
                "package p\n{\n    var v:int;\n    var v:int;\n    function dupfn():void {}\n    function dupfn():void {}\n    /** Doc. */\n    public class DupTop {}\n    class DupTop {}\n}\n",
            ),
            (
                "src/p/ClassIface.as",
                "package p\n{\n    /** Doc. */\n    public class ClassIface {}\n    interface ClassIface {}\n}\n",
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Iface.as", "o1");
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert_eq!(
        occurrences(
            &stderr,
            "Variable declarations are not permitted in interfaces."
        ),
        2
    );
    assert_eq!(occurrences(&stderr, DUP_FN), 1);
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DupTop.as", "o2");
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert!(stderr.contains("A conflict exists with definition v in namespace internal."));
    assert_eq!(occurrences(&stderr, DUP_FN), 1);
    assert!(stderr.contains("Duplicate class definition: DupTop."));
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ClassIface.as", "o3");
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert!(stderr.contains("Duplicate interface definition: ClassIface."));
    assert_eq!(
        occurrences(
            &stderr,
            "internal error in FA::InterfaceDefinitionNode has no slot"
        ),
        2
    );
    let _ = std::fs::remove_dir_all(&dir);
}
