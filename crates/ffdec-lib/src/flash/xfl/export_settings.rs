// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `XFLExportSettings.java`
//! (`flash/xfl/XFLExportSettings.java:24-43`).

use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;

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
    /// all available cores in the exporter).
    pub threads: usize,
    /// Heuristic local variable naming
    /// (FLEX-251 port extension; default false).
    pub heuristic_local_names: bool,
    /// Deobfuscation level (FLEX-256 port
    /// extension over Java
    /// `Configuration.autoDeobfuscate`,
    /// `Configuration.java:91` default false;
    /// `None` = off, byte-identical output).
    /// Seeds the AS3 `ConvertData` mode and
    /// the AS1/2 `ActionList` mode.
    pub deobfuscation_level: Option<DeobfuscationLevel>,
}

impl Default for XflExportSettings {
    fn default() -> Self {
        Self {
            compressed: false,
            export_script: true,
            tween_detection_quality: 100,
            threads: 0,
            heuristic_local_names: false,
            deobfuscation_level: None,
        }
    }
}

impl XflExportSettings {
    /// AS3 `ConvertData.deobfuscationMode`
    /// seed (Java `DeobfuscationLevel.getLevel`
    /// values via `ConvertData.java:72`).
    #[must_use]
    pub const fn convert_deobfuscation_mode(self) -> i32 {
        match self.deobfuscation_level {
            Some(level) => level.level(),
            None => 0,
        }
    }

    /// AS1/2 `ActionList` deobfuscation mode
    /// (Java `SWF.getCachedActionList`:
    /// `autoDeobfuscate ? 1 : 0`, SWF.java:5037;
    /// the AS1/2 reader knows only on/off, so
    /// any level maps to 1).
    #[must_use]
    pub const fn action_deobfuscation_mode(self) -> i32 {
        match self.deobfuscation_level {
            Some(_) => 1,
            None => 0,
        }
    }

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
