// SPDX-License-Identifier: LGPL-3.0-or-later
//! ash-transplant CLI: transplant recompiled per-file ABCs into the app SWF.
//!
//! ```text
//! ash-transplant --app APP.SWF --main frame2 \
//!          --replace OUT.SWF[:com.foo.Bar]... \
//!          -o PATCHED.SWF
//! ```
//! Exit codes: 0 ok; 2 usage/structural error; 3 transplant valve (the
//! caller should fall back to FFDec for the file).
//!
//! All planning lives in [`ash_transplant_lib::plan`]; this binary only parses args
//! and maps the typed result to an exit code.
use ash_transplant_lib::plan::{self, Replace};
use clap::Parser;
use std::process::ExitCode;

/// Transplant recompiled per-file ABCs into the app SWF (merge-in-place).
#[derive(Parser)]
struct Cli {
    /// App SWF to transplant into.
    #[arg(long, value_name = "APP.SWF")]
    app: String,
    /// DoABC2 tag name holding the main ABC (e.g. frame2).
    #[arg(long, value_name = "NAME")]
    main: String,
    /// Patched output SWF.
    #[arg(short, value_name = "OUT.SWF")]
    out: String,
    /// Recompiled SWF plus the class it defines, as SWF[:CLASS].
    /// Without :CLASS the last ABC in the file is used. Repeatable.
    #[arg(long, value_name = "SWF[:CLASS]", value_parser = plan::parse_replace_spec, required = true)]
    replace: Vec<Replace>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if let Err(e) = plan::run(&cli.app, &cli.main, &cli.replace, &cli.out) {
        eprintln!("error: {e}");
        // Valves are the caller's cue to fall back to FFDec.
        let code = match e {
            plan::PlanError::Valve { .. } => 3,
            plan::PlanError::Other(_) => 2,
        };
        return ExitCode::from(code);
    }
    ExitCode::SUCCESS
}
