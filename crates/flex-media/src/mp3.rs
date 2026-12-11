#![allow(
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
//! | `sampleCount = frames × (layer==I ? 384 : 1152)` | Σ `frame.samples` (identical for uniform streams) |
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
    /// Number of valid MPEG audio frames found.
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mp3Error {
    /// Mirrors `NotInMP3Format` (input < 5 bytes or no MPEG sync found).
    NotMp3,
    /// Mirrors `UnsupportedSamplingRate(frequency)` — anything outside
    /// 11025/22050/44100 Hz (e.g. 48 kHz files; SWF `DefineSound.rate`
    /// is 2 bits and cannot represent them).
    UnsupportedSamplingRate(u32),
    /// Mirrors `CouldNotDetermineSampleFrameCount` (no valid frames).
    CouldNotDetermineSampleFrameCount,
}

impl core::fmt::Display for Mp3Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotMp3 => write!(f, "not in MP3 format"),
            Self::UnsupportedSamplingRate(hz) => {
                write!(f, "unsupported sampling rate: {hz} Hz")
            }
            Self::CouldNotDetermineSampleFrameCount => {
                write!(f, "could not determine sample frame count")
            }
        }
    }
}

impl std::error::Error for Mp3Error {}

/// Probe MP3 bytes for `DefineSound` emission.
///
/// Returns the sound parameters plus the tag-stripped audio payload
/// (the bytes that follow the 2-byte skip header in `DefineSound.data`).
pub fn probe_mp3(bytes: &[u8]) -> Result<(Mp3SoundInfo, &[u8]), Mp3Error> {
    if bytes.len() < 5 || !nanomp3::detect(bytes) {
        return Err(Mp3Error::NotMp3);
    }
    let stripped = nanomp3::strip_tags(bytes);

    let mut frames = 0u32;
    let mut sample_count = 0u64;
    let mut first: Option<nanomp3::Frame<'_>> = None;
    for frame in nanomp3::frames(stripped) {
        if first.is_none() {
            first = Some(frame);
        }
        frames += 1;
        sample_count += frame.samples as u64;
    }
    let first = first.ok_or(Mp3Error::CouldNotDetermineSampleFrameCount)?;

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
