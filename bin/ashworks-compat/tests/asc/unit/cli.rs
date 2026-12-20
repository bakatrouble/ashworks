//! Argument handling: help shapes, missing filespec, value-flag
//! crashes, dialect tokens, and flag-order effects.

use ash_asc::options::{java_parse_int, parse_config_var};
use ashworks_compat::asc::help::HELP_TEXT;

use crate::common::{TempDir, run_port};

#[test]
fn help_text_and_triggers() {
    assert!(HELP_TEXT.starts_with("ActionScript 3.0 for AVM+\nversion 1.0 build 20171115\n"));
    assert!(HELP_TEXT.contains(
        "  asc {-AS3|-ES|-d|-f|-h|-i|-import <filename>|-in <filename>|-m|-p}* filespec\n"
    ));
    let temp = TempDir::new("help");
    for args in [
        vec![],
        vec!["-h"],
        vec!["-help"],
        vec!["--help"],
        vec!["-version"],
        vec!["-"],
    ] {
        let res = run_port(&temp.path, &args);
        assert_eq!(res.code, 1, "args={args:?}");
        assert_eq!(res.stdout, HELP_TEXT, "args={args:?}");
        assert!(res.stderr.is_empty(), "args={args:?} err={}", res.stderr);
    }
}

#[test]
fn missing_filespec_message() {
    let temp = TempDir::new("nofile");
    for args in [vec!["-o"], vec!["-t"], vec!["-!"]] {
        let res = run_port(&temp.path, &args);
        assert_eq!(res.code, 1, "args={args:?}");
        assert_eq!(res.stderr, "An AS source file was not specified.\n");
        assert!(res.stdout.is_empty());
    }
}

#[test]
fn missing_flag_values_crash_with_aioobe_traces() {
    let temp = TempDir::new("noval");
    for (flag, line) in [
        ("-exe", 230),
        ("-in", 119),
        ("-import", 125),
        ("-use", 317),
        ("-config", 187),
        ("-language", 253),
        ("-swf", 218),
    ] {
        let res = run_port(&temp.path, &[flag]);
        assert_eq!(res.code, 1, "flag={flag}");
        assert_eq!(
            res.stderr,
            format!(
                "Exception in thread \"main\" java.lang.ArrayIndexOutOfBoundsException: Index 1 out of bounds for length 1\n\tat macromedia.asc.embedding.Main.main(Main.java:{line})\n"
            ),
            "flag={flag}"
        );
    }
    // `-avmtarget` without a value falls into the help path instead.
    let res = run_port(&temp.path, &["-avmtarget"]);
    assert_eq!(res.code, 1);
    assert_eq!(res.stdout, HELP_TEXT);
}

#[test]
fn files_before_help_compile_files_after_do_not() {
    let temp = TempDir::new("helporder");
    temp.write_src("Good.as", "var x = 1;\n");
    let res = run_port(&temp.path, &["src/Good.as", "-h"]);
    assert_eq!(res.code, 1);
    assert!(res.stdout.contains("Usage:"));
    assert!(temp.path.join("src/Good.abc").exists());

    let temp2 = TempDir::new("helporder2");
    temp2.write_src("Good.as", "var x = 1;\n");
    let res2 = run_port(&temp2.path, &["-h", "src/Good.as"]);
    assert_eq!(res2.code, 1);
    assert_eq!(res2.stdout, HELP_TEXT);
    assert!(!temp2.path.join("src/Good.abc").exists());
}

#[test]
fn flag_effects_start_at_their_token() {
    // `-p` after the filespec does not apply to it.
    let temp = TempDir::new("order1");
    temp.write_src("Good.as", "var x = 1;\n");
    let res = run_port(&temp.path, &["src/Good.as", "-p"]);
    assert_eq!(res.code, 0, "err={}", res.stderr);
    assert!(temp.path.join("src/Good.abc").exists());
    assert!(!temp.path.join("src/Good.p").exists());
    // `-p` before switches the file to parse-tree mode.
    let temp2 = TempDir::new("order2");
    temp2.write_src("Good.as", "var x = 1;\n");
    let res2 = run_port(&temp2.path, &["-p", "src/Good.as"]);
    assert_eq!(res2.code, 0, "err={}", res2.stderr);
    assert!(!temp2.path.join("src/Good.abc").exists());
    assert!(temp2.path.join("src/Good.p").exists());
}

#[test]
fn missing_input_file_is_stderr_line_and_exit_zero() {
    let temp = TempDir::new("missing");
    let res = run_port(&temp.path, &["src/Missing.as"]);
    assert_eq!(res.code, 0);
    assert_eq!(res.stderr, "Unable to open file: src/Missing.as\n");
    assert!(res.stdout.is_empty());
}

#[test]
fn dialect_and_config_helpers() {
    assert_eq!(java_parse_int("-10"), Some(-10));
    assert_eq!(java_parse_int("-0"), Some(0));
    assert_eq!(java_parse_int("-x"), None);
    assert_eq!(java_parse_int("-9999999999"), None);
    assert_eq!(
        parse_config_var("foo::bar=1"),
        Some(("foo".to_string(), "bar".to_string(), "1".to_string()))
    );
    assert_eq!(parse_config_var("bad"), None);
    assert_eq!(parse_config_var("ns::novalue"), None);
}

#[test]
fn bad_dialect_and_unknown_flags_show_help() {
    let temp = TempDir::new("baddialect");
    temp.write_src("Good.as", "var x = 1;\n");
    for args in [
        vec!["-12", "src/Good.as"],
        vec!["-z", "src/Good.as"],
        vec!["-config", "bad", "src/Good.as"],
        vec!["-avmtarget", "9", "src/Good.as"],
    ] {
        let res = run_port(&temp.path, &args);
        assert_eq!(res.code, 1, "args={args:?}");
        assert_eq!(res.stdout, HELP_TEXT, "args={args:?}");
    }
    for args in [
        vec!["-7", "src/Good.as"],
        vec!["-0", "src/Good.as"],
        vec!["-ES", "src/Good.as"],
        vec!["-ES4", "src/Good.as"],
    ] {
        let res = run_port(&temp.path, &args);
        assert_eq!(res.code, 0, "args={args:?} err={}", res.stderr);
        assert!(temp.path.join("src/Good.abc").exists());
    }
}

#[test]
fn test_mode_compiles_nothing() {
    let temp = TempDir::new("testmode");
    temp.write_src("Good.as", "var x = 1;\n");
    let res = run_port(&temp.path, &["-t", "src/Good.as"]);
    assert_eq!(res.code, 0);
    assert!(res.stdout.is_empty() && res.stderr.is_empty());
    assert!(!temp.path.join("src/Good.abc").exists());
}

#[test]
fn empty_arg_and_directory_arg_crash_traces() {
    let temp = TempDir::new("crashes");
    let res = run_port(&temp.path, &[""]);
    assert_eq!(res.code, 1);
    assert!(
        res.stderr
            .starts_with("Exception in thread \"main\" java.lang.StringIndexOutOfBoundsException")
    );
    assert!(res.stderr.contains("Main.main(Main.java:93)"));
    let res2 = run_port(&temp.path, &["src"]);
    assert_eq!(res2.code, 1);
    assert!(res2.stderr.starts_with(
        "Exception in thread \"main\" java.io.FileNotFoundException: src (Is a directory)"
    ));
    assert!(res2.stderr.contains("Main.handleFile(Main.java:469)"));
}
