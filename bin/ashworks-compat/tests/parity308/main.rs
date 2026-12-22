//!  cross-adapter parity matrix: the legacy
//! adapters in this crate (`asc`, `asdoc`, `fdb`,
//! `copylocale` — the tools whose modern front ends live in
//! `flex-cli` and cannot be imported from there, per the
//!  dependency-direction rule) against the modern
//! `flex` subcommands over the same libraries, on twin
//! fixtures. Exit codes, streams (paths/sizes masked) and
//! produced artifacts must match semantically. The small
//! kit tools (`digest`, `fontswf`, `swcdepends`) and the
//! compiler (`mxmlc`/`compc`) matrices live in `flex-cli`'s
//! own suite, which can reach their libraries directly.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

static NEXT: AtomicU64 = AtomicU64::new(0);

fn scratch(tag: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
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
    let code = ashworks::flex::run(args, &mut out, &mut err);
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
    let (dir_legacy, file_legacy) = asc_fixture(&format!("{tag}-legacy"), text);
    let (dir_modern, file_modern) = asc_fixture(&format!("{tag}-modern"), text);

    let mut legacy_args: Vec<String> = legacy_prefix.iter().map(|s| (*s).to_string()).collect();
    legacy_args.push(file_legacy.display().to_string());
    let mut out_legacy = String::new();
    let mut err_legacy = String::new();
    let code_legacy = ashworks_compat::asc::run(&legacy_args, &mut out_legacy, &mut err_legacy);

    let mut modern_args = vec!["asc".to_string(), file_modern.display().to_string()];
    modern_args.extend(modern_suffix.iter().map(|s| (*s).to_string()));
    let (code_modern, out_modern, err_modern) = run_modern(&modern_args);

    assert_eq!(
        exit_n(code_modern),
        exit_n(code_legacy),
        "{tag}: modern err: {err_modern}"
    );
    assert_eq!(
        normalize(&out_modern, &dir_modern),
        normalize(&out_legacy, &dir_legacy),
        "{tag} stdout"
    );
    assert_eq!(
        normalize(&err_modern, &dir_modern),
        normalize(&err_legacy, &dir_legacy),
        "{tag} stderr"
    );
    assert_eq!(
        tree(&dir_modern.join("src")),
        tree(&dir_legacy.join("src")),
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
    let (dir_legacy, src_legacy, out_legacy_dir) = make("asdoc-legacy");
    let (dir_modern, src_modern, out_modern_dir) = make("asdoc-modern");

    let legacy_args = vec![
        "-doc-sources".to_string(),
        src_legacy.display().to_string(),
        "-o".to_string(),
        out_legacy_dir.display().to_string(),
        "-skip-xsl=true".to_string(),
    ];
    let mut out_legacy = String::new();
    let mut err_legacy = String::new();
    let code_legacy = ashworks_compat::asdoc::run(&legacy_args, &mut out_legacy, &mut err_legacy);

    let (code_modern, out_modern, err_modern) = run_modern(&[
        "doc".to_string(),
        "--doc-sources".to_string(),
        src_modern.display().to_string(),
        "-o".to_string(),
        out_modern_dir.display().to_string(),
        "--skip-xsl".to_string(),
    ]);

    assert_eq!(
        exit_n(code_modern),
        exit_n(code_legacy),
        "modern err: {err_modern}"
    );
    assert_eq!(
        normalize(&out_modern, &dir_modern),
        normalize(&out_legacy, &dir_legacy),
        "stdout"
    );
    assert_eq!(
        normalize(&err_modern, &dir_modern),
        normalize(&err_legacy, &dir_legacy),
        "stderr"
    );
    assert_eq!(
        masked_tree(&out_modern_dir, &dir_modern),
        masked_tree(&out_legacy_dir, &dir_legacy)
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
    let mut out_legacy = String::new();
    let mut err_legacy = String::new();
    let code_legacy =
        ashworks_compat::fdb::run(&[], &mut input_l, &mut out_legacy, &mut err_legacy);

    let mut input_m = script
        .iter()
        .map(|s| (*s).to_string())
        .collect::<Vec<_>>()
        .into_iter();
    let mut out_modern = String::new();
    let mut err_modern = String::new();
    let owned: Vec<String> = modern_args.iter().map(|s| (*s).to_string()).collect();
    let code_modern =
        ashworks::flex::run_with_stdin(&owned, &mut input_m, &mut out_modern, &mut err_modern);

    assert_eq!(exit_n(code_modern), exit_n(code_legacy), "{tag}");
    assert_eq!(out_modern, out_legacy, "{tag} stdout");
    assert_eq!(err_modern, err_legacy, "{tag} stderr");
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
    let env = ash_cli_kit::Env::default().with_var("FLEX_HOME", sdk.as_os_str());
    let mut inv = ash_cli_kit::Invocation::with_env(args, &mut out, &mut err, env);
    let code = ashworks_compat::copylocale::run(&mut inv).as_i32();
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
    let sdk_legacy = make("legacy");
    let sdk_modern = make("modern");
    let (code_legacy, out_legacy, err_legacy) =
        run_legacy_copylocale(&sdk_legacy, "en_US", "de_DE");
    let (code_modern, out_modern, err_modern) = run_modern(&[
        "locale".to_string(),
        "en_US".to_string(),
        "de_DE".to_string(),
        "--flexlib".to_string(),
        sdk_modern.display().to_string(),
        // Legacy-parity pin: modern `flex`
        // defaults to pretty/short diagnostics.
        "--diagnostics-format=text".to_string(),
    ]);
    assert_eq!(
        exit_n(code_modern),
        u32::try_from(code_legacy).unwrap_or(99),
        "{tag}"
    );
    assert_eq!(
        normalize(&out_modern, &sdk_modern),
        normalize(&out_legacy, &sdk_legacy),
        "{tag} stdout"
    );
    assert_eq!(
        normalize(&err_modern, &sdk_modern),
        normalize(&err_legacy, &sdk_legacy),
        "{tag} stderr"
    );
    if make_src {
        let copied_m = std::fs::read_to_string(
            sdk_modern.join("frameworks/projects/framework/bundles/de_DE/test.properties"),
        )
        .expect("modern copied bundle");
        let copied_l = std::fs::read_to_string(
            sdk_legacy.join("frameworks/projects/framework/bundles/de_DE/test.properties"),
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
