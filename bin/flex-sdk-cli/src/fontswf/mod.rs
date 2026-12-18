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

use crate::fontswf::args::{Args, parse};

/// Run the tool over `args` (without argv[0]); returns the exit
/// code (0 success/help, 1 any error).
pub fn run(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> i32 {
    let started = Instant::now();
    let parsed = match parse(args) {
        Ok(parsed) => parsed,
        Err(message) => {
            let _ = write!(out, "{}", help::BANNER);
            let _ = writeln!(err, "Error: {message}");
            return 1;
        }
    };
    if parsed.help {
        let _ = write!(out, "{}\n{}", help::BANNER, help::USAGE);
        return 0;
    }
    let Some(input) = parsed.input.clone() else {
        let _ = write!(out, "{}", help::BANNER);
        let _ = writeln!(out);
        let _ = writeln!(out, "Error: Missing font input path");
        let _ = write!(out, "{}", help::USAGE);
        return 1;
    };
    let bytes = match std::fs::read(&input) {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = write!(out, "{}", help::BANNER);
            let _ = writeln!(err, "Error: {} ({})", input, io_strerror(&e));
            return 1;
        }
    };
    let _ = writeln!(out, "{}", help::BANNER.trim_end());
    let _ = writeln!(out);
    let _ = writeln!(out, "Reading font from file:{}", absolute_path(&input));
    match build::build_font_swf(&bytes, &parsed) {
        Ok(built) => {
            for warning in &built.warnings {
                let _ = writeln!(err, "Warning: {warning}");
            }
            let output = output_path(&input, &parsed);
            if let Err(e) = std::fs::write(&output, &built.bytes) {
                let _ = writeln!(err, "Error: {} ({})", output.display(), io_strerror(&e));
                return 1;
            }
            let _ = writeln!(
                out,
                "Generated SWF at {} in {}ms",
                output.display(),
                started.elapsed().as_millis()
            );
            0
        }
        Err(message) => {
            let _ = writeln!(err, "Error: {message}");
            1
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

/// `File.getAbsolutePath` shape: cwd-joined when relative (same
/// helper contract as `digest-cli`).
fn absolute_path(path: &str) -> String {
    let p = Path::new(path);
    if p.is_absolute() {
        return path.to_string();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(p).to_string_lossy().into_owned(),
        Err(_) => path.to_string(),
    }
}

/// OS strerror text without Rust's ` (os error N)` suffix.
fn io_strerror(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(idx) => text[..idx].to_string(),
        None => text,
    }
}
