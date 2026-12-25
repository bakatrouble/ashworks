//! Authored publish-profile overrides (`AS3Strict`, `OmitTraceActions`,
//! `AS3Optimize`) and header-owned movie config values for XFL targets:
//! read from the package publish settings, with malformed profiles
//! reported as typed compile errors at the call site.

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::driver_typed::{DiagnosticCollector, collect_block};

/// Emit one XFL file-scoped error (`{target}: Error: {message}`) and
/// collect its typed record.
fn emit_xfl_error(
    target: &str,
    message: String,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
    code: ReportedCode,
) {
    let block =
        DiagnosticBlock::file_line(target, ReportedSeverity::Error, message).with_code(code);
    let _ = writeln!(stderr, "{}", block.render());
    collect_block(records, &block);
}

/// Authored AS3Strict override from the publish profile:
/// outer `None` = already-reported gate; inner `None` =
/// unauthored (caller keeps its strict setting).
#[expect(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
pub(crate) fn publish_strict_override(
    package: &ash_xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(strict) = ash_xfl_compile::publish_as3_strict(&settings) {
                Some(strict)
            } else {
                emit_xfl_error(
                    target,
                    ash_xfl_compile::publish_settings_problem(&settings),
                    stderr,
                    records,
                    ReportedCode::Xfl,
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(error) => {
            emit_xfl_error(
                target,
                error.to_string(),
                stderr,
                records,
                ReportedCode::Xfl,
            );
            None
        }
    }
}

/// Authored OmitTraceActions override from the publish
/// profile: outer `None` = already-reported gate; inner
/// `None` = unauthored (caller keeps today's omission).
#[expect(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
pub(crate) fn publish_omit_trace_override(
    package: &ash_xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(omit) = ash_xfl_compile::publish_omit_trace(&settings) {
                Some(omit)
            } else {
                emit_xfl_error(
                    target,
                    ash_xfl_compile::publish_settings_problem(&settings),
                    stderr,
                    records,
                    ReportedCode::Xfl,
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(error) => {
            emit_xfl_error(
                target,
                error.to_string(),
                stderr,
                records,
                ReportedCode::Xfl,
            );
            None
        }
    }
}

/// Authored AS3Optimize override from the publish profile:
/// outer `None` = already-reported gate; inner `None` = unauthored
/// (caller keeps its optimizer selection).
#[expect(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
pub(super) fn publish_optimize_override(
    package: &ash_xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(opt) = ash_xfl_compile::publish_as3_optimize(&settings) {
                Some(opt)
            } else {
                emit_xfl_error(
                    target,
                    ash_xfl_compile::publish_settings_problem(&settings),
                    stderr,
                    records,
                    ReportedCode::Xfl,
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(error) => {
            emit_xfl_error(
                target,
                error.to_string(),
                stderr,
                records,
                ReportedCode::Xfl,
            );
            None
        }
    }
}

/// `#RRGGBB` stage background (`DOMDocument` `backgroundColor`);
/// anything else keeps the linker default.
fn stage_background(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    Some((channel(0..2)?, channel(2..4)?, channel(4..6)?))
}

/// Movie config with header-owned publish settings applied
/// (compression/version) and the document's own stage
/// (size, frame rate, background from `DOMDocument` attrs —
/// the FLA's authored stage, not linker defaults). Other
/// defaults untouched when unauthored. `None` reports + gates.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "document stage px/rate round before casting; canvas-bounded values"
)]
pub(super) fn publish_movie_config(
    package: &ash_xfl::XflPackage,
    document: &ash_xfl::DomDocument,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Option<ash_linker::FlexMovieConfig> {
    let mut config = ash_linker::FlexMovieConfig::default();
    let stage = &document.stage;
    if stage.width.is_finite() && stage.width > 0.0 {
        config.width_px = stage.width.round() as u32;
    }
    if stage.height.is_finite() && stage.height > 0.0 {
        config.height_px = stage.height.round() as u32;
    }
    if stage.frame_rate.is_finite() && stage.frame_rate > 0.0 {
        config.frame_rate = stage.frame_rate as f32;
    }
    if let Some(background) = stage_background(&stage.background_color) {
        config.background = background;
    }
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            let Some(opts) = ash_xfl_compile::publish_header_options(&settings) else {
                emit_xfl_error(
                    target,
                    ash_xfl_compile::publish_settings_problem(&settings),
                    stderr,
                    records,
                    ReportedCode::Xfl,
                );
                return None;
            };
            if let Some(compress) = opts.compress {
                config.compress = compress;
            }
            config.lzma = opts.lzma;
            if let Some(version) = opts.version {
                config.swf_version = version;
            }
            Some(config)
        }
        Ok(None) => Some(config),
        Err(error) => {
            emit_xfl_error(
                target,
                error.to_string(),
                stderr,
                records,
                ReportedCode::Xfl,
            );
            None
        }
    }
}
