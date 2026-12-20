//! Frame sound envelope model (`<SoundEnvelope>` points).

use crate::model::RawAttrs;

/// One `<SoundEnvelopePoint>`: `mark44` sample position at
/// 44.1 kHz, `level0`/`level1` left/right volumes (32768 = full).
#[derive(Debug, Clone, PartialEq)]
pub struct SoundEnvelopePoint {
    pub mark44: Option<f64>,
    pub level0: Option<f64>,
    pub level1: Option<f64>,
    pub raw_attrs: RawAttrs,
}
