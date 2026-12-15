//! `swcdepends-cli` binary: `bin/swcdepends` equivalent.
//! Collects argv and forwards real stdio; the pipeline lives
//! in the library (`swcdepends_cli::run`).

use std::io::Write as _;
use std::process::ExitCode;

struct StringWriter<T>(T);

impl std::fmt::Write for StringWriter<std::io::Stdout> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|_| std::fmt::Error)
    }
}

impl std::fmt::Write for StringWriter<std::io::Stderr> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|_| std::fmt::Error)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = swcdepends_cli::run(
        &args,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    );
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
