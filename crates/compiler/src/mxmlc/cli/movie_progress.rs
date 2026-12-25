//! RSL progress diagnostics and target display (split from `movie_emit`
//! for the layout cap).

use std::path::Path;

use ash_linker::{FrameworkScript, RslLink};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::driver_typed::{DiagnosticCollector, collect_block};
use crate::mxmlc::staging::validate::MISSING_FACTORY_CLASS_WARNING;
use crate::mxmlc::staging::validate::required_rsl_lines;

/// Absolute display form of the target (reference diagnostic paths).
#[must_use]
pub(crate) fn absolute_target(target: &str) -> String {
    let path = Path::new(target);
    if path.is_absolute() {
        return target.to_string();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path).to_string_lossy().into_owned(),
        Err(_) => target.to_string(),
    }
}

/// RSL progress lines for the movie (`Required RSLs:` + URLs, or the
/// loader-less warning). Extracted from [`super::movie_emit::assemble_movie`].
#[expect(
    clippy::too_many_arguments,
    reason = "RSL progress threads framework scripts, links, URLs, loader flag, writers and record sink"
)]
pub(crate) fn emit_rsl_progress(
    framework: &[FrameworkScript],
    rsl_links: &[RslLink],
    runtime_urls: &[String],
    has_loader: bool,
    target: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) {
    if !has_loader {
        let display = absolute_target(target);
        let block = DiagnosticBlock::file_error_with(
            &display,
            ReportedSeverity::Warning,
            MISSING_FACTORY_CLASS_WARNING,
        )
        .with_code(ReportedCode::PreLink);
        let _ = write!(stderr, "{}", block.render());
        collect_block(records, &block);
        return;
    }
    let _ = writeln!(stdout, "Required RSLs:");
    let contributing: std::collections::HashSet<&str> = framework
        .iter()
        .map(|script| {
            Path::new(&script.swc_location)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&script.swc_location)
        })
        .collect();
    let used: Vec<RslLink> = rsl_links
        .iter()
        .filter(|link| {
            Path::new(&link.swc)
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|base| contributing.contains(base))
        })
        .cloned()
        .collect();
    for line in required_rsl_lines(&used) {
        let _ = writeln!(stdout, "{line}");
    }
    for url in runtime_urls {
        let _ = writeln!(stdout, "    {url}");
    }
}
