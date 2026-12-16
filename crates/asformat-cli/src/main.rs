//! `asformat`: `bin/asformat` equivalent (slice-1 prototype) —
//! collects argv and forwards real stdio; the pipeline lives in
//! `asformat_cli::cli`.

use std::process::ExitCode;

use asformat_cli::cli::run;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    run(&args, &mut std::io::stdout(), &mut std::io::stderr())
}
