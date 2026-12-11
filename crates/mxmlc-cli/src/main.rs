//! `mxmlc-cli`: `bin/mxmlc` equivalent — arg parsing, `flexlib`
//! resolution, config layering, single-file compile pipeline, exit codes.
//!
//! The pipeline lives in the library (`mxmlc_cli::cli`); this binary only
//! collects argv and forwards real stdio.

use std::process::ExitCode;

use mxmlc_cli::cli::run;

/// Adapter letting [`run`] write to real stdio while staying testable.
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
    run(
        &args,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    )
}
