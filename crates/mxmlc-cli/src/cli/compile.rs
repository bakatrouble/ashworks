//! One file-spec compile request plus the orchestrator: loading line,
//! MIME dispatch, target read, then the stage → drive → assemble phases.
//!
//! Phase bodies live in [`super::stage`], [`super::drive`] and
//! [`super::assemble`]; this file only wires them so each file stays under
//! the layout cap and [`compile_target`] stays readable.

use std::path::Path;
use std::process::ExitCode;

use flex_config::{FlexConfig, TokenContext};

use super::args::Args;
use super::diagnostics;
use super::{assemble, drive, stage};

/// One file-spec compile request: everything [`compile_target`] needs beyond
/// the already-resolved config (keeps the parameter list small).
pub(crate) struct CompileRequest<'a> {
    pub(crate) target: &'a str,
    pub(crate) config: &'a FlexConfig,
    pub(crate) tokens: &'a TokenContext,
    pub(crate) args: &'a Args,
    pub(crate) config_texts: &'a [String],
    pub(crate) link_report: Option<&'a Path>,
}

pub(crate) fn compile_target(
    request: &CompileRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // The loading line is printed by `run()` (it owns config resolution, so
    // it also covers the missing-spec shape); printing it here too would
    // duplicate it.

    let Some(mime) = diagnostics::mime_for_target(request.target) else {
        let _ = writeln!(stderr, "Error: Unsupported file type: {}", request.target);
        return ExitCode::from(1);
    };

    let text = match std::fs::read(request.target) {
        Ok(bytes) => flex_compiler_core::decode_source_text(&bytes),
        Err(e) => {
            // Reference `Error: unable to open '…'` exits 1 (one `Error:`
            // line → exit 1 under the exit-==count rule; measured against
            // the binary SDK, `mxmlc Missing.mxml` → exit 1).
            let _ = writeln!(stderr, "Error: cannot read '{}': {e}", request.target);
            return ExitCode::from(1);
        }
    };

    let staged = match stage::stage_inputs(request, &text, stderr) {
        Ok(staged) => staged,
        Err(code) => return code,
    };
    let driven = match drive::run_driver(
        staged,
        request.config.compiler.strict.value,
        request.target,
        &text,
        request.config.compiler.keep_generated_actionscript.value,
        &generated_dir(request),
        request.config.compiler.debug.value,
        &request.config.compiler.keep_as3_metadata.value,
        stderr,
    ) {
        Ok(driven) => driven,
        Err(code) => return code,
    };
    assemble::link_and_write(&driven, request, mime, &text, stdout, stderr)
}

/// Kept-sources directory next to the output file
/// (`ToolsConfiguration.createOutputDirectory(…, "generated")`:
/// output parent, falling back to the target's parent).
fn generated_dir(request: &CompileRequest<'_>) -> std::path::PathBuf {
    let derived;
    let output = if let Some(output) = &request.args.output {
        output.as_str()
    } else if let Some(tracked) = &request.config.output {
        tracked.value.as_str()
    } else {
        derived = std::path::Path::new(request.target)
            .with_extension("swf")
            .to_string_lossy()
            .into_owned();
        &derived
    };
    match std::path::Path::new(output).parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("generated"),
        _ => match std::path::Path::new(request.target).parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join("generated"),
            _ => std::path::PathBuf::from("generated"),
        },
    }
}
