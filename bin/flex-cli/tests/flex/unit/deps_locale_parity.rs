//! `flex deps` / `flex locale` parity (FLEX-308 slice 2):
//! modern invocations against the equivalent legacy library
//! invocations (`flex_swc_deps::run` / `flex_copylocale::run`
//! with a recording stub compiler) on identical fixtures;
//! exit codes and streams must match. The deps bump keeps
//! the full `SCHEMA` account: every represented canonical
//! name is asserted present in the schema, and known
//! unrepresented names are pinned so the unrepresented set
//! stays explicit (see `tool_deps` module docs).

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use super::{exit_n, run_flex, scratch};

/// One catalog script fixture: `(name, defs, deps)`.
type ScriptSpec<'a> = (&'a str, &'a [&'a str], &'a [(&'a str, &'a str)]);

fn catalog(scripts: &[ScriptSpec<'_>]) -> String {
    let mut body = String::new();
    for (name, defs, deps) in scripts {
        let _ = writeln!(body, "    <script name=\"{name}\" mod=\"1000\">");
        for def in *defs {
            let _ = writeln!(body, "      <def id=\"{def}\" />");
        }
        for (id, ty) in *deps {
            let _ = writeln!(body, "      <dep id=\"{id}\" type=\"{ty}\" />");
        }
        body.push_str("    </script>\n");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n<versions><swc version=\"1.2\" /><flex version=\"4.16.1\" build=\"20171115\" minimumSupportedVersion=\"3.0.0\" /></versions>\n<libraries><library path=\"library.swf\">\n{body}</library></libraries>\n</swc>\n"
    )
}

fn write_swc(dir: &Path, file: &str, catalog: &str) {
    let f = std::fs::File::create(dir.join(file)).expect("swc");
    let mut zip = zip::ZipWriter::new(f);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("catalog.xml", options).expect("entry");
    zip.write_all(catalog.as_bytes()).expect("bytes");
    zip.start_file("library.swf", options).expect("entry");
    zip.write_all(b"x").expect("bytes");
    zip.finish().expect("zip");
}

/// The a -> b -> c chain in one scratch dir (tools do not
/// mutate deps inputs, so legacy and modern run in-place).
fn deps_fixture(tag: &str) -> PathBuf {
    let dir = scratch(tag);
    write_swc(
        &dir,
        "a.swc",
        &catalog(&[(
            "com/example/A",
            &["com.example.A"],
            &[("com.example.B", "i"), ("com.example.C", "s")],
        )]),
    );
    write_swc(
        &dir,
        "b.swc",
        &catalog(&[(
            "com/example/B",
            &["com.example.B"],
            &[("com.example.C", "e")],
        )]),
    );
    write_swc(
        &dir,
        "c.swc",
        &catalog(&[("com/example/C", &["com.example.C"], &[])]),
    );
    std::fs::write(dir.join("empty.xml"), "<flex-config>\n</flex-config>\n").expect("config");
    // The seeded defaults reference ${flexlib}/localFonts.ser
    // and the spark.css theme; both must resolve at commit.
    let frameworks = dir.join("frameworks");
    std::fs::create_dir_all(frameworks.join("themes/Spark")).expect("theme dir");
    std::fs::write(frameworks.join("localFonts.ser"), b"").expect("localFonts");
    std::fs::write(frameworks.join("themes/Spark/spark.css"), b"").expect("theme");
    dir
}

fn comma_paths(dir: &Path, files: &[&str]) -> String {
    files
        .iter()
        .map(|f| dir.join(f).display().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn run_legacy_deps(legacy: &[String]) -> (i32, String, String) {
    let args: Vec<std::ffi::OsString> = legacy.iter().map(std::ffi::OsString::from).collect();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let mut inv = flex_cli_kit::Invocation::new(args, &mut out, &mut err);
    let code = flex_swc_deps::run(&mut inv).as_i32();
    (
        code,
        String::from_utf8(out).expect("utf8"),
        String::from_utf8(err).expect("utf8"),
    )
}

#[test]
fn deps_chain_matches_legacy() {
    let dir = deps_fixture("deps-chain");
    let libs = comma_paths(&dir, &["a.swc", "b.swc", "c.swc"]);
    let empty = dir.join("empty.xml").display().to_string();
    let flexlib = dir.join("frameworks");
    let (code_l, out_l, err_l) = run_legacy_deps(&[
        format!("+flexlib={}", flexlib.display()),
        format!("-load-config={empty}"),
        format!("-compiler.library-path={libs}"),
    ]);
    let (code_m, out_m, err_m) = run_flex(&[
        "deps".into(),
        "--flexlib".into(),
        flexlib.to_string_lossy().into_owned(),
        "--load-config".into(),
        empty,
        "--library-path".into(),
        libs,
    ]);
    assert_eq!(
        exit_n(code_m),
        u32::try_from(code_l).unwrap_or(99),
        "stderr: {err_m}"
    );
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    assert!(
        out_m.contains("a.swc:\n"),
        "dump: {out_m}\nlegacy out: {out_l}\nlegacy err: {err_l}"
    );
}

#[test]
fn deps_show_and_types_match_legacy() {
    let dir = deps_fixture("deps-show");
    let libs = comma_paths(&dir, &["a.swc", "b.swc", "c.swc"]);
    let empty = dir.join("empty.xml").display().to_string();
    let flexlib = dir.join("frameworks");
    let (code_l, out_l, err_l) = run_legacy_deps(&[
        format!("+flexlib={}", flexlib.display()),
        format!("-load-config={empty}"),
        format!("-compiler.library-path={libs}"),
        "-dependency.show-external-classes=true".into(),
        "-dependency.show-types=true".into(),
    ]);
    let (code_m, out_m, err_m) = run_flex(&[
        "deps".into(),
        "--flexlib".into(),
        flexlib.to_string_lossy().into_owned(),
        "--load-config".into(),
        empty,
        "--library-path".into(),
        libs,
        "--show-external-classes".into(),
        "--show-types".into(),
    ]);
    assert_eq!(
        exit_n(code_m),
        u32::try_from(code_l).unwrap_or(99),
        "stderr: {err_m}"
    );
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
}

#[test]
fn deps_json_mode() {
    let dir = deps_fixture("deps-json");
    let libs = comma_paths(&dir, &["a.swc", "b.swc", "c.swc"]);
    let empty = dir.join("empty.xml").display().to_string();
    let (code, out, err) = run_flex(&[
        "deps".into(),
        "--json".into(),
        "--flexlib".into(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--show-external-classes".into(),
        "--load-config".into(),
        empty,
        "--library-path".into(),
        libs,
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json stdout");
    assert_eq!(value["tool"], "deps");
    assert_eq!(value["success"], true);
    let swcs = value["swcs"].as_array().expect("swcs array");
    assert_eq!(swcs.len(), 3, "json: {out}");
    let a = swcs
        .iter()
        .find(|s| s["path"].as_str().is_some_and(|p| p.ends_with("a.swc")))
        .expect("a.swc entry");
    let deps = a["dependencies"].as_array().expect("a deps");
    assert!(
        deps.iter()
            .any(|d| d["path"].as_str().is_some_and(|p| p.ends_with("b.swc"))),
        "a deps: {deps:?}"
    );
}

#[test]
fn deps_help_and_translate() {
    let (code, out, err) = run_flex(&["deps".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: flex deps"), "stdout: {out}");
    for flag in ["--library-path", "--show-types", "--json", "--load-config"] {
        assert!(out.contains(flag), "help missing {flag}: {out}");
    }
    assert!(flex_cli::flex::translate(&["deps".to_string()]).is_err());
}

/// Canonical names the modern surface exposes (the
/// `tool_deps::legacy_argv` mapping); each must exist in the
/// legacy schema (or be an invocation token), and the known
/// unrepresented names must stay unrepresented.
#[test]
fn deps_schema_account() {
    let represented = [
        "flexlib",
        "configname",
        "target-player",
        "load-config",
        "compiler.library-path",
        "compiler.external-library-path",
        "compiler.source-path",
        "compiler.locale",
        "compiler.theme",
        "compiler.include-libraries",
        "runtime-shared-library-path",
        "static-link-runtime-shared-libraries",
        "dependency.show-external-classes",
        "dependency.show-types",
        "dependency.types",
        "dependency.show-swcs",
        "dependency.minimize-dependency-set",
        "warnings",
        "dump-config",
    ];
    let schema_names: Vec<&str> = flex_swc_deps::config::SCHEMA
        .iter()
        .map(|row| row.0)
        .collect();
    for name in represented {
        // flexlib/configname are invocation tokens, not schema vars.
        if matches!(name, "flexlib" | "configname") {
            continue;
        }
        assert!(
            schema_names.contains(&name),
            "represented {name} not in swcdepends SCHEMA"
        );
    }
    // Spot-pin the unrepresented remainder (full enumeration
    // in docs/workflow/modern-cli.md): vars accepted by the
    // legacy parser (and reachable via --load-config files)
    // but not exposed as modern flags.
    for name in [
        "benchmark",
        "compiler.debug",
        "compiler.optimize",
        "compiler.strict",
        "compiler.define",
        "frames.frame",
        "output",
        "file-specs",
        "compiler.keep-generated-actionscript",
        "default-size",
        "tools-locale",
    ] {
        assert!(
            schema_names.contains(&name),
            "schema changed: {name} gone (update the unrepresented list)"
        );
        assert!(
            !represented.contains(&name),
            "{name} unexpectedly represented (update docs)"
        );
    }
}

// ---------------------------------------------------------------------------
// locale
// ---------------------------------------------------------------------------

fn run_legacy_copylocale(sdk: &Path, src: &str, dst: &str) -> (i32, String, String) {
    let args: Vec<std::ffi::OsString> =
        vec![std::ffi::OsString::from(src), std::ffi::OsString::from(dst)];
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let env = flex_cli_kit::Env::default().with_var("FLEX_HOME", sdk.as_os_str());
    let mut inv = flex_cli_kit::Invocation::with_env(args, &mut out, &mut err, env);
    let mut stub =
        |_args: &[String], _out: &mut dyn std::io::Write, _err: &mut dyn std::io::Write| {};
    let code = flex_copylocale::run(&mut inv, &mut stub).as_i32();
    (
        code,
        String::from_utf8(out).expect("utf8"),
        String::from_utf8(err).expect("utf8"),
    )
}

#[test]
fn locale_missing_projects_dir_matches_legacy_trace() {
    let sdk = scratch("locale-empty");
    let (code_l, out_l, err_l) = run_legacy_copylocale(&sdk, "en_US", "de_DE");
    let (code_m, out_m, err_m) = run_flex(&[
        "locale".into(),
        "en_US".into(),
        "de_DE".into(),
        "--flexlib".into(),
        sdk.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99));
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    assert_eq!(exit_n(code_m), 1);
    assert!(err_m.contains("CopyLocale.java:142"), "stderr: {err_m}");
}

#[test]
fn locale_missing_source_dir_matches_legacy() {
    let sdk = scratch("locale-nosrc");
    // One project with a bundles dir but no en_US inside.
    std::fs::create_dir_all(sdk.join("frameworks/projects/framework/bundles")).expect("mkdir");
    let (code_l, out_l, err_l) = run_legacy_copylocale(&sdk, "en_US", "de_DE");
    let (code_m, out_m, err_m) = run_flex(&[
        "locale".into(),
        "en_US".into(),
        "de_DE".into(),
        "--flexlib".into(),
        sdk.to_string_lossy().into_owned(),
        "--diagnostics-format=text".into(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99));
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    assert!(err_m.contains("does not exist"), "stderr: {err_m}");
}

#[test]
fn locale_copy_happy_path() {
    let sdk = scratch("locale-copy");
    let bundles = sdk.join("frameworks/projects/framework/bundles");
    let src_dir = bundles.join("en_US");
    std::fs::create_dir_all(&src_dir).expect("mkdir src");
    std::fs::write(src_dir.join("test.properties"), "hello=Hello\n").expect("properties");
    let (code, _out, _err) = run_flex(&[
        "locale".into(),
        "en_US".into(),
        "de_DE".into(),
        "--flexlib".into(),
        sdk.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code), 0);
    let copied = bundles.join("de_DE/test.properties");
    assert_eq!(
        std::fs::read_to_string(&copied).expect("copied bundle"),
        "hello=Hello\n"
    );
}

#[test]
fn locale_help_and_translate() {
    let (code, out, err) = run_flex(&["locale".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: flex locale"), "stdout: {out}");
    assert!(out.contains("--flexlib"), "stdout: {out}");
    assert!(
        flex_cli::flex::translate(&[
            "locale".to_string(),
            "en_US".to_string(),
            "de_DE".to_string(),
        ])
        .is_err()
    );
}
