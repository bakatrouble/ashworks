//! `--disasm` CLI wiring: section selection, precedence over the
//! symbolic/summary sections, JSON consistency, malformed-unit
//! error lines.

use std::fs;

use crate::fixture::{Variant, rich_swf, temp_path};

fn run_dump(path: &std::path::Path, flags: &[&str]) -> (u8, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let mut args = vec!["dump".to_owned(), path.to_string_lossy().into_owned()];
    args.extend(flags.iter().map(|f| (*f).to_owned()));
    let code = ash_inspect::cli::run(&args, &mut out, &mut err);
    (code, out, err)
}

#[test]
fn disasm_flag_prints_disasm_section_only() {
    let good = temp_path("disasm-good.swf");
    fs::write(&good, rich_swf(&Variant::default())).unwrap();
    let (code, out, err) = run_dump(&good, &["--disasm"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("abc_disasm_units: 1"), "out:\n{out}");
    assert!(out.contains("abc0 tag_name="), "unit header:\n{out}");
    assert!(out.contains("; body method="), "body header:\n{out}");
    assert!(!out.contains("abc0:body0:"), "summary leaked:\n{out}");
    assert!(
        !out.contains("abc_symbolic_units:"),
        "symbolic leaked:\n{out}"
    );
    let _ = fs::remove_file(&good);
}

#[test]
fn disasm_wins_over_symbolic_and_summary() {
    let good = temp_path("disasm-precedence.swf");
    fs::write(&good, rich_swf(&Variant::default())).unwrap();
    for flags in [
        &["--disasm", "--abc-symbolic"][..],
        &["--abc-symbolic", "--disasm"][..],
        &["--abc", "--disasm"][..],
    ] {
        let (code, out, err) = run_dump(&good, flags);
        assert_eq!(code, 0, "flags {flags:?} stderr: {err}");
        assert!(
            out.contains("abc_disasm_units: 1"),
            "flags {flags:?} out:\n{out}"
        );
        assert!(
            !out.contains("abc_symbolic_units:"),
            "symbolic leaked:\n{out}"
        );
        assert!(!out.contains("abc0:body0:"), "summary leaked:\n{out}");
    }
    let _ = fs::remove_file(&good);
}

#[test]
fn disasm_with_json_prints_json_like_other_flags() {
    let good = temp_path("disasm-json.swf");
    fs::write(&good, rich_swf(&Variant::default())).unwrap();
    let (code, out, err) = run_dump(&good, &["--disasm", "--json"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("\"file\""), "json root:\n{out}");
    assert!(out.contains("\"abc_units\""), "json units:\n{out}");
    assert!(
        !out.contains("abc_disasm_units:"),
        "disasm text leaked into json:\n{out}"
    );
    let _ = fs::remove_file(&good);
}

#[test]
fn disasm_includes_avm1_sections() {
    let path =
        crate::manifest_dir().join("../../crates/as2/tests/fixtures/rascal-swf/try_catch.swf");
    if !path.exists() {
        return; // fixture not checked out next to the crate
    }
    let (code, out, err) = run_dump(&path, &["--disasm"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("avm1 tag#"), "avm1 section header:\n{out}");
    assert!(out.contains("ConstantPool"), "avm1 pool line");
    assert!(out.contains("Try {"), "avm1 try block");
    assert!(out.contains("Catch \"e\" {"), "avm1 catch block");
}

#[test]
fn disasm_stats_suffixes_only_with_flag() {
    let good = temp_path("disasm-stats.swf");
    fs::write(&good, rich_swf(&Variant::default())).unwrap();
    let (code, out, err) = run_dump(&good, &["--disasm", "--disasm-stats"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("abc_disasm_units: 1"), "out:\n{out}");
    assert!(out.contains(" 0:0"), "stats suffix present:\n{out}");
    // Without the stats flag no suffixes.
    let (code, out, err) = run_dump(&good, &["--disasm"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(!out.contains(" 0:0"), "stats suffix leaked:\n{out}");
    // Stats flag alone does not select the disasm section.
    let (code, out, err) = run_dump(&good, &["--disasm-stats"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("abc0:body0:"), "summary default:\n{out}");
    assert!(!out.contains("abc_disasm_units:"), "disasm leaked:\n{out}");
    let _ = fs::remove_file(&good);
}

#[test]
fn disasm_malformed_unit_renders_error_line_exit0() {
    let bad_variant = Variant {
        abc: vec![0xff, 0xff, 0xff],
        ..Variant::default()
    };
    let bad = temp_path("disasm-bad.swf");
    fs::write(&bad, rich_swf(&bad_variant)).unwrap();
    let (code, out, err) = run_dump(&bad, &["--disasm"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("disasm error"), "out:\n{out}");
    let _ = fs::remove_file(&bad);
}
