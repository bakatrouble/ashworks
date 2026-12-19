//! `asformat` binary: forwards real stdio to
//! [`flex_fmt_cli::cli::run`] (thin main; the pipeline lives
//! in `flex_format`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    flex_fmt_cli::cli::run(&args, &mut stdout, &mut stderr)
}
