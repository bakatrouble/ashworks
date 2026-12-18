// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `XFLExportSettings.java`
//! (`flash/xfl/XFLExportSettings.java:24-43`).

/// XFL export settings (Java
/// `XFLExportSettings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XflExportSettings {
    /// Compressed (binary FLA) output flag
    /// (Java `compressed`); the XFL writer in
    /// this crate always emits the loose XFL
    /// form, so the flag is carried for parity
    /// with the Java selection rules.
    pub compressed: bool,
    /// Export script flag (Java
    /// `exportScript`, default `true`).
    pub export_script: bool,
    /// Tween detection quality 0..=100 (Java
    /// `tweenDetectionQuality`, default 100).
    pub tween_detection_quality: i32,
    /// Pack-render thread count for the AS3
    /// script export step (port plumbing;
    /// Java shares the application pool).
    /// `0` selects auto (available parallelism
    /// capped at 16 in the exporter).
    pub threads: usize,
    /// Heuristic local variable naming
    /// (FLEX-251 port extension; default false).
    pub heuristic_local_names: bool,
}

impl Default for XflExportSettings {
    fn default() -> Self {
        Self {
            compressed: false,
            export_script: true,
            tween_detection_quality: 100,
            threads: 0,
            heuristic_local_names: false,
        }
    }
}

impl XflExportSettings {
    /// Validate the tween-detection quality
    /// range (Java `XFLConverter.java:6032-6034`
    /// `IllegalArgumentException`).
    ///
    /// # Errors
    /// Returns the offending quality when it
    /// is outside `0..=100`.
    pub fn validate_tween_quality(self) -> Result<Self, i32> {
        if self.tween_detection_quality < 0 || self.tween_detection_quality > 100 {
            Err(self.tween_detection_quality)
        } else {
            Ok(self)
        }
    }
}
