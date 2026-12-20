//! `ashworks.toml` project layer: schema parsing with span
//! errors, discovery, CLI-over-project precedence, per-target
//! output resolution, and the `convert-config` delegation.
//! Parse/discovery rows use the public `flex_cli::flex::project` API;
//! run rows go through `flex_cli::flex::run` on hermetic scratch
//! fixtures (same minimal config the other suites use).

use std::path::Path;
use std::sync::Mutex;

use super::{exit_n, fixture_config, run_flex, run_flex_strs, scratch, write_file};
use flex_cli::flex::project::{discover_project_from, parse_project_str};

/// Serializes the chdir tests (the process cwd is shared state
/// under a plain test runner; nextest isolates per test anyway).
static CWD_LOCK: Mutex<()> = Mutex::new(());

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

/// Project header pointing at the hermetic frameworks dir + the
/// shared minimal config — the same `[project] flexlib` /
/// `[compiler] load-config` shape pipeline project files use.
fn project_header(dir: &Path) -> String {
    format!(
        "[project]\nflexlib = \"{}\"\n\n[compiler]\nload-config = [\"{}\"]\n",
        dir.join("frameworks").display(),
        fixture_config().display()
    )
}

fn valid_text() -> &'static str {
    "\
[project]\nname = \"demo\"\nflexlib = \"/fw\"\nconfigname = \"flex\"\n\n\
[compiler]\nsource-path = [\"src\"]\nlibrary-path = [\"libs\"]\nexternal-library-path = [\"ext\"]\n\
locale = [\"en_US\"]\ntheme = [\"t.css\"]\nnamespace = [\"http://e/a,manifest.xml\"]\n\
include-resource-bundles = [\"bundle1\"]\nrsl-domain = [\"a.swc,current\"]\n\
runtime-shared-library-path = [\"a.swc,http://e/a.swf\"]\nruntime-shared-libraries = [\"http://e/b.swf\"]\n\
defines = [\"NS::name,value\"]\nexterns = [\"Foo\"]\nincludes = [\"Bar\"]\n\
static-link-runtime-shared-libraries = true\ninclude-inheritance-dependencies-only = true\nbenchmark = false\nresource-bundle-list = \"bundles.txt\"\n\
link-report = \"report.txt\"\ndiagnostics-format = \"json\"\nswf-version = 38\ndebug = false\n\
default-size = [800, 600]\njobs = 4\n\n\
[[target]]\nname = \"app\"\nkind = \"library\"\nmain = \"src/Main.as\"\noutput = \"bin/app.swc\"\n\
compiler = { debug = true, source-path = [\"extra\"] }\n"
}

#[test]
fn parse_valid_document_covers_flex_surface() {
    let file = parse_project_str(valid_text()).expect("valid ashworks.toml parses");
    assert_eq!(file.project.name.as_deref(), Some("demo"));
    assert_eq!(file.project.configname.as_deref(), Some("flex"));
    assert_eq!(file.compiler.source_path, ["src"]);
    assert_eq!(file.compiler.external_library_path, ["ext"]);
    assert_eq!(file.compiler.include_resource_bundles, ["bundle1"]);
    assert_eq!(file.compiler.rsl_domain, ["a.swc,current"]);
    assert_eq!(file.compiler.defines, ["NS::name,value"]);
    assert_eq!(file.compiler.link_report.as_deref(), Some("report.txt"));
    assert_eq!(file.compiler.diagnostics_format.as_deref(), Some("json"));
    assert_eq!(file.compiler.swf_version, Some(38));
    assert_eq!(file.compiler.default_size, Some(vec![800, 600]));
    assert_eq!(file.compiler.jobs.as_deref(), Some("4"));
}

#[test]
fn parse_valid_target_fields() {
    let file = parse_project_str(valid_text()).expect("valid ashworks.toml parses");
    let target = &file.targets[0];
    assert_eq!(target.name.as_deref(), Some("app"));
    assert_eq!(target.kind.as_str(), "library");
    assert_eq!(target.compiler.debug, Some(true));
}

#[test]
fn resolution_merges_and_resolves_paths() {
    // Target scalars win, lists concatenate defaults-first,
    // paths resolve against the project dir.
    let file = parse_project_str(valid_text()).expect("valid ashworks.toml parses");
    let base = scratch("parse-resolve");
    let resolved = file.resolved_targets(&base);
    let compiler = &resolved[0].compiler;
    assert_eq!(compiler.debug, Some(true), "target scalar wins");
    assert_eq!(
        compiler.source_path,
        [
            base.join("src").to_string_lossy().into_owned(),
            base.join("extra").to_string_lossy().into_owned(),
        ],
        "lists concatenate defaults-first, resolved against project dir"
    );
    assert_eq!(
        resolved[0].output.as_deref(),
        Some(base.join("bin/app.swc").to_string_lossy().as_ref()),
    );
    assert_eq!(compiler.static_link_runtime_shared_libraries, Some(true));
    assert_eq!(compiler.include_inheritance_dependencies_only, Some(true));
    assert_eq!(compiler.benchmark, Some(false));
    assert_eq!(
        compiler.resource_bundle_list.as_deref(),
        Some(base.join("bundles.txt").to_string_lossy().as_ref())
    );
}

#[test]
fn unknown_key_error_carries_key_span() {
    let text = "[compiler]\nbogus = 1\n";
    let err = parse_project_str(text).expect_err("unknown key rejected");
    assert!(
        err.message.contains("unknown key 'bogus' in [compiler]"),
        "message: {}",
        err.message
    );
    assert_eq!(err.line, Some(2), "line: {err:?}");
    assert_eq!(err.column, Some(1), "column: {err:?}");
    let span = err.span.expect("span present");
    assert_eq!(&text[span], "bogus", "span points at the key token");
}

#[test]
fn unknown_target_key_error_carries_span() {
    let text = "[[target]]\nmain = \"A.as\"\nwats = 1\n";
    let err = parse_project_str(text).expect_err("unknown target key rejected");
    assert!(
        err.message.contains("unknown key 'wats' in [[target]]"),
        "message: {}",
        err.message
    );
    assert_eq!(err.line, Some(3), "line: {err:?}");
    assert_eq!(&text[err.span.expect("span present")], "wats");
}

#[test]
fn type_error_carries_value_span_line() {
    let text = "[compiler]\ndebug = \"yes\"\n";
    let err = parse_project_str(text).expect_err("string for bool rejected");
    assert_eq!(err.line, Some(2), "line: {err:?}");
    let span = err.span.expect("span present");
    let line_start = text.find("debug").expect("debug line");
    let line_end = text[line_start..]
        .find('\n')
        .map_or(text.len(), |n| line_start + n);
    assert!(
        span.start >= line_start && span.start < line_end,
        "span {span:?} starts on the debug line [{line_start}, {line_end})"
    );
}

#[test]
fn validation_errors_carry_key_lines() {
    let size = parse_project_str("[compiler]\ndefault-size = [800]\n")
        .expect_err("one-element default-size rejected");
    assert!(
        size.message
            .contains("'default-size' must be [width, height]"),
        "message: {}",
        size.message
    );
    assert_eq!(size.line, Some(2), "line: {size:?}");

    let format = parse_project_str("[compiler]\ndiagnostics-format = \"yaml\"\n")
        .expect_err("bad diagnostics-format rejected");
    assert!(
        format
            .message
            .contains("'diagnostics-format' must be one of"),
        "message: {}",
        format.message
    );
    assert_eq!(format.line, Some(2), "line: {format:?}");

    let dup = parse_project_str(
        "[[target]]\nname = \"app\"\nmain = \"A.as\"\n\n[[target]]\nname = \"app\"\nmain = \"B.as\"\n",
    )
    .expect_err("duplicate target name rejected");
    assert!(
        dup.message.contains("duplicate target name 'app'"),
        "message: {}",
        dup.message
    );
    assert!(dup.span.is_some(), "duplicate carries a span: {dup:?}");
}

#[test]
fn discovery_walks_ancestors_nearest_wins() {
    let dir = scratch("discover");
    write_file(&dir, "ashworks.toml", "[project]\n");
    let deep = write_file(&dir, "sub/deeper/.keep", "");
    assert_eq!(
        discover_project_from(deep.parent().unwrap()),
        Some(dir.join("ashworks.toml")),
        "ancestor ashworks.toml found from a nested dir"
    );
    write_file(&dir, "sub/ashworks.toml", "[project]\n");
    assert_eq!(
        discover_project_from(deep.parent().unwrap()),
        Some(dir.join("sub/ashworks.toml")),
        "nearest ashworks.toml wins"
    );
}

#[test]
fn cli_link_report_overrides_project_link_report() {
    let dir = scratch("precedence-link-report");
    std::fs::create_dir_all(dir.join("frameworks")).expect("mkdir frameworks");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.to_string_lossy().into_owned();
    // Flex-only TOML key (the pipeline schema rejects it): the
    // project layer resolves it against the project directory.
    let toml = format!(
        "{}link-report = \"toml-report.txt\"\n",
        project_header(&dir)
    );
    let project = write_file(&dir, "ashworks.toml", &toml);
    let project_arg = project.to_string_lossy().into_owned();

    let args = to_owned(&["build", "--project", &project_arg, &src_arg]);
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 0, "project build stderr: {err}");
    assert!(
        dir.join("toml-report.txt").is_file(),
        "TOML link-report written next to the project file"
    );

    std::fs::remove_file(dir.join("toml-report.txt")).expect("remove report");
    std::fs::remove_file(dir.join("Solo.swf")).expect("remove swf");
    let cli_report = dir.join("cli-report.txt").to_string_lossy().into_owned();
    let args = to_owned(&[
        "build",
        "--project",
        &project_arg,
        "--link-report",
        &cli_report,
        &src_arg,
    ]);
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 0, "CLI override build stderr: {err}");
    assert!(dir.join("cli-report.txt").is_file(), "CLI link-report wins");
    assert!(
        !dir.join("toml-report.txt").exists(),
        "project link-report dropped when CLI sets it"
    );
}

#[test]
fn target_output_resolves_against_project_dir() {
    let dir = scratch("target-output");
    std::fs::create_dir_all(dir.join("frameworks")).expect("mkdir frameworks");
    std::fs::create_dir_all(dir.join("bin")).expect("mkdir bin");
    write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let toml = format!(
        "{}\n[[target]]\nmain = \"Solo.as\"\noutput = \"bin/app.swf\"\n",
        project_header(&dir)
    );
    let project = write_file(&dir, "ashworks.toml", &toml);
    let project_arg = project.to_string_lossy().into_owned();
    let (code, _out, err) = run_flex(&to_owned(&["build", "--project", &project_arg]));
    assert_eq!(exit_n(code), 0, "target build stderr: {err}");
    assert!(dir.join("bin/app.swf").is_file(), "target output written");
}

#[test]
fn invalid_project_file_is_flex_error_exit2() {
    let dir = scratch("invalid-project");
    write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let project = write_file(&dir, "ashworks.toml", "[compiler]\nbogus = 1\n");
    let project_arg = project.to_string_lossy().into_owned();
    let src_arg = dir.join("Solo.as").to_string_lossy().into_owned();
    let (code, out, err) = run_flex(&to_owned(&["build", "--project", &project_arg, &src_arg]));
    assert_eq!(exit_n(code), 2, "stdout: {out}");
    assert!(out.is_empty(), "no StartMessage on the flex surface: {out}");
    assert!(
        err.contains("(2:1): error: unknown key 'bogus'"),
        "span-rendered flex diagnostic: {err}"
    );
    assert!(
        err.contains(&project_arg),
        "diagnostic names the project path: {err}"
    );
}

#[test]
fn discovered_project_applies_with_positional_and_no_project_opts_out() {
    let _guard = CWD_LOCK.lock().expect("cwd lock");
    let dir = scratch("discovery-run");
    std::fs::create_dir_all(dir.join("frameworks")).expect("mkdir frameworks");
    std::fs::create_dir_all(dir.join("sub")).expect("mkdir sub");
    write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    // Defaults-only project (flex-only key proves the flex layer
    // consumed the discovered file, not the pipeline's).
    let toml = format!(
        "{}link-report = \"disc-report.txt\"\n",
        project_header(&dir)
    );
    write_file(&dir, "ashworks.toml", &toml);
    let original = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(dir.join("sub")).expect("chdir sub");
    let fw = dir.join("frameworks").to_string_lossy().into_owned();
    let cfg = fixture_config().to_string_lossy().into_owned();
    let (code, _out, err) = run_flex_strs(&[
        "build",
        "--flexlib",
        &fw,
        "--load-config",
        &cfg,
        "../Solo.as",
    ]);
    assert_eq!(exit_n(code), 0, "discovered build stderr: {err}");
    assert!(
        dir.join("disc-report.txt").is_file(),
        "discovered ashworks.toml defaults applied with a positional target"
    );

    std::fs::remove_file(dir.join("disc-report.txt")).expect("remove report");
    std::fs::remove_file(dir.join("Solo.swf")).expect("remove swf");
    let (code, _out, err) = run_flex_strs(&[
        "build",
        "--no-project",
        "--flexlib",
        &fw,
        "--load-config",
        &cfg,
        "../Solo.as",
    ]);
    std::env::set_current_dir(&original).expect("restore cwd");
    assert_eq!(exit_n(code), 0, "--no-project build stderr: {err}");
    assert!(
        !dir.join("disc-report.txt").exists(),
        "--no-project disables discovery"
    );
}

#[test]
fn convert_config_translate_row() {
    let argv = flex_cli::flex::translate(&to_owned(&[
        "convert-config",
        "--convert-config=a.xml",
        "--convert-config",
        "b.xml",
        "-o",
        "out.toml",
        "--convert-main=Main.as",
        "--convert-kind=library",
        "--flexlib=/fw",
    ]))
    .expect("convert-config translates");
    assert_eq!(
        argv,
        [
            "--convert-config=a.xml",
            "--convert-config=b.xml",
            "--output=out.toml",
            "--convert-main=Main.as",
            "--convert-kind=library",
            "--flexlib=/fw",
        ]
    );
}

#[test]
fn convert_config_end_to_end_writes_parseable_flex_toml() {
    let dir = scratch("convert-run");
    let out = dir.join("out.toml");
    let out_arg = out.to_string_lossy().into_owned();
    let input_arg = fixture_config().to_string_lossy().into_owned();
    let (code, _stdout, err) = run_flex(&to_owned(&[
        "convert-config",
        "--convert-config",
        &input_arg,
        "-o",
        &out_arg,
    ]));
    assert_eq!(exit_n(code), 0, "convert stderr: {err}");
    let text = std::fs::read_to_string(&out).expect("converted ashworks.toml written");
    let file = parse_project_str(&text).expect("converted ashworks.toml parses in the flex layer");
    assert_eq!(file.compiler.target_player.as_deref(), Some("27.0"));
    assert_eq!(file.compiler.swf_version, Some(38));
    assert_eq!(file.compiler.locale, ["en_US"]);
}
