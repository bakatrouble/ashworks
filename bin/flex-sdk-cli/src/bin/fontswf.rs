//! `fontswf` binary: forwards real stdio to
//! [`flex_sdk_cli::dispatch::run_named`] (thin main; the
//! pipeline lives in `flex_sdk_cli::fontswf`).

use std::process::ExitCode;

/// Adapter letting the library write to real stdio while
/// staying testable (same shape as the old `fontswf-cli` main).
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
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    flex_sdk_cli::dispatch::run_named(
        "fontswf",
        &args,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    )
}
