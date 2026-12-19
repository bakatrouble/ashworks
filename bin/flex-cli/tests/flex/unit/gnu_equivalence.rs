//! FLEX-160 equivalence matrix: the hand-written `CommonArgs`
//! oracle probed before the migration (build/check/dump-config
//! help, parse accept/reject behavior for every flag, exit-2
//! error text, completions shape), pinned here against the
//! migrated surface — shared `flex_config::defs` groups flattened
//! plus the `flex`-only derive groups in `config_args`. Every
//! accepted row must translate to the identical `mxmlc` argv the
//! hand-written surface produced; every rejected row must stay a
//! clap exit-2 error on stderr. Help pins cover the accepted
//! delta set: shared-def doc text replaces the flex paraphrases
//! (see `docs/workflow/config-crate.md`, FLEX-160 slice).

use super::{exit_n, run_flex_strs};

fn translate_ok(args: &[&str]) -> Vec<String> {
    let owned: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    flex_cli::flex::translate(&owned).expect("translate flex argv")
}

/// Help text with all whitespace runs collapsed, so pins survive
/// clap's line wrapping (subcommand help now wraps at 100 cols).
fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn translate_single_flag_rows_match_handwritten_oracle() {
    let cases: Vec<(&[&str], &[&str])> = vec![
        // InvocationTokens (shared defs).
        (&["build", "--flexlib", "/fw"], &["--flexlib=/fw"]),
        (&["build", "--flexlib=/fw"], &["--flexlib=/fw"]),
        (&["build", "--configname", "air"], &["--configname=air"]),
        (&["build", "--configname=air"], &["--configname=air"]),
        // flex-only Invocation group (repeatable, order kept).
        (
            &["build", "--load-config", "a.xml", "--load-config=b.xml"],
            &["--load-config=a.xml", "--load-config=b.xml"],
        ),
        (&["build", "--project", "p.toml"], &["--project=p.toml"]),
        // flex-only Paths group; library-path maps to the
        // pipeline's canonical compiler.library-path spelling.
        (
            &["build", "--source-path", "s1", "--source-path=s2"],
            &["--source-path=s1", "--source-path=s2"],
        ),
        (
            &["build", "--library-path", "l1", "--library-path=l2"],
            &["--compiler.library-path=l1", "--compiler.library-path=l2"],
        ),
        // FLEX-2 paths extras: external-library-path maps to the
        // pipeline's canonical dotted spelling (the prefix-less
        // form alone rejects in `mxmlc`, probed); locale/theme/
        // namespace forward prefix-less, comma values verbatim.
        (
            &[
                "build",
                "--external-library-path",
                "e1",
                "--external-library-path=e2",
            ],
            &[
                "--compiler.external-library-path=e1",
                "--compiler.external-library-path=e2",
            ],
        ),
        (
            &["build", "--locale", "en_US", "--locale=en_US,en_GB"],
            &["--locale=en_US", "--locale=en_US,en_GB"],
        ),
        (
            &["build", "--theme", "t.css", "--theme=t2.swc"],
            &["--theme=t.css", "--theme=t2.swc"],
        ),
        (
            &[
                "build",
                "--namespace",
                "http://e/a,m1.xml",
                "--namespace=http://f/b,m2.xml",
            ],
            &[
                "--namespace=http://e/a,m1.xml",
                "--namespace=http://f/b,m2.xml",
            ],
        ),
        // TargetPlayer (shared def).
        (
            &["build", "--target-player", "27.0"],
            &["--target-player=27.0"],
        ),
        // Diagnostics (shared def): every possible value.
        (
            &["build", "--diagnostics-format", "text"],
            &["--diagnostics-format=text"],
        ),
        (
            &["build", "--diagnostics-format=json"],
            &["--diagnostics-format=json"],
        ),
        (
            &["check", "--diagnostics-format", "sarif"],
            &["--diagnostics-format=sarif", "--check"],
        ),
        // flex-only Remainder group.
        (
            &["build", "--diagnostics-output", "d.json"],
            &["--diagnostics-output=d.json"],
        ),
        (
            &["build", "--target", "a=A.swf", "--target=b"],
            &["--target=a=A.swf", "--target=b"],
        ),
        // OutputFile (shared def, build only): all -o forms.
        (&["build", "-o", "out.swf"], &["--output=out.swf"]),
        (&["build", "-oout.swf"], &["--output=out.swf"]),
        (&["build", "--output=out.swf"], &["--output=out.swf"]),
        // dump-config -o forms (dump destination, not SWF output).
        (
            &["dump-config", "-o", "dump.xml"],
            &["--dump-config=dump.xml"],
        ),
        (&["dump-config", "-odump.xml"], &["--dump-config=dump.xml"]),
        (
            &["dump-config", "--output=dump.xml"],
            &["--dump-config=dump.xml"],
        ),
        // `+token` definitions are not parsed at this layer: the
        // token rides through as a file-spec and the pipeline's
        // own extraction handles it (probed oracle behavior).
        (
            &["build", "+flexlib=/fw", "X.as"],
            &["+flexlib=/fw", "X.as"],
        ),
    ];
    for (args, expected) in cases {
        assert_eq!(translate_ok(args).as_slice(), expected, "argv {args:?}");
    }
}

#[test]
fn translate_empty_equals_values_stay_accepted_at_flex_layer() {
    // Probed oracle: empty `--flag=` values parse at the flex
    // surface and forward verbatim (the pipeline then judges
    // them); the exceptions are the bool and possible-values
    // parsers (error rows below).
    let cases: Vec<(&[&str], &[&str])> = vec![
        (&["build", "--flexlib="], &["--flexlib="]),
        (&["build", "--configname="], &["--configname="]),
        (&["build", "--load-config="], &["--load-config="]),
        (&["build", "--project="], &["--project="]),
        (&["build", "--source-path="], &["--source-path="]),
        (&["build", "--library-path="], &["--compiler.library-path="]),
        (
            &["build", "--external-library-path="],
            &["--compiler.external-library-path="],
        ),
        (&["build", "--locale="], &["--locale="]),
        (&["build", "--theme="], &["--theme="]),
        (&["build", "--namespace="], &["--namespace="]),
        (&["build", "--externs="], &["--externs="]),
        (&["build", "--includes="], &["--includes="]),
        (
            &["build", "--include-libraries="],
            &["--compiler.include-libraries="],
        ),
        (
            &["build", "--include-resource-bundles="],
            &["--include-resource-bundles="],
        ),
        (
            &["build", "--runtime-shared-library-path="],
            &["--runtime-shared-library-path="],
        ),
        (
            &["build", "--runtime-shared-libraries="],
            &["--runtime-shared-libraries="],
        ),
        (&["build", "--rsl-domain="], &["--rsl-domain="]),
        (
            &["build", "--resource-bundle-list="],
            &["--resource-bundle-list="],
        ),
        (&["build", "--target-player="], &["--target-player="]),
        (
            &["build", "--diagnostics-output="],
            &["--diagnostics-output="],
        ),
        (&["build", "--target="], &["--target="]),
        (&["build", "--output="], &["--output="]),
        (&["dump-config", "--output="], &["--dump-config="]),
    ];
    for (args, expected) in cases {
        assert_eq!(translate_ok(args).as_slice(), expected, "argv {args:?}");
    }
}

#[test]
fn translate_tri_state_bools_match_handwritten_oracle() {
    let cases: Vec<(&[&str], &[&str])> = vec![
        (&["build", "--debug"], &["--debug=true"]),
        (&["build", "--debug=true"], &["--debug=true"]),
        (&["build", "--debug=false"], &["--debug=false"]),
        (&["build", "--optimize"], &["--optimize=true"]),
        (&["build", "--optimize=false"], &["--optimize=false"]),
        (&["build", "--strict"], &["--strict=true"]),
        (&["build", "--strict=false"], &["--strict=false"]),
        // Space form never consumes a value (require_equals): the
        // next token is the positional target, debug reads true.
        (&["build", "--debug", "false"], &["--debug=true", "false"]),
        (
            &["build", "--strict", "true", "X.as"],
            &["--strict=true", "true", "X.as"],
        ),
    ];
    for (args, expected) in cases {
        assert_eq!(translate_ok(args).as_slice(), expected, "argv {args:?}");
    }
}

#[test]
fn translate_canonical_order_normalizes_interleaving() {
    assert_eq!(
        translate_ok(&[
            "build",
            "X.as",
            "--target-player",
            "27.0",
            "--flexlib",
            "/fw",
            "--debug",
            "--load-config",
            "c.xml",
            "--namespace",
            "http://e/a,m.xml",
            "--locale",
            "en_US",
            "--external-library-path",
            "ext",
            "--library-path",
            "libs",
            "--theme",
            "t.css",
            "--rsl-domain",
            "a.swc,current",
            "--externs",
            "Foo",
            "--include-libraries",
            "a.swc",
            "--runtime-shared-libraries",
            "http://e/a.swf",
        ]),
        [
            "--load-config=c.xml",
            "--flexlib=/fw",
            "--target-player=27.0",
            "--debug=true",
            "--compiler.library-path=libs",
            "--compiler.external-library-path=ext",
            "--locale=en_US",
            "--theme=t.css",
            "--namespace=http://e/a,m.xml",
            "--externs=Foo",
            "--compiler.include-libraries=a.swc",
            "--runtime-shared-libraries=http://e/a.swf",
            "--rsl-domain=a.swc,current",
            "X.as",
        ]
    );
}

#[test]
fn help_pins_shared_def_text_and_remainder_text() {
    // Shared-def doc text now renders verbatim on every pipeline
    // subcommand (the accepted FLEX-160 help delta).
    let shared_present = [
        "Flex framework directory (`application.home/frameworks`, else `FLEX_HOME`, else `\".\"`). Env layer: `$FLEX_HOME` gains the `frameworks` segment (`env_suffix`); the launcher's `+flexlib=` token normalizes to this flag (see `normalize`).",
        "Config name (default `flex`) for the default config path.",
        "Target player version (Java `-target-player`).",
        "Diagnostics format: `text` (default), `json`, `sarif`, or the modern `pretty`/`short` renderings.",
        // flex-only groups keep the former flex help text.
        "exactly like `mxmlc --load-config`",
        "Translated to the pipeline's `--compiler.library-path`",
        "Structured diagnostics file (default stdout; json/sarif only)",
        // FLEX-2 paths extras (flex-local group).
        "Extern SWC library path (repeatable, type-check only). Translated to the pipeline's `--compiler.external-library-path`",
        "--external-library-path <path>",
        "--locale <locale>",
        "--theme <filename>",
        "--namespace <uri,manifest>",
        // FLEX-2 SWC/RSL lists (flex-local group).
        "Extern class list (repeatable, comma-separated)",
        "SWC to force-load at link (repeatable). Translated to the pipeline's `--compiler.include-libraries`",
        "--externs <classname>",
        "--includes <classname>",
        "--include-libraries <library>",
        "--include-resource-bundles <bundle>",
        "--runtime-shared-library-path <swc,rsl-url>",
        "--runtime-shared-libraries <rsl-url,...>",
        "--rsl-domain <swc,domain>",
        // FLEX-2 defaults (flex-local groups).
        "--use-network[=<bool>]",
        "--default-size <width> [height]",
        "--default-script-limits <max-recursion-depth> [max-execution-time]",
        "--default-background-color <int>",
        "--default-frame-rate <int>",
        "--swf-version <version>",
        "--link-report <filename>",
        // FLEX-2 SWC/RSL remainder (flex-local group).
        "--static-link-runtime-shared-libraries[=<bool>]",
        "--include-inheritance-dependencies-only[=<bool>]",
        "--benchmark[=<bool>]",
        "--resource-bundle-list <filename>",
    ];
    let shared_absent = [
        "Flex framework directory (the `mxmlc` `--flexlib`)",
        "Target player version (e.g. `27.0`)",
        "Structured formats are rendered by the shared pipeline",
        // The dotted mxmlc spellings must not leak onto the
        // modern surface as flags (external-library-path's
        // dotted form appears only as translation prose).
        "--compiler.locale",
        "--compiler.theme",
        "--compiler.namespaces.namespace",
        "--compiler.external-library-path <",
        "--compiler.include-libraries <",
        // frames.frame is dotted-only: no modern spelling.
        "--frames.frame <",
        "--frames.frame[=",
    ];
    for sub in ["build", "check", "dump-config"] {
        let (code, out, err) = run_flex_strs(&[sub, "--help"]);
        assert_eq!(exit_n(code), 0, "{sub} stderr: {err}");
        let text = squash(&out);
        for needle in shared_present {
            assert!(
                text.contains(needle),
                "{sub} help missing {needle:?}: {text}"
            );
        }
        for needle in shared_absent {
            assert!(
                !text.contains(needle),
                "{sub} help still has old text {needle:?}"
            );
        }
    }
    // build output: shared OutputFile text replaces the flex
    // paraphrase; check offers no --output at all; dump-config's
    // output stays the hand-written required dump flag.
    let (code, out, err) = run_flex_strs(&["build", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    let text = squash(&out);
    assert!(
        text.contains("Output file (Java `-output`; `mxmlc` derives `<target>.swf` when absent, `compc` requires it — checked by the caller)."),
        "build help output text: {text}"
    );
    assert!(
        !text.contains("With multiple `--target` specs each spec names its own output instead"),
        "build help still has old output text"
    );
    let (code, out, _) = run_flex_strs(&["check", "--help"]);
    assert_eq!(exit_n(code), 0);
    assert!(
        !out.contains("--output <"),
        "check must not offer --output: {out}"
    );
    let (code, out, err) = run_flex_strs(&["dump-config", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    let text = squash(&out);
    assert!(
        text.contains("Configuration dump file to write (required). Translated to `mxmlc --dump-config=<file>`; it does not set the pipeline's SWF `--output`"),
        "dump-config help output text unchanged: {text}"
    );
    assert!(
        !text.contains("`mxmlc` derives `<target>.swf`"),
        "dump-config must not show the SWF output text"
    );
}

#[test]
fn completions_embed_shared_help_text_with_unchanged_flag_sets() {
    // Bash embeds no help text (byte-identical to the oracle);
    // fish embeds descriptions: the shared-def texts appear and
    // the old flex paraphrases do not. Flag entries themselves
    // are pinned by `completions.rs` (live-Command equality).
    let (code, out, err) = run_flex_strs(&["completions", "fish"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("application.home/frameworks"), "fish: {out}");
    assert!(!out.contains("(e.g. `27.0`)"), "fish still has old text");
    assert!(
        !out.contains("Structured formats are rendered"),
        "fish still has old text"
    );
    let (code, bash, err) = run_flex_strs(&["completions", "bash"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(bash.contains("_flex"), "bash stdout: {bash}");
}
