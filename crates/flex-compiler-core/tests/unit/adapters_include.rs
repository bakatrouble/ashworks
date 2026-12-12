//! `include "file";` expansion through the ASC adapter (public API only).
//!
//! The scanner pastes included files inline (textual inclusion), so
//! included declarations behave like same-file declarations for resolution
//! and codegen. Missing files stay silent (today's behavior); cycles and
//! nesting terminate. Every test drives the real `Driver`, like the
//! fabricated valid inputs do.

use flex_compiler_core::{
    AscAdapter, CompileConfig, Driver, LinkInput, NullBenchmark, Source, SubCompiler,
};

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
    let source = Source::file(dir.join("Main.as"), flex_compiler_core::mime::AS);
    let mut benchmark = NullBenchmark;
    let mut symbols = flex_compiler_core::SymbolTable::default();
    let mut prelink = flex_compiler_core::NoPreLink;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut benchmark,
    );
    driver
        .compile(vec![source], &mut symbols, &mut prelink)
        .map_err(|err| err.to_string())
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
        unit.definitions
            .iter()
            .any(|definition| definition == "Main")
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
fn include_cycle_terminates() {
    // `a` includes `b` includes `a`: the cycle guard stops recursion and
    // both files contribute their declarations once.
    let dir = scratch_dir("cycle");
    std::fs::write(dir.join("a.as"), "var A:int = 1;\ninclude \"b.as\"\n").unwrap();
    std::fs::write(dir.join("b.as"), "var B:int = 2;\ninclude \"a.as\"\n").unwrap();
    write_main(&dir, "include \"a.as\"\n trace(A + B);");
    compile_main(&dir).expect("driver compiles");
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
