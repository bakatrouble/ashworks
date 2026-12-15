//! Ruffle execution for the semantic harness: display ownership
//! (caller's `DISPLAY` or a harness-spawned Xvfb) for the desktop
//! binary, or the vendored display-less `--headless` build when
//! the selected binary is headless-capable — explicit
//! `RUFFLE_HEADLESS=1|0` (else legacy `FLEXSDK_RUFFLE_HEADLESS`)
//! wins, otherwise `crate::ruffle_harness` probes the binary's
//! `--help` once per process (see
//! `docs/workflow/ruffle-headless.md`). Each run returns the
//! movie's `trace()` lines; the desktop run is quiescence-killed,
//! the headless run exits on its own.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(100);
const QUIET: Duration = Duration::from_millis(1000);
const DEADLINE: Duration = Duration::from_secs(10);
const XVFB_WAIT: Duration = Duration::from_secs(5);
/// Virtual-frame cap handed to the vendored `--headless` binary
/// (its own default is also 600; passed explicitly so the harness's
/// bound does not drift with that default). Single-sourced in
/// `crate::ruffle_harness`.
const HEADLESS_FRAMES: &str = crate::ruffle_harness::HEADLESS_FRAMES;

/// Ruffle executable: `$FLEXSDK_RUFFLE_BIN`, else `$RUFFLE_BIN`,
/// else `/usr/bin/ruffle` (see `crate::ruffle_harness`).
pub fn ruffle_bin() -> PathBuf {
    crate::ruffle_harness::ruffle_bin()
}

/// Whether `bin` runs display-less via `--headless` (and no Xvfb
/// is spawned): explicit `RUFFLE_HEADLESS=1|0` / legacy
/// `FLEXSDK_RUFFLE_HEADLESS=1|0` wins, otherwise the binary's
/// `--help` is probed once per process (see
/// `crate::ruffle_harness`).
pub fn headless_enabled(bin: &Path) -> bool {
    crate::ruffle_harness::headless_enabled(bin)
}

/// An X display for Ruffle: the caller's `DISPLAY` when set, else an
/// Xvfb this process spawned (killed by PID on drop, including its
/// socket/lock files, which a SIGKILL would otherwise strand).
pub struct DisplayGuard {
    child: Option<Child>,
    pub display: String,
    owned_num: Option<u32>,
}

impl Drop for DisplayGuard {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(n) = self.owned_num {
            let _ = std::fs::remove_file(format!("/tmp/.X11-unix/X{n}"));
            let _ = std::fs::remove_file(format!("/tmp/.X{n}-lock"));
        }
    }
}

pub fn ensure_display() -> Option<DisplayGuard> {
    if let Ok(d) = std::env::var("DISPLAY")
        && !d.is_empty()
    {
        return Some(DisplayGuard {
            child: None,
            display: d,
            owned_num: None,
        });
    }
    // Own Xvfb: scan upward from 400 (never the shared :99-:106
    // range); a lost race shows up as an instantly-exited child.
    for n in 400..432u32 {
        let socket = format!("/tmp/.X11-unix/X{n}");
        if Path::new(&socket).exists() || Path::new(&format!("/tmp/.X{n}-lock")).exists() {
            continue;
        }
        let mut child = match Command::new("Xvfb")
            .arg(format!(":{n}"))
            .args([
                "-screen",
                "0",
                "1024x768x24",
                "+extension",
                "GLX",
                "+render",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                eprintln!("skip ruffle-semantic: cannot spawn Xvfb: {e}");
                return None;
            }
        };
        let start = Instant::now();
        let mut ready = false;
        while start.elapsed() < XVFB_WAIT {
            if Path::new(&socket).exists() {
                ready = true;
                break;
            }
            match child.try_wait() {
                Ok(None) => std::thread::sleep(POLL),
                Ok(Some(_)) | Err(_) => break,
            }
        }
        if ready {
            return Some(DisplayGuard {
                child: Some(child),
                display: format!(":{n}"),
                owned_num: Some(n),
            });
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    eprintln!("skip ruffle-semantic: no free X display for Xvfb");
    None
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

fn extract_traces(text: &str) -> Vec<String> {
    let mut traces = Vec::new();
    for line in text.lines() {
        let clean = strip_ansi(line);
        if let Some(pos) = clean.find("avm_trace: ") {
            traces.push(clean[pos + "avm_trace: ".len()..].to_string());
        }
    }
    traces
}

fn read_lossy(path: &Path) -> String {
    std::fs::read(path).map_or_else(
        |_| String::new(),
        |b| String::from_utf8_lossy(&b).into_owned(),
    )
}

/// Run one SWF and return its `trace()` lines: the desktop binary
/// under `display` when one is given, else the vendored
/// `--headless` binary display-less.
pub fn run_ruffle(
    bin: &Path,
    swf: &Path,
    work: &Path,
    display: Option<&str>,
) -> Result<Vec<String>, String> {
    match display {
        Some(display) => run_ruffle_gui(bin, swf, work, display),
        None => run_ruffle_headless(bin, swf, work),
    }
}

/// Run one SWF under the vendored `--headless` Ruffle: no window,
/// GPU, or display (the child gets no `DISPLAY`/`WAYLAND_DISPLAY`
/// and no Xvfb is spawned for it). The process exits on its own —
/// `0` quiescent, `3` at the `--headless-frames` cap while still
/// active — with plain `trace()` lines alone on stdout and
/// diagnostics on stderr; the [`DEADLINE`] poll only guards a hang.
/// Traces are read from stdout only, so stderr noise cannot leak
/// into the compared output. A cap exit still yields its traces
/// when non-empty; every other outcome is an error carrying the
/// stderr tail.
pub fn run_ruffle_headless(bin: &Path, swf: &Path, work: &Path) -> Result<Vec<String>, String> {
    let out_path = work.join("ruffle.stdout.log");
    let err_path = work.join("ruffle.stderr.log");
    let out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("create {}: {e}", out_path.display()))?;
    let err_file = std::fs::File::create(&err_path)
        .map_err(|e| format!("create {}: {e}", err_path.display()))?;
    let mut child = Command::new(bin)
        .arg("--headless")
        .args(["--headless-frames", HEADLESS_FRAMES])
        .arg(swf)
        .stdin(Stdio::null())
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("RUST_LOG", "warn")
        .spawn()
        .map_err(|e| format!("spawn {}: {e}", bin.display()))?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed() < DEADLINE => std::thread::sleep(POLL),
            Ok(None) => break None,
            Err(e) => return Err(format!("wait ruffle: {e}")),
        }
    };
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!(
            "headless ruffle did not exit within {DEADLINE:?} for {} (stderr tail: {})",
            swf.display(),
            read_lossy(&err_path).lines().last().unwrap_or("")
        ));
    };
    let stdout = read_lossy(&out_path);
    let stderr = read_lossy(&err_path);
    let tail = stderr.lines().last().unwrap_or("");
    // Plain lines: the headless binary writes nothing else to stdout.
    let traces: Vec<String> = stdout.lines().map(ToString::to_string).collect();
    match status.code() {
        Some(0 | 3) if !traces.is_empty() => Ok(traces),
        Some(0 | 3) => Err(format!(
            "headless ruffle exit {} produced no traces for {} (stderr tail: {})",
            status.code().unwrap_or(-1),
            swf.display(),
            tail
        )),
        code => Err(format!(
            "headless ruffle exit {code:?} for {} (stderr tail: {})",
            swf.display(),
            tail
        )),
    }
}

/// Run one SWF under the desktop Ruffle and return its `trace()`
/// lines. The desktop player never exits on its own, so the child is
/// killed once traces have been seen and output has been quiet for
/// [`QUIET`], or at [`DEADLINE`]. Cases are synchronous (all work in
/// document-class construction), so quiescence cannot split a case.
fn run_ruffle_gui(
    bin: &Path,
    swf: &Path,
    work: &Path,
    display: &str,
) -> Result<Vec<String>, String> {
    let cfg = work.join("ruffle-config");
    let cache = work.join("ruffle-cache");
    for dir in [&cfg, &cache] {
        std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    }
    let out_path = work.join("ruffle.stdout.log");
    let err_path = work.join("ruffle.stderr.log");
    let out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("create {}: {e}", out_path.display()))?;
    let err_file = std::fs::File::create(&err_path)
        .map_err(|e| format!("create {}: {e}", err_path.display()))?;
    let mut child = Command::new(bin)
        .arg("--no-gui")
        .args(["-g", "gl"])
        .args(["--storage", "memory"])
        .arg(format!("--config={}", cfg.display()))
        .arg(format!("--cache-directory={}", cache.display()))
        .args(["--tcp-connections", "deny"])
        .args(["--filesystem-access-mode", "deny"])
        .arg(swf)
        .stdin(Stdio::null())
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file))
        .env_remove("WAYLAND_DISPLAY")
        .env("DISPLAY", display)
        .env("RUST_LOG", "avm_trace=info")
        .spawn()
        .map_err(|e| format!("spawn {}: {e}", bin.display()))?;
    let start = Instant::now();
    let mut last_size = usize::MAX;
    let mut quiet_since: Option<Instant> = None;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(e) => return Err(format!("wait ruffle: {e}")),
        }
        if start.elapsed() >= DEADLINE {
            break;
        }
        std::thread::sleep(POLL);
        let out_text = read_lossy(&out_path);
        let size = out_text.len() + read_lossy(&err_path).len();
        if !extract_traces(&out_text).is_empty() && size == last_size {
            match quiet_since {
                None => quiet_since = Some(Instant::now()),
                Some(t) if t.elapsed() >= QUIET => break,
                Some(_) => {}
            }
        } else {
            quiet_since = None;
        }
        last_size = size;
    }
    let _ = child.kill();
    let _ = child.wait();
    let text = format!("{}\n{}", read_lossy(&out_path), read_lossy(&err_path));
    let traces = extract_traces(&text);
    if traces.is_empty() {
        return Err(format!(
            "ruffle produced no traces for {} (tail: {})",
            swf.display(),
            text.lines().last().unwrap_or("")
        ));
    }
    Ok(traces)
}
