//! Slice-4 `aslint-config.xml` loading through the CLI:
//! explicit `--load-config` files, local discovery in the
//! config dir, `--skip-local-config-file`, precedence
//! (defaults < explicit < local < CLI), and fatal config
//! problems (exit 2). Runs go through
//! `run_with_stdin_in_dir` so local discovery never depends on
//! the test process's cwd.

use flex_sdk_cli::asformat::lint_cli::run_with_stdin_in_dir;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn run(dir: &Path, args: &[&str], stdin: &str) -> (ExitCode, String, String) {
    let mut input = Cursor::new(stdin.as_bytes().to_vec());
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let cli_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let code = run_with_stdin_in_dir(&cli_args, &mut input, &mut out, &mut err, dir);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aslint-config-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

const DIRTY: &str = "with (o) {}\nvar a = 0123;\n";

/// A non-default syntactic rule (FLEX-21 follow-up) is off by
/// default through the CLI and on when a config file enables
/// it — the slice-4 semantics apply unchanged to the new
/// rules.
#[test]
fn config_enables_nondefault_rule() {
    let dir = scratch("nondefault");
    let dirty = "trace(x);\n";
    let (code, out, err) = run(&dir, &["-"], dirty);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    let on = write(
        &dir,
        "on.xml",
        "<aslint-config><no-trace>true</no-trace></aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &on, "-"], dirty);
    assert_eq!(code, ExitCode::from(1), "{err} {out}");
    assert!(out.contains("no-trace"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explicit_config_disables_and_later_file_reenables() {
    let dir = scratch("explicit");
    let off = write(
        &dir,
        "off.xml",
        "<aslint-config>\n<no-with>false</no-with>\n<no-leading-zero>false</no-leading-zero>\n</aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &off, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    // A second explicit file setting the rule back to true wins
    // (cross-source replacement, Royale `storeValue`).
    let on = write(
        &dir,
        "on.xml",
        "<aslint-config><no-with>true</no-with></aslint-config>\n",
    );
    let (code, out, _) = run(
        &dir,
        &["--load-config", &off, "--load-config", &on, "-"],
        DIRTY,
    );
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains(": no-with: "), "{out}");
    assert!(!out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_enable_overrides_config_disable_and_vice_versa() {
    let dir = scratch("cli-wins");
    let cfg = write(
        &dir,
        "c.xml",
        "<aslint-config><no-with>false</no-with><no-leading-zero>true</no-leading-zero></aslint-config>\n",
    );
    // CLI --enable beats config disable; CLI --disable beats
    // config enable. Both at once: only no-with remains.
    let (code, out, _) = run(
        &dir,
        &[
            "--load-config",
            &cfg,
            "--enable",
            "no-with",
            "--disable",
            "no-leading-zero",
            "-",
        ],
        DIRTY,
    );
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains(": no-with: "), "{out}");
    assert!(!out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn local_config_auto_discovered_skip_flag_and_local_beats_explicit() {
    let dir = scratch("local");
    write(
        &dir,
        "aslint-config.xml",
        "<aslint-config><no-leading-zero>false</no-leading-zero></aslint-config>\n",
    );
    // Discovered without any flag.
    let (code, out, _) = run(&dir, &["-"], DIRTY);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(!out.contains("no-leading-zero"), "{out}");
    assert!(out.contains(": no-with: "), "{out}");
    // --skip-local-config-file restores the default.
    let (code, out, _) = run(&dir, &["--skip-local-config-file", "-"], DIRTY);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    // Local beats explicit for the same rule; explicit still
    // applies to rules the local file does not mention.
    let explicit = write(
        &dir,
        "explicit.xml",
        "<aslint-config><no-with>false</no-with><no-leading-zero>true</no-leading-zero></aslint-config>\n",
    );
    write(
        &dir,
        "aslint-config.xml",
        "<aslint-config><no-leading-zero>false</no-leading-zero><no-with>true</no-with></aslint-config>\n",
    );
    let (code, out, _) = run(&dir, &["--load-config", &explicit, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains(": no-with: "), "{out}");
    assert!(!out.contains("no-leading-zero"), "{out}");
    // The skip flag skips only the local file, not explicit ones.
    let (code, out, _) = run(
        &dir,
        &["--load-config", &explicit, "--skip-local-config-file", "-"],
        DIRTY,
    );
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(!out.contains(": no-with: "), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explicit_config_skip_local_element_skips_discovery() {
    let dir = scratch("skip-in-file");
    write(
        &dir,
        "aslint-config.xml",
        "<aslint-config><no-leading-zero>false</no-leading-zero></aslint-config>\n",
    );
    let cfg = write(
        &dir,
        "c.xml",
        "<aslint-config><skip-local-config-file>true</skip-local-config-file><no-with>false</no-with></aslint-config>\n",
    );
    let (code, out, _) = run(&dir, &["--load-config", &cfg, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}"); // local skipped
    assert!(!out.contains(": no-with: "), "{out}"); // explicit applied
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_explicit_config_is_fatal_exit_2() {
    let dir = scratch("missing");
    let missing = dir.join("nope.xml").display().to_string();
    let (code, out, err) = run(&dir, &["--load-config", &missing, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(2));
    assert_eq!(out, "");
    assert!(err.contains("nope.xml"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_problems_are_fatal_exit_2() {
    let dir = scratch("problems");
    let cases: &[(&str, &str, &str)] = &[
        // (file name, text, stderr needle)
        (
            "malformed.xml",
            "<aslint-config><no-with>true</aslint-config>\n",
            "malformed config XML",
        ),
        ("empty.xml", "", "malformed config XML"),
        (
            "unclosed.xml",
            "<aslint-config><no-with>true</no-with>\n",
            "malformed config XML",
        ),
        (
            "wrongroot.xml",
            "<config><no-with>false</no-with></config>\n",
            "expected root element 'aslint-config', found 'config'",
        ),
        (
            "unknown.xml",
            "<aslint-config><bogus>true</bogus></aslint-config>\n",
            "unknown element 'bogus'",
        ),
        (
            "badbool-semi.xml",
            "<aslint-config><missing-semicolon>yes</missing-semicolon></aslint-config>\n",
            "invalid boolean value 'yes' for 'missing-semicolon'",
        ),
        (
            "deferred.xml",
            "<aslint-config><help>x</help></aslint-config>\n",
            "unsupported element 'help'",
        ),
        (
            "badbool.xml",
            "<aslint-config><no-with>yes</no-with></aslint-config>\n",
            "invalid boolean value 'yes' for 'no-with'",
        ),
        (
            "emptyelem.xml",
            "<aslint-config><no-with/></aslint-config>\n",
            "invalid boolean value '' for 'no-with'",
        ),
        (
            "dup.xml",
            "<aslint-config><no-with>true</no-with><no-with>false</no-with></aslint-config>\n",
            "duplicate element 'no-with'",
        ),
        (
            "nested.xml",
            "<aslint-config><no-with><x>true</x></no-with></aslint-config>\n",
            "unexpected element 'x' inside 'no-with'",
        ),
        (
            "badappend.xml",
            "<aslint-config><no-with append=\"yes\">false</no-with></aslint-config>\n",
            "invalid append value 'yes' for 'no-with'",
        ),
    ];
    for (name, text, needle) in cases {
        let path = write(&dir, name, text);
        let (code, out, err) = run(&dir, &["--load-config", &path, "-"], DIRTY);
        assert_eq!(code, ExitCode::from(2), "{name}: {err}");
        assert_eq!(out, "", "{name}");
        assert!(err.contains(needle), "{name}: {err}");
        assert!(err.contains(name), "{name}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn boolean_values_trim_case_cdata_comments_and_flex_config_root() {
    let dir = scratch("values");
    // Trim + lowercase conversion; XML declaration, comments and
    // CDATA are accepted (`characters()` semantics); the legacy
    // `flex-config` root is accepted like Royale's loader.
    let cfg = write(
        &dir,
        "c.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- comment -->\n<flex-config>\n<no-with> FALSE </no-with>\n<no-leading-zero><![CDATA[false]]></no-leading-zero>\n</flex-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &cfg, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(0), "{err}{out}");
    // append="true" is accepted (value validation only here).
    let cfg2 = write(
        &dir,
        "c2.xml",
        "<aslint-config><no-with append=\"TRUE\">false</no-with></aslint-config>\n",
    );
    let (code, out, _) = run(&dir, &["--load-config", &cfg2, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(!out.contains(": no-with: "), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    // An empty config is valid and changes nothing.
    let cfg3 = write(&dir, "c3.xml", "<aslint-config/>\n");
    let (code, out, _) = run(&dir, &["--load-config", &cfg3, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains(": no-with: "), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn list_rules_reflects_config_then_cli() {
    let dir = scratch("list");
    let cfg = write(
        &dir,
        "c.xml",
        "<aslint-config><no-with>false</no-with></aslint-config>\n",
    );
    let (code, out, _) = run(&dir, &["--list-rules", "--load-config", &cfg], "");
    assert_eq!(code, ExitCode::from(0), "{out}");
    assert!(out.contains("no-with: disabled"), "{out}");
    assert!(out.contains("no-leading-zero: enabled"), "{out}");
    let (code, out, _) = run(
        &dir,
        &["--list-rules", "--load-config", &cfg, "--enable", "no-with"],
        "",
    );
    assert_eq!(code, ExitCode::from(0), "{out}");
    assert!(out.contains("no-with: enabled"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_and_suppression_apply_independently_per_point() {
    let dir = scratch("suppress");
    // Config disables `empty-statement` only. The `@linter:off`
    // region still suppresses `no-with` per point, and code
    // after `@linter:on` is flagged normally.
    let cfg = write(
        &dir,
        "c.xml",
        "<aslint-config><empty-statement>false</empty-statement></aslint-config>\n",
    );
    let src = "var a = 1;;\n// @linter:off\nwith (o) {}\n// @linter:on\nwith (o) {}\n";
    let (code, out, _) = run(&dir, &["--load-config", &cfg, "-"], src);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.contains("<stdin>:5:1: no-with: "), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
