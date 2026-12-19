//! `flex-asc`: the `bin/asc` ActionScript-to-ABC compiler
//! library — port of `macromedia.asc.embedding.Main`
//! (FLEX-36 slice 4), extracted from `flex-sdk-cli`'s `asc`
//! module in FLEX-322 (cli C4' of
//! `docs/workflow/arch-review-cli.md` sections 3.7/4).
//!
//! The library is argv-free. Callers hand it a typed
//! [`Options`] snapshot per filespec:
//! [`compile::compile_file`] compiles one filespec and
//! reports the per-file outcome as a [`compile::Flow`]
//! (keep scanning, or stop with this code); [`run`] is the
//! whole-job entry on the `flex-cli-kit` contract
//! ([`Invocation`] in, [`ExitCode`] out) for embedders such
//! as the modern `flex asc` front end (FLEX-308): each
//! `(filespec, options)` job compiles in order with the
//! options snapshot taken for it, and the first
//! `Flow::Stop` ends the run with that code.
//!
//! The legacy `asc` binary stays in `flex-sdk-cli` as a thin
//! adapter owning the single-pass argv grammar, the
//! reference help text, the Java crash traces for missing
//! flag values / empty tokens, and exit-code rendering.
//! The split is forced by the reference semantics: switches
//! mutate one flag set while scanning `Main.main`, and each
//! filespec compiles immediately with the state accumulated
//! up to its own token (a `-p` after the filespec does not
//! apply to it; `-h` after a filespec still compiles that
//! file first). The adapter therefore drives
//! `compile_file` incrementally in scan order instead of
//! handing over one up-front job list.
//!
//! Behavior map and gaps: `docs/workflow/small-tools.md`
//! and `docs/workflow/asc-followups.md`. The `-f` flow-graph
//! flag is accepted and prints nothing (no emitter-call port
//! exists in `asc-frontend`); compile errors exit 0 on the
//! legacy binary, help/missing-filespec/crash paths exit 1
//! — those codes are the adapter's, not this library's.

pub mod abc_import;
pub mod alone;
pub mod classify;
pub mod compile;
pub mod doc;
pub mod doc_comment;
pub mod doc_elements;
pub mod emit;
pub mod names;
pub mod options;
pub mod outputs;
pub mod parse_checks;
pub mod registration;
pub mod report;
pub mod resolve;
pub mod strict_calls;
pub mod strict_walk;
pub mod swf;

pub use options::Options;

use flex_cli_kit::{ExitCode, Invocation};

/// Filespec suffix dispatch (`Main.main`): `.as`/`.es`/`.js`
/// by case-sensitive `endsWith`, else `""`.
#[must_use]
#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "Java endsWith is case-sensitive"
)]
pub fn filespec_ext(display: &str) -> &'static str {
    if display.ends_with(".as") {
        ".as"
    } else if display.ends_with(".es") {
        ".es"
    } else if display.ends_with(".js") {
        ".js"
    } else {
        ""
    }
}

/// Adapter letting the pipeline (which writes through
/// `fmt::Write`, the legacy tool shape) write to the kit's
/// `io::Write` streams for the duration of one run.
struct IoFmt<'a>(&'a mut dyn std::io::Write);

impl std::fmt::Write for IoFmt<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0
            .write_all(text.as_bytes())
            .map_err(|_| std::fmt::Error)
    }
}

/// Compile each `(filespec, options)` job in order over the
/// invocation's streams: the filespec suffix is derived
/// from the display name ([`filespec_ext`]), each compile
/// uses its own options snapshot, and the first
/// [`compile::Flow::Stop`] ends the run, mapped through the
/// kit's legacy `i32` conversion (`ExitCode::from_i32`).
/// Compile errors are diagnostics on stderr, not failures:
/// a run whose files all merely failed to compile still
/// returns `Success`, matching the reference binary.
pub fn run(inv: &mut Invocation<'_>, files: &[(String, Options)]) -> ExitCode {
    let mut reporter = inv.reporter();
    let (out, err) = reporter.split();
    let mut out = IoFmt(out);
    let mut err = IoFmt(err);
    for (display, options) in files {
        match compile::compile_file(display, filespec_ext(display), options, &mut out, &mut err) {
            compile::Flow::Continue => {}
            compile::Flow::Stop(code) => return ExitCode::from_i32(code),
        }
    }
    ExitCode::Success
}
