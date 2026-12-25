//! `-dump-config` side effect, extracted from [`super::driver`] so the
//! driver file stays under the layout cap; behavior is unchanged.

use std::process::ExitCode;

use ash_config::FlexConfig;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::driver_typed::{DiagnosticCollector, collect_block};

/// `-dump-config` side effect (dumps the config, then links).
/// Returns `Some(code)` when the driver should stop.
pub(crate) fn maybe_dump_config(
    parsed: &MxmlcArgs,
    config: &FlexConfig,
    sink: Option<&crate::compile_api::ArtifactSink>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Option<ExitCode> {
    let dump_path = parsed.output_extras.dump_config.as_ref()?;
    // The reference prints the tracked `output` value as given on the
    // command line; runners rewrite `-output` to an absolute path, so
    // relativize it against the workdir before dumping (the fingerprint
    // records the relative invocation).
    let cwd = std::env::current_dir().ok();
    let dumped = match (&cwd, &config.output) {
        (Some(cwd), Some(output)) => {
            let mut dumped_config = config.clone();
            if let Ok(rel) = std::path::Path::new(&output.value).strip_prefix(cwd)
                && let Some(tracked) = &mut dumped_config.output
            {
                tracked.value = rel.to_string_lossy().into_owned();
            }
            dumped_config.dump_xml()
        }
        _ => config.dump_xml(),
    };
    // Reference prints the dump path as given (relative `dump.xml`,
    // not the runner-rewritten absolute); relativize against the
    // workdir when inside it.
    let shown = cwd.and_then(|cwd| {
        dump_path
            .strip_prefix(&cwd)
            .ok()
            .map(std::path::Path::to_path_buf)
    });
    let shown = shown.as_deref().unwrap_or(dump_path);
    let _ = writeln!(stdout, "Writing configuration dump to {}", shown.display());
    // The dump is an explicit-path side file: it lands on disk in
    // both emission modes (a later compile failure still leaves
    // it behind, as in the reference), and the typed sink also
    // records a copy for the in-memory result.
    if std::fs::write(dump_path, &dumped).is_err() {
        // `Error: unable to open 'sub/dump.xml'` with `StartMessage`
        // already on stdout.
        let _ = write!(stdout, "{}", super::help::start_message());
        let shown_str = shown.display().to_string();
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Error,
            format!("unable to open '{shown_str}'"),
        )
        .with_code(ReportedCode::Output);
        let _ = write!(stderr, "{}\n{}", block.render(), super::help::HELP_SUFFIX);
        collect_block(records, &block);
        return Some(ExitCode::from(1));
    }
    if let Some(sink) = sink {
        sink.record(
            dump_path.clone(),
            dumped.into_bytes(),
            crate::compile_api::ArtifactKind::DumpConfig,
        );
    }
    // Fall through to compile after dumping.
    None
}
