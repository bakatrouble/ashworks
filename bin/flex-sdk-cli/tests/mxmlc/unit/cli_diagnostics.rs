//! `mxmlc-cli` probe/diagnostic tests: package rule, custom-namespace
//! probe, base-class fold and ASC diagnostics — driven through the public
//! [`flex_sdk_cli::mxmlc::cli::run`] on temp snippets with the same assertions on the
//! same stderr text.

use std::path::{Path, PathBuf};

use super::cli_basic::run_to_string;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("mxmlc-cli-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Compile `file` (absolute) with the fixture config and no SDK flexlib.
fn compile(dir: &Path, file: &str, extra: &[&str]) -> (u8, String, String) {
    let target = dir.join(file).to_string_lossy().into_owned();
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push(target);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

#[test]
fn package_probe_reads_dotted_name() {
    let dir = scratch("pkg");
    // Packaged definition outside its package dir fails like the reference.
    std::fs::write(
        dir.join("Wrong.as"),
        "package com.example {\n public class Wrong {} }",
    )
    .expect("write Wrong.as");
    let (code, _, err) = compile(&dir, "Wrong.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("com.example"), "stderr was: {err}");
    assert!(err.contains("same package structure"), "stderr was: {err}");
    // Comments and strings do not confuse the probe: the error names the
    // real package, never the commented-out one.
    std::fs::write(
        dir.join("Commented.as"),
        "// package fake.nope\npackage real.one {\n public class Commented {} }",
    )
    .expect("write Commented.as");
    let (code, _, err) = compile(&dir, "Commented.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("real.one"), "stderr was: {err}");
    assert!(!err.contains("fake.nope"), "stderr was: {err}");
    // Top-level `package {` is not a package rule violation.
    std::fs::write(dir.join("Top.as"), "package {\n public class Top {} }").expect("write Top.as");
    let (_, _, err) = compile(&dir, "Top.as", &[]);
    assert!(!err.contains("same package structure"), "stderr was: {err}");
}

/// E1 precedence (Java `CompilerAPI.analyze` phase 1): semantic
/// duplicate-definition errors and census failures win over
/// `WrongPackageName`; package + stem mismatches are both logged
/// (exit = error count) when the census is exactly one definition.
#[test]
fn package_rule_defers_to_duplicate_and_census() {
    let dir = scratch("pkg-prec");
    // Duplicate definitions + wrong package dir: the positioned
    // duplicate conflict wins, no package-structure error.
    std::fs::write(
        dir.join("DupE1.as"),
        "package foo {\nvar dupE1:int;\nvar dupE1:int;\npublic class DupE1 { public function DupE1() {} }\n}",
    )
    .expect("write DupE1.as");
    let (code, _, err) = compile(&dir, "DupE1.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("A conflict exists with definition dupE1 in namespace internal."),
        "stderr was: {err}"
    );
    assert!(!err.contains("same package structure"), "stderr was: {err}");
    // Census (two visible definitions) + wrong package dir: census
    // wins, with package-qualified names.
    std::fs::write(
        dir.join("Census.as"),
        "package foo {\nvar other:int;\npublic class Census { public function Census() {} }\n}",
    )
    .expect("write Census.as");
    let (code, _, err) = compile(&dir, "Census.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains(
            "can not have more than one externally visible definition. foo:other;foo:Census"
        ),
        "stderr was: {err}"
    );
    assert!(!err.contains("same package structure"), "stderr was: {err}");
    // Zero visible definitions in a named package: census wins.
    std::fs::write(dir.join("Empty.as"), "package foo {\n}\n").expect("write Empty.as");
    let (code, _, err) = compile(&dir, "Empty.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("must have an externally visible definition."),
        "stderr was: {err}"
    );
    assert!(!err.contains("same package structure"), "stderr was: {err}");
    // Package + stem mismatches (census exactly one): both logged.
    std::fs::write(
        dir.join("Stem.as"),
        "package foo {\npublic class Other { public function Other() {} }\n}",
    )
    .expect("write Stem.as");
    let (code, _, err) = compile(&dir, "Stem.as", &[]);
    assert_eq!(code, 2, "stderr was: {err}");
    assert!(err.contains("same package structure"), "stderr was: {err}");
    assert!(
        err.contains(
            "A file found in a source-path 'Stem' must have the same name as the class definition inside the file 'Other'."
        ),
        "stderr was: {err}"
    );
}

#[test]
fn mxml_probe_flags_only_custom_namespaces() {
    let dir = scratch("mxml-probe");
    std::fs::write(
        dir.join("App.mxml"),
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:comps=\"comps:*\">\n  <s:Button/>\n  <comps:Widget/>\n</s:Application>",
    )
    .expect("write App.mxml");
    let (code, _, err) = compile(&dir, "App.mxml", &[]);
    // Exactly one error (exit == count) naming the custom component.
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("Widget"), "stderr was: {err}");
}

#[test]
fn base_class_error_extracts_reference_text() {
    let dir = scratch("base-class");
    std::fs::write(
        dir.join("G.mxml"),
        "<UnitTester xmlns:mx=\"http://www.adobe.com/2006/mxml\" xmlns=\"*\"/>",
    )
    .expect("write G.mxml");
    let (code, _, err) = compile(&dir, "G.mxml", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("Unable to locate specified base class 'UnitTester' for component class 'G'."),
        "stderr was: {err}"
    );
    // An unrelated component failure keeps its own shape (no base-class line).
    let dir = scratch("base-class-other");
    std::fs::write(
        dir.join("Tags.mxml"),
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:comps=\"comps:*\"><comps:Alpha/></s:Application>",
    )
    .expect("write Tags.mxml");
    let (_, _, err) = compile(&dir, "Tags.mxml", &[]);
    assert!(
        !err.contains("Unable to locate specified base class"),
        "stderr was: {err}"
    );
}

#[test]
fn asc_diagnostics_import_only_matches_old_shape() {
    let dir = scratch("asc-import");
    // Two dotted imports: one positioned error block per import, exit ==
    // error count.
    std::fs::write(
        dir.join("T.as"),
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    )
    .expect("write T.as");
    let target = dir.join("T.as").to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "T.as", &[]);
    assert_eq!(code, 2, "stderr was: {err}");
    assert_eq!(
        err,
        format!(
            "{target}(2): col: 9 Error: Definition a:B could not be found.\n\nimport a.B;\n        ^\n\n{target}(3): col: 9 Error: Definition c:D could not be found.\n\nimport c.D;\n        ^\n"
        )
    );
}

#[test]
fn asc_diagnostics_positioned_import_matches_blessed_tail() {
    let dir = scratch("asc-positioned");
    // Dotted import with a recorded span: blessed `listcollectionview-sort`
    // tail — colon-folded QName, separator-dot position, excerpt + caret.
    std::fs::write(
        dir.join("U.as"),
        "package {\n    import org.flexunit.assertThat;\n    public class U { public function U() { assertThat; } } }",
    )
    .expect("write U.as");
    let target = dir.join("U.as").to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "U.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert_eq!(
        err,
        format!(
            "{target}(2): col: 24 Error: Definition org.flexunit:assertThat could not be found.\n\n    import org.flexunit.assertThat;\n                       ^\n"
        )
    );
    let _ = target;
}

#[test]
fn asc_diagnostics_method_block_matches_blessed_shape() {
    let dir = scratch("asc-method");
    std::fs::write(
        dir.join("V.as"),
        "package {\n            assertEquals(\"x\", -1, i);\n            public class V {} }",
    )
    .expect("write V.as");
    let target = dir.join("V.as").to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "V.as", &[]);
    assert_eq!(code, 2, "stderr was: {err}");
    assert_eq!(
        err,
        format!(
            "{target}(2): col: 13 Error: Call to a possibly undefined method assertEquals.\n\n            assertEquals(\"x\", -1, i);\n            ^\n\n{target}(2): col: 35 Error: Access of undefined property i.\n\n            assertEquals(\"x\", -1, i);\n                                  ^\n"
        )
    );
}

#[test]
fn asc_diagnostics_generic_positioned_block() {
    let dir = scratch("asc-generic");
    // A non-method, non-import semantic error still renders the
    // reference multi-line block (header + excerpt + caret), exit 1.
    std::fs::write(
        dir.join("W.as"),
        "package { public class W { public function W() { var i:int = \"nope\"; } } }",
    )
    .expect("write W.as");
    let target = dir.join("W.as").to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "W.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert_eq!(
        err,
        format!(
            "{target}(1): col: 62 Error: Implicit coercion of a value of type String to an unrelated type int.\n\npackage {{ public class W {{ public function W() {{ var i:int = \"nope\"; }} }} }}\n                                                             ^\n"
        )
    );
}

#[test]
fn asc_diagnostics_sibling_file_excerpt() {
    let dir = scratch("asc-sibling");
    // The error lives in the pulled-in sibling: header names the sibling
    // file and the excerpt comes from it, not from the target.
    std::fs::write(
        dir.join("M.as"),
        "package { public class M { public function M() { H.go(); } } }",
    )
    .expect("write M.as");
    std::fs::write(
        dir.join("H.as"),
        "package { public class H { public static function go():void { return 1; } } }",
    )
    .expect("write H.as");
    let helper = dir.join("H.as").to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "M.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert_eq!(
        err,
        format!(
            "{helper}(1): col: 71 Error: Return value must be undefined.\n\npackage {{ public class H {{ public static function go():void {{ return 1; }} }} }}\n                                                                      ^\n"
        )
    );
}

#[test]
fn asc_diagnostics_methods_sort_before_imports() {
    let dir = scratch("asc-both");
    std::fs::write(
        dir.join("T.as"),
        "package {\nimport a.B;\npublic class T {\n    public function m():void { foo(); }\n}\n}\n",
    )
    .expect("write T.as");
    let target = dir.join("T.as").to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "T.as", &[]);
    assert_eq!(code, 2, "stderr was: {err}");
    let method_at = err.find("possibly undefined").expect("method");
    let import_at = err.find("could not be found").expect("import");
    assert!(method_at < import_at, "{err}");
    assert!(
        err.starts_with(&format!("{target}(4):")),
        "stderr was: {err}"
    );
}

#[test]
fn asc_diagnostics_ignores_unrelated_messages() {
    let dir = scratch("asc-unrelated");
    std::fs::write(dir.join("T.as"), "package { !!! }").expect("write T.as");
    let (code, _, err) = compile(&dir, "T.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        !err.contains("could not be found") && !err.contains("possibly undefined"),
        "stderr was: {err}"
    );
}

#[test]
fn mxml_probe_accepts_package_form_fxg_view() {
    // `<f:x0/>` under `fxg.views.*` resolves to `fxg/views/x0.fxg` beside the
    // target: no "Could not resolve" probe line, the view compiles.
    let dir = scratch("mxml-fxg-view");
    std::fs::create_dir_all(dir.join("fxg/views")).expect("create fxg dir");
    std::fs::write(
        dir.join("fxg/views/x0.fxg"),
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"/></Graphic>",
    )
    .expect("write x0.fxg");
    std::fs::write(
        dir.join("App.mxml"),
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:f=\"fxg.views.*\"><f:x0/></s:Application>",
    )
    .expect("write App.mxml");
    // The reference resolves package-form views through the source path, so
    // the test passes it the way the fabricated harness does.
    let source_path = format!("-source-path={}", dir.to_string_lossy());
    let (code, _, err) = compile(&dir, "App.mxml", &[source_path.as_str()]);
    assert!(!err.contains("Could not resolve"), "stderr was: {err}");
    assert!(!err.contains("could not be found"), "stderr was: {err}");
    assert_eq!(code, 0, "stderr was: {err}");
}

#[test]
fn application_root_character_data_is_rejected() {
    // `mu-pex-cdata` shape: character data directly under an
    // `Application` root is not assignable to the default property's
    // element type (`mx.core.IVisualElement`).
    let dir = scratch("root-text");
    std::fs::write(
        dir.join("App.mxml"),
        "<mx:Application xmlns:mx=\"library://ns.adobe.com/flex/mx\">hello</mx:Application>",
    )
    .expect("write App.mxml");
    let (code, _, err) = compile(&dir, "App.mxml", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains(
            "'' declaration must be contained within the <Declarations> tag, since it is not assignable to the default property's element type 'mx.core.IVisualElement'."
        ),
        "stderr was: {err}"
    );
    // Whitespace-only content under the root stays silent.
    let dir = scratch("root-text-ws");
    std::fs::write(
        dir.join("App.mxml"),
        "<mx:Application xmlns:mx=\"library://ns.adobe.com/flex/mx\">\n  <mx:Label text=\"x\"/>\n</mx:Application>",
    )
    .expect("write App.mxml");
    let (_, _, err) = compile(&dir, "App.mxml", &[]);
    assert!(
        !err.contains("must be contained within the <Declarations> tag"),
        "stderr was: {err}"
    );
}
