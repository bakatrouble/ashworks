//! Shared Ruffle-oracle invocation for this crate's tests: binary
//! resolution, headless-capability detection, and one bounded run
//! (trace extraction + exit-code mapping). Contract:
//!
//! * Binary: `$FLEXSDK_RUFFLE_BIN`, else `$RUFFLE_BIN`, else
//!   `/usr/bin/ruffle`.
//! * Mode: explicit env wins — `RUFFLE_HEADLESS=1|0`, else the
//!   legacy `FLEXSDK_RUFFLE_HEADLESS=1|0`. When neither is set (or
//!   set to a value other than `1`/`0`), the selected binary's
//!   `--help` output is probed for a `--headless` token once per
//!   process per binary (cached), so the vendored display-free
//!   build is used automatically while a stock binary (which
//!   rejects `--headless` with exit 2) keeps the windowed
//!   invocation. `=0` forces windowed even for a capable binary;
//!   `=1` forces headless and then fails downstream on a stock
//!   binary, by design.
//! * Headless run: `--headless --headless-frames 600`, the child
//!   gets no `DISPLAY`/`WAYLAND_DISPLAY`, and traces are the bare
//!   stdout lines (stderr diagnostics are never parsed). Exit `0`
//!   is quiescence; exit `3` is "still active at the frames cap",
//!   the headless equivalent of the windowed run's `timeout`
//!   kill — traces collected so far are returned either way and
//!   the caller's exact-vector assertion decides. Load/usage
//!   failures (`1`/`2`) log the stderr tail and surface as
//!   (usually empty) traces for the caller to reject. The outer
//!   `timeout` remains the 10 s wall-clock hang guard.
//! * Windowed run (fallback): `--no-gui -g gl` under the caller's
//!   display (only `WAYLAND_DISPLAY` stripped, as before); traces
//!   are scraped from `avm_trace: ` log lines on stdout+stderr.
//!
//! Duplicated in `mxmlc-cli`'s tests on purpose: the two test
//! binaries share no dev-dependency test-util crate (the one
//! shared crate, `golden-harness`, is the compile-corpus
//! comparator, not a process runner, and `abc` does not
//! dev-depend on it). Keep the two copies in sync by hand.
//! The white-box unit tests at the bottom of this copy are the
//! single home for those assertions (FLEX-170); the
//! `mxmlc-cli` copy carries no duplicate tests.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

/// Virtual-frame cap for headless runs. 600 is the vendor binary's
/// own default; passed explicitly so the bound cannot drift with
/// it. At the fixtures' frame rates this is the same order as the
/// windowed harness's 10 s wall-clock kill.
pub const HEADLESS_FRAMES: &str = "600";

const TIMEOUT: &str = "10s";
const TIMEOUT_KILL_AFTER: &str = "2s";

/// Ruffle executable: `$FLEXSDK_RUFFLE_BIN`, else `$RUFFLE_BIN`,
/// else `/usr/bin/ruffle`.
pub fn ruffle_bin() -> PathBuf {
    std::env::var_os("FLEXSDK_RUFFLE_BIN")
        .or_else(|| std::env::var_os("RUFFLE_BIN"))
        .map_or_else(|| PathBuf::from("/usr/bin/ruffle"), PathBuf::from)
}

/// Only `"1"`/`"0"` count as an explicit override; anything else
/// (unset, empty, other words) defers to probing.
fn flag_value(value: Option<&str>) -> Option<bool> {
    match value {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    }
}

fn explicit_override() -> Option<bool> {
    flag_value(std::env::var("RUFFLE_HEADLESS").ok().as_deref())
        .or_else(|| flag_value(std::env::var("FLEXSDK_RUFFLE_HEADLESS").ok().as_deref()))
}

fn help_advertises_headless(help: &str) -> bool {
    help.split_whitespace()
        .any(|token| token == "--headless" || token.starts_with("--headless-"))
}

fn probe_cache() -> &'static Mutex<HashMap<PathBuf, bool>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, bool>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn probe_headless(bin: &Path) -> bool {
    if let Ok(cache) = probe_cache().lock()
        && let Some(&capable) = cache.get(bin)
    {
        return capable;
    }
    let capable = Command::new(bin)
        .arg("--help")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .is_ok_and(|output| {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            help_advertises_headless(&text)
        });
    if let Ok(mut cache) = probe_cache().lock() {
        cache.insert(bin.to_path_buf(), capable);
    }
    capable
}

/// Whether `bin` runs display-free via `--headless`: explicit env
/// (`RUFFLE_HEADLESS`, else legacy `FLEXSDK_RUFFLE_HEADLESS`) wins,
/// otherwise the cached `--help` probe decides.
pub fn headless_enabled(bin: &Path) -> bool {
    explicit_override().unwrap_or_else(|| probe_headless(bin))
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c2 in chars.by_ref() {
                if c2 == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Windowed parsing: `avm_trace: ` payloads from stdout, then
/// stderr, ANSI stripped (the pre-headless behaviour, preserved).
fn parse_windowed(stdout: &str, stderr: &str) -> Vec<String> {
    let mut traces = Vec::new();
    for line in stdout.lines().chain(stderr.lines()) {
        let clean = strip_ansi(line);
        if let Some(pos) = clean.find("avm_trace: ") {
            traces.push(clean[pos + "avm_trace: ".len()..].to_string());
        }
    }
    traces
}

/// Headless parsing: stdout is bare trace lines only, verbatim.
fn parse_headless(stdout: &str) -> Vec<String> {
    stdout.lines().map(ToString::to_string).collect()
}

/// Run `swf` under `bin` headlessly when capable (see the module
/// contract), else windowed, bounded by `timeout -k 2s 10s`, and
/// return the traces in order. Exit codes are mapped inside: a
/// headless `0`/`3` (or the wrapper's 124 on wall-clock timeout)
/// yields whatever traces were collected; other headless codes
/// log the stderr tail before returning the (usually empty)
/// traces for the caller's assertion to reject.
pub fn run_ruffle_bounded(bin: &Path, swf: &Path) -> Vec<String> {
    let headless = headless_enabled(bin);
    let mut cmd = Command::new("timeout");
    cmd.args(["-k", TIMEOUT_KILL_AFTER, TIMEOUT]).arg(bin);
    if headless {
        cmd.args(["--headless", "--headless-frames", HEADLESS_FRAMES])
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("RUST_LOG", "warn");
    } else {
        cmd.args(["--no-gui", "-g", "gl"])
            .env_remove("WAYLAND_DISPLAY")
            .env("RUST_LOG", "avm_trace=info,ruffle=info");
    }
    let output = cmd.arg(swf).output().expect("spawn timeout/ruffle");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let code = output.status.code();
    if headless && !matches!(code, Some(0 | 3)) {
        eprintln!(
            "ruffle headless run of {} exited {code:?} (stderr tail: {})",
            swf.display(),
            stderr.lines().last().unwrap_or("")
        );
    }
    if headless {
        parse_headless(&stdout)
    } else {
        parse_windowed(&stdout, &stderr)
    }
}

#[test]
fn ruffle_harness_flag_value_accepts_only_1_and_0() {
    assert_eq!(flag_value(Some("1")), Some(true));
    assert_eq!(flag_value(Some("0")), Some(false));
    assert_eq!(flag_value(Some("true")), None);
    assert_eq!(flag_value(Some("")), None);
    assert_eq!(flag_value(None), None);
}

#[test]
fn ruffle_harness_help_probe_detects_headless_token() {
    assert!(help_advertises_headless("--headless\n  Run the movie"));
    assert!(help_advertises_headless("--headless-frames <N>"));
    assert!(!help_advertises_headless("--no-gui -g gl"));
    assert!(!help_advertises_headless("run in headless mode"));
}

#[test]
fn ruffle_harness_windowed_parse_scrapes_avm_trace_only() {
    let traces = parse_windowed(
        "noise\n\x1b[31mavm_trace: red\x1b[0m\nplain line",
        "avm_trace: world",
    );
    assert_eq!(traces, vec!["red".to_string(), "world".to_string()]);
}

#[test]
fn ruffle_harness_headless_parse_keeps_bare_stdout_verbatim() {
    let traces = parse_headless("line1\n\navm_trace: not a prefix\n");
    assert_eq!(
        traces,
        vec![
            "line1".to_string(),
            String::new(),
            "avm_trace: not a prefix".to_string()
        ]
    );
}
