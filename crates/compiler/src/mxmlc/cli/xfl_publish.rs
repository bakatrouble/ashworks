//! Authored publish-profile overrides (`AS3Strict`,
//! `OmitTraceActions`) for XFL targets: read from the
//! package publish settings, with malformed profiles
//! reported as compile errors at the call site.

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
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(strict) = ash_xfl_compile::publish_as3_strict(&settings) {
                Some(strict)
            } else {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: {}",
                    ash_xfl_compile::publish_settings_problem(&settings)
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(error) => {
            let _ = writeln!(stderr, "{target}: Error: {error}");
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
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(omit) = ash_xfl_compile::publish_omit_trace(&settings) {
                Some(omit)
            } else {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: {}",
                    ash_xfl_compile::publish_settings_problem(&settings)
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(error) => {
            let _ = writeln!(stderr, "{target}: Error: {error}");
            None
        }
    }
}
