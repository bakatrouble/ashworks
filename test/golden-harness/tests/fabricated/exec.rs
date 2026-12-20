//! Child-process execution for the fabricated harness: wall-clock timeout
//! with both pipes drained on reader threads.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Run the binary with a wall-clock timeout. Returns
/// `(exit_code, stdout, stderr, timed_out)`; `exit_code == None` marks a
/// crash (killed by signal) or a spawn failure handled by the caller.
/// `tool` is `Some` for the port multicall binary (explicit
/// first-argument form) and `None` for a plain reference binary.
///
/// The child gets the reference compile environment (`FLEX_HOME`,
/// `PLAYERGLOBAL_HOME`, headless) rather than inheriting whatever the test
/// runner happened to have — the port resolves its framework and default
/// config from `FLEX_HOME` exactly like `bin/mxmlc` does.
pub fn run_with_timeout(
    binary: &Path,
    tool: Option<&str>,
    argv: &[String],
    work: &Path,
    flex_home: &str,
    timeout: Duration,
) -> (Option<i32>, Vec<u8>, Vec<u8>, bool) {
    let player_global = format!("{flex_home}/frameworks/libs/player");
    let mut command = Command::new(binary);
    if let Some(tool) = tool {
        command.arg(tool);
    }
    command
        .current_dir(work)
        .args(argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("FLEX_HOME", flex_home)
        .env("PLAYERGLOBAL_HOME", player_global)
        .env_remove("DISPLAY");
    // Forward the parser escape hatch explicitly (the child would
    // inherit it anyway): Chumsky is the default; only
    // `ASC_PARSER=handwritten` changes the child's parser.
    if let Ok(parser) = std::env::var("ASC_PARSER") {
        command.env("ASC_PARSER", parser);
    }
    let Ok(mut child) = command.spawn() else {
        return (None, Vec::new(), Vec::new(), false);
    };
    let start = Instant::now();
    // Drain both pipes on reader threads while polling: a case emitting
    // more than the pipe capacity (e.g. the 300-error burst, ~49 KB of
    // stderr) would otherwise block on write forever and misreport as a
    // timeout. Readers own the pipe handles; the main thread only polls.
    let mut child_out = child.stdout.take();
    let mut child_err = child.stderr.take();
    let out_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(o) = child_out.as_mut() {
            use std::io::Read as _;
            let _ = o.read_to_end(&mut buf);
        }
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(e) = child_err.as_mut() {
            use std::io::Read as _;
            let _ = e.read_to_end(&mut buf);
        }
        buf
    });
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let out = out_reader.join().unwrap_or_default();
                    let err = err_reader.join().unwrap_or_default();
                    return (None, out, err, true);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return (None, Vec::new(), Vec::new(), false),
        }
    }
    match child.wait() {
        Ok(status) => (
            status.code(),
            out_reader.join().unwrap_or_default(),
            err_reader.join().unwrap_or_default(),
            false,
        ),
        Err(_) => (None, Vec::new(), Vec::new(), false),
    }
}
