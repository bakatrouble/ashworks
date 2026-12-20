// SPDX-License-Identifier: LGPL-3.0-or-later
//! Frame sound-envelope emission (split from `write`
//! for the file-size cap). Emission is genco-xml
//! tokens (see `write_tokens`).

use genco_lang_xml::Tokens;

use crate::model::Frame;
use crate::write_tokens::{Attr, container, empty, pair};

/// Envelope numbers are integral 44.1 kHz marks / levels
/// (Java `Long.toString` / `Integer.toString`); fractional
/// model values fall back to plain formatting.
#[expect(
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
pub(crate) fn sound_envelope_xml(frame: &Frame) -> Tokens {
    if frame.sound_envelope.is_empty() {
        return Tokens::new();
    }
    let points: Vec<Tokens> = frame
        .sound_envelope
        .iter()
        .map(|point| {
            let mut attrs: Vec<Attr> = Vec::new();
            if let Some(mark44) = point.mark44 {
                attrs.push(pair("mark44", &envelope_number(mark44)));
            }
            if let Some(level0) = point.level0 {
                attrs.push(pair("level0", &envelope_number(level0)));
            }
            if let Some(level1) = point.level1 {
                attrs.push(pair("level1", &envelope_number(level1)));
            }
            empty("SoundEnvelopePoint", &attrs)
        })
        .collect();
    container("SoundEnvelope", &[], &points)
}
