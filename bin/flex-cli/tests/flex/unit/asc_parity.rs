//! `flex asc` parity (FLEX-308 slice 3): modern invocations
//! against direct `flex_asc::compile::compile_file` runs with
//! hand-built legacy `Options` snapshots on twin fixtures;
//! exit codes, streams (paths/sizes masked) and produced
//! artifact trees must match. The legacy single-pass adapter
//! in `flex-sdk-cli` is not reachable here (dependency
//! direction); its own suite pins it against the same
//! library, and the cross-adapter matrix lives with it.

use std::path::{Path, PathBuf};

use flex_asc::compile::Flow;
use flex_asc::options::Options;

use super::{exit_n, run_flex, scratch};

fn fixture(tag: &str, file: &str, text: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(tag);
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("mkdir");
    let path = src.join(file);
    std::fs::write(&path, text).expect("source");
    (dir, path)
}

fn run_legacy(display: &Path, options: &Options) -> (i32, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let name = display.to_string_lossy().into_owned();
    let flow = flex_asc::compile::compile_file(
        &name,
        flex_asc::filespec_ext(&name),
        options,
        &mut out,
        &mut err,
    );
    let code = match flow {
        Flow::Continue => 0,
        Flow::Stop(code) => code,
    };
    (code, out, err)
}

fn mask_bytes_written(line: &str) -> String {
    let Some(pos) = line.find(" bytes written") else {
        return line.to_string();
    };
    let prefix = &line[..pos];
    let digits = prefix
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .count();
    format!(
        "{}N bytes written{}",
        &prefix[..prefix.len() - digits],
        &line[pos + " bytes written".len()..]
    )
}

fn normalize(text: &str, dir: &Path) -> String {
    let body = text.replace(&dir.display().to_string(), "{DIR}");
    let masked: Vec<String> = body.lines().map(mask_bytes_written).collect();
    let mut joined = masked.join("\n");
    if text.ends_with('\n') && !joined.is_empty() {
        joined.push('\n');
    }
    joined
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, std::fs::read(&path).expect("read artifact")));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn compare(tag: &str, text: &str, options: &Options, modern: &[&str]) {
    let (dir_l, file_l) = fixture(&format!("{tag}-legacy"), "Good.as", text);
    let (dir_m, file_m) = fixture(&format!("{tag}-modern"), "Good.as", text);
    let (code_l, out_l, err_l) = run_legacy(&file_l, options);
    let mut argv: Vec<String> = vec!["asc".into(), file_m.to_string_lossy().into_owned()];
    argv.extend(modern.iter().map(|s| (*s).to_string()));
    let (code_m, out_m, err_m) = run_flex(&argv);
    assert_eq!(
        exit_n(code_m),
        u32::try_from(code_l).unwrap_or(99),
        "{tag}: stderr: {err_m}"
    );
    assert_eq!(
        normalize(&out_m, &dir_m),
        normalize(&out_l, &dir_l),
        "{tag} stdout"
    );
    assert_eq!(
        normalize(&err_m, &dir_m),
        normalize(&err_l, &dir_l),
        "{tag} stderr"
    );
    assert_eq!(
        tree(&dir_m.join("src")),
        tree(&dir_l.join("src")),
        "{tag} artifacts"
    );
}

#[test]
fn asc_plain_compile_matches_legacy() {
    compare("asc-plain", "var x = 1;\n", &Options::default(), &[]);
}

#[test]
fn asc_parse_tree_and_instructions_match_legacy() {
    let parsetree = Options {
        show_parsetrees: true,
        ..Options::default()
    };
    compare("asc-p", "var x = 1;\n", &parsetree, &["-p"]);

    let instructions = Options {
        show_instructions: true,
        ..Options::default()
    };
    compare("asc-i", "var x = 1;\n", &instructions, &["-i"]);

    let machinecode = Options {
        show_instructions: true,
        show_machinecode: true,
        ..Options::default()
    };
    compare("asc-m", "var x = 1;\n", &machinecode, &["-m"]);
}

#[test]
fn asc_debug_and_as3_dialect_match_legacy() {
    let debug = Options {
        emit_debug_info: true,
        ..Options::default()
    };
    compare("asc-d", "var x = 1;\n", &debug, &["-d"]);

    let as3 = Options {
        dialect: 10,
        ..Options::default()
    };
    compare(
        "asc-as3",
        "package { public class A {} }\n",
        &as3,
        &["--as3"],
    );
}

#[test]
fn asc_swf_g_quirk_and_config_match_legacy() {
    let swf = Options {
        swf_options: "Good,550,400,24-g".to_string(),
        emit_debug_info: true,
        ..Options::default()
    };
    compare(
        "asc-swf",
        "var x = 1;\n",
        &swf,
        &["--swf", "Good,550,400,24-g"],
    );

    let configured = Options {
        config_vars: vec![("NS".into(), "flag".into(), "true".into())],
        ..Options::default()
    };
    compare(
        "asc-config",
        "var x = 1;\n",
        &configured,
        &["--config", "NS::flag=true"],
    );
}

#[test]
fn asc_multiple_files_and_compile_errors_match_legacy() {
    let (dir_l, file_l) = fixture("asc-multi-legacy", "Good.as", "var x = 1;\n");
    let second_l = dir_l.join("src/Other.as");
    std::fs::write(&second_l, "var y = 2;\n").expect("second");
    let (dir_m, file_m) = fixture("asc-multi-modern", "Good.as", "var x = 1;\n");
    let second_m = dir_m.join("src/Other.as");
    std::fs::write(&second_m, "var y = 2;\n").expect("second");

    let mut out_l = String::new();
    let mut err_l = String::new();
    for file in [&file_l, &second_l] {
        let name = file.to_string_lossy().into_owned();
        let _ = flex_asc::compile::compile_file(
            &name,
            flex_asc::filespec_ext(&name),
            &Options::default(),
            &mut out_l,
            &mut err_l,
        );
    }
    let (code_m, out_m, err_m) = run_flex(&[
        "asc".into(),
        file_m.to_string_lossy().into_owned(),
        second_m.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code_m), 0, "stderr: {err_m}");
    assert_eq!(normalize(&out_m, &dir_m), normalize(&out_l, &dir_l));
    assert_eq!(normalize(&err_m, &dir_m), normalize(&err_l, &dir_l));
    assert_eq!(tree(&dir_m.join("src")), tree(&dir_l.join("src")));
}

#[test]
fn asc_json_and_test_modes() {
    let (_dir, file) = fixture("asc-json", "Good.as", "var x = 1;\n");
    let (code, out, err) = run_flex(&[
        "asc".into(),
        file.to_string_lossy().into_owned(),
        "--json".into(),
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json stdout");
    assert_eq!(value["tool"], "asc");
    assert_eq!(value["success"], true);
    assert!(value["stdout"].is_string());
    // Compile summaries are stderr diagnostics: forwarded verbatim.
    assert!(err.contains("bytes written"), "stderr: {err}");

    // --test accepts without compiling: no artifacts appear.
    let (dir2, file2) = fixture("asc-test-mode", "Good.as", "var x = 1;\n");
    let (code, out, err) = run_flex(&[
        "asc".into(),
        file2.to_string_lossy().into_owned(),
        "--test".into(),
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.is_empty() && err.is_empty(), "out={out:?} err={err:?}");
    let artifacts: Vec<String> = tree(&dir2.join("src"))
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(artifacts, vec!["Good.as".to_string()]);
}

#[test]
fn asc_help_errors_and_translate() {
    let (code, out, err) = run_flex(&["asc".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: flex asc"), "stdout: {out}");
    for flag in [
        "--parse-tree",
        "--strict",
        "--swf",
        "--config",
        "--optimizer-config",
        "--json",
    ] {
        assert!(out.contains(flag), "help missing {flag}: {out}");
    }
    // Conflicting dialects and malformed config vars are clap errors.
    let (code, _out, _err) =
        run_flex(&["asc".into(), "A.as".into(), "--as3".into(), "--es".into()]);
    assert_eq!(exit_n(code), 2);
    let (code, _out, _err) = run_flex(&[
        "asc".into(),
        "A.as".into(),
        "--config".into(),
        "bogus".into(),
    ]);
    assert_eq!(exit_n(code), 2);
    assert!(flex_cli::flex::translate(&["asc".to_string(), "A.as".to_string(),]).is_err());
}
