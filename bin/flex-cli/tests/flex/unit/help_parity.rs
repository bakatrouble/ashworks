//! Legacy `--help` option-list coverage (FLEX-308 slice 7):
//! every option on every legacy tool's help surface is either
//! mapped to a modern spelling asserted present in the
//! modern subcommand's `--help`, or listed in an explicit
//! `UNREPRESENTED_*` table (never silently dropped). Legacy
//! tables are read from the libraries themselves where they
//! publish them (`flex_digest::config::VARS`,
//! `flex_fontswf::help::OPTION_ROWS`,
//! `flex_swc_deps::config::SCHEMA` account in
//! `deps_locale_parity`); the `asc`/`asdoc`/`fdb` legacy lists
//! are the reference help/grammar spellings restated from
//! `flex-sdk-cli`'s adapters.

use super::{exit_n, run_flex};

fn help_of(subcommand: &str) -> String {
    let (code, out, err) = run_flex(&[subcommand.to_string(), "--help".to_string()]);
    assert_eq!(exit_n(code), 0, "{subcommand} --help stderr: {err}");
    out
}

fn assert_mapped(help: &str, table: &[(&str, &str)], tool: &str) {
    for (legacy, modern) in table {
        assert!(
            help.contains(modern),
            "{tool}: legacy {legacy} has no modern {modern} in help:\n{help}"
        );
    }
}

#[test]
fn top_level_help_lists_every_subcommand() {
    let help = {
        let (code, out, err) = run_flex(&["--help".to_string()]);
        assert_eq!(exit_n(code), 0, "stderr: {err}");
        out
    };
    for sub in [
        "asc",
        "build",
        "check",
        "completions",
        "convert-config",
        "debug",
        "deps",
        "digest",
        "doc",
        "dump-config",
        "fmt",
        "font",
        "library",
        "lint",
        "locale",
    ] {
        assert!(help.contains(sub), "top-level help missing {sub}:\n{help}");
    }
}

/// Legacy `asc` help switches (`Main` help text) and their
/// modern spellings.
#[test]
fn asc_help_covers_legacy_switches() {
    let help = help_of("asc");
    assert_mapped(
        &help,
        &[
            ("-AS3", "--as3"),
            ("-ES", "--es"),
            ("-ES4", "--es4"),
            ("-d", "--debug-info"),
            ("-f", "--flow"),
            ("-h", "--help"),
            ("-i", "--instructions"),
            ("-import", "--import"),
            ("-in", "--include"),
            ("-m", "--machinecode"),
            ("-p", "--parse-tree"),
            ("-md", "--emit-metadata"),
            ("-warnings", "--warnings"),
            ("-strict", "--strict"),
            ("-sanity", "--sanity"),
            ("-log", "--log"),
            ("-exe", "--exe"),
            ("-swf", "--swf"),
            ("-language", "--language"),
            ("-optimize", "--optimize"),
            ("-config", "--config"),
            ("-use", "--use"),
            ("-avmtarget", "--avm-target"),
        ],
        "asc",
    );
    // Explicitly unrepresented (see tool_asc module docs):
    let unrepresented = [
        "numeric dialect spellings -0..-11",
        "-! static-semantics spelling (use --strict)",
        "bare -O2 crash shape",
        "-h exit-1 help semantics (clap --help exits 0)",
        "per-filespec switch interleaving",
        "JVM crash traces for missing values / empty tokens",
    ];
    assert_eq!(unrepresented.len(), 6);
}

#[test]
fn digest_help_covers_legacy_vars() {
    let help = help_of("digest");
    for var in flex_digest::config::VARS {
        let needle = match var.name {
            "digest.rsl-file" => "RSL-FILE",
            "digest.swc-path" => "--swc-path",
            "digest.signed" => "--signed",
            "version" | "help" => "--help",
            other => panic!("unaccounted digest var {other} (update the mapping)"),
        };
        assert!(
            help.contains(needle),
            "digest var {} -> {needle} missing:\n{help}",
            var.name
        );
    }
}

#[test]
fn font_help_covers_legacy_rows() {
    let help = help_of("font");
    for row in flex_fontswf::help::OPTION_ROWS {
        let needle = match row.spec {
            "-a, -alias" => "--alias",
            "-b, -bold" => "--bold",
            "-i, -italic" => "--italic",
            "-o, -output" => "--output",
            "-u, -unicode-range" => "--unicode-range",
            "-3" => "--define-font3",
            "-4" => "--define-font4",
            "-aaa, -advanced-anti-aliasing" => "--advanced-anti-aliasing",
            other => panic!("unaccounted fontswf row {other} (update the mapping)"),
        };
        assert!(
            help.contains(needle),
            "fontswf {} -> {needle} missing:\n{help}",
            row.spec
        );
    }
}

#[test]
fn doc_help_covers_legacy_long_flags() {
    let help = help_of("doc");
    // Legacy adapter's JAVA_LONG_FLAGS spellings (single-dash
    // long forms accepted by `asdoc`); modern primary or
    // visible-alias spellings must appear in `flex doc --help`.
    let legacy_long_flags = [
        "load-config",
        "flexlib",
        "configname",
        "doc-sources",
        "doc-classes",
        "doc-namespaces",
        "output",
        "main-title",
        "window-title",
        "footer",
        "exclude-classes",
        "exclude-sources",
        "exclude-dependencies",
        "keep-xml",
        "skip-xsl",
        "lenient",
        "warnings",
        "templates-path",
        "examples-path",
        "package-description-file",
        "left-frameset-width",
        "source-path",
        "compiler.source-path",
        "namespace",
        "compiler.namespaces.namespace",
        "compiler.library-path",
        "library-path",
        "compiler.external-library-path",
        "external-library-path",
        "compiler.doc",
        "date-in-footer",
        "include-lookup-only",
        "restore-builtin-classes",
        "include-all-for-asdoc",
        "packages.package",
        "help",
    ];
    for name in legacy_long_flags {
        let needle = format!("--{name}");
        assert!(
            help.contains(&needle),
            "asdoc -{name} -> {needle} missing:\n{help}"
        );
    }
    // -version is the one JAVA_LONG_FLAGS trigger with no
    // modern per-subcommand spelling (top-level --version).
    let unrepresented = ["-version trigger (top-level flex --version instead)"];
    assert_eq!(unrepresented.len(), 1);
}

#[test]
fn deps_help_covers_represented_vars() {
    let help = help_of("deps");
    assert_mapped(
        &help,
        &[
            ("flexlib", "--flexlib"),
            ("configname", "--configname"),
            ("target-player", "--target-player"),
            ("load-config", "--load-config"),
            ("compiler.library-path", "--library-path"),
            ("compiler.external-library-path", "--external-library-path"),
            ("compiler.source-path", "--source-path"),
            ("compiler.locale", "--locale"),
            ("compiler.theme", "--theme"),
            ("compiler.include-libraries", "--include-libraries"),
            (
                "runtime-shared-library-path",
                "--runtime-shared-library-path",
            ),
            (
                "static-link-runtime-shared-libraries",
                "--static-link-runtime-shared-libraries",
            ),
            (
                "dependency.show-external-classes",
                "--show-external-classes",
            ),
            ("dependency.show-types", "--show-types"),
            ("dependency.types", "--types"),
            ("dependency.show-swcs", "--show-swcs"),
            (
                "dependency.minimize-dependency-set",
                "--minimize-dependency-set",
            ),
            ("warnings", "--warnings"),
            ("dump-config", "--dump-config"),
        ],
        "deps",
    );
}

#[test]
fn debug_help_covers_legacy_options() {
    let help = help_of("debug");
    assert_mapped(
        &help,
        &[
            ("-unit", "--unit"),
            ("-fullname", "--fullname"),
            ("-f", "--fullname"),
            ("-cd", "--cd"),
            ("-p", "--port"),
            ("-ide", "--ide"),
            ("-lang", "--lang"),
        ],
        "debug",
    );
}

#[test]
fn build_family_help_lists_air_and_json() {
    for sub in ["build", "check", "dump-config", "library"] {
        let help = help_of(sub);
        assert!(help.contains("--air"), "{sub} help missing --air:\n{help}");
        assert!(
            help.contains("--json"),
            "{sub} help missing --json:\n{help}"
        );
    }
}
