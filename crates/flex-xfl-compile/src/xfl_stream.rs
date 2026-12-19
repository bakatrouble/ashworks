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
//! continues silently (no further blocks). Loops repeat the
//! trimmed segment across the span; PCM envelopes bake as
//! gain (see `xfl_stream_loop`); MP3 in-trims refine through
//! the first block's SeekSamples (out-trims keep whole final
//! frames, under one MP3 frame of tail deviation). MP3
//! envelopes decode, bake, and re-encode sample-accurate
//! (`xfl_stream_mp3`); their first block instead seats
//! SeekSamples at the encoder priming.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "cumulative sample targets are range-checked (u16/i16) before casting; counts derive from in-memory payloads"
)]

use crate::xfl_sound::{guide_layer_has_sound, mark44_to_sample};
use crate::xfl_sprite::Lowerer;
use crate::xfl_stream_loop::{StreamLoops, bake_envelope, parse_stream_loops};
use crate::xfl_stream_mp3::{EncodedEnvelope, Mp3Prep, encode_envelope_mp3, prep_mp3};
use flex_xfl::{Frame, Layer, SoundEnvelopePoint};
use std::collections::HashMap;

struct StreamSpan {
    start: usize,
    end: usize,
    name: String,
    in44: Option<f64>,
    out44: Option<f64>,
    loops: StreamLoops,
    envelope: Vec<SoundEnvelopePoint>,
}

/// Prepared MP3 route for one span: whole-frame prep
/// (no envelope) or decode/bake/re-encode (envelope).
enum Mp3Route<'x> {
    Prepared(Mp3Prep<'x>),
    Encoded(EncodedEnvelope),
}

impl Mp3Route<'_> {
    fn skip(&self) -> i64 {
        match self {
            Mp3Route::Prepared(prep) => prep.skip,
            Mp3Route::Encoded(enc) => enc.skip,
        }
    }
}

impl StreamSpan {
    fn mp3_route<'x>(
        &self,
        payload: &'x [u8],
        rate_hz: u32,
        stereo: bool,
        in_s: i64,
        out_s: Option<i64>,
        ideal: f64,
    ) -> Option<Mp3Route<'x>> {
        if self.envelope.is_empty() {
            Some(Mp3Route::Prepared(prep_mp3(payload, rate_hz, in_s, out_s)?))
        } else {
            Some(Mp3Route::Encoded(encode_envelope_mp3(
                payload,
                rate_hz,
                stereo,
                in_s,
                out_s,
                self.loops,
                &self.envelope,
                self.end - self.start,
                ideal,
            )?))
        }
    }
}

/// Preset effects without envelope points gate (preset
/// generation is unimplemented, as on the event route);
/// envelope points are authoritative when present. Loop
/// attrs parse via `parse_stream_loops` (malformed gates).
fn stream_frame_gated(frame: &Frame) -> bool {
    frame.sound_envelope.is_empty() && frame.raw_attrs.contains_key("soundEffect")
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
                loops: parse_stream_loops(frame)?,
                envelope: frame.sound_envelope.clone(),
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

pub(crate) fn ideal_target(k: usize, ideal: f64) -> i64 {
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
            // MP3 prep (trim inclusion + first-block skip)
            // decides the head LatencySeek (= first block's
            // SeekSamples per the SWF spec). Enveloped MP3
            // streams take the decode/bake/re-encode route
            // instead (`xfl_stream_mp3`); its skip seats the
            // encoder priming.
            let mp3_route = if is_mp3 {
                Some(span.mp3_route(&payload, rate_hz, stereo, in_s, out_s, ideal)?)
            } else {
                None
            };
            let first_skip = mp3_route.as_ref().map_or(0, Mp3Route::skip);
            let head = swf::SoundStreamHead {
                stream_format: format.clone(),
                playback_format: format,
                num_samples_per_block: per_block,
                latency_seek: i16::try_from(first_skip).ok()?,
            };
            by_frame
                .entry(span.start)
                .or_default()
                .push(swf::Tag::SoundStreamHead2(head));
            match &mp3_route {
                Some(Mp3Route::Prepared(prep)) => slice_mp3(span, prep, ideal, &mut by_frame)?,
                Some(Mp3Route::Encoded(enc)) => {
                    slice_encoded(span, enc, ideal, &mut by_frame)?;
                }
                None => {
                    let frame_bytes = (usize::from(is16) + 1) * (usize::from(stereo) + 1);
                    let total = (payload.len() / frame_bytes) as i64;
                    let end_s = out_s.unwrap_or(total).min(total);
                    if in_s >= end_s {
                        return None;
                    }
                    let lo = (in_s as usize) * frame_bytes;
                    let hi = (end_s as usize) * frame_bytes;
                    let segment = &payload[lo..hi];
                    let seg_samples = end_s - in_s;
                    let needed = ideal_target(span.end - span.start - 1, ideal);
                    let reps = span.loops.repetitions(seg_samples, needed);
                    let take = (needed.min(seg_samples * reps as i64) as usize) * frame_bytes;
                    let mut sequence = Vec::with_capacity(take);
                    while sequence.len() < take {
                        let room = take - sequence.len();
                        sequence.extend_from_slice(&segment[..room.min(segment.len())]);
                    }
                    if !span.envelope.is_empty() {
                        bake_envelope(&mut sequence, is16, stereo, &span.envelope, rate_hz)?;
                    }
                    slice_pcm(span, &sequence, is16, stereo, ideal, &mut by_frame);
                }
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

fn slice_mp3(
    span: &StreamSpan,
    prep: &Mp3Prep<'_>,
    ideal: f64,
    by_frame: &mut HashMap<usize, Vec<swf::Tag<'_>>>,
) -> Option<()> {
    let frames = &prep.frames;
    let seg_samples: i64 = prep
        .included
        .iter()
        .map(|&i| frames[i].samples as i64)
        .sum();
    // Loop sequence: the included frame run repeated (MP3
    // frames re-emitted byte-wise; a re-encoded continuous
    // stream is not modeled at loop boundaries). Truncated
    // to the span's ideal total.
    let needed = ideal_target(span.end - span.start - 1, ideal);
    let reps = span.loops.repetitions(seg_samples, needed);
    let mut sequence: Vec<usize> = Vec::new();
    let mut built_samples: i64 = 0;
    'outer: for _ in 0..reps {
        for &fi in &prep.included {
            sequence.push(fi);
            built_samples += frames[fi].samples as i64;
            if built_samples >= needed {
                break 'outer;
            }
        }
    }
    let owned: Vec<(i64, &[u8])> = frames.iter().map(|f| (f.samples as i64, f.data)).collect();
    distribute_mp3(span, &owned, &sequence, prep.skip, ideal, by_frame)
}

/// Slice a re-encoded envelope-route stream: its frames
/// already carry the trimmed/loops/baked played sequence
/// continuously, so they distribute in order with the
/// encoder-priming skip.
fn slice_encoded(
    span: &StreamSpan,
    enc: &EncodedEnvelope,
    ideal: f64,
    by_frame: &mut HashMap<usize, Vec<swf::Tag<'_>>>,
) -> Option<()> {
    let frames: Vec<(i64, &[u8])> = enc
        .frames
        .iter()
        .map(|(samples, data)| (*samples, data.as_slice()))
        .collect();
    let sequence: Vec<usize> = (0..frames.len()).collect();
    distribute_mp3(span, &frames, &sequence, enc.skip, ideal, by_frame)
}

/// Whole-frame distribution over `sequence` indices into
/// `frames` (`(samples, bytes)`): frames join a block
/// while the cumulative played total (excluding the
/// first block's `skip`) stays within the ideal target;
/// later blocks seat SeekSamples at the ideal drift.
fn distribute_mp3<'a>(
    span: &StreamSpan,
    frames: &[(i64, &[u8])],
    sequence: &[usize],
    skip: i64,
    ideal: f64,
    by_frame: &mut HashMap<usize, Vec<swf::Tag<'a>>>,
) -> Option<()> {
    let mut cursor = 0usize;
    // Played samples exclude the first block's skipped head.
    let mut written: i64 = 0;
    let mut prev_ideal_end: i64 = 0;
    for k in 0..(span.end - span.start) {
        if cursor >= sequence.len() {
            break;
        }
        let ideal_end = ideal_target(k, ideal);
        let mut count = 0usize;
        let mut count_samples: i64 = 0;
        while cursor + count < sequence.len() {
            let next = frames[sequence[cursor + count]].0;
            let skip_now = if k == 0 { skip } else { 0 };
            if written + count_samples + next - skip_now > ideal_end {
                break;
            }
            count_samples += next;
            count += 1;
        }
        let seek: i16 = if k == 0 {
            i16::try_from(skip).ok()?
        } else {
            i16::try_from(prev_ideal_end - written).ok()?
        };
        let sample_count = u16::try_from(count_samples).ok()?;
        let mut block = Vec::new();
        block.extend_from_slice(&sample_count.to_le_bytes());
        block.extend_from_slice(&seek.to_le_bytes());
        for &fi in &sequence[cursor..cursor + count] {
            block.extend_from_slice(frames[fi].1);
        }
        let data: &'a [u8] = Box::leak(block.into_boxed_slice());
        by_frame
            .entry(span.start + k)
            .or_default()
            .push(swf::Tag::SoundStreamBlock(data));
        cursor += count;
        written += count_samples - if k == 0 { skip } else { 0 };
        prev_ideal_end = ideal_end;
    }
    Some(())
}
