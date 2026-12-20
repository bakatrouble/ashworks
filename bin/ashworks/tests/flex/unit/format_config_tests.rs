//! Formatter config loading: `asformat-config.xml`
//! discovery, explicit `--load-config`, precedence
//! (defaults < explicit < local < CLI per Royale's
//! formatter `Configurator`), skip-local, fatal problems,
//! and inert-but-validated known options.

use super::fmt_lint_support::run_format_with_stdin_in_dir as run_with_stdin_in_dir;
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
    let dir = std::env::temp_dir().join(format!("asformat-cfg-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

const NESTED: &str = "package p {\npublic class C {\nfunction f():void {\nfoo();\n}\n}\n}\n";

#[test]
fn local_config_applies_and_cli_wins() {
    let dir = scratch("local");
    write(
        &dir,
        "asformat-config.xml",
        "<asformat-config><insert-spaces>true</insert-spaces><tab-size>2</tab-size></asformat-config>\n",
    );
    let (code, out, err) = run(&dir, &["-"], NESTED);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert!(out.contains("\n  public class C {"), "{out:?}");
    assert!(!out.contains('\t'), "{out:?}");
    // CLI re-applied on top: --tab-size 8 wins over local 2.
    let (code, out, err) = run(&dir, &["--tab-size", "8", "-"], NESTED);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert!(
        out.contains("\n                        foo();"),
        "depth-3 at 8 spaces: {out:?}"
    );
    // --skip-local-config-file restores tab defaults.
    let (code, out, _) = run(&dir, &["--skip-local-config-file", "-"], NESTED);
    assert_eq!(code, ExitCode::from(0), "{out}");
    assert!(out.contains("\t\t\tfoo();"), "{out:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explicit_load_config_and_mode_booleans() {
    let dir = scratch("explicit");
    let cfg = write(
        &dir,
        "fmt.xml",
        "<asformat-config><insert-final-new-line>false</insert-final-new-line></asformat-config>\n",
    );
    let cfg_s = cfg.display().to_string();
    let (code, out, _) = run(&dir, &["--load-config", &cfg_s, "-"], "var x:int;");
    assert_eq!(code, ExitCode::from(0));
    assert_eq!(out, "var x: int;");
    let (code, out, _) = run(&dir, &["-"], "var x:int;");
    assert_eq!(code, ExitCode::from(0));
    assert_eq!(out, "var x: int;\n");
    // write-files from config rewrites without the flag.
    let file = write(&dir, "A.as", "var x:int;\n\n\n\nvar y:int;\n");
    write(
        &dir,
        "asformat-config.xml",
        "<asformat-config><write-files>true</write-files></asformat-config>\n",
    );
    let (code, _, err) = run(&dir, &[&file.display().to_string()], "");
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "var x: int;\n\n\nvar y: int;\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inert_known_options_are_validated_but_accepted() {
    // Brace/indent options stay inert by design; `semicolons`
    // now applies: remove strips the terminator.
    let dir = scratch("inert");
    let cfg = write(
        &dir,
        "inert.xml",
        "<asformat-config><open-brace-new-line>true</open-brace-new-line><semicolons>remove</semicolons><indent-switch-contents>false</indent-switch-contents></asformat-config>\n",
    );
    let (code, out, err) = run(
        &dir,
        &["--load-config", &cfg.display().to_string(), "-"],
        NESTED,
    );
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert!(out.contains("foo()\n"), "{out:?}");
    assert!(!out.contains("foo();"), "{out:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fu18_spacing_options_apply_from_config() {
    //: the five landed spacing/mxml booleans apply
    // from config (anonymous-function spacing on, comma
    // spacing off); the remaining ten stay inert-validated.
    let dir = scratch("spacing18");
    let cfg = write(
        &dir,
        "spacing.xml",
        "<asformat-config><insert-space-anonymous-function-keyword>true</insert-space-anonymous-function-keyword><insert-space-comma-delimiter>false</insert-space-comma-delimiter><insert-space-control-flow-keywords>false</insert-space-control-flow-keywords></asformat-config>\n",
    );
    let src = "function f():void {\nvar g = function() { return 1; };\nif(x) { y(a,b); }\n}\n";
    let (code, out, err) = run(
        &dir,
        &["--load-config", &cfg.display().to_string(), "-"],
        src,
    );
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert!(out.contains("function ()"), "{out:?}");
    assert!(out.contains("if(x)"), "{out:?}");
    assert!(out.contains("y(a,b)"), "{out:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_problems_are_fatal_exit_2() {
    let dir = scratch("problems");
    let cases: &[(&str, &str, &str)] = &[
        (
            "unknown.xml",
            "<asformat-config><bogus>true</bogus></asformat-config>\n",
            "unknown option 'bogus'",
        ),
        (
            "wrongroot.xml",
            "<aslint-config><insert-spaces>true</insert-spaces></aslint-config>\n",
            "expected root element 'asformat-config', found 'aslint-config'",
        ),
        (
            "badint.xml",
            "<asformat-config><tab-size>abc</tab-size></asformat-config>\n",
            "invalid integer value 'abc' for 'tab-size'",
        ),
        (
            "badbool.xml",
            "<asformat-config><insert-spaces>yes</insert-spaces></asformat-config>\n",
            "invalid boolean value 'yes' for 'insert-spaces'",
        ),
        (
            "dup.xml",
            "<asformat-config><tab-size>2</tab-size><tab-size>4</tab-size></asformat-config>\n",
            "duplicate element 'tab-size'",
        ),
        (
            "ignore.xml",
            "<asformat-config><ignore-parsing-problems>true</ignore-parsing-problems></asformat-config>\n",
            "unsupported option value 'true' for 'ignore-parsing-problems'",
        ),
        (
            "files.xml",
            "<asformat-config><files>Some.as</files></asformat-config>\n",
            "unsupported option 'files'",
        ),
        (
            "badsemi.xml",
            "<asformat-config><semicolons>sometimes</semicolons></asformat-config>\n",
            "invalid value 'sometimes' for 'semicolons'",
        ),
    ];
    for (name, text, needle) in cases {
        let cfg = write(&dir, name, text);
        let (code, out, err) = run(
            &dir,
            &["--load-config", &cfg.display().to_string(), "-"],
            "var x:int;\n",
        );
        assert_eq!(code, ExitCode::from(2), "{name}: {err}");
        assert_eq!(out, "", "{name}");
        assert!(err.contains(needle), "{name}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
