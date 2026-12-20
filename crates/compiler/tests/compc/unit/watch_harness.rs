//! Shared harness for the compc `--watch` tests: fixture writers,
//! the SWC payload oracle, and a spawned-binary child wrapper
//! with reader-threaded output and exact-PID signalling.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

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
    let dir = std::env::temp_dir().join(format!("compc-watch-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

pub(crate) fn helper_as(body: &str) -> String {
    format!(
        "package com.dir {{ public class Helper {{ \
         public function greet():String {{ return \"{body}\"; }} }} }}\n"
    )
}

pub(crate) const BROKEN_HELPER: &str =
    "package com.dir {\npublic class Helper {\npublic function greet():String { return \"x\";\n";

pub(crate) fn write_helper(dir: &Path, text: &str) {
    std::fs::create_dir_all(dir.join("src/com/dir")).expect("src/com/dir");
    std::fs::create_dir_all(dir.join("flexlib/libs")).expect("flexlib/libs");
    std::fs::write(dir.join("src/com/dir/Helper.as"), text).expect("write Helper.as");
}

/// Binary argv for one archive-mode library compile in `dir`.
pub(crate) fn fixture_args(dir: &Path, extra: &[String]) -> Vec<String> {
    let mut args: Vec<String> = vec![
        format!("-output={}", dir.join("lib.swc").display()),
        format!("-flexlib={}", dir.join("flexlib").display()),
        format!("-source-path={}", dir.join("src").display()),
        "-include-classes=com.dir.Helper".to_string(),
    ];
    args.extend(extra.iter().cloned());
    args
}

fn sorted_payloads(swf: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut payloads = ash_swc::library_script_payloads(swf);
    payloads.sort();
    payloads
}

/// ABC payloads of the archive-mode output SWC in `dir`.
pub(crate) fn archive_payloads(dir: &Path) -> Vec<(String, Vec<u8>)> {
    try_archive_payloads(dir).expect("open lib.swc")
}

/// Archive payloads, `None` while missing/torn (the watch child
/// rewrites `lib.swc` in place; readers racing a rewrite or a
/// bounded recheck rebuild can observe a transient state —
/// pollers retry, like `dir_payloads`).
pub(crate) fn try_archive_payloads(dir: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let archive = ash_swc::SwcArchive::open(&dir.join("lib.swc")).ok()?;
    let swf = archive.library_bytes(ash_swc::LIBRARY_SWF)?;
    Some(sorted_payloads(swf))
}

/// Poll the archive payloads until `pred` holds (bounded by
/// `WAIT`), returning the settled payloads. A progress line
/// proves a write finished, but a bounded recheck rebuild may
/// immediately rewrite the SWC; single-shot reads after the
/// progress wait can observe that transient. On timeout the
/// last observed payloads (or the strict `archive_payloads`
/// panic) surface for diagnosis.
pub(crate) fn wait_archive_payloads(
    dir: &Path,
    pred: impl Fn(&[(String, Vec<u8>)]) -> bool,
) -> Vec<(String, Vec<u8>)> {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(payloads) = try_archive_payloads(dir)
            && pred(&payloads)
        {
            return payloads;
        }
        if Instant::now() >= deadline {
            return archive_payloads(dir);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// ABC payloads of a directory-mode `library.swf`; `None` while
/// missing/torn (directory writes are not atomic — pollers retry).
pub(crate) fn dir_payloads(out_dir: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let swf = std::fs::read(out_dir.join("library.swf")).ok()?;
    let payloads = sorted_payloads(&swf);
    (!payloads.is_empty()).then_some(payloads)
}

/// Clean reference compile (in-process runner, same code the
/// binary forwards): returns the archive payloads and removes
/// the SWC so watcher state is undisturbed.
pub(crate) fn clean_payloads(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let args = fixture_args(dir, &[]);
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ash_compiler::compc::run(&args, &mut stdout, &mut stderr);
    assert_eq!(
        code,
        std::process::ExitCode::SUCCESS,
        "clean compc: {stderr}"
    );
    let payloads = archive_payloads(dir);
    std::fs::remove_file(dir.join("lib.swc")).ok();
    // The in-process runner keeps the test binary's cwd, while
    // watch children run under `dir` — so the clean side's
    // DebugFile names carry the absolute scratch path where the
    // watch side carries `./…` (cwd-relative debug names).
    // Reduce the absolute prefix to `.` for the comparison.
    let needle = dir.to_string_lossy().into_owned().into_bytes();
    payloads
        .into_iter()
        .map(|(name, abc)| (name, replace_debug_dir(&abc, &needle)))
        .collect()
}

/// Replace the absolute scratch prefix of the DebugFile string with
/// `.`, patching its single-byte uleb128 length prefix (the string
/// is well under 128 bytes in these fixtures).
fn replace_debug_dir(abc: &[u8], needle: &[u8]) -> Vec<u8> {
    let mut out = abc.to_vec();
    let mut from = 0;
    while let Some(rel) = out[from..].windows(needle.len()).position(|w| w == needle) {
        let at = from + rel;
        if at >= 1 {
            let old_len = usize::from(out[at - 1]);
            let new_len = old_len + 1 - needle.len();
            if new_len < 128 {
                out[at - 1] = u8::try_from(new_len).unwrap_or(u8::MAX);
            }
        }
        out.splice(at..at + needle.len(), *b".");
        from = at + 1;
    }
    out
}

/// Progress line carries the archive byte count; compare modulo it.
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

/// Output-bounded hang deadline (addendum): polls for
/// expected output, so the value only binds on true hangs or
/// box starvation (the lead gate failed these at 20s under
/// workspace-nextest contention; isolated runs pass in <1s).
pub(crate) const WAIT: Duration = Duration::from_secs(60);

/// A spawned watch-mode child with piped, reader-threaded output.
pub(crate) struct WatchChild {
    child: Child,
    out_rx: Receiver<String>,
    err_rx: Receiver<String>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

impl WatchChild {
    pub(crate) fn spawn(dir: &Path, args: &[String]) -> Self {
        let mut child = Command::new(exe())
            .arg("compc")
            .current_dir(dir)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn compc (ashworks-compat)");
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
        // (empty output despite exit code 1 — the watch_compose
        // flake). Drain until both channels disconnect instead.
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
