// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/deobfuscation`: the
//! AS1/2 deobfuscator passes and small detectors.
//!
//! `ActionDeobfuscator` (the pass driver and its
//! `executeActions` interpreter) lands with the
//! reader mode-1 wiring slice; the execute
//! interpreter foundation it runs on
//! (`LocalDataArea`, runtime object model,
//! per-action `execute` bodies) is in place.

/// Broken-script detection (Java
/// `BrokenScriptDetector`).
pub mod broken_script_detector;

pub use broken_script_detector::BrokenScriptDetector;
