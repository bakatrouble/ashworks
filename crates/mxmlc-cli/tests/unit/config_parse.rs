//! `MxmlcArgs` parse tests (FLEX-152 slices 2/3a): definitions live in
//! `mxmlc-cli`/`flex-config` and are the *only* definition, so the
//! slice-1 argv-matrix equivalence expectations are pinned directly
//! against `MxmlcArgs::parse_compat`. Driver-level byte behavior
//! (exit codes, stderr) is covered by the `cli_*` suites.

use mxmlc_cli::cli::config_args::mxmlc_args::MxmlcArgs;

pub(crate) fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

fn parse_ok(raw: &[&str]) -> MxmlcArgs {
    MxmlcArgs::parse_compat(&argv(raw))
        .unwrap_or_else(|e| panic!("expected accept for {raw:?}, got: {}", e.render()))
}

fn parse_err(raw: &[&str]) {
    assert!(
        MxmlcArgs::parse_compat(&argv(raw)).is_err(),
        "expected rejection for {raw:?}"
    );
}

/// The slice-1 equivalence matrix, minus its old-`Args` oracle:
/// every row must still accept (values spot-checked below) —
/// a dropped/misspelled definition shows up as a rejection here.
const ACCEPT_CASES: &[&[&str]] = &[
    &[],
    &["Main.mxml"],
    &["--", "-weird.mxml"],
    &["--", "--locale", "a", "b"],
    &["-output=out.swf", "Main.mxml"],
    &["--output", "out.swf", "Main.mxml"],
    &["-o", "out.swf", "Main.mxml"],
    &["-o=out.swf", "Main.mxml"],
    &["-target-player", "27.0", "Main.mxml"],
    &["--target-player=27.0", "--swf-version=20", "Main.mxml"],
    &[
        "--dump-config=dump.xml",
        "--link-report=link.txt",
        "Main.mxml",
    ],
    &["--target=src/A.mxml=bin/A.swf", "--target=src/B.mxml"],
    &["--debug", "Main.mxml"],
    &["-debug=false", "Main.mxml"],
    &["-compiler.debug", "Main.mxml"],
    &["--compiler.optimize=true", "Main.mxml"],
    &["-strict=false", "-accessible", "Main.mxml"],
    &["--as3", "--es=false", "--warnings=false", "Main.mxml"],
    &["--benchmark", "--compiler.mobile=true", "Main.mxml"],
    &["-compiler.incremental", "--compiler.doc=false", "Main.mxml"],
    &["--check", "Main.mxml"],
    &["--check=true", "Main.mxml"],
    &["--check=false", "Main.mxml"],
    &["--check", "false", "Main.mxml"],
    &[
        "--diagnostics-format=json",
        "--diagnostics-output=out.json",
        "Main.mxml",
    ],
    &["-diagnostics-format=sarif", "Main.mxml"],
    &["--diagnostics-format=text", "Main.mxml"],
    &["--locale=en_US,ja_JP", "--locale=fr_FR", "Main.mxml"],
    &["-locale", "en_US", "Main.mxml"],
    &["-source-path=a,b", "-source-path", "c", "Main.mxml"],
    &["-compiler.source-path=x", "Main.mxml"],
    &["--source-path=", "Main.mxml"],
    &["--theme=t.css", "-theme", "u.css", "Main.mxml"],
    &["-namespace=u,m", "--namespace=u2,m2", "Main.mxml"],
    &["--externs=a.B,c.D", "--includes=E", "Main.mxml"],
    &[
        "-compiler.library-path=libs",
        "-l",
        "shortlibs",
        "Main.mxml",
    ],
    &["--compiler.external-library-path=ext", "Main.mxml"],
    &["--compiler.locale=ja_JP", "Main.mxml"],
    &["--compiler.keep-as3-metadata=A,B", "Main.mxml"],
    &["--version", "Main.mxml"],
    &["--help"],
    &["--help", "xyz"],
    &["-help", "xyz"],
    &["--flexlib=/opt/fx", "--configname=flex", "Main.mxml"],
    &["+flexlib=/opt/fx", "Main.mxml"],
    &["+flexlib", "/opt/fx", "Main.mxml"],
    &["+configname=air", "Main.mxml"],
    &["--load-config=a.xml", "--load-config=b.xml", "Main.mxml"],
    &["-load-config+=a.xml", "Main.mxml"],
    &["--project=flex.toml", "Main.mxml"],
    &["--default-size", "800", "600", "Main.mxml"],
    &["--default-size=800,600", "Main.mxml"],
    &["-default-size=800,600", "Main.mxml"],
    &["--default-script-limits", "2000", "90", "Main.mxml"],
    &["-use-network=false", "--default-frame-rate=30", "Main.mxml"],
    &["--frames.frame=extra,Foo,Bar", "Main.mxml"],
    &["-default-background-color=0xFF0000", "Main.mxml"],
    &["--runtime-shared-library-path=s.swc,u.swf", "Main.mxml"],
    &["--runtime-shared-libraries=u1,u2", "Main.mxml"],
    &["--static-link-runtime-shared-libraries=false", "Main.mxml"],
    &["--compiler.include-libraries=forced.swc", "Main.mxml"],
    &["--include-libraries=forced.swc", "Main.mxml"],
    &[
        "--include-resource-bundles=b1",
        "--resource-bundle-list=list.txt",
        "Main.mxml",
    ],
    &["--include-inheritance-dependencies-only", "Main.mxml"],
    &["--rsl-domain=s.swc,app", "Main.mxml"],
    &[
        "--optimizer.optimize=true",
        "--optimizer.passes=a,b",
        "Main.mxml",
    ],
    &["-optimizer.passes=nop-removal", "Main.mxml"],
    // Dual *single-set* spellings (`--keep` +
    // `--compiler.keep-generated-actionscript`) now reject (FLEX-161;
    // pinned in `config_alias` / `matrix_rejects`).
    &["--define=NS::x,1", "--compiler.define=NS::y,2", "Main.mxml"],
    &[
        "--metadata.title=Hi",
        "--compiler.context-root=/app",
        "Main.mxml",
    ],
    &["--tools-locale=en_US", "--projector=app.exe", "Main.mxml"],
    &[
        "--licenses.license=prod,ser",
        "--raw-metadata=<x/>",
        "Main.mxml",
    ],
    &["--compiler.mxml.compatibility-version=3.0.0", "Main.mxml"],
    &[
        "--show-actionscript-warnings=false",
        "--compiler.show-binding-warnings",
        "Main.mxml",
    ],
    // Dual show-deprecation spellings now reject (FLEX-161; see
    // `config_alias`).
    &["--incremental-cache-dir=/tmp/cache", "Main.mxml"],
    &["-jobs=4", "Main.mxml"],
    &["--jobs=2", "Main.mxml"],
    &["-j=3", "Main.mxml"],
    &["-jobs", "Main.mxml"],
    &["-j", "Main.mxml"],
    &["--jobs", "Main.mxml"],
    &["-jobs=auto", "Main.mxml"],
];

#[test]
fn matrix_accepts() {
    for raw in ACCEPT_CASES {
        let _ = parse_ok(raw);
    }
}

#[test]
fn matrix_rejects() {
    // Unknown, duplicate, missing value, bad bool/format. The two
    // former quirks (`-library-path=x`, `-compiler.theme=x.css`)
    // now accept via the leaf/dotted aliases (FLEX-161; Java
    // accepts both) — see `config_alias`.
    for raw in [
        &["--nope=1", "Main.mxml"][..],
        &["--output=a", "--output=b", "Main.mxml"][..],
        &["--output"][..],
        &["--debug=maybe", "Main.mxml"][..],
        &["--diagnostics-format=yaml", "Main.mxml"][..],
        // Attached short value is not a spelling (normalize rewrites
        // multi-char single-dash forms to unknown longs), as before.
        &["-j4", "Main.mxml"][..],
        // `PathBuf` fields reject empty values (slice 3a: this is
        // why `link-report`/`diagnostics-output` stay per-consumer
        // — compc's `String` fields accept `--link-report=`).
        &["--link-report=", "Main.mxml"][..],
        &["--diagnostics-output=", "Main.mxml"][..],
    ] {
        parse_err(raw);
    }
}

#[test]
fn jobs_spellings_and_effective_values() {
    // Port-only `-jobs` (FLEX-1; Compiler group): absent = 1,
    // bare = available parallelism, explicit = the value.
    // Range validation is the driver's (see `jobs_equivalence`).
    let absent = parse_ok(&["Main.mxml"]);
    assert_eq!(absent.compiler.jobs, None);
    assert_eq!(absent.compiler.effective_jobs(), 1);
    let auto = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    for raw in [
        &["-jobs", "Main.mxml"][..],
        &["--jobs", "Main.mxml"][..],
        &["-j", "Main.mxml"][..],
        &["-jobs=auto", "Main.mxml"][..],
    ] {
        let parsed = parse_ok(raw);
        assert_eq!(parsed.compiler.jobs.as_deref(), Some("auto"), "{raw:?}");
        assert_eq!(parsed.compiler.effective_jobs(), auto, "{raw:?}");
        assert_eq!(parsed.file_specs, vec!["Main.mxml"], "{raw:?}");
    }
    for (raw, want) in [
        (&["-jobs=4", "Main.mxml"][..], 4usize),
        (&["--jobs=2", "Main.mxml"][..], 2),
        (&["-j=3", "Main.mxml"][..], 3),
        (&["-jobs=1", "Main.mxml"][..], 1),
    ] {
        let parsed = parse_ok(raw);
        assert_eq!(parsed.compiler.effective_jobs(), want, "{raw:?}");
        assert_eq!(parsed.file_specs, vec!["Main.mxml"], "{raw:?}");
    }
    // Require-equals: space form leaves `4` a positional, bare = auto.
    let parsed = parse_ok(&["--jobs", "4", "Main.mxml"]);
    assert_eq!(parsed.compiler.jobs.as_deref(), Some("auto"));
    assert_eq!(parsed.file_specs, vec!["4", "Main.mxml"]);
    // Derive-generated layer merge carries the scalar across.
    let mut base = parse_ok(&["Main.mxml"]);
    let upper = parse_ok(&["-jobs=4", "Main.mxml"]);
    mxmlc_cli::cli::config_args::merge::merge_over(&mut base, &upper);
    assert_eq!(base.compiler.effective_jobs(), 4);
}

#[test]
fn invocation_and_plus_tokens() {
    let parsed = parse_ok(&["+flexlib=/opt/fx", "+configname=air", "Main.mxml"]);
    assert_eq!(parsed.tokens.flexlib.as_deref(), Some("/opt/fx"));
    assert_eq!(parsed.tokens.configname.as_deref(), Some("air"));
    // Bare `+flexlib` maps through normalize like the `=` form.
    let parsed = parse_ok(&["+flexlib", "/opt/fx", "Main.mxml"]);
    assert_eq!(parsed.tokens.flexlib.as_deref(), Some("/opt/fx"));
    assert!(parse_ok(&["--version"]).invocation.version);
    assert_eq!(parse_ok(&["-help", "xyz"]).invocation.help, vec!["xyz"]);
    assert!(parse_ok(&["-load-config+=a.xml", "Main.mxml"]).load_config_append());
    assert!(!parse_ok(&["--load-config=a.xml", "Main.mxml"]).load_config_append());
}

#[test]
fn bools_bare_equals_and_resolved_accessors() {
    // Bare dotted bool never eats the file-spec (require_equals).
    let parsed = parse_ok(&["-compiler.debug", "Main.mxml"]);
    assert_eq!(parsed.compiler.debug_value(), Some(true));
    assert_eq!(parsed.file_specs, vec!["Main.mxml"]);
    assert_eq!(
        parse_ok(&["-debug=false", "Main.mxml"])
            .compiler
            .debug_value(),
        Some(false)
    );
    // Dual single-set spellings reject (FLEX-161; Java
    // `IllegalMultipleSet`). Formerly "short spelling wins".
    parse_err(&["--debug=false", "--compiler.debug=true", "Main.mxml"]);
    parse_err(&[
        "--compiler.keep-generated-actionscript=true",
        "--keep=false",
        "Main.mxml",
    ]);
    // define order: argv order across spellings (allow-multiple).
    let parsed = parse_ok(&["--compiler.define=NS::y,2", "--define=NS::x,1", "Main.mxml"]);
    assert_eq!(
        parsed.compiler.define_values(),
        vec!["NS::y,2".to_string(), "NS::x,1".to_string()]
    );
    // locale: both spellings merge in argv order via split_multi
    // (Java `cfgLocale` merge; formerly short-wins). The occurrence
    // fallback feeds the FLEX-163 prepend fold over separator
    // occurrences (details in `config_env_merge`).
    let parsed = parse_ok(&[
        "--compiler.locale=ja_JP",
        "--locale=en_US,fr_FR",
        "Main.mxml",
    ]);
    assert_eq!(
        parsed.paths.locale_values(),
        Some(vec![
            "ja_JP".to_string(),
            "en_US".to_string(),
            "fr_FR".to_string()
        ])
    );
    let occ = parsed.paths.locale_occurrences().expect("locale layer");
    let folded_all = flex_config::fold_locale_layer(&[], &occ);
    let folded: Vec<&str> = folded_all.iter().map(String::as_str).collect();
    assert_eq!(folded, ["en_US", "fr_FR", "ja_JP"]);
}

#[test]
fn check_diagnostics_and_multi() {
    assert!(parse_ok(&["--check", "Main.mxml"]).is_check_mode());
    assert!(!parse_ok(&["--check=false", "Main.mxml"]).is_check_mode());
    // Space form: require_equals leaves `false` a positional.
    let parsed = parse_ok(&["--check", "false", "Main.mxml"]);
    assert!(parsed.is_check_mode());
    assert_eq!(parsed.file_specs, vec!["false", "Main.mxml"]);
    let parsed = parse_ok(&[
        "--diagnostics-format=json",
        "--diagnostics-output=out.json",
        "Main.mxml",
    ]);
    assert_eq!(
        parsed.diagnostics.diagnostics_format.as_deref(),
        Some("json")
    );
    assert_eq!(
        parsed
            .diagnostics_extras
            .diagnostics_output
            .as_deref()
            .map(|p| p.to_string_lossy()),
        Some("out.json".into())
    );
    // Multi-target specs land in OutputExtras.target.
    let parsed = parse_ok(&["--target=src/A.mxml=bin/A.swf", "--target=src/B.mxml"]);
    assert_eq!(parsed.output_extras.target.len(), 2);
    assert!(parsed.file_specs.is_empty());
}

#[test]
fn movie_defaults_space_and_comma() {
    let parsed = parse_ok(&["--default-size", "800", "600", "Main.mxml"]);
    assert_eq!(
        parsed.defaults.default_size,
        Some(vec!["800".to_string(), "600".to_string()])
    );
    let parsed = parse_ok(&["--default-size=800,600", "Main.mxml"]);
    assert_eq!(
        parsed.defaults.default_size,
        Some(vec!["800,600".to_string()])
    );
    let parsed = parse_ok(&["-use-network=false", "--default-frame-rate=30", "Main.mxml"]);
    assert_eq!(parsed.defaults.use_network, Some(false));
    assert_eq!(parsed.defaults.default_frame_rate.as_deref(), Some("30"));
    assert_eq!(
        parse_ok(&["--frames.frame=extra,Foo,Bar", "Main.mxml"])
            .swc_rsl
            .frames_frame,
        vec!["extra,Foo,Bar".to_string()]
    );
}

#[test]
fn optimizer_and_dotted_extras() {
    let parsed = parse_ok(&[
        "--optimizer.optimize=true",
        "--optimizer.passes=a,b",
        "Main.mxml",
    ]);
    assert_eq!(parsed.optimizer.optimizer_optimize, Some(true));
    assert_eq!(parsed.optimizer.optimizer_passes, vec!["a,b".to_string()]);
    let parsed = parse_ok(&[
        "--metadata.title=Hi",
        "--compiler.context-root=/app",
        "Main.mxml",
    ]);
    assert_eq!(parsed.dotted.metadata_title.as_deref(), Some("Hi"));
    assert_eq!(parsed.dotted.compiler_context_root.as_deref(), Some("/app"));
    // GNU alias spelling writes the same field as the compat long.
    let via_alias = parse_ok(&["--include-libraries=forced.swc", "Main.mxml"]);
    let via_long = parse_ok(&["--compiler.include-libraries=forced.swc", "Main.mxml"]);
    assert_eq!(via_alias.swc_rsl, via_long.swc_rsl);
}

#[test]
fn incremental_cache_dir_field() {
    // Port-only flag, formerly the hand-written CacheArgs flatten;
    // now one field on the Compiler group.
    let parsed = parse_ok(&["--incremental-cache-dir=/tmp/cache", "Main.mxml"]);
    assert_eq!(
        parsed.compiler.incremental_cache_dir.as_deref(),
        Some("/tmp/cache")
    );
    assert_eq!(
        parse_ok(&["Main.mxml"]).compiler.incremental_cache_dir,
        None
    );
}

#[test]
fn normalize_and_ambiguous_agree_with_runtime() {
    // Token-identical normalization and AmbiguousParse verdicts are
    // the runtime's contract (flex-config tests pin the tables);
    // here the driver-facing cases are pinned through the same
    // runtime the driver calls.
    let raw = argv(&["-compiler.locale", "en_US", "Hello.as"]);
    let normalized = flex_config::normalize::normalize_java_flags(&raw);
    assert_eq!(normalized[0], "--compiler.locale");
    assert_eq!(
        flex_config::normalize::ambiguous_list_var(&normalized),
        Some("compiler.locale")
    );
    assert_eq!(
        flex_config::normalize::ambiguous_list_var(&flex_config::normalize::normalize_java_flags(
            &argv(&["--locale=en_US", "Hello.as"])
        )),
        None
    );
    assert_eq!(
        flex_config::normalize::split_multi(&argv(&["a,b", "c"])),
        Some(vec!["a".to_string(), "b".to_string(), "c".to_string()])
    );
    assert_eq!(flex_config::normalize::split_multi(&[]), None);
}
