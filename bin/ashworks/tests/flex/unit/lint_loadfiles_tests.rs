//! Slice-6 `<load-config>` / `<files>` elements, per Royale
//! `develop` source (see the doc §7 addendum): in-file
//! `<load-config>` is existence-validated but INERT — the
//! referenced file is never loaded (Royale `loadConfig()` runs
//! once over CLI-peeked values before any file loads).
//! `<files>` items are `<string>` elements feeding the lint
//! target list: CLI positionals replace the config list,
//! a later config source replaces an earlier one unless the
//! first `<files>` element there has `append="true"`, and
//! nonexistent entries are fatal.

use super::fmt_lint_support::run_lint_with_stdin_in_dir as run_with_stdin_in_dir;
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
    let dir = std::env::temp_dir().join(format!("aslint-loadfiles-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

const DIRTY: &str = "with (o) {}\nvar a = 0123;\n";

#[test]
fn in_file_load_config_is_inert_referenced_values_never_load() {
    let dir = scratch("inert");
    // Child would disable no-leading-zero if it were loaded.
    write(
        &dir,
        "child.xml",
        "<aslint-config><no-leading-zero>false</no-leading-zero></aslint-config>\n",
    );
    let parent = write(
        &dir,
        "parent.xml",
        "<aslint-config><load-config>child.xml</load-config><no-with>false</no-with></aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &parent, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(1), "{err}");
    // no-with off (parent's own value), no-leading-zero STILL on:
    // the referenced child was validated, not loaded.
    assert!(!out.contains(": no-with: "), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn in_file_load_config_missing_is_fatal_with_reference_line() {
    let dir = scratch("missing-ref");
    let parent = write(
        &dir,
        "parent.xml",
        "<aslint-config>\n<load-config>missing.xml</load-config>\n</aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &parent, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert_eq!(out, "");
    assert!(err.contains("parent.xml:2: "), "{err}");
    assert!(
        err.contains("load-config file does not exist: 'missing.xml'"),
        "{err}"
    );
    // Empty reference is fatal too (Java File("").exists() == false).
    let empty = write(
        &dir,
        "empty.xml",
        "<aslint-config><load-config/></aslint-config>\n",
    );
    let (code, _, err) = run(&dir, &["--load-config", &empty, "-"], DIRTY);
    assert_eq!(code, ExitCode::from(2), "{err}");
    assert!(err.contains("load-config file does not exist: ''"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_config_resolves_relative_to_including_file_directory() {
    let dir = scratch("relative-ref");
    // Sibling exists only inside sub/ — resolution must use the
    // including file's directory, not the config dir (user.dir).
    write(&dir.join("sub"), "sibling.xml", "<aslint-config/>\n");
    let parent = write(
        &dir,
        "sub/parent.xml",
        "<aslint-config><load-config>sibling.xml</load-config></aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &parent, "-"], "var a = 1;\n");
    assert_eq!(code, ExitCode::from(0), "{err}{out}");
    // A name existing only at the top level does NOT satisfy a
    // reference from sub/parent.xml.
    write(&dir, "top.xml", "<aslint-config/>\n");
    let parent2 = write(
        &dir,
        "sub/parent2.xml",
        "<aslint-config><load-config>top.xml</load-config></aslint-config>\n",
    );
    let (code, _, err) = run(&dir, &["--load-config", &parent2, "-"], "var a = 1;\n");
    assert_eq!(code, ExitCode::from(2), "{err}");
    assert!(
        err.contains("load-config file does not exist: 'top.xml'"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_config_multiple_elements_allowed_and_local_file_context() {
    let dir = scratch("multi-ref");
    write(&dir, "child.xml", "<aslint-config/>\n");
    // Two elements (allowMultiple in Royale) — no duplicate error.
    let parent = write(
        &dir,
        "parent.xml",
        "<aslint-config><load-config>child.xml</load-config><load-config>child.xml</load-config></aslint-config>\n",
    );
    let (code, _, err) = run(&dir, &["--load-config", &parent, "-"], "var a = 1;\n");
    assert_eq!(code, ExitCode::from(0), "{err}");
    // In the local file, relative refs resolve against the
    // config dir (Royale context is null -> user.dir).
    write(
        &dir,
        "aslint-config.xml",
        "<aslint-config><load-config>child.xml</load-config></aslint-config>\n",
    );
    let (code, _, err) = run(&dir, &["-"], "var a = 1;\n");
    assert_eq!(code, ExitCode::from(0), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_element_supplies_targets_when_cli_has_none() {
    let dir = scratch("files-basic");
    let dirty = write(&dir, "Dirty.as", DIRTY);
    let cfg = write(
        &dir,
        "c.xml",
        &format!("<aslint-config><files><string>{dirty}</string></files></aslint-config>\n"),
    );
    // No positional paths at all: the config list is linted.
    let (code, out, err) = run(&dir, &["--load-config", &cfg], "");
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("Dirty.as"), "{out}");
    assert!(out.contains(": no-with: "), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_cli_positionals_replace_config_list() {
    let dir = scratch("files-cli-wins");
    let a = write(&dir, "A.as", "with (o) {}\n");
    let b = write(&dir, "B.as", "var b = 0123;\n");
    let cfg = write(
        &dir,
        "c.xml",
        &format!("<aslint-config><files><string>{a}</string></files></aslint-config>\n"),
    );
    let (code, out, _) = run(&dir, &["--load-config", &cfg, &b], "");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("B.as"), "{out}");
    assert!(!out.contains("A.as"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_local_replaces_explicit_unless_append_true() {
    let dir = scratch("files-layers");
    let a = write(&dir, "A.as", "with (o) {}\n");
    let b = write(&dir, "B.as", "var b = 0123;\n");
    let explicit = write(
        &dir,
        "explicit.xml",
        &format!("<aslint-config><files><string>{a}</string></files></aslint-config>\n"),
    );
    // Local without append replaces the explicit list entirely.
    write(
        &dir,
        "aslint-config.xml",
        &format!("<aslint-config><files><string>{b}</string></files></aslint-config>\n"),
    );
    let (code, out, _) = run(&dir, &["--load-config", &explicit], "");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("B.as"), "{out}");
    assert!(!out.contains("A.as"), "{out}");
    // append="true" on the local element accumulates instead.
    write(
        &dir,
        "aslint-config.xml",
        &format!(
            "<aslint-config><files append=\"true\"><string>{b}</string></files></aslint-config>\n"
        ),
    );
    let (code, out, _) = run(&dir, &["--load-config", &explicit], "");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("A.as"), "{out}");
    assert!(out.contains("B.as"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_empty_element_clears_earlier_list() {
    let dir = scratch("files-empty");
    let a = write(&dir, "A.as", "with (o) {}\n");
    let explicit = write(
        &dir,
        "explicit.xml",
        &format!("<aslint-config><files><string>{a}</string></files></aslint-config>\n"),
    );
    // Royale storeValue clears on the later source even for an
    // empty value list: effective list is empty -> fatal
    // "at least one PATH" (our missing-input analogue).
    write(
        &dir,
        "aslint-config.xml",
        "<aslint-config><files/></aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &explicit], "");
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert_eq!(out, "");
    assert!(err.contains("at least one PATH"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_nonexistent_entry_is_fatal_and_relative_entries_use_config_dir() {
    let dir = scratch("files-relative");
    let missing = write(
        &dir,
        "missing.xml",
        "<aslint-config><files><string>Nope.as</string></files></aslint-config>\n",
    );
    // Relative entry resolved against the config dir (the
    // user.dir seam): Nope.as is not there -> fatal, like
    // Royale's "Input file does not exist" (exit 2 here).
    let (code, out, err) = run(&dir, &["--load-config", &missing], "");
    assert_eq!(code, ExitCode::from(2), "{err}");
    assert_eq!(out, "");
    assert!(err.contains("Nope.as"), "{err}");
    assert!(err.contains("no such file"), "{err}");
    // Same relative form finds the file once it exists there.
    write(&dir, "Nope.as", "var a = 0123;\n");
    let (code, out, _) = run(&dir, &["--load-config", &missing], "");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_format_errors_are_fatal() {
    let dir = scratch("files-format");
    let cases: &[(&str, &str, &str)] = &[
        (
            "bare-text.xml",
            "<aslint-config><files>Some.as</files></aslint-config>\n",
            "unexpected text in 'files'",
        ),
        (
            "wrong-item.xml",
            "<aslint-config><files><path>Some.as</path></files></aslint-config>\n",
            "unexpected element 'path' inside 'files'",
        ),
        (
            "nested-item.xml",
            "<aslint-config><files><string><b>x</b></string></files></aslint-config>\n",
            "unexpected element 'b' inside 'string'",
        ),
    ];
    for (name, text, needle) in cases {
        let path = write(&dir, name, text);
        let (code, out, err) = run(&dir, &["--load-config", &path, "-"], DIRTY);
        assert_eq!(code, ExitCode::from(2), "{name}: {err}");
        assert_eq!(out, "", "{name}");
        assert!(err.contains(needle), "{name}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
