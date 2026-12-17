//! `flex`: modern CLI binary — collect argv and forward real stdio
//! to [`flex_cli::run`] (mirrors the `mxmlc-cli` thin-bin shape).

use std::process::ExitCode;

/// Adapter letting [`flex_cli::run`] write to real stdio while
/// staying testable (same shape as `mxmlc-cli`).
struct StringWriter<T>(T);

impl std::fmt::Write for StringWriter<std::io::Stdout> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        use std::io::Write as _;
        self.0.write_all(s.as_bytes()).map_err(|_| std::fmt::Error)
    }
}

impl std::fmt::Write for StringWriter<std::io::Stderr> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        use std::io::Write as _;
        self.0.write_all(s.as_bytes()).map_err(|_| std::fmt::Error)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    flex_cli::run(
        &args,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    )
}
