//! `flex.toml` schema tests: parse/validation errors, defaults merging
//! and the exact argv a resolved target compiles with. End-to-end run
//! tests live in `project_toml_run`.

use std::path::Path;

use flex_compiler::mxmlc::cli::project::{compc_argv, compile_one_argv, parse_project_str};

#[test]
fn schema_merges_defaults_under_target() {
    let text = "\
[project]\nname = \"demo\"\n\n[compiler]\ndebug = false\nsource-path = [\"src\"]\nstrict = true\n\n[[target]]\nname = \"lib\"\nkind = \"library\"\nmain = \"src/Lib.as\"\noutput = \"bin/Lib.swc\"\ncompiler = { debug = true, source-path = [\"extra\"] }\n";
    let file = parse_project_str(text).expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    assert_eq!(targets.len(), 1);
    let target = &targets[0];
    assert_eq!(target.kind.as_str(), "library");
    assert_eq!(target.main, "/proj/src/Lib.as");
    assert_eq!(target.output.as_deref(), Some("/proj/bin/Lib.swc"));
    // Scalar: target wins. List: defaults then target (Java merge).
    assert_eq!(target.compiler.debug, Some(true));
    assert_eq!(target.compiler.strict, Some(true));
    assert_eq!(
        target.compiler.source_path,
        vec!["/proj/src".to_string(), "/proj/extra".to_string()]
    );
}

#[test]
fn compile_one_argv_is_the_equivalent_flag_invocation() {
    let text = "\
[compiler]\nuse-network = false\ndefault-size = [800, 600]\ndefault-frame-rate = 30\nload-config = [\"extra.xml\"]\nframes = [{ label = \"extra\", classes = [\"Foo\", \"Bar\"] }]\n\n[[target]]\nmain = \"TinyMain.as\"\noutput = \"out.swf\"\n";
    let file = parse_project_str(text).expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    assert_eq!(
        compile_one_argv(&targets[0]),
        vec![
            "--load-config=/proj/extra.xml",
            "--use-network=false",
            "--default-size=800,600",
            "--default-frame-rate=30",
            "--frames.frame=extra,Foo,Bar",
            "--output=/proj/out.swf",
            "/proj/TinyMain.as",
        ]
    );
}

/// FLEX-74 slice 15: `[compiler] benchmark` /
/// `benchmark-compiler-details` merge (target wins) and render as
/// CLI scalars in the target argv (slice 13's project-mode drop
/// closed); absent fields render nothing.
#[test]
fn benchmark_fields_merge_and_render_in_argv() {
    let text = "\
[compiler]\nbenchmark = true\nbenchmark-compiler-details = 1\n\n[[target]]\nmain = \"TinyMain.as\"\ncompiler = { benchmark-compiler-details = 5 }\n";
    let file = parse_project_str(text).expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    assert_eq!(targets[0].compiler.benchmark, Some(true));
    assert_eq!(targets[0].compiler.benchmark_compiler_details, Some(5));
    let argv = compile_one_argv(&targets[0]);
    assert!(
        argv.contains(&"--benchmark=true".to_string()),
        "argv: {argv:?}"
    );
    assert!(
        argv.contains(&"--benchmark-compiler-details=5".to_string()),
        "argv: {argv:?}"
    );
    // Absent in a bare project: no benchmark flags synthesized.
    let bare = parse_project_str("[[target]]\nmain = \"TinyMain.as\"\n").expect("parse");
    let bare_targets = bare.resolved_targets(Path::new("/proj"));
    let bare_argv = compile_one_argv(&bare_targets[0]);
    assert!(
        bare_argv.iter().all(|a| !a.contains("benchmark")),
        "argv: {bare_argv:?}"
    );
}

#[test]
fn unknown_key_is_hard_error_naming_key_with_line() {
    let text = "[project]\nname = \"x\"\n\n[[target]]\nmain = \"TinyMain.as\"\nbogus-key = 1\n";
    let error = parse_project_str(text).expect_err("unknown key");
    assert!(error.message.contains("bogus-key"), "{}", error.message);
    assert_eq!(error.line, Some(6));
    // Nested compiler table and root get the same treatment.
    let nested = "[[target]]\nmain = \"TinyMain.as\"\ncompiler = { bogus = 1 }\n";
    let error = parse_project_str(nested).expect_err("unknown nested key");
    assert!(error.message.contains("bogus"), "{}", error.message);
    let root = "wat = 1\n";
    let error = parse_project_str(root).expect_err("unknown root key");
    assert!(error.message.contains("wat"), "{}", error.message);
}

#[test]
fn type_error_carries_toml_line() {
    let text = "[compiler]\ndebug = \"yes\"\n\n[[target]]\nmain = \"TinyMain.as\"\n";
    let error = parse_project_str(text).expect_err("type error");
    assert!(error.message.contains("boolean"), "{}", error.message);
    assert_eq!(error.line, Some(2));
}

#[test]
fn structural_validation_rejects_duplicates_and_bad_frames() {
    let dup_name =
        "[[target]]\nname = \"a\"\nmain = \"A.as\"\n[[target]]\nname = \"a\"\nmain = \"B.as\"\n";
    let error = parse_project_str(dup_name).expect_err("dup name");
    assert!(
        error.message.contains("duplicate target name 'a'"),
        "{}",
        error.message
    );
    let dup_output = "[[target]]\nmain = \"A.as\"\noutput = \"x.swf\"\n[[target]]\nmain = \"B.as\"\noutput = \"x.swf\"\n";
    let error = parse_project_str(dup_output).expect_err("dup output");
    assert!(
        error.message.contains("duplicate target output 'x.swf'"),
        "{}",
        error.message
    );
    let bad_frame =
        "[compiler]\nframes = [{ label = \"x\", classes = [] }]\n[[target]]\nmain = \"A.as\"\n";
    let error = parse_project_str(bad_frame).expect_err("bad frame");
    assert!(
        error.message.contains("at least one class"),
        "{}",
        error.message
    );
    let bad_size = "[compiler]\ndefault-size = [800]\n[[target]]\nmain = \"A.as\"\n";
    let error = parse_project_str(bad_size).expect_err("bad size");
    assert!(error.message.contains("default-size"), "{}", error.message);
}

/// Slice 3a (map item 8): `flex.toml` carries `jobs` like any
/// other scalar — integer, numeric-string, and `"auto"` forms
/// merge (target over `[compiler]`) and reach the driver argv as
/// `--jobs=…`, resolving to the same `effective_jobs()` as the
/// equivalent CLI flag. (CLI-beats-project is pinned end-to-end
/// in `project_toml_run`.)
/// Slice 2: a library target's compc argv carries the compc-supported
/// subset (mxmlc-only options dropped), the explicit output, and the
/// `-include-classes` root derived from the matching source-path root.
#[test]
fn library_argv_is_compc_shaped() {
    let text = "\
[compiler]\nsource-path = [\"src\"]\nuse-network = false\ndebug = true\ntheme = [\"t.css\"]\n\n[[target]]\nname = \"lib\"\nkind = \"library\"\nmain = \"src/com/acme/Foo.as\"\noutput = \"bin/Foo.swc\"\n";
    let file = parse_project_str(text).expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    let argv = compc_argv(&targets[0]);
    assert!(
        argv.iter().any(|a| a == "--output=/proj/bin/Foo.swc"),
        "{argv:?}"
    );
    assert!(
        argv.iter().any(|a| a == "--include-classes=com.acme.Foo"),
        "{argv:?}"
    );
    assert!(
        argv.iter().any(|a| a == "--source-path=/proj/src"),
        "{argv:?}"
    );
    assert!(argv.iter().any(|a| a == "--debug=true"), "{argv:?}");
    for dropped in ["--use-network", "--theme"] {
        assert!(!argv.iter().any(|a| a.starts_with(dropped)), "{argv:?}");
    }
    // No source-path root contains main: parent dir is added as the
    // root and the output derives `<main>.swc`.
    let file =
        parse_project_str("[[target]]\nkind = \"library\"\nmain = \"Lib.as\"\n").expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    let argv = compc_argv(&targets[0]);
    assert!(
        argv.iter().any(|a| a == "--output=/proj/Lib.swc"),
        "{argv:?}"
    );
    assert!(
        argv.iter().any(|a| a == "--include-classes=Lib"),
        "{argv:?}"
    );
    assert!(argv.iter().any(|a| a == "--source-path=/proj"), "{argv:?}");
}

#[test]
fn jobs_key_merges_and_reaches_effective_jobs() {
    use flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;

    let effective = |text: &str| {
        let file = parse_project_str(text).expect("parse project");
        let targets = file.resolved_targets(Path::new("/proj"));
        let argv = compile_one_argv(&targets[0]);
        let parsed = MxmlcArgs::parse_compat(&argv).expect("argv parses");
        (
            targets[0].compiler.jobs.clone(),
            argv,
            parsed.compiler.effective_jobs(),
        )
    };

    // Integer form.
    let (jobs, argv, want) = effective(
        "[compiler]\njobs = 4\n\n[[target]]\nmain = \"TinyMain.as\"\noutput = \"out.swf\"\n",
    );
    assert_eq!(jobs.as_deref(), Some("4"));
    assert!(argv.iter().any(|a| a == "--jobs=4"), "{argv:?}");
    assert_eq!(want, 4);

    // Numeric-string form.
    let (jobs, argv, want) =
        effective("[compiler]\njobs = \"3\"\n\n[[target]]\nmain = \"TinyMain.as\"\n");
    assert_eq!(jobs.as_deref(), Some("3"));
    assert!(argv.iter().any(|a| a == "--jobs=3"), "{argv:?}");
    assert_eq!(want, 3);

    // `"auto"` form resolves to available parallelism, like the
    // bare CLI flag.
    let auto = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let (jobs, argv, want) =
        effective("[compiler]\njobs = \"auto\"\n\n[[target]]\nmain = \"TinyMain.as\"\n");
    assert_eq!(jobs.as_deref(), Some("auto"));
    assert!(argv.iter().any(|a| a == "--jobs=auto"), "{argv:?}");
    assert_eq!(want, auto);

    // Per-target table wins over `[compiler]` defaults.
    let (jobs, argv, want) = effective(
        "[compiler]\njobs = 2\n\n[[target]]\nmain = \"TinyMain.as\"\ncompiler = { jobs = 4 }\n",
    );
    assert_eq!(jobs.as_deref(), Some("4"));
    assert!(argv.iter().any(|a| a == "--jobs=4"), "{argv:?}");
    assert_eq!(want, 4);

    // Absent stays absent (serial baseline; no flag emitted).
    let file = parse_project_str("[[target]]\nmain = \"TinyMain.as\"\n").expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    assert_eq!(targets[0].compiler.jobs, None);
    assert!(
        !compile_one_argv(&targets[0])
            .iter()
            .any(|a| a.starts_with("--jobs")),
        "no jobs flag when unset"
    );
}
