//! `fontswf-cli`: `bin/fontswf` equivalent — open replacement for
//! the proprietary Adobe fontswf tool (`flex-fontkit.jar`, absent
//! from the Apache SDK).
//!
//! Converts a single font face (TTF/OTF/TTC/DFONT) into a
//! standalone font SWF (`DefineFont3`, or `DefineFont4` CFF
//! passthrough with `-4`) on the `flex-media` font transcoder,
//! shaped for the compiler's `@font-face src:url(…)` and
//! `[Embed(symbol=…)]` lookups (`Dictionary.getFontFace` /
//! `getTag`). The reference CLI surface, the interop contract,
//! and the named gates (`fontswf-cff-synthesis`,
//! `fontswf-cff-subset`, `fontswf-aaa-zones`,
//! `fontswf-face-index`) are documented in
//! `docs/workflow/fontswf.md`.

pub mod args;
pub mod build;
pub mod help;

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::args::{Args, parse};
use flex_cli_kit::text_io::{absolute_path, io_strerror};
use flex_cli_kit::{ExitCode, Invocation};

/// Run the tool over the invocation; returns the exit code
/// (success/help 0, any error 1).
pub fn run(inv: &mut Invocation<'_>) -> ExitCode {
    let started = Instant::now();
    let args = inv.arg_strings();
    let cwd = inv.env().cwd();
    let mut rep = inv.reporter();
    let parsed = match parse(&args) {
        Ok(parsed) => parsed,
        Err(message) => {
            let _ = write!(rep.stdout(), "{}", help::BANNER);
            rep.error(&message);
            return ExitCode::Failure;
        }
    };
    if parsed.help {
        let _ = write!(rep.stdout(), "{}\n{}", help::BANNER, help::usage());
        return ExitCode::Success;
    }
    let Some(input) = parsed.input.clone() else {
        let _ = write!(rep.stdout(), "{}", help::BANNER);
        let _ = writeln!(rep.stdout());
        let _ = writeln!(rep.stdout(), "Error: Missing font input path");
        let _ = write!(rep.stdout(), "{}", help::usage());
        return ExitCode::Failure;
    };
    let bytes = match std::fs::read(&input) {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = write!(rep.stdout(), "{}", help::BANNER);
            rep.error(&format!("{} ({})", input, io_strerror(&e)));
            return ExitCode::Failure;
        }
    };
    let _ = writeln!(rep.stdout(), "{}", help::BANNER.trim_end());
    let _ = writeln!(rep.stdout());
    let _ = writeln!(
        rep.stdout(),
        "Reading font from file:{}",
        absolute_path(&input, &cwd)
    );
    match build::build_font_swf(&bytes, &parsed) {
        Ok(built) => {
            for warning in &built.warnings {
                rep.warning(warning);
            }
            let output = output_path(&input, &parsed);
            if let Err(e) = std::fs::write(&output, &built.bytes) {
                rep.error(&format!("{} ({})", output.display(), io_strerror(&e)));
                return ExitCode::Failure;
            }
            let _ = writeln!(
                rep.stdout(),
                "Generated SWF at {} in {}ms",
                output.display(),
                started.elapsed().as_millis()
            );
            ExitCode::Success
        }
        Err(message) => {
            rep.error(&message);
            ExitCode::Failure
        }
    }
}

/// `-o` value, or the input path with its extension replaced by
/// `.swf` (the reference default output naming is not recorded;
/// see `docs/workflow/fontswf.md` §5).
fn output_path(input: &str, args: &Args) -> PathBuf {
    match &args.output {
        Some(path) => PathBuf::from(path),
        None => Path::new(input).with_extension("swf"),
    }
}
