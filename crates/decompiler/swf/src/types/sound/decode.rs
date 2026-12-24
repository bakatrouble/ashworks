// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound decoding dispatch (Java
//! `SoundFormat.getDecoder`/`decode`,
//! `flash/types/sound/SoundFormat.java:151-172,228-251`):
//! raw sound ranges (MP3 seek prefixes already
//! stripped by the caller, Java
//! `getRawSoundData`) decode to signed 16-bit
//! little-endian PCM, then `skip_samples` frames
//! are dropped from the front. MP3 frames decode
//! through the workspace's `nanomp3` decoder (the
//! repo-decided stand-in for Java's JLayer-based
//! `MP3Decoder`, `MP3Decoder.java:110-147`); the
//! decoded rate/channel count mutates the result
//! exactly as `MP3Decoder` mutates the Java
//! `SoundFormat`. Speex has no Java decoder
//! (`getDecoder` returns null) and stays
//! unsupported.

use super::adpcm::decode_adpcm;
use super::nellymoser::decode_nellymoser;
use super::sound_format::SoundFormat;
use super::sound_format::format;

/// Decoded PCM plus the post-decode rate/channel
/// fields (Java `SoundFormat` fields mutated by
/// the MP3/Nellymoser decoders).
#[derive(Debug, Clone)]
pub struct DecodedSound {
    /// Signed 16-bit little-endian PCM bytes
    /// (uncompressed inputs pass through verbatim).
    pub pcm: Vec<u8>,
    /// Sampling rate in Hz after decoding.
    pub sample_rate_hz: i32,
    /// Stereo flag after decoding.
    pub stereo: bool,
}

/// Decode one sound payload (Java
/// `SoundFormat.decode(soundInfo, ranges,
/// skipSamples)` with a null soundInfo).
/// `format` carries the tag rate/stereo/16-bit
/// fields (Nellymoser rates are forced onto it).
/// Returns `None` when the format has no decoder
/// (Speex/unknown) or MP3 data holds no frames.
#[must_use]
pub fn decode_sound_data(
    format: &SoundFormat,
    data: &[u8],
    skip_samples: i32,
) -> Option<DecodedSound> {
    let mut fmt = *format;
    fmt.ensure_format();
    let (mut pcm, mut rate_hz, mut stereo) = match fmt.format_id {
        format::UNCOMPRESSED_NATIVE_ENDIAN | format::UNCOMPRESSED_LITTLE_ENDIAN => {
            (data.to_vec(), fmt.sampling_rate, fmt.stereo)
        }
        format::ADPCM => (
            decode_adpcm(data, fmt.stereo),
            fmt.sampling_rate,
            fmt.stereo,
        ),
        format::MP3 => {
            let decoded = nanomp3::decode_all::<i16>(data);
            let mut pcm_bytes = Vec::with_capacity(decoded.samples.len() * 2);
            for sample in &decoded.samples {
                pcm_bytes.extend_from_slice(&sample.to_le_bytes());
            }
            let frame_stereo = match decoded.channels {
                Some(nanomp3::Channels::Stereo) => true,
                Some(nanomp3::Channels::Mono) => false,
                None => fmt.stereo,
            };
            let frame_rate = i32::try_from(decoded.sample_rate).unwrap_or(0);
            (
                pcm_bytes,
                if frame_rate > 0 {
                    frame_rate
                } else {
                    fmt.sampling_rate
                },
                frame_stereo,
            )
        }
        format::NELLYMOSER16KHZ | format::NELLYMOSER8KHZ | format::NELLYMOSER => {
            (decode_nellymoser(data), fmt.sampling_rate, false)
        }
        _ => return None,
    };
    if skip_samples > 0 {
        pcm = apply_skip(pcm, &fmt, stereo, skip_samples);
        let _ = (&mut rate_hz, &mut stereo);
    }
    Some(DecodedSound {
        pcm,
        sample_rate_hz: rate_hz,
        stereo,
    })
}

/// Java post-decode skip (`SoundFormat.java:238-248`):
/// drop `skip_samples` frames at the decoded
/// sample width/channel count.
fn apply_skip(pcm: Vec<u8>, fmt: &SoundFormat, stereo: bool, skip_samples: i32) -> Vec<u8> {
    if skip_samples <= 0 {
        return pcm;
    }
    let bytes_per_sample = if fmt.is_decoded_16bit() { 2 } else { 1 };
    let channels = if stereo { 2 } else { 1 };
    let skip = (usize::try_from(skip_samples).unwrap_or(usize::MAX))
        .saturating_mul(bytes_per_sample)
        .saturating_mul(channels);
    if skip >= pcm.len() {
        Vec::new()
    } else {
        pcm[skip..].to_vec()
    }
}
