//! `ashworks-compat` multicall binary: forwards real stdio
//! to [`ashworks_compat::dispatch::run_multicall`], which picks
//! the legacy tool by invoked program name (or explicit
//! first argument) and forwards argv (thin main; the
//! pipelines live in the tool modules and `flex-compiler`).

use std::ffi::OsString;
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
    let mut args = std::env::args_os();
    let argv0 = args.next().unwrap_or_default();
    let rest: Vec<OsString> = args.collect();
    let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from(&argv0));
    ashworks_compat::dispatch::run_multicall(
        &argv0,
        &rest,
        &exe,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    )
}
