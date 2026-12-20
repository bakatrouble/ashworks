//! `digest` binary: forwards real stdio to
//! [`flex_small_cli::run_digest`] (thin main; the pipeline
//! lives in `flex_digest`).

use std::process::ExitCode;

fn main() -> ExitCode {
    flex_cli_kit::run_main(flex_small_cli::run_digest)
}
