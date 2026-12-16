//! Stream-sync sound slicing (SWF19 "Frame subdivision for
//! streaming sound"): ideal samples per SWF frame =
//! sample_rate / frame_rate; cumulative ideal targets are
//! rounded per frame boundary. Uncompressed blocks carry
//! exactly the samples between successive rounded targets.
//! MP3 blocks carry whole MP3 frames without exceeding the
//! cumulative ideal; each block's SeekSamples is the prior
//! frame's ideal-minus-actual difference (first block = 0
//! latency in our payloads), SampleCount is its sample total.
//! A frame that fits no whole MP3 frame gets an empty block
//! while frames remain; after the sound is exhausted the span
//! continues silently (no further blocks).
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "cumulative sample targets are range-checked (u16/i16) before casting; counts derive from in-memory payloads"
)]

use crate::xfl_sound::{guide_layer_has_sound, mark44_to_sample};
use crate::xfl_sprite::Lowerer;
use flex_xfl::{Frame, Layer};
use std::collections::HashMap;

struct StreamSpan {
    start: usize,
    end: usize,
    name: String,
    in44: Option<f64>,
    out44: Option<f64>,
}

/// Authored stream attrs beyond sync/name/trim points gate:
/// loops (no in-tree evidence Flash repeats stream data),
/// effects, and envelope points (stream blocks carry no
/// envelope; gain-baking is not evidenced) have no stream form.
fn stream_frame_gated(frame: &Frame) -> bool {
    !frame.sound_envelope.is_empty()
        || ["soundLoopMode", "soundLoop", "soundEffect"]
            .iter()
            .any(|attr| frame.raw_attrs.contains_key(*attr))
}

fn parse_mark(frame: &Frame, attr: &str) -> Option<f64> {
    frame
        .raw_attrs
        .get(attr)
        .map(|raw| raw.trim().parse::<f64>().unwrap_or(f64::NAN))
}

fn collect_spans(layers: &[&Layer]) -> Option<Vec<StreamSpan>> {
    let mut spans = Vec::new();
    for layer in layers {
        for frame in &layer.frames {
            if frame.raw_attrs.get("soundSync").map(String::as_str) != Some("stream") {
                continue;
            }
            if stream_frame_gated(frame) {
                return None;
            }
            let name = frame.raw_attrs.get("soundName")?.clone();
            if frame.duration == 0 {
                return None;
            }
            spans.push(StreamSpan {
                start: frame.index,
                end: frame.index.saturating_add(frame.duration as usize),
                name,
                in44: parse_mark(frame, "inPoint44"),
                out44: parse_mark(frame, "outPoint44"),
            });
        }
    }
    spans.sort_by_key(|s| s.start);
    for pair in spans.windows(2) {
        if pair[1].start < pair[0].end {
            return None;
        }
    }
    Some(spans)
}

fn ideal_target(k: usize, ideal: f64) -> i64 {
    ((k + 1) as f64 * ideal).round() as i64
}

impl<'a> Lowerer<'a> {
    /// Guide gate + combined StartSound/stream collection for
    /// one timeline (guide sounds gate: they would not publish).
    pub(crate) fn prepare_sounds(
        &mut self,
        timeline_layers: &[Layer],
        flat_layers: &[&Layer],
    ) -> Option<HashMap<usize, Vec<swf::Tag<'a>>>> {
        if guide_layer_has_sound(timeline_layers) {
            return None;
        }
        let mut by_frame = self.stream_sounds(flat_layers)?;
        for (index, tags) in self.frame_starts(flat_layers)? {
            by_frame.entry(index).or_default().extend(tags);
        }
        Some(by_frame)
    }

    /// SoundStreamHead + per-frame SoundStreamBlock tags by
    /// frame index for every stream span in this timeline.
    /// Overlapping spans gate (one stream at a time per
    /// timeline); every span's head precedes its first block.
    pub(crate) fn stream_sounds(
        &mut self,
        layers: &[&Layer],
    ) -> Option<HashMap<usize, Vec<swf::Tag<'a>>>> {
        let spans = collect_spans(layers)?;
        let mut by_frame: HashMap<usize, Vec<swf::Tag<'a>>> = HashMap::new();
        if spans.is_empty() {
            return Some(by_frame);
        }
        let fps = self.frame_rate;
        if !fps.is_finite() || fps <= 0.0 {
            return None;
        }
        for span in &spans {
            let (format, _num, payload, rate_hz) = self.resolve_sound(&span.name)?;
            let ideal = f64::from(rate_hz) / fps;
            let per_block = u16::try_from(ideal.round() as i64).ok()?;
            let is_mp3 = format.compression == swf::AudioCompression::Mp3;
            let (is16, stereo) = (format.is_16_bit, format.is_stereo);
            let head = swf::SoundStreamHead {
                stream_format: format.clone(),
                playback_format: format,
                num_samples_per_block: per_block,
                latency_seek: 0,
            };
            // Trim marks (44.1 kHz units) convert at the sound's
            // rate; inverted/empty ranges gate loudly.
            let in_s = match span.in44 {
                None => 0i64,
                Some(v) => i64::from(mark44_to_sample(v, rate_hz)?),
            };
            let out_s = match span.out44 {
                None => None,
                Some(v) => Some(i64::from(mark44_to_sample(v, rate_hz)?)),
            };
            if let Some(o) = out_s
                && in_s >= o
            {
                return None;
            }
            by_frame
                .entry(span.start)
                .or_default()
                .push(swf::Tag::SoundStreamHead2(head));
            if is_mp3 {
                slice_mp3(span, &payload, rate_hz, ideal, in_s, out_s, &mut by_frame)?;
            } else {
                let frame_bytes = (usize::from(is16) + 1) * (usize::from(stereo) + 1);
                let total = (payload.len() / frame_bytes) as i64;
                let end_s = out_s.unwrap_or(total).min(total);
                if in_s >= end_s {
                    return None;
                }
                let lo = (in_s as usize) * frame_bytes;
                let hi = (end_s as usize) * frame_bytes;
                slice_pcm(span, &payload[lo..hi], is16, stereo, ideal, &mut by_frame);
            }
        }
        Some(by_frame)
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "slicer carries span payload format points and accumulators like place_element"
)]
fn slice_pcm<'a>(
    span: &StreamSpan,
    payload: &[u8],
    is16: bool,
    stereo: bool,
    ideal: f64,
    by_frame: &mut HashMap<usize, Vec<swf::Tag<'a>>>,
) {
    let frame_bytes = (usize::from(is16) + 1) * (usize::from(stereo) + 1);
    let total = (payload.len() / frame_bytes) as i64;
    let mut prev = 0i64;
    for k in 0..(span.end - span.start) {
        if prev >= total {
            break;
        }
        let end = ideal_target(k, ideal).min(total);
        if end > prev {
            let lo = (prev as usize) * frame_bytes;
            let hi = (end as usize) * frame_bytes;
            let data: &'a [u8] = Box::leak(payload[lo..hi].to_vec().into_boxed_slice());
            by_frame
                .entry(span.start + k)
                .or_default()
                .push(swf::Tag::SoundStreamBlock(data));
        }
        prev = end;
    }
}

fn slice_mp3<'a>(
    span: &StreamSpan,
    payload: &[u8],
    rate_hz: u32,
    ideal: f64,
    in_s: i64,
    out_s: Option<i64>,
    by_frame: &mut HashMap<usize, Vec<swf::Tag<'a>>>,
) -> Option<()> {
    // Payload from build_sound MP3 path: [0,0] skip prefix
    // + stripped frames. Stream blocks re-emit whole frames
    // from the stripped payload (their own SampleCount +
    // SeekSamples header replaces the event skip prefix).
    let stripped = payload.strip_prefix(&[0, 0])?;
    let frames: Vec<nanomp3::Frame<'_>> = nanomp3::frames(stripped).collect();
    if frames.is_empty()
        || frames
            .iter()
            .any(|f| f.sample_rate != rate_hz || f.layer != 3)
    {
        return None;
    }
    // Trim at MP3 frame granularity: keep whole frames whose
    // start lies in [in_s, out_s). Deviation from the authored
    // marks is under one MP3 frame (SeekSamples refinement is
    // not modeled); empty trims gate.
    let end_limit = out_s.unwrap_or(i64::MAX);
    let mut acc: i64 = 0;
    let mut included: Vec<usize> = Vec::new();
    for (i, frame) in frames.iter().enumerate() {
        if acc >= in_s && acc < end_limit {
            included.push(i);
        }
        acc += frame.samples as i64;
    }
    if included.is_empty() {
        return None;
    }
    let mut cursor = 0usize;
    let mut written: i64 = 0;
    let mut prev_ideal_end: i64 = 0;
    for k in 0..(span.end - span.start) {
        if cursor >= included.len() {
            break;
        }
        let ideal_end = ideal_target(k, ideal);
        let mut count = 0usize;
        let mut count_samples: i64 = 0;
        while cursor + count < included.len()
            && written + count_samples + frames[included[cursor + count]].samples as i64
                <= ideal_end
        {
            count_samples += frames[included[cursor + count]].samples as i64;
            count += 1;
        }
        let seek: i16 = if k == 0 {
            0
        } else {
            i16::try_from(prev_ideal_end - written).ok()?
        };
        let sample_count = u16::try_from(count_samples).ok()?;
        let mut block = Vec::new();
        block.extend_from_slice(&sample_count.to_le_bytes());
        block.extend_from_slice(&seek.to_le_bytes());
        for &fi in &included[cursor..cursor + count] {
            block.extend_from_slice(frames[fi].data);
        }
        let data: &'a [u8] = Box::leak(block.into_boxed_slice());
        by_frame
            .entry(span.start + k)
            .or_default()
            .push(swf::Tag::SoundStreamBlock(data));
        cursor += count;
        written += count_samples;
        prev_ideal_end = ideal_end;
    }
    Some(())
}
