// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter channel extraction for tween
//! detection (Java `FilterTweenDetector.read`
//! / `changing` / `normalizeIdentity`,
//! `FilterTweenDetector.java:28-331` subset),
//! ported onto the typed flex-xfl
//! `FilterEntry` model instead of XML attrs.
//!
//! Deviations (documented): the Java XML
//! attribute allow-list check has no model
//! equivalent (typed fields are the
//! allow-list); absent numeric attributes use
//! the Java defaults (blur 4, strength 1,
//! angle 45, distance 5, quality 1).
//! `write` (motion-object property curves,
//! lines 333-430) is deferred with the
//! MotionTweenDetector slice; `tolerance`
//! and `strengthPercent` are ported for it.

pub use super::filter_tween_identity::normalize_identity;

use ash_xfl::FilterEntry;

use super::filter_tween_read::FilterReadWalk;
use crate::numconv::count_f64_i64;

/// One recognized filter's numeric channels
/// (Java `FilterTweenDetector.Filter`).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterChannel {
    /// Native container prefix (`Blur`, `Glow`, ...).
    pub prefix: &'static str,
    /// Numeric attribute names in channel order.
    pub numeric: &'static [&'static str],
    /// Color attribute names in channel order.
    pub colors: &'static [&'static str],
    /// Channel values (strength scaled x100).
    pub values: Vec<f64>,
    /// Per-value tolerances.
    pub tolerances: Vec<f64>,
    /// Offset of `values[0]` in the sample
    /// value vector (Java `offset`, from 14).
    pub offset: usize,
    /// Gradient stop count (0 = not gradient).
    pub gradient_stops: usize,
    /// Discrete settings (name, integer value).
    pub settings: Vec<(&'static str, String)>,
}

/// Read filter channels from typed model
/// entries (Java `FilterTweenDetector.read`).
/// Returns `None` when any entry is not a
/// recognized native channel (Java `null`).
#[must_use]
pub fn read(entries: &[FilterEntry]) -> Option<Vec<FilterChannel>> {
    let mut walk = FilterReadWalk::new();
    walk.run(entries)
}

/// Whether any filter channel (value index
/// from index 14) changes across the sample range
/// (Java `FilterTweenDetector.changing`).
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "exact channel equality for change detection by design"
)]
pub fn changing(samples_values: &[&[f64]], start: usize, end: usize) -> bool {
    let first = samples_values[start];
    for values in &samples_values[start + 1..=end] {
        for (offset, &first_c) in first[14..].iter().enumerate() {
            let c = 14 + offset;
            if values.get(c).copied().unwrap_or(0.0) != first_c {
                return true;
            }
        }
    }
    false
}

/// Per-component tolerance for a filter
/// channel component (Java
/// `FilterTweenDetector.tolerance`).
///
/// # Panics
/// Panics when no channel covers the
/// component (Java `IllegalArgumentException`).
#[must_use]
pub fn tolerance(channel: &FilterChannel, component: usize) -> f64 {
    channel.tolerances[component - channel.offset]
}

/// Native CS6 strength percent for a scaled
/// strength value, or -1 (Java
/// `strengthPercent`, lines 327-331).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "fixed8 strength quantization (round/truncate)"
)]
pub fn strength_percent(value: f64) -> i64 {
    let fixed = (value * 256.0 / 100.0).round() as i64;
    let percent = (count_f64_i64(fixed) * 100.0 / 256.0).ceil() as i64;
    if (count_f64_i64(percent) * 256.0 / 100.0).floor() as i64 == fixed {
        percent
    } else {
        -1
    }
}
