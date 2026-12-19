//! `copylocale` binary: forwards real stdio to
//! [`flex_sdk_cli::copylocale::run`] (thin main; the copy
//! phase lives in `flex_copylocale`, the bundle compile in
//! the legacy `compc` pipeline wired by the adapter).

use std::process::ExitCode;

fn main() -> ExitCode {
    flex_cli_kit::run_main(flex_sdk_cli::copylocale::run)
}
