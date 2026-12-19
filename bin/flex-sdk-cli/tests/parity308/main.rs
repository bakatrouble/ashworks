//! FLEX-308 cross-adapter parity matrix: the legacy
//! adapters in this crate (`asc`, `asdoc`, `fdb`,
//! `copylocale` — the tools whose modern front ends live in
//! `flex-cli` and cannot be imported from there, per the
//! FLEX-306 dependency-direction rule) against the modern
//! `flex` subcommands over the same libraries, on twin
//! fixtures. Exit codes, streams (paths/sizes masked) and
//! produced artifacts must match semantically. The small
//! kit tools (`digest`, `fontswf`, `swcdepends`) and the
//! compiler (`mxmlc`/`compc`) matrices live in `flex-cli`'s
//! own suite, which can reach their libraries directly.

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn scratch(tag: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("parity308-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn exit_n(code: ExitCode) -> u32 {
    (0..=255u16)
        .find(|&n| code == ExitCode::from(u8::try_from(n).unwrap_or(u8::MAX)))
        .map_or(999, u32::from)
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

fn masked_tree(root: &Path, dir: &Path) -> Vec<(String, Vec<u8>)> {
    tree(root)
        .into_iter()
        .map(|(name, bytes)| {
            let text = String::from_utf8_lossy(&bytes)
                .replace(&dir.display().to_string(), "{DIR}")
                .into_bytes();
            (name, text)
        })
        .collect()
}

fn run_modern(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_cli::flex::run(args, &mut out, &mut err);
    (code, out, err)
}

// ---------------------------------------------------------------------------
// asc
// ---------------------------------------------------------------------------

fn asc_fixture(tag: &str, text: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(tag);
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("mkdir");
    let file = src.join("Good.as");
    std::fs::write(&file, text).expect("source");
    (dir, file)
}

fn asc_compare(tag: &str, text: &str, legacy_prefix: &[&str], modern_suffix: &[&str]) {
    let (dir_l, file_l) = asc_fixture(&format!("{tag}-legacy"), text);
    let (dir_m, file_m) = asc_fixture(&format!("{tag}-modern"), text);

    let mut legacy_args: Vec<String> = legacy_prefix.iter().map(|s| (*s).to_string()).collect();
    legacy_args.push(file_l.display().to_string());
    let mut out_l = String::new();
    let mut err_l = String::new();
    let code_l = flex_sdk_cli::asc::run(&legacy_args, &mut out_l, &mut err_l);

    let mut modern_args = vec!["asc".to_string(), file_m.display().to_string()];
    modern_args.extend(modern_suffix.iter().map(|s| (*s).to_string()));
    let (code_m, out_m, err_m) = run_modern(&modern_args);

    assert_eq!(exit_n(code_m), exit_n(code_l), "{tag}: modern err: {err_m}");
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
fn parity_asc_plain_parse_tree_and_dialect() {
    asc_compare("asc-plain", "var x = 1;\n", &[], &[]);
    asc_compare("asc-p", "var x = 1;\n", &["-p"], &["-p"]);
    asc_compare(
        "asc-as3",
        "package { public class A {} }\n",
        &["-AS3"],
        &["--as3"],
    );
    asc_compare("asc-d", "var x = 1;\n", &["-d"], &["-d"]);
}

// ---------------------------------------------------------------------------
// asdoc
// ---------------------------------------------------------------------------

#[test]
fn parity_asdoc_basic() {
    let make = |tag: &str| -> (PathBuf, PathBuf, PathBuf) {
        let dir = scratch(tag);
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("mkdir");
        std::fs::write(
            src.join("Widget.as"),
            "package {\n/** Widget docs. */\npublic class Widget {\n\
             /** Makes widgets. */\npublic function make():void {}\n}\n}\n",
        )
        .expect("source");
        (dir.clone(), src, dir.join("out"))
    };
    let (dir_l, src_l, out_l_dir) = make("asdoc-legacy");
    let (dir_m, src_m, out_m_dir) = make("asdoc-modern");

    let legacy_args = vec![
        "-doc-sources".to_string(),
        src_l.display().to_string(),
        "-o".to_string(),
        out_l_dir.display().to_string(),
        "-skip-xsl=true".to_string(),
    ];
    let mut out_l = String::new();
    let mut err_l = String::new();
    let code_l = flex_sdk_cli::asdoc::run(&legacy_args, &mut out_l, &mut err_l);

    let (code_m, out_m, err_m) = run_modern(&[
        "doc".to_string(),
        "--doc-sources".to_string(),
        src_m.display().to_string(),
        "-o".to_string(),
        out_m_dir.display().to_string(),
        "--skip-xsl".to_string(),
    ]);

    assert_eq!(exit_n(code_m), exit_n(code_l), "modern err: {err_m}");
    assert_eq!(
        normalize(&out_m, &dir_m),
        normalize(&out_l, &dir_l),
        "stdout"
    );
    assert_eq!(
        normalize(&err_m, &dir_m),
        normalize(&err_l, &dir_l),
        "stderr"
    );
    assert_eq!(
        masked_tree(&out_m_dir, &dir_m),
        masked_tree(&out_l_dir, &dir_l)
    );
}

// ---------------------------------------------------------------------------
// fdb
// ---------------------------------------------------------------------------

fn fdb_compare(tag: &str, modern_args: &[&str], script: &[&str]) {
    let mut input_l = script
        .iter()
        .map(|s| (*s).to_string())
        .collect::<Vec<_>>()
        .into_iter();
    let mut out_l = String::new();
    let mut err_l = String::new();
    let code_l = flex_sdk_cli::fdb::run(&[], &mut input_l, &mut out_l, &mut err_l);

    let mut input_m = script
        .iter()
        .map(|s| (*s).to_string())
        .collect::<Vec<_>>()
        .into_iter();
    let mut out_m = String::new();
    let mut err_m = String::new();
    let owned: Vec<String> = modern_args.iter().map(|s| (*s).to_string()).collect();
    let code_m = flex_cli::flex::run_with_stdin(&owned, &mut input_m, &mut out_m, &mut err_m);

    assert_eq!(exit_n(code_m), exit_n(code_l), "{tag}");
    assert_eq!(out_m, out_l, "{tag} stdout");
    assert_eq!(err_m, err_l, "{tag} stderr");
}

#[test]
fn parity_fdb_eof_and_script() {
    fdb_compare("fdb-eof", &["debug"], &[]);
    fdb_compare("fdb-script", &["debug"], &["help", "quit"]);
}

// ---------------------------------------------------------------------------
// copylocale
// ---------------------------------------------------------------------------

fn run_legacy_copylocale(sdk: &Path, src: &str, dst: &str) -> (i32, String, String) {
    let args: Vec<std::ffi::OsString> =
        vec![std::ffi::OsString::from(src), std::ffi::OsString::from(dst)];
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let env = flex_cli_kit::Env::default().with_var("FLEX_HOME", sdk.as_os_str());
    let mut inv = flex_cli_kit::Invocation::with_env(args, &mut out, &mut err, env);
    let code = flex_sdk_cli::copylocale::run(&mut inv).as_i32();
    (
        code,
        String::from_utf8(out).expect("utf8"),
        String::from_utf8(err).expect("utf8"),
    )
}

fn locale_compare(tag: &str, make_src: bool) {
    let make = |suffix: &str| -> PathBuf {
        let sdk = scratch(&format!("{tag}-{suffix}"));
        let bundles = sdk.join("frameworks/projects/framework/bundles");
        if make_src {
            let src_dir = bundles.join("en_US");
            std::fs::create_dir_all(&src_dir).expect("mkdir src");
            std::fs::write(src_dir.join("test.properties"), "hello=Hello\n").expect("properties");
        } else {
            std::fs::create_dir_all(&bundles).expect("mkdir bundles");
        }
        sdk
    };
    let sdk_l = make("legacy");
    let sdk_m = make("modern");
    let (code_l, out_l, err_l) = run_legacy_copylocale(&sdk_l, "en_US", "de_DE");
    let (code_m, out_m, err_m) = run_modern(&[
        "locale".to_string(),
        "en_US".to_string(),
        "de_DE".to_string(),
        "--flexlib".to_string(),
        sdk_m.display().to_string(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99), "{tag}");
    assert_eq!(
        normalize(&out_m, &sdk_m),
        normalize(&out_l, &sdk_l),
        "{tag} stdout"
    );
    assert_eq!(
        normalize(&err_m, &sdk_m),
        normalize(&err_l, &sdk_l),
        "{tag} stderr"
    );
    if make_src {
        let copied_m = std::fs::read_to_string(
            sdk_m.join("frameworks/projects/framework/bundles/de_DE/test.properties"),
        )
        .expect("modern copied bundle");
        let copied_l = std::fs::read_to_string(
            sdk_l.join("frameworks/projects/framework/bundles/de_DE/test.properties"),
        )
        .expect("legacy copied bundle");
        assert_eq!(copied_m, copied_l);
    }
}

#[test]
fn parity_copylocale_missing_src_and_happy_path() {
    locale_compare("locale-nosrc", false);
    locale_compare("locale-copy", true);
}
