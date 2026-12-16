//! `aslint`: `bin/aslint` equivalent (FLEX-21 slice 2) — collects
//! argv and forwards real stdio; the pipeline lives in
//! `asformat_cli::lint_cli`. A separate binary from `asformat`,
//! mirroring Royale's formatter/linter split.

use std::process::ExitCode;

use asformat_cli::lint_cli::run;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    run(&args, &mut std::io::stdout(), &mut std::io::stderr())
}
