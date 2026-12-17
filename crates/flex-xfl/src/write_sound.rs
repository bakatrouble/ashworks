// SPDX-License-Identifier: LGPL-3.0-or-later
//! Frame sound-envelope emission (split from `write`
//! for the file-size cap).

use crate::model::Frame;
use std::fmt::Write as _;

/// Envelope numbers are integral 44.1 kHz marks / levels
/// (Java `Long.toString` / `Integer.toString`); fractional
/// model values fall back to plain formatting.
#[allow(
    clippy::cast_possible_truncation,
    reason = "integral checked via fract()==0 and magnitude < 2^53 above"
)]
fn envelope_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// Sound envelope (Java `convertSoundUsage` writes
/// `<SoundEnvelope>` in the frame, XFLConverter.java:2866):
/// points carry 44.1 kHz marks + 0..=32768 levels.
pub(crate) fn sound_envelope_xml(frame: &Frame, out: &mut String) {
    if frame.sound_envelope.is_empty() {
        return;
    }
    out.push_str("<SoundEnvelope>");
    for point in &frame.sound_envelope {
        out.push_str("<SoundEnvelopePoint");
        if let Some(mark44) = point.mark44 {
            let _ = write!(out, " mark44=\"{}\"", envelope_number(mark44));
        }
        if let Some(level0) = point.level0 {
            let _ = write!(out, " level0=\"{}\"", envelope_number(level0));
        }
        if let Some(level1) = point.level1 {
            let _ = write!(out, " level1=\"{}\"", envelope_number(level1));
        }
        out.push_str("/>");
    }
    out.push_str("</SoundEnvelope>");
}
