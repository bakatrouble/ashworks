//! `fdb` binary: collect argv and forward real stdio to
//! [`fdb_cli::run`] (mirrors the `compc-cli` thin-bin shape).

use std::process::ExitCode;

/// Adapter letting [`fdb_cli::run`] write to real stdio while staying
/// testable (same shape as `compc-cli`).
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
    let stdin = std::io::stdin();
    let locked = stdin.lock();
    let mut lines = std::io::BufRead::lines(locked).map_while(Result::ok);
    fdb_cli::run(
        args.as_slice(),
        &mut lines,
        &mut StringWriter(std::io::stdout()),
        &mut StringWriter(std::io::stderr()),
    )
}
