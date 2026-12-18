//! `amxmlc-cli` binary: forwards real stdio to
//! [`flex_sdk_cli::dispatch::run_named`] (thin main; the
//! pipeline lives in the `amxmlc-cli` module of `flex_sdk_cli`).

use std::process::ExitCode;

/// Adapter letting the library write to real stdio while
/// staying testable (same shape as the old thin mains).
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
    flex_sdk_cli::dispatch::run_named(
        "amxmlc-cli",
        &args,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    )
}
