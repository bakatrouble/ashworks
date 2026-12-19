//! `flex font` parity (FLEX-308 slice 1): see
//! `digest_parity` for the digest half of the matrix.

use std::path::Path;

use super::{exit_n, manifest_dir, masked_tag_dump, run_flex, scratch, stdout_modulo_byte_counts};

fn roboto_ttf() -> String {
    manifest_dir()
        .join("../../apache-flex-sdk-4.16.1-src/frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf")
        .to_string_lossy()
        .into_owned()
}

fn run_legacy_font(legacy: &[String]) -> (i32, String, String) {
    let args: Vec<std::ffi::OsString> = legacy.iter().map(std::ffi::OsString::from).collect();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let mut inv = flex_cli_kit::Invocation::new(args, &mut out, &mut err);
    let code = flex_fontswf::run(&mut inv).as_i32();
    (
        code,
        String::from_utf8(out).expect("utf8"),
        String::from_utf8(err).expect("utf8"),
    )
}

fn mask_font_stdout(stdout: &str, out_swf: &Path) -> String {
    stdout_modulo_byte_counts(stdout).replace(&out_swf.display().to_string(), "{OUT}")
}

#[test]
fn font_define_font3_subset_matches_legacy() {
    let dir_l = scratch("font-legacy");
    let dir_m = scratch("font-modern");
    let out_l = dir_l.join("legacy.swf");
    let out_m = dir_m.join("modern.swf");
    let (code_l, stdout_l, err_l) = run_legacy_font(&[
        "-3".into(),
        "-u".into(),
        "U+0041-U+0043".into(),
        "-o".into(),
        out_l.to_string_lossy().into_owned(),
        roboto_ttf(),
    ]);
    let (code_m, stdout_m, err_m) = run_flex(&[
        "font".into(),
        roboto_ttf(),
        "-3".into(),
        "--unicode-range".into(),
        "U+0041-U+0043".into(),
        "-o".into(),
        out_m.to_string_lossy().into_owned(),
    ]);
    assert_eq!(
        exit_n(code_m),
        u32::try_from(code_l).unwrap_or(99),
        "stderr: {err_m}"
    );
    assert_eq!(
        mask_font_stdout(&stdout_m, &out_m),
        mask_font_stdout(&stdout_l, &out_l)
    );
    assert_eq!(err_m, err_l);
    assert_eq!(
        masked_tag_dump(&std::fs::read(&out_m).expect("modern swf")),
        masked_tag_dump(&std::fs::read(&out_l).expect("legacy swf"))
    );
}

#[test]
fn font_alias_style_and_default_mode_match_legacy() {
    let dir_l = scratch("font-alias-legacy");
    let dir_m = scratch("font-alias-modern");
    let out_l = dir_l.join("legacy.swf");
    let out_m = dir_m.join("modern.swf");
    let (code_l, _stdout_l, err_l) = run_legacy_font(&[
        "-a".into(),
        "MyAlias".into(),
        "-bold".into(),
        "-italic".into(),
        "-o".into(),
        out_l.to_string_lossy().into_owned(),
        roboto_ttf(),
    ]);
    let (code_m, _stdout_m, err_m) = run_flex(&[
        "font".into(),
        roboto_ttf(),
        "--alias".into(),
        "MyAlias".into(),
        "--bold".into(),
        "--italic".into(),
        "-o".into(),
        out_m.to_string_lossy().into_owned(),
        "--diagnostics-format=text".into(),
    ]);
    assert_eq!(
        exit_n(code_m),
        u32::try_from(code_l).unwrap_or(99),
        "stderr: {err_m}"
    );
    assert_eq!(err_m, err_l);
    assert!(err_m.contains("fontswf-cff-synthesis"), "stderr: {err_m}");
    assert_eq!(
        masked_tag_dump(&std::fs::read(&out_m).expect("modern swf")),
        masked_tag_dump(&std::fs::read(&out_l).expect("legacy swf"))
    );
}

#[test]
fn font_explicit_define_font4_on_glyf_matches_legacy_gate() {
    let (code_l, _stdout_l, err_l) = run_legacy_font(&["-4".into(), roboto_ttf()]);
    let (code_m, _stdout_m, err_m) = run_flex(&[
        "font".into(),
        roboto_ttf(),
        "-4".into(),
        "--diagnostics-format=text".into(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99));
    assert_eq!(err_m, err_l);
    assert_eq!(exit_n(code_m), 1);
}

#[test]
fn font_json_mode() {
    let dir = scratch("font-json");
    let out_swf = dir.join("j.swf");
    let (code, stdout, err) = run_flex(&[
        "font".into(),
        roboto_ttf(),
        "-3".into(),
        "--alias".into(),
        "JsonAlias".into(),
        "-o".into(),
        out_swf.to_string_lossy().into_owned(),
        "--json".into(),
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json stdout");
    assert_eq!(value["tool"], "font");
    assert_eq!(value["success"], true);
    assert_eq!(value["alias"], "JsonAlias");
    assert_eq!(value["mode"], "define-font3");
    assert!(out_swf.exists());
}

#[test]
fn font_help_and_translate() {
    let (code, out, err) = run_flex(&["font".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: flex font"), "stdout: {out}");
    for flag in [
        "--alias",
        "--output",
        "--unicode-range",
        "--define-font3",
        "--define-font4",
        "--bold",
        "--advanced-anti-aliasing",
        "--json",
    ] {
        assert!(out.contains(flag), "help missing {flag}: {out}");
    }
    assert!(flex_cli::flex::translate(&["font".to_string(), "A.ttf".to_string()]).is_err());
}

/// Option spellings of the legacy `fontswf` parser with no
/// modern equivalent (listed explicitly; functionality is
/// covered by the GNU spellings).
#[test]
fn unrepresented_font_options() {
    let unrepresented = [
        "-aaa false space-separated boolean (use --advanced-anti-aliasing=false)",
        "--<short> double-dash one-letter spellings (clap shorts cover them)",
        "legacy -help text (clap --help instead)",
    ];
    assert_eq!(unrepresented.len(), 3);
}
