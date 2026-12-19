//! `fontswf` binary: forwards real stdio to
//! [`flex_small_cli::run_fontswf`] (thin main; the pipeline
//! lives in `flex_fontswf`).

use std::process::ExitCode;

fn main() -> ExitCode {
    flex_cli_kit::run_main(flex_small_cli::run_fontswf)
}
