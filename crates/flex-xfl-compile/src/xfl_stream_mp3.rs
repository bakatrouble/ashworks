//! MP3 stream envelopes: decode -> trim -> loop ->
//! gain-bake -> re-encode (see `xfl_stream`): SWF stream
//! blocks carry no envelope field, so an authored custom
//! envelope on an MP3 stream bakes as per-sample gain into
//! decoded PCM exactly like the PCM route
//! (`xfl_stream_loop::bake_envelope`), then the played
//! sequence re-encodes as one continuous MP3 stream.
//! Trims are sample-accurate on this route (no whole-frame
//! retention); loops replicate in the PCM domain before
//! encoding, so loop boundaries encode continuously.
//! The encoder's Info tag frame is dropped (it is not
//! audio); its priming is compensated by seating the
//! first block's SeekSamples at the encoder delay
//! (`rusty_mp3::encode::lametag::ENCODER_DELAY`), leaving
//! only the decoder-side priming every MP3 decode carries
//! plus tail padding under one MP3 frame.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "cumulative sample targets are range-checked (i64) before casting; counts derive from in-memory payloads"
)]

use crate::xfl_stream::ideal_target;
use crate::xfl_stream_loop::{StreamLoops, bake_envelope};
use flex_xfl::SoundEnvelopePoint;

/// Re-encoded envelope-route audio: whole MP3 frames as
/// `(samples, frame bytes)` in stream order (Info tag
/// dropped), plus the first block's SeekSamples (encoder
/// priming compensation).
pub(crate) struct EncodedEnvelope {
    pub frames: Vec<(i64, Vec<u8>)>,
    pub skip: i64,
}

/// Decode an MP3 sound payload (`[0,0]` skip prefix +
/// stripped frames), trim sample-accurate to `[in_s,
/// out_s)`, replicate per `loops` across the span's ideal
/// total (mirroring the PCM route), bake the envelope,
/// and re-encode CBR. `None` gates (unsupported shape:
/// format change mid-stream — permanent FU80 gate, no
/// reference decode-domain semantics; see the FU80
/// format-change disposition in
/// `docs/workflow/xfl-compilation.md` — non-Layer-III,
/// channel or rate mismatch, invalid envelope, encoder
/// failure).
#[allow(
    clippy::too_many_arguments,
    reason = "encode route carries span trim/loop/envelope points like slice_pcm"
)]
pub(crate) fn encode_envelope_mp3(
    payload: &[u8],
    rate_hz: u32,
    stereo: bool,
    in_s: i64,
    out_s: Option<i64>,
    loops: StreamLoops,
    envelope: &[SoundEnvelopePoint],
    span_frames: usize,
    ideal: f64,
) -> Option<EncodedEnvelope> {
    let stripped = payload.strip_prefix(&[0, 0])?;
    let decoded = nanomp3::decode_all::<i16>(stripped);
    let channels_ok = matches!(
        (stereo, decoded.channels),
        (true, Some(nanomp3::Channels::Stereo)) | (false, Some(nanomp3::Channels::Mono))
    );
    if decoded.format_changed
        || decoded.sample_rate != rate_hz
        || decoded.layer != 3
        || !channels_ok
    {
        return None;
    }
    let channels = usize::from(stereo) + 1;
    let total = i64::try_from(decoded.samples.len() / channels).ok()?;
    // Sample-accurate trim (mirrors the PCM route's
    // empty-range gate).
    let end_s = out_s.unwrap_or(total).min(total);
    if in_s >= end_s {
        return None;
    }
    let lo = usize::try_from(in_s).ok()? * channels;
    let hi = usize::try_from(end_s).ok()? * channels;
    let segment = &decoded.samples[lo..hi];
    let seg_samples = end_s - in_s;
    let needed = ideal_target(span_frames - 1, ideal);
    let reps = loops.repetitions(seg_samples, needed);
    let reps_i64 = i64::try_from(reps).ok()?;
    let take = usize::try_from(needed.min(seg_samples * reps_i64)).ok()? * channels;
    let mut sequence: Vec<i16> = Vec::with_capacity(take);
    while sequence.len() < take {
        let room = take - sequence.len();
        sequence.extend_from_slice(&segment[..room.min(segment.len())]);
    }
    let mut pcm: Vec<u8> = Vec::with_capacity(sequence.len() * 2);
    for sample in &sequence {
        pcm.extend_from_slice(&sample.to_le_bytes());
    }
    bake_envelope(&mut pcm, true, stereo, envelope, rate_hz)?;
    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig::default());
    encoder
        .push_pcm_s16le(&pcm, u16::try_from(channels).ok()?, rate_hz)
        .ok()?;
    encoder.finish();
    let mut packets: Vec<Vec<u8>> = Vec::new();
    loop {
        match encoder.next_packet() {
            Ok(packet) => packets.push(packet),
            Err(rusty_mp3::Error::Eof) => break,
            Err(_) => return None,
        }
    }
    // First packet is the Info/Xing tag frame (not audio).
    if packets.len() < 2 {
        return None;
    }
    let mut joined: Vec<u8> = Vec::new();
    for packet in &packets[1..] {
        joined.extend_from_slice(packet);
    }
    let frames: Vec<nanomp3::Frame<'_>> = nanomp3::frames(&joined).collect();
    if frames.is_empty()
        || frames
            .iter()
            .any(|f| f.sample_rate != rate_hz || f.layer != 3)
    {
        return None;
    }
    let frames = frames
        .iter()
        .map(|f| Some((i64::try_from(f.samples).ok()?, f.data.to_vec())))
        .collect::<Option<Vec<_>>>()?;
    Some(EncodedEnvelope {
        frames,
        skip: i64::try_from(rusty_mp3::encode::lametag::ENCODER_DELAY).ok()?,
    })
}

/// Prepared MP3 trim (non-envelope route): whole frames
/// overlapping `[in_s, out_s)` plus the first block's skip
/// (`in_s` minus the first included frame's start).
pub(crate) struct Mp3Prep<'x> {
    pub frames: Vec<nanomp3::Frame<'x>>,
    pub included: Vec<usize>,
    pub skip: i64,
}

pub(crate) fn prep_mp3(
    payload: &[u8],
    rate_hz: u32,
    in_s: i64,
    out_s: Option<i64>,
) -> Option<Mp3Prep<'_>> {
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
    // Overlap inclusion (refined in-point): the frame
    // containing in_s is included and its pre-trim samples
    // ride the first block's SeekSamples skip. Out-point
    // tails keep the containing frame whole (under one MP3
    // frame of tail deviation on this route; the envelope
    // route above trims sample-accurate instead).
    let end_limit = out_s.unwrap_or(i64::MAX);
    let mut acc: i64 = 0;
    let mut included: Vec<usize> = Vec::new();
    let mut first_start: i64 = 0;
    for (i, frame) in frames.iter().enumerate() {
        let start = acc;
        acc += i64::try_from(frame.samples).ok()?;
        if start < end_limit && acc > in_s {
            if included.is_empty() {
                first_start = start;
            }
            included.push(i);
        }
    }
    if included.is_empty() {
        return None;
    }
    Some(Mp3Prep {
        frames,
        included,
        skip: (in_s - first_start).max(0),
    })
}
