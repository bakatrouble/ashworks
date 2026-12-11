//! CLI exit codes (0 equal/ok, 1 different, 2 error) and output.

use swf_inspect::cli::run;

use crate::fixture::{manual_swf, rich_swf, temp_path, Variant};

fn run_cli(args: &[&str]) -> (u8, String, String) {
    let owned: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&owned, &mut out, &mut err);
    (code, out, err)
}

#[test]
fn dump_exit_codes_and_json() {
    let good = temp_path("cli-good.swf");
    std::fs::write(&good, rich_swf(&Variant::default())).unwrap();
    let good_s = good.to_string_lossy().into_owned();

    let (code, out, err) = run_cli(&["dump", &good_s]);
    assert_eq!(code, 0, "dump ok: {err}");
    assert!(out.contains("code=82 DoAbc2"), "dump text: {out}");

    let (code, out, _) = run_cli(&["dump", &good_s, "--json"]);
    assert_eq!(code, 0);
    assert!(out.contains("\"tag_count\""));
    assert!(out.contains("\"abc0:body0:method1:doInit\""));

    let (code, out, _) = run_cli(&["dump", &good_s, "--abc"]);
    assert_eq!(code, 0);
    assert!(out.contains("abc_units: 1"));

    let (code, _, err) = run_cli(&["dump"]);
    assert_eq!(code, 2, "missing file arg: {err}");
    let (code, _, _) = run_cli(&["dump", &good_s, "--bogus"]);
    assert_eq!(code, 2, "unknown flag");
    let missing = temp_path("cli-missing.swf").to_string_lossy().into_owned();
    let (code, _, err) = run_cli(&["dump", &missing]);
    assert_eq!(code, 2, "missing file: {err}");
    let _ = std::fs::remove_file(&good);
}

#[test]
fn diff_exit_codes_text_and_json() {
    let a = temp_path("cli-a.swf");
    let b = temp_path("cli-b.swf");
    let pitch = temp_path("cli-pitch.swf");
    std::fs::write(&a, rich_swf(&Variant::default())).unwrap();
    std::fs::write(&b, rich_swf(&Variant::default())).unwrap();
    let variant = Variant {
        symbol_id: 2,
        ..Variant::default()
    };
    std::fs::write(&pitch, rich_swf(&variant)).unwrap();
    let (a_s, b_s, pitch_s) = (
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
        pitch.to_string_lossy().into_owned(),
    );

    let (code, out, err) = run_cli(&["diff", &a_s, &b_s]);
    assert_eq!(code, 0, "identical diff: {err}");
    assert!(out.contains("equal: true"), "{out}");

    let (code, out, _) = run_cli(&["diff", &a_s, &pitch_s]);
    assert_eq!(code, 1, "different diff must exit 1");
    assert!(out.contains("equal: false"), "{out}");
    assert!(out.contains("field=symbols"), "{out}");
    assert!(out.contains("1=Main"), "{out}");

    let (code, out, _) = run_cli(&["diff", &a_s, &pitch_s, "--json"]);
    assert_eq!(code, 1);
    assert!(out.contains("\"equal\": false"), "{out}");
    assert!(out.contains("\"field\": \"symbols\""), "{out}");
    let _ = (a_s, b_s, pitch_s);
    let _ = std::fs::remove_file(&a);
    let _ = std::fs::remove_file(&b);
    let _ = std::fs::remove_file(&pitch);
}

#[test]
fn malformed_and_usage_exit_2() {
    let bad = temp_path("cli-bad.swf");
    std::fs::write(&bad, b"junkjunkjunk").unwrap();
    let bad_s = bad.to_string_lossy().into_owned();
    let good = temp_path("cli-good2.swf");
    std::fs::write(&good, manual_swf()).unwrap();
    let good_s = good.to_string_lossy().into_owned();

    let (code, _, err) = run_cli(&["dump", &bad_s]);
    assert_eq!(code, 2, "malformed dump: {err}");
    let (code, _, err) = run_cli(&["diff", &good_s, &bad_s]);
    assert_eq!(code, 2, "malformed diff: {err}");
    assert!(err.contains("diff"), "{err}");

    let (code, out, _) = run_cli(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("swf-inspect diff"), "{out}");
    let (code, _, _) = run_cli(&[]);
    assert_eq!(code, 2, "no command");
    let (code, _, _) = run_cli(&["frobnicate", &good_s]);
    assert_eq!(code, 2, "unknown command");
    let (code, _, _) = run_cli(&["diff", &good_s]);
    assert_eq!(code, 2, "diff needs two files");
    let _ = std::fs::remove_file(&bad);
    let _ = std::fs::remove_file(&good);
}
