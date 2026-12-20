//! `ashworks-lsp` binary: wires real stdio into
//! [`flex_lsp::server::run`] and maps its exit code (`0` after a
//! `shutdown` request, `1` otherwise) onto the process.

use std::io::{BufReader, Write as _};
use std::process::ExitCode;

fn main() -> ExitCode {
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let stdout = std::io::stdout();
    let mut writer = stdout.lock();
    let _ = writer.flush();
    ExitCode::from(flex_lsp::server::run(&mut reader, &mut writer))
}
