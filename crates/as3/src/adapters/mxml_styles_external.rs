//! External `<fx:Style source="…">` handling
//! (`SyntaxAnalyzer.analyze(StyleNode)`, `SyntaxAnalyzer.java:
//! 107-148`): ignore-inline warning, binding-expression error,
//! not-found error, and standalone parsing of the external file.
//! Split from `mxml_styles` for the layout cap.

use super::embed;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{CompileError, ReportedCode, Source};

/// Split the rendered stream into call-site warnings (external
/// entries only) and the abort result: with errors, the whole
/// stream is the diagnostic body; without, it is discarded except
/// for the external warnings.
pub(super) fn finish_styles(
    source: &Source,
    rendered: &[(bool, DiagnosticBlock)],
    errors: usize,
) -> (Vec<DiagnosticBlock>, Result<(), CompileError>) {
    let warnings: Vec<DiagnosticBlock> = rendered
        .iter()
        .filter(|(surface, _)| *surface)
        .map(|(_, block)| block.clone())
        .collect();
    if errors > 0 {
        let blocks: Vec<DiagnosticBlock> = rendered.iter().map(|(_, b)| b.clone()).collect();
        return (
            warnings,
            Err(embed::css_diagnostics_error(source, &blocks, errors)),
        );
    }
    (warnings, Ok(()))
}

/// One `<fx:Style source="…">` block (`SyntaxAnalyzer.java:107-148`):
/// ignore-inline warning, binding-expression error, not-found error,
/// or a standalone parse of the external file (diagnostics carry the
/// CSS file's own path/lines, `parseStyle(node, file.getName(), …)`).
#[expect(
    clippy::too_many_arguments,
    reason = "style-block context threaded beside accumulators"
)]
pub(super) fn check_external_style(
    source: &Source,
    path: &str,
    file_lines: &[&str],
    inner: &str,
    src: &str,
    src_line: usize,
    rendered: &mut Vec<(bool, DiagnosticBlock)>,
    errors: &mut usize,
) {
    use ash_css::CheckLevel;
    let generic = |diag: &ash_css::CssDiag| {
        DiagnosticBlock::generic(
            path,
            diag.line,
            diag.level == CheckLevel::Warning,
            &diag.message,
            file_lines,
        )
        .with_code(ReportedCode::Css)
    };
    if !inner.trim().is_empty() {
        rendered.push((
            true,
            generic(&ash_css::CssDiag {
                line: i32::try_from(src_line).unwrap_or(i32::MAX),
                level: CheckLevel::Warning,
                sac: false,
                message: "Ignoring embedded stylesheet because a source file was defined."
                    .to_string(),
            }),
        ));
    }
    if ash_mxml::r#gen::is_binding_expression(src) {
        *errors += 1;
        rendered.push((
            false,
            generic(&ash_css::CssDiag {
                line: i32::try_from(src_line).unwrap_or(i32::MAX),
                level: CheckLevel::Error,
                sac: false,
                message:
                    "Data binding expressions not supported with attributes processed at compile time."
                        .to_string(),
            }),
        ));
        return;
    }
    let candidate = {
        let raw = std::path::Path::new(src);
        if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            match source.file_path.as_deref().and_then(|f| f.parent()) {
                Some(dir) => dir.join(raw),
                None => raw.to_path_buf(),
            }
        }
    };
    let Ok(bytes) = std::fs::read(&candidate) else {
        *errors += 1;
        rendered.push((
            false,
            generic(&ash_css::CssDiag {
                line: i32::try_from(src_line).unwrap_or(i32::MAX),
                level: CheckLevel::Error,
                sac: false,
                message: format!("Problem finding external stylesheet: {src}"),
            }),
        ));
        return;
    };
    let css_text = ash_resolve::decode_source_text(&bytes);
    let css_path = super::external_xml::display_candidate(&candidate);
    let css_lines: Vec<&str> = css_text.lines().collect();
    let check = ash_css::check_stylesheet(&css_text, false, 0);
    for diag in &check.diags {
        let block = if diag.sac {
            embed::css_error_block_record(&css_path, &css_lines, diag)
        } else {
            embed::generic_block_record(&css_path, &css_lines, diag)
        };
        if diag.level == CheckLevel::Error {
            *errors += 1;
            rendered.push((false, block));
        } else {
            rendered.push((true, block));
        }
    }
    if check.parse_error {
        *errors += 1;
        rendered.push((
            false,
            DiagnosticBlock::stylesheet_parse_error(&css_path, None).with_code(ReportedCode::Css),
        ));
    }
}
