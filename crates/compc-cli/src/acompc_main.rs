//! `acompc-cli` binary: `bin/acompc` equivalent — forwards real stdio
//! to [`compc_cli::run_air`], which injects `+configname=air` exactly
//! like the reference launcher script (`compc +configname=air "$@"`).

use std::process::ExitCode;

/// Adapter letting [`compc_cli::run_air`] write to real stdio while
/// staying testable (same shape as `compc-cli`).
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
    compc_cli::run_air(
        &args,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    )
}
