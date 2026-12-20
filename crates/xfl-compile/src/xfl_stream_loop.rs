//! Stream loop counts and PCM envelope baking for
//! stream-sync sounds (see `xfl_stream`): loops repeat
//! the trimmed segment across the span (Adobe/Phoenix
//! authoring: the trimmed part repeats), and custom
//! envelope points bake as per-sample gain over the
//! played sequence (SWF stream blocks carry no envelope
//! field; publishers mix/bake stream audio). MP3 streams
//! bake the same way over decoded PCM, then re-encode
//! (see `xfl_stream_mp3`).
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "envelope gains are validated 0..=32768 levels; baked samples clamp before casting"
)]

use crate::xfl_sound::mark44_to_sample;
use flex_xfl::{Frame, SoundEnvelopePoint};

/// Authored stream repetitions, mirroring the event
/// route's `soundLoopMode`/`soundLoop` dispositions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StreamLoops {
    Once,
    Repeat(u16),
    Infinite,
}

pub(crate) fn parse_stream_loops(frame: &Frame) -> Option<StreamLoops> {
    let count = match frame.raw_attrs.get("soundLoop") {
        None => None,
        Some(raw) => Some(raw.trim().parse::<u16>().ok()?),
    };
    match (
        frame.raw_attrs.get("soundLoopMode").map(String::as_str),
        count,
    ) {
        (None, None) => Some(StreamLoops::Once),
        (None | Some("repeat"), Some(c)) if c > 0 => Some(StreamLoops::Repeat(c)),
        (Some("loop"), None | Some(32767)) => Some(StreamLoops::Infinite),
        _ => None,
    }
}

impl StreamLoops {
    /// Repetitions needed to cover `needed` played samples
    /// of a `seg_samples`-long trimmed segment.
    pub(crate) fn repetitions(self, seg_samples: i64, needed: i64) -> usize {
        match self {
            StreamLoops::Once => 1,
            StreamLoops::Repeat(n) => usize::from(n),
            StreamLoops::Infinite => {
                let seg = seg_samples.max(1);
                usize::try_from(((needed + seg - 1) / seg).max(1)).unwrap_or(1)
            }
        }
    }
}

struct GainPoint {
    sample: u32,
    left: f32,
    right: f32,
}

/// Convert authored points like the event route (mark44
/// required, levels 0..=32768 with absent = silence),
/// sorted by sample with duplicate marks last-wins.
fn convert_points(points: &[SoundEnvelopePoint], rate_hz: u32) -> Option<Vec<GainPoint>> {
    let mut converted = Vec::with_capacity(points.len());
    for point in points {
        let level = |v: Option<f64>| -> Option<f32> {
            let v = v.unwrap_or(0.0);
            (v.is_finite() && (0.0..=32768.0).contains(&v)).then_some((v / 32768.0) as f32)
        };
        converted.push(GainPoint {
            sample: mark44_to_sample(point.mark44?, rate_hz)?,
            left: level(point.level0)?,
            right: level(point.level1)?,
        });
    }
    converted.sort_by_key(|p| p.sample);
    let mut deduped: Vec<GainPoint> = Vec::with_capacity(converted.len());
    for point in converted {
        match deduped.last_mut() {
            Some(last) if last.sample == point.sample => *last = point,
            _ => deduped.push(point),
        }
    }
    Some(deduped)
}

fn gain_at(points: &[GainPoint], sample: u32) -> (f32, f32) {
    let first = &points[0];
    if sample <= first.sample {
        return (first.left, first.right);
    }
    let last = &points[points.len() - 1];
    if sample >= last.sample {
        return (last.left, last.right);
    }
    let hi = points.partition_point(|p| p.sample <= sample);
    let (a, b) = (&points[hi - 1], &points[hi]);
    let t = (sample - a.sample) as f32 / (b.sample - a.sample) as f32;
    (
        a.left + (b.left - a.left) * t,
        a.right + (b.right - a.right) * t,
    )
}

/// Bake envelope gain into uncompressed PCM data in place
/// (16-bit signed LE or 8-bit unsigned biased samples,
/// per-channel gains; mono averages the channel levels,
/// matching the event-envelope player convention).
/// Holds flat past the first/last point.
pub(crate) fn bake_envelope(
    data: &mut [u8],
    is_16_bit: bool,
    stereo: bool,
    points: &[SoundEnvelopePoint],
    rate_hz: u32,
) -> Option<()> {
    let gains = convert_points(points, rate_hz)?;
    if gains.is_empty() {
        return Some(());
    }
    let channels = usize::from(stereo) + 1;
    if is_16_bit {
        let frame = 2 * channels;
        for (index, chunk) in data.chunks_exact_mut(frame).enumerate() {
            let (mut left, mut right) = gain_at(&gains, u32::try_from(index).ok()?);
            if !stereo {
                left = left.midpoint(right);
                right = left;
            }
            for (slot, gain) in [(0usize, left), (1usize, right)] {
                if slot < channels {
                    let at = slot * 2;
                    let value = i16::from_le_bytes([chunk[at], chunk[at + 1]]);
                    let scaled = ((f32::from(value) * gain).round()).clamp(-32768.0, 32767.0);
                    chunk[at..at + 2].copy_from_slice(&(scaled as i16).to_le_bytes());
                }
            }
        }
    } else {
        for (index, chunk) in data.chunks_exact_mut(channels).enumerate() {
            let (mut left, mut right) = gain_at(&gains, u32::try_from(index).ok()?);
            if !stereo {
                left = left.midpoint(right);
                right = left;
            }
            for (slot, gain) in [(0usize, left), (1usize, right)] {
                if slot < channels {
                    let centered = f32::from(chunk[slot]) - 128.0;
                    let scaled = (128.0 + (centered * gain).round()).clamp(0.0, 255.0);
                    chunk[slot] = scaled as u8;
                }
            }
        }
    }
    Some(())
}
