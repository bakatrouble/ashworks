//! `swf-inspect` binary: collects argv, forwards real stdio, maps
//! [`swf_inspect::cli::run`]'s exit code.

use std::io::Write as _;
use std::process::ExitCode;

struct Adapter<T>(T);

impl std::fmt::Write for Adapter<std::io::Stdout> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|_| std::fmt::Error)
    }
}

impl std::fmt::Write for Adapter<std::io::Stderr> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|_| std::fmt::Error)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = Adapter(std::io::stdout());
    let mut err = Adapter(std::io::stderr());
    ExitCode::from(swf_inspect::cli::run(&args, &mut out, &mut err))
}
