//! `include "file";` expansion through the ASC adapter (public API only).
//!
//! The scanner pastes included files inline (textual inclusion), so
//! included declarations behave like same-file declarations for resolution
//! and codegen. Missing targets report the reference open error (plus
//! the brace-body cascade); include-trail cycles report the reference
//! recursion error (`Parser.java:4839-4845`). Every test drives the real
//! `Driver`, like the fabricated valid inputs do.

use flex_as3::adapters::AscAdapter;
use flex_driver::{Driver, LinkInput, NullBenchmark};
use flex_prelink::prelink::DependencyPreLink;
use flex_resolve::{CompileConfig, Source, SourcePath, SubCompiler};

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_inc_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_main(dir: &std::path::Path, body: &str) {
    std::fs::write(
        dir.join("Main.as"),
        format!(
            "package {{\npublic class Main {{\npublic function Main() {{\n{body}\n}}\n}}\n}}\n"
        ),
    )
    .unwrap();
}

/// Compile one on-disk target through the real driver (all ASC stages).
fn compile_main(dir: &std::path::Path) -> Result<LinkInput, String> {
    let asc = AscAdapter::new();
    let source = Source::file(dir.join("Main.as"), flex_resolve::mime::AS);
    let mut benchmark = NullBenchmark;
    let mut symbols = flex_resolve::SymbolTable::default();
    let mut prelink = flex_resolve::NoPreLink;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut benchmark,
    );
    driver
        .compile(vec![source], &mut symbols, &mut prelink)
        .map_err(|e| e.to_string())
}

#[test]
fn include_expands_for_resolution() {
    // `incFn`/`INCV` live in the included file; the including unit
    // compiles and registers its own class.
    let dir = scratch_dir("basic");
    std::fs::write(
        dir.join("inc.as"),
        "var INCV:int = 0;\nfunction incFn():int { return 0; }\n",
    )
    .unwrap();
    write_main(&dir, "include \"inc.as\"\n trace(INCV + \":\" + incFn());");
    let input = compile_main(&dir).expect("driver compiles");
    assert!(input.units.iter().any(|unit| {
        unit.defs
            .definitions()
            .any(|q| q == flex_ids::QName::parse_any("Main"))
    }));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn include_missing_reports_reference_error() {
    // A missing include aborts with the reference `Unable to open
    // included file` diagnostic (plus the parser's follow-on error from
    // the skipped directive).
    let dir = scratch_dir("missing");
    write_main(&dir, "include \"nope.as\"\n trace(1);");
    let err = compile_main(&dir).expect_err("missing include fails");
    assert!(
        err.contains("Unable to open included file"),
        "unexpected error: {err}"
    );
    // Inside the ctor's braced body the reference adds the
    // expecting-rightbrace cascade for the following token.
    assert!(
        err.contains("expecting rightbrace before trace"),
        "brace-body cascade missing: {err}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn include_missing_at_program_level_reports_open_error_only() {
    // A program-level directive has no enclosing braced statement
    // list, so the reference reports only the open error (probed:
    // exit 1, no cascade) — unlike the ctor-body shape above.
    let dir = scratch_dir("missingprog");
    std::fs::write(
        dir.join("Main.as"),
        "include \"nope.as\";\nclass Foo {\npublic function Foo() { trace(1); }\n}\n",
    )
    .unwrap();
    let err = compile_main(&dir).expect_err("missing program include fails");
    assert!(
        err.contains("Unable to open included file"),
        "unexpected error: {err}"
    );
    assert!(
        !err.contains("expecting rightbrace"),
        "program-level cascade must not surface: {err}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn include_syntax_error_reports_generated_code_origin() {
    // `mu-as-include-bad` shape: a syntax error inside included text
    // renders in the generated-code form naming the included file's
    // true coordinates, not the spliced line in the includer.
    let dir = scratch_dir("badinc");
    std::fs::write(dir.join("inc.as"), "var broken @@@ = ;\n").unwrap();
    write_main(&dir, "include \"inc.as\";");
    let err = compile_main(&dir).expect_err("broken include fails");
    let inc = dir.join("inc.as");
    assert!(
        err.contains(&format!(
            "[Generated code (use -keep to save): Path: {}, Line: 1, Column: 12]",
            inc.display()
        )),
        "unexpected error: {err}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn include_cycle_reports_recursion_error() {
    // `a` includes `b` includes `a`: the reference's include trail
    // (`Parser.java:4839-4845`) rejects the re-entry with
    // `kError_Parser_FileIncludesItself` instead of recursing.
    let dir = scratch_dir("cycle");
    std::fs::write(dir.join("a.as"), "var A:int = 1;\ninclude \"b.as\"\n").unwrap();
    std::fs::write(dir.join("b.as"), "var B:int = 2;\ninclude \"a.as\"\n").unwrap();
    write_main(&dir, "include \"a.as\"\n trace(A + B);");
    let err = compile_main(&dir).expect_err("include cycle fails");
    assert!(
        err.contains("Possible infinite recursion due to this file include:"),
        "unexpected error: {err}"
    );
    assert!(
        err.contains("a.as"),
        "cycle names the re-entered file: {err}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn include_self_reports_recursion_error() {
    // A file including itself trips the same trail check at its own
    // directive (rendered with the included file's true origin).
    let dir = scratch_dir("selfcycle");
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() { trace(new Helper().greet()); }\n}\n}\ninclude \"Helper.as\";\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Helper.as"),
        "include \"Helper.as\";\nclass Helper {\npublic function greet():String { return \"hi\"; }\n}\n",
    )
    .unwrap();
    let err = compile_main(&dir).expect_err("self include fails");
    assert!(
        err.contains("Possible infinite recursion due to this file include:"),
        "unexpected error: {err}"
    );
    assert!(
        err.contains("Helper.as, Line: 1, Column: 9"),
        "true included origin missing: {err}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn diamond_include_reports_duplicate_at_included_origin() {
    // `A` and `B` both include `Common.as`: the trail pops between
    // includers, so the second splice duplicates the class — the
    // reference reports the duplicate at Common.as's own coordinates
    // (line 1, col 7 = the repeated class name).
    let dir = scratch_dir("diamond");
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() { trace(new Common().greet()); }\n}\n}\ninclude \"A.as\";\ninclude \"B.as\";\n",
    )
    .unwrap();
    std::fs::write(dir.join("A.as"), "include \"Common.as\";\n").unwrap();
    std::fs::write(dir.join("B.as"), "include \"Common.as\";\n").unwrap();
    std::fs::write(
        dir.join("Common.as"),
        "class Common {\npublic function greet():String { return \"common\"; }\n}\n",
    )
    .unwrap();
    let err = compile_main(&dir).expect_err("diamond duplicate fails");
    assert!(
        err.contains("Duplicate class definition: Common."),
        "unexpected error: {err}"
    );
    assert!(
        err.contains("[at 1:7]"),
        "duplicate must carry Common.as coordinates: {err}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Compile `dir/Main.as` through the real driver with
/// source-path dependency staging (the `mxmlc` PreLink shape).
fn compile_main_staged(dir: &std::path::Path) -> Result<LinkInput, String> {
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let asc = AscAdapter::new().with_source_path(source_path.clone());
    let source = Source::file(dir.join("Main.as"), flex_resolve::mime::AS);
    let mut benchmark = NullBenchmark;
    let mut symbols = flex_resolve::SymbolTable::default();
    let mut prelink = DependencyPreLink::new(source_path);
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut benchmark,
    );
    driver
        .compile(vec![source], &mut symbols, &mut prelink)
        .map_err(|e| e.to_string())
}

#[test]
fn included_secondary_class_is_not_staged_as_unit() {
    // The gap shape: `Helper.as` holds only a file-internal class,
    // spliced into Main by the include after the package block.
    // Staging must not pull it back as its own unit (which would
    // reject it for lacking an externally visible definition); the
    // reference inlines it into the including unit.
    let dir = scratch_dir("staged");
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() { trace(new Helper().greet()); }\n}\n}\ninclude \"Helper.as\";\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Helper.as"),
        "class Helper {\npublic function greet():String { return \"hi\"; }\n}\n",
    )
    .unwrap();
    let input = compile_main_staged(&dir).expect("included secondary class compiles staged");
    assert!(
        !input
            .units
            .iter()
            .any(|unit| unit.source_name.ends_with("Helper.as")),
        "included file must not be staged as its own unit: {:?}",
        input
            .units
            .iter()
            .map(|unit| &unit.source_name)
            .collect::<Vec<_>>()
    );
    assert!(input.units.iter().any(|unit| {
        unit.defs
            .definitions()
            .any(|q| q == flex_ids::QName::parse_any("Main"))
    }));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn include_in_comment_and_string_ignored() {
    // Directives inside comments or string literals are not directives.
    let dir = scratch_dir("masked");
    std::fs::write(dir.join("real.as"), "var R:int = 1;\n").unwrap();
    write_main(
        &dir,
        "// include \"real.as\"\n/* include \"real.as\" */\nvar s:String = \"include \\\"real.as\\\"\";\n trace(s);",
    );
    compile_main(&dir).expect("driver compiles");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn include_nesting_resolves_relative() {
    // Nested includes resolve against the including file's directory.
    let dir = scratch_dir("nested");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/deep.as"), "var D:int = 4;\n").unwrap();
    std::fs::write(
        dir.join("mid.as"),
        "include \"sub/deep.as\"\nvar M:int = D + 1;\n",
    )
    .unwrap();
    write_main(&dir, "include \"mid.as\"\n trace(M);");
    compile_main(&dir).expect("driver compiles");
    std::fs::remove_dir_all(&dir).ok();
}
