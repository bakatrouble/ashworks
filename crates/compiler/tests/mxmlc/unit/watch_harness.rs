//! Shared harness for the `--watch` tests: fixture writers, the
//! masked-SWF oracle, and a spawned-binary child wrapper with
//! reader-threaded output and exact-PID signalling.
//! binary, drive it by exact-PID signals (`kill <pid>` only; the
//! child handle's own `kill` for cleanup), and bound every wait by
//! output with a deadline — no sleeps except bounded idle checks.
//! Contract: , "Watch mode".

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use ash_compiler::mxmlc::cli::run;

/// Built binary path. Cargo sets `CARGO_BIN_EXE_ashworks-compat` only
/// for tests in the package that owns the bin; since
/// these tests live in `ash-compiler` (no bins), so the fallback
/// walks up from the test binary to the profile dir (`debug/` /
/// `release/`) holding the `ashworks-compat` bin built alongside.
/// Scoped nextest runs build that bin first (setup script in
/// `.config/nextest.toml`); plain `cargo test` runs of this
/// suite on their own need `cargo build -p ashworks-compat` first.
pub(crate) fn exe() -> PathBuf {
    if let Ok(path) = std::env::var("CARGO_BIN_EXE_ashworks-compat") {
        return PathBuf::from(path);
    }
    let exe = std::env::current_exe().expect("current exe");
    let mut dir = exe.parent().expect("test binary dir");
    for _ in 0..16 {
        let candidate = dir.join("ashworks-compat");
        if candidate.is_file() {
            return candidate;
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => break,
        }
    }
    panic!(
        "ashworks-compat binary not found above {}; build it first \
         (cargo build -p ashworks-compat), or run via cargo nextest, \
         which builds it automatically for this package",
        exe.display()
    );
}

pub(crate) fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-watch-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

pub(crate) fn fixture_config() -> PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

pub(crate) const MAIN_AS: &str = "package {\nimport util.Helper;\npublic class Main {\n\
     public function run():String { return new Helper().greet(); }\n}\n}\n";

pub(crate) fn helper_as(body: &str) -> String {
    format!(
        "package util {{\npublic class Helper {{\n\
         public function greet():String {{ return \"{body}\"; }}\n}}\n}}\n"
    )
}

pub(crate) const BROKEN_HELPER: &str = "package util {\nimport com.example.Missing;\n\
     public class Helper {\npublic function greet():String { return \"x\"; }\n}\n}\n";

/// `Main.as` (default package) + `src/util/Helper.as` via
/// `-source-path=src`, output outside the watched tree.
pub(crate) fn write_fixture(dir: &Path, helper_body: &str) {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    std::fs::create_dir_all(dir.join("src").join("util")).expect("src/util");
    std::fs::write(dir.join("src").join("Main.as"), MAIN_AS).unwrap();
    write_helper(dir, &helper_as(helper_body));
}

pub(crate) fn write_helper(dir: &Path, text: &str) {
    std::fs::write(dir.join("src").join("util").join("Helper.as"), text).unwrap();
}

/// Binary argv for one compile of the fixture in `dir`.
pub(crate) fn fixture_args(dir: &Path, extra: &[String]) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
        format!("-source-path={}", dir.join("src").display()),
        format!("-output={}", dir.join("out.swf").display()),
    ];
    args.extend(extra.iter().cloned());
    args.push(
        dir.join("src")
            .join("Main.as")
            .to_string_lossy()
            .into_owned(),
    );
    args
}

/// Tag dump with volatile fields masked (same oracle as the
/// incremental-cache tests).
fn masked_tag_dump(swf_bytes: &[u8]) -> Vec<String> {
    let movie = swf::decompress_swf(swf_bytes).expect("decompress out.swf");
    let movie = swf::parse_swf(&movie).expect("parse out.swf");
    movie
        .tags
        .iter()
        .map(|tag| {
            let mut debug = format!("{tag:?}");
            if let Some(pos) = debug.find("compilation_date:") {
                let after = &debug[pos + "compilation_date:".len()..];
                let skipped = after.len() - after.trim_start().len();
                let value_start = pos + "compilation_date:".len() + skipped;
                let value_len = debug[value_start..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .map(char::len_utf8)
                    .sum::<usize>();
                debug.replace_range(value_start..value_start + value_len, "0");
            }
            if debug.starts_with("DebugId") {
                debug = "DebugId".to_string();
            }
            debug
        })
        .collect()
}

pub(crate) fn swf_dump(dir: &Path) -> Vec<String> {
    let bytes = std::fs::read(dir.join("out.swf")).expect("read out.swf");
    masked_tag_dump(&bytes)
}

/// Clean reference compile through the in-process entry point
/// (same code the binary forwards); returns the masked dump
/// and removes the SWF so watcher state is undisturbed.
pub(crate) fn clean_dump(dir: &Path) -> Vec<String> {
    let args = fixture_args(dir, &[]);
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&args, &mut out, &mut err);
    assert_eq!(code, std::process::ExitCode::SUCCESS, "clean: {err}");
    let dump = swf_dump(dir);
    std::fs::remove_file(dir.join("out.swf")).ok();
    dump
}

/// Progress line carries a volatile byte count; compare modulo it.
pub(crate) fn normalize_progress(stdout: &str) -> String {
    let Some(at) = stdout.rfind(" (") else {
        return stdout.to_string();
    };
    let Some(end) = stdout[at..].find(" bytes)") else {
        return stdout.to_string();
    };
    format!("{} (N bytes){}", &stdout[..at], &stdout[at + end + 7..])
}

pub(crate) fn progress_lines(stdout: &str) -> usize {
    stdout.matches("bytes)").count()
}

pub(crate) fn cache_entries(cache: &Path) -> usize {
    std::fs::read_dir(cache.join("entries")).map_or(0, std::iter::Iterator::count)
}

/// A spawned watch-mode child with piped, reader-threaded output.
pub(crate) struct WatchChild {
    pub(crate) child: Child,
    pub(crate) out_rx: Receiver<String>,
    pub(crate) err_rx: Receiver<String>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

impl WatchChild {
    pub(crate) fn spawn(dir: &Path, args: &[String]) -> Self {
        let mut child = Command::new(exe())
            .arg("mxmlc")
            .current_dir(dir)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn mxmlc (ashworks-compat)");
        let out_rx = pump(child.stdout.take().expect("stdout pipe"));
        let err_rx = pump(child.stderr.take().expect("stderr pipe"));
        WatchChild {
            child,
            out_rx,
            err_rx,
            stdout: String::new(),
            stderr: String::new(),
        }
    }

    pub(crate) fn drain(&mut self) {
        let _ = self.drain_out();
        let _ = self.drain_err();
    }

    /// Drain stdout; true once the reader thread has disconnected
    /// (pipe EOF and every buffered chunk delivered).
    fn drain_out(&mut self) -> bool {
        loop {
            match self.out_rx.try_recv() {
                Ok(chunk) => self.stdout.push_str(&chunk),
                Err(std::sync::mpsc::TryRecvError::Empty) => return false,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return true,
            }
        }
    }

    /// Drain stderr; true once the reader thread has disconnected.
    fn drain_err(&mut self) -> bool {
        loop {
            match self.err_rx.try_recv() {
                Ok(chunk) => self.stderr.push_str(&chunk),
                Err(std::sync::mpsc::TryRecvError::Empty) => return false,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return true,
            }
        }
    }

    /// Wait (bounded) until `pred` accepts the accumulated output.
    pub(crate) fn wait_until(
        &mut self,
        timeout: Duration,
        mut pred: impl FnMut(&str, &str) -> bool,
    ) -> bool {
        let start = Instant::now();
        loop {
            self.drain();
            if pred(&self.stdout, &self.stderr) {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    pub(crate) fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Signal this exact PID (`kill` by number, never `pkill -f`).
    pub(crate) fn signal(&mut self, sig: &str) {
        let pid = self.child.id().to_string();
        let status = Command::new("kill")
            .arg(sig)
            .arg(&pid)
            .status()
            .expect("spawn kill");
        assert!(status.success(), "kill {sig} {pid} failed: {status}");
    }

    pub(crate) fn wait_exit(&mut self, timeout: Duration) -> Option<ExitStatus> {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                return Some(status);
            }
            if start.elapsed() >= timeout {
                return None;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// Wait for exit (bounded), then drain final output.
    pub(crate) fn finish(mut self, timeout: Duration) -> (ExitStatus, String, String) {
        let status = self
            .wait_exit(timeout)
            .expect("watch child did not exit within bound");
        // Reader threads forward asynchronously: after exit their
        // pipes EOF once buffered chunks are delivered, but a single
        // try_recv snapshot races pump-thread scheduling under load
        // (exit code observed, banner delivered, stderr still in
        // flight — the watch_compose flake). Drain until
        // both channels disconnect instead (EOF + queue empty).
        let start = Instant::now();
        loop {
            let out_done = self.drain_out();
            let err_done = self.drain_err();
            if (out_done && err_done) || start.elapsed() >= timeout {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        (status, self.stdout.clone(), self.stderr.clone())
    }
}

impl Drop for WatchChild {
    fn drop(&mut self) {
        // Cleanup by exact child handle (SIGKILL to this PID only).
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn pump(mut stream: impl std::io::Read + Send + 'static) -> Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0_u8; 4096];
        loop {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let chunk = String::from_utf8_lossy(&buf[..n]).into_owned();
                    if tx.send(chunk).is_err() {
                        break;
                    }
                }
            }
        }
    });
    rx
}

/// Output-bounded hang deadline (addendum): polls for
/// expected output, so the value only binds on true hangs or
/// box starvation (the lead gate failed these at 20s under
/// workspace-nextest contention; isolated runs pass in <1s).
pub(crate) const WAIT: Duration = Duration::from_secs(60);
