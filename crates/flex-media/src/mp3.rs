#![expect(
    clippy::cast_possible_truncation,
    reason = "DefineSound rate is 11025/22050/44100 by the probe match above; the u16 cast is exact"
)]
//! MP3 → `DefineSound` probe (spike decision: `nanomp3` 0.2).
//!
//! Ports `flex2.compiler.media.SoundTranscoder` (MP3-only, `audio/mpeg`):
//! Java hand-rolls a frame-sync scan (`readFully`), a header parse with the
//! `mp3frequencies` table (only 11025/22050/44100 Hz accepted, else
//! `UnsupportedSamplingRate`), and a `countFrames` walk over per-frame
//! bitrate/length headers (`format=2`, `size=1`/16-bit, 2-byte zero skip
//! header, `sampleCount = frames × samplesPerFrame`).
//!
//! This module replaces the hand-rolled tables with `nanomp3` 0.2, keeping
//! Java-observable behavior (see `docs/workflow/spike-media-mp3.md`):
//!
//! | Java step | `nanomp3` equivalent |
//! |---|---|
//! | `readFully` sync scan (strip leading tags) | [`nanomp3::strip_tags`] (+ trailing `ID3v1`/`APEv2`, a strict improvement — Java keeps trailing junk in `DefineSound.data`) |
//! | `mp3frequencies` header → `rate` 1/2/3 | first [`nanomp3::Frame`]'s `sample_rate`, mapped 11025→1, 22050→2, 44100→3, else [`Mp3Error::UnsupportedSamplingRate`] |
//! | channel mode → `type` mono/stereo | [`nanomp3::Frame`]'s `channels` |
//! | `countFrames` walk (bitrate/length validation, LAME off-by-one retry) | [`nanomp3::frames`] iterator (validates chained headers, minimp3-exact) |
//! | `sampleCount = frames × (layer==I ? 384 : 1152)` | literal port of Java `countFrames` over the skip-prefixed data (its 144·bitrate/rate stepping mis-walks MPEG2 streams exactly like Java) |
//! | `NotInMP3Format` (< 5 bytes / no sync) | [`nanomp3::detect`] == false → [`Mp3Error::NotMp3`] |
//! | `CouldNotDetermineSampleFrameCount` | zero valid frames → [`Mp3Error::CouldNotDetermineSampleFrameCount`] |
//!
//! Deliberate deviations from Java (documented, Flash-safe):
//! - Trailing `ID3v1`/`APEv2` tags are stripped from the embedded bytes;
//!   Java embeds them as trailing audio garbage.
//! - Only the first frame's header sets rate/type; Java does the same
//!   (`ds.data[3..5]`), so VBR files whose first frame disagrees behave
//!   identically (rate error included).

/// What a `DefineSound` (MP3, `format=2`) needs from the probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp3SoundInfo {
    /// `DefineSound.rate`: 1 = 11 kHz, 2 = 22 kHz, 3 = 44 kHz.
    pub rate_flag: u8,
    /// Sample rate in Hz (11025, 22050, or 44100).
    pub sample_rate_hz: u32,
    /// `DefineSound.type`: false = mono, true = stereo.
    pub stereo: bool,
    /// `DefineSound.sampleCount` (Java parity: raw frame count × spp).
    pub sample_count: u32,
    /// Java `countFrames` result over the skip-prefixed data.
    pub frames: u32,
    /// Byte offset of the first audio byte in the original input
    /// (ID3v2/junk skipped).
    pub data_offset: usize,
    /// Length of the tag-stripped audio payload (`DefineSound.data`
    /// without the 2-byte skip header).
    pub stripped_len: usize,
}

impl Mp3SoundInfo {
    /// Playback duration in seconds (`sample_count / sample_rate_hz`).
    #[must_use]
    pub fn duration_secs(&self) -> f64 {
        f64::from(self.sample_count) / f64::from(self.sample_rate_hz)
    }
}

/// Errors mirroring `SoundTranscoder`'s `TranscoderException`s.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Mp3Error {
    /// Mirrors `NotInMP3Format` (input < 5 bytes or no MPEG sync found).
    #[error("not in MP3 format")]
    NotMp3,
    /// Mirrors `UnsupportedSamplingRate(frequency)` — anything outside
    /// 11025/22050/44100 Hz (e.g. 48 kHz files; SWF `DefineSound.rate`
    /// is 2 bits and cannot represent them).
    #[error("unsupported sampling rate: {0} Hz")]
    UnsupportedSamplingRate(u32),
    /// Mirrors `CouldNotDetermineSampleFrameCount` (no valid frames).
    #[error("could not determine sample frame count")]
    CouldNotDetermineSampleFrameCount,
}

/// Probe MP3 bytes for `DefineSound` emission.
///
/// Returns the sound parameters plus the tag-stripped audio payload
/// (the bytes that follow the 2-byte skip header in `DefineSound.data`).
pub fn probe_mp3(bytes: &[u8]) -> Result<(Mp3SoundInfo, &[u8]), Mp3Error> {
    if bytes.len() < 5 || !nanomp3::detect(bytes) {
        return Err(Mp3Error::NotMp3);
    }
    let stripped = nanomp3::strip_tags(bytes);

    let first = nanomp3::frames(stripped)
        .next()
        .ok_or(Mp3Error::CouldNotDetermineSampleFrameCount)?;

    // Java parity: `countFrames` over the 2-byte-skip-prefixed data,
    // times 1152 (or 384 for Layer I) — regardless of MPEG version.
    let sound_data = define_sound_data(stripped);
    let frames = java_count_frames(&sound_data);
    let layer = (sound_data[3] >> 1) & 0x3;
    let sample_count = u64::from(frames) * if layer == 3 { 384 } else { 1152 };

    let rate_flag = match first.sample_rate {
        11025 => 1,
        22050 => 2,
        44100 => 3,
        hz => return Err(Mp3Error::UnsupportedSamplingRate(hz)),
    };
    let info = Mp3SoundInfo {
        rate_flag,
        sample_rate_hz: first.sample_rate,
        stereo: matches!(first.channels, nanomp3::Channels::Stereo),
        sample_count: u32::try_from(sample_count)
            .map_err(|_| Mp3Error::CouldNotDetermineSampleFrameCount)?,
        frames,
        data_offset: stripped.as_ptr() as usize - bytes.as_ptr() as usize,
        stripped_len: stripped.len(),
    };
    Ok((info, stripped))
}

/// `DefineSound` payload: the 2-byte zero skip header (Flash drops the
/// first 2 MP3 frames on seek, so sounds start with 2 skipped samples)
/// followed by the tag-stripped audio. Mirrors `SoundTranscoder`, which
/// writes 2 zero bytes then the input from the first frame sync.
#[must_use]
pub fn define_sound_data(stripped: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(stripped.len() + 2);
    data.extend_from_slice(&[0, 0]);
    data.extend_from_slice(stripped);
    data
}

/// `DefineSound.format` for a probed MP3: `format=2` (MP3), `size=1`
/// (16-bit), rate from the header table, mono/stereo from channel mode.
#[must_use]
pub fn sound_format(info: &Mp3SoundInfo) -> swf::SoundFormat {
    swf::SoundFormat {
        compression: swf::AudioCompression::Mp3,
        sample_rate: info.sample_rate_hz as u16,
        is_stereo: info.stereo,
        is_16_bit: true,
    }
}

/// Java `SoundTranscoder` static tables.
const MP3_FREQUENCIES: [[i32; 4]; 4] = [
    [11025, 0, 22050, 44100],
    [12000, 0, 24000, 48000],
    [8000, 0, 16000, 32000],
    [0, 0, 0, 0],
];
const MP3_BITRATES: [[i32; 5]; 16] = [
    [0, 0, 0, 0, 0],
    [32, 32, 32, 32, 8],
    [64, 48, 40, 48, 16],
    [96, 56, 48, 56, 24],
    [128, 64, 56, 64, 32],
    [160, 80, 64, 80, 40],
    [192, 96, 80, 96, 48],
    [224, 112, 96, 112, 56],
    [256, 128, 112, 128, 64],
    [288, 160, 128, 144, 80],
    [320, 192, 160, 160, 96],
    [352, 224, 192, 176, 112],
    [384, 256, 224, 192, 128],
    [416, 320, 256, 224, 144],
    [448, 384, 320, 256, 160],
    [-1, -1, -1, -1, -1],
];
const MP3_BITRATE_INDICES: [[i32; 4]; 4] = [
    [-1, 4, 4, 3],
    [-1, -1, -1, -1],
    [-1, 4, 4, 3],
    [-1, 2, 1, 0],
];

/// Literal port of Java `SoundTranscoder.countFrames` over the
/// skip-prefixed `DefineSound` data, including the LAME off-by-one
/// retry. (Deviation: a negative computed frame length breaks the
/// walk instead of stepping backwards like Java.)
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "start stays within data bounds by the loop guard and frame_length<=0 break; casts mirror Java int indexing"
)]
fn java_count_frames(data: &[u8]) -> u32 {
    let mut count = 0u32;
    let mut start: i64 = 2;
    let mut skipped = false;
    while start + 2 < data.len() as i64 {
        let idx = start as usize;
        let (mut b1, mut b2, mut b3) = (data[idx], data[idx + 1], data[idx + 2]);
        if b1 != 255 || (b2 >> 5 & 0x7) != 7 {
            if !skipped && start > 0 {
                b3 = b2;
                b2 = b1;
                b1 = data[idx - 1];
                if b1 != 255 || (b2 >> 5 & 0x7) != 7 {
                    start += 1;
                    continue;
                }
                start -= 1;
            } else {
                start += 1;
                continue;
            }
        }
        let version = (b2 >> 3) & 0x3;
        let layer = (b2 >> 1) & 0x3;
        let bits = (b3 >> 4) & 0xF;
        let bitrate_index = MP3_BITRATE_INDICES[version as usize][layer as usize];
        let bitrate = if bitrate_index == -1 {
            -1
        } else {
            MP3_BITRATES[bits as usize][bitrate_index as usize] * 1000
        };
        if bitrate == -1 {
            skipped = true;
            start += 1;
            continue;
        }
        let sampling_rate = (b3 >> 2) & 0x3;
        let frequency = MP3_FREQUENCIES[sampling_rate as usize][version as usize];
        if frequency == 0 {
            skipped = true;
            start += 1;
            continue;
        }
        let padding = i32::from((b3 >> 1) & 0x1);
        let frame_length = if layer == 3 {
            (12 * bitrate / frequency + padding) * 4
        } else {
            144 * bitrate / frequency + padding
        };
        if frame_length <= 0 {
            break;
        }
        start += i64::from(frame_length);
        skipped = false;
        count += 1;
    }
    count
}

/// `DefineSound` tag body for a probed MP3 (`data` borrows the output of
/// [`define_sound_data`]; `num_samples` is the Java-parity raw
/// `frames × samplesPerFrame` count).
#[must_use]
pub fn make_sound<'a>(id: u16, info: &Mp3SoundInfo, data: &'a [u8]) -> swf::Sound<'a> {
    swf::Sound {
        id,
        format: sound_format(info),
        num_samples: info.sample_count,
        data,
    }
}
