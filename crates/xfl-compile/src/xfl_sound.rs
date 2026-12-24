//! XFL sound lowering: `DOMSoundItem` bytes (MP3/raw-PCM bin
//! `.dat` per `format`, or WAV via `href`) -> `DefineSound`;
//! frame `soundName`/`soundSync` placements -> `StartSound` at
//! span start; button state-frame sounds -> `DefineButtonSound`.
//! Attrs follow real-export schema (Phoenix/JPEXS); stream
//! sync and preset effects without envelope points gate.
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "mark44/level conversions are range-checked before casting; levels are finite 0..=32768"
)]

use crate::xfl_sprite::Lowerer;
use ash_xfl::{Frame, Layer, LayerType, MediaItem, MediaKind, Timeline};
use std::collections::HashMap;

/// One registered `DOMSoundItem`'s byte sources + PCM description.
#[derive(Debug, Clone)]
pub(crate) struct SoundSource {
    pub data_href: Option<String>,
    pub href: Option<String>,
    pub format: Option<String>,
    pub sample_count: Option<u32>,
}

impl SoundSource {
    fn from_media(item: &MediaItem) -> Self {
        Self {
            data_href: item
                .raw_attrs
                .get("soundDataHRef")
                .cloned()
                .or_else(|| item.href.clone()),
            href: item.href.clone(),
            format: item.raw_attrs.get("format").cloned(),
            sample_count: item
                .raw_attrs
                .get("sampleCount")
                .and_then(|v| v.trim().parse().ok()),
        }
    }
}

fn parse_pcm_format(format: &str) -> Option<(u32, bool, bool)> {
    let (mut rate, mut is16, mut stereo) = (None, None, None);
    for token in format.split_whitespace() {
        let t = token.to_ascii_lowercase();
        match t.as_str() {
            "44khz" | "44100hz" => rate = Some(44100),
            "22khz" | "22050hz" => rate = Some(22050),
            "11khz" | "11025hz" => rate = Some(11025),
            "5khz" | "5512hz" => rate = Some(5512),
            "16bit" => is16 = Some(true),
            "8bit" => is16 = Some(false),
            "stereo" => stereo = Some(true),
            "mono" => stereo = Some(false),
            _ => return None,
        }
    }
    Some((rate?, is16?, stereo?))
}

fn parse_wav(bytes: &[u8]) -> Option<(u32, bool, bool, &[u8])> {
    if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let u16le = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u32le =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let mut pos = 12usize;
    let (mut fmt, mut data) = (None, None);
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32le(pos + 4) as usize;
        let body = pos + 8;
        if body + size > bytes.len() {
            return None;
        }
        if id == b"fmt " && size >= 16 {
            fmt = Some((
                u16le(body),
                u16le(body + 2),
                u32le(body + 4),
                u16le(body + 14),
            ));
        } else if id == b"data" {
            data = Some(&bytes[body..body + size]);
        }
        pos = body + size + (size % 2);
    }
    let (audio_format, channels, rate, bits) = fmt?;
    if audio_format != 1 || !(1..=2).contains(&channels) {
        return None;
    }
    match (rate, bits) {
        (5512 | 11025 | 22050 | 44100, 8) => Some((rate, channels == 2, false, data?)),
        (5512 | 11025 | 22050 | 44100, 16) => Some((rate, channels == 2, true, data?)),
        _ => None,
    }
}

/// Build (format, num_samples, payload, rate_hz) for one sound
/// item's bytes, or `None` to gate (unsupported shape).
fn build_sound(
    bytes: &[u8],
    source: Option<&SoundSource>,
) -> Option<(swf::SoundFormat, u32, Vec<u8>, u32)> {
    if let Some((rate, stereo, is16, data)) = parse_wav(bytes) {
        let frame = (usize::from(is16) + 1) * (usize::from(stereo) + 1);
        let num = u32::try_from(data.len() / frame).ok()?;
        return Some((
            swf::SoundFormat {
                compression: swf::AudioCompression::Uncompressed,
                sample_rate: u16::try_from(rate).ok()?,
                is_stereo: stereo,
                is_16_bit: is16,
            },
            num,
            data.to_vec(),
            rate,
        ));
    }
    if let Ok((info, stripped)) = ash_media::mp3::probe_mp3(bytes) {
        return Some((
            ash_media::mp3::sound_format(&info),
            info.sample_count,
            ash_media::mp3::define_sound_data(stripped),
            info.sample_rate_hz,
        ));
    }
    let source = source?;
    let (rate, is16, stereo) = parse_pcm_format(source.format.as_deref()?)?;
    let frame = (usize::from(is16) + 1) * (usize::from(stereo) + 1);
    let num = source
        .sample_count
        .unwrap_or(u32::try_from(bytes.len() / frame).ok()?);
    Some((
        swf::SoundFormat {
            compression: swf::AudioCompression::Uncompressed,
            sample_rate: u16::try_from(rate).ok()?,
            is_stereo: stereo,
            is_16_bit: is16,
        },
        num,
        bytes.to_vec(),
        rate,
    ))
}

pub(crate) fn mark44_to_sample(mark44: f64, rate_hz: u32) -> Option<u32> {
    if !mark44.is_finite() || mark44 < 0.0 {
        return None;
    }
    let sample = (mark44 * f64::from(rate_hz) / 44100.0).round();
    if sample > f64::from(u32::MAX) {
        return None;
    }
    Some(sample as u32)
}

enum FramePoint {
    Absent,
    At(u32),
}

fn frame_point(frame: &Frame, attr_name: &str, rate_hz: u32) -> Option<FramePoint> {
    match frame.raw_attrs.get(attr_name) {
        None => Some(FramePoint::Absent),
        Some(raw) => raw
            .trim()
            .parse::<f64>()
            .ok()
            .and_then(|v| mark44_to_sample(v, rate_hz))
            .map(FramePoint::At),
    }
}

fn sound_info(frame: &Frame, rate_hz: u32) -> Option<swf::SoundInfo> {
    let event = match frame.raw_attrs.get("soundSync").map(String::as_str) {
        None | Some("event") => swf::SoundEvent::Event,
        Some("start") => swf::SoundEvent::Start,
        Some("stop") => swf::SoundEvent::Stop,
        // "stream" needs SoundStreamHead/blocks (separate slice);
        // anything else is an unknown spelling. Both gate.
        Some(_) => return None,
    };
    let count = match frame.raw_attrs.get("soundLoop") {
        None => None,
        Some(raw) => Some(raw.trim().parse::<u16>().ok()?),
    };
    let num_loops = match (
        frame.raw_attrs.get("soundLoopMode").map(String::as_str),
        count,
    ) {
        (None, None) => 1,
        (None | Some("repeat"), Some(c)) => c,
        (Some("loop"), None | Some(32767)) => 32767,
        _ => return None,
    };
    if num_loops == 0 {
        return None;
    }
    let in_sample = match frame_point(frame, "inPoint44", rate_hz)? {
        FramePoint::Absent => None,
        FramePoint::At(v) => Some(v),
    };
    let out_sample = match frame_point(frame, "outPoint44", rate_hz)? {
        FramePoint::Absent => None,
        FramePoint::At(v) => Some(v),
    };
    if let (Some(i), Some(o)) = (in_sample, out_sample)
        && i >= o
    {
        return None;
    }
    let envelope = if frame.sound_envelope.is_empty() {
        match frame.raw_attrs.get("soundEffect").map(String::as_str) {
            // Preset effects without envelope points need preset
            // generation (not implemented); "none" is the default.
            None | Some("none") => None,
            Some(_) => return None,
        }
    } else {
        // Envelope points are authoritative when present.
        let mut points = Vec::with_capacity(frame.sound_envelope.len());
        for point in &frame.sound_envelope {
            // FFDec's default envelope point has no
            // mark44 (XFLConverter.java:2872-2874); missing = start.
            let mark44 = point.mark44.unwrap_or(0.0);
            let level = |v: Option<f64>| -> Option<f32> {
                let v = v.unwrap_or(0.0);
                (v.is_finite() && (0.0..=32768.0).contains(&v)).then_some((v / 32768.0) as f32)
            };
            points.push(swf::SoundEnvelopePoint {
                sample: mark44_to_sample(mark44, rate_hz)?,
                left_volume: level(point.level0)?,
                right_volume: level(point.level1)?,
            });
        }
        Some(points)
    };
    Some(swf::SoundInfo {
        event,
        in_sample,
        out_sample,
        num_loops,
        envelope,
    })
}

/// True when any guide layer (folder-descended included)
/// carries a frame sound: guide layers do not publish, so an
/// authored sound there gates instead of vanishing silently.
pub(crate) fn guide_layer_has_sound(layers: &[Layer]) -> bool {
    layers.iter().any(|layer| match layer.layer_type {
        LayerType::Guide => layer
            .frames
            .iter()
            .any(|f| f.raw_attrs.contains_key("soundName")),
        LayerType::Folder => guide_layer_has_sound(&layer.children),
        _ => false,
    })
}

impl<'a> Lowerer<'a> {
    /// Register document sound media (by item name; first wins).
    pub(crate) fn register_sound_media(&mut self, media: &[MediaItem]) {
        for item in media {
            if item.kind == MediaKind::Sound
                && let Some(name) = item.name.as_deref()
            {
                self.sound_sources
                    .entry(name.to_string())
                    .or_insert_with(|| SoundSource::from_media(item));
            }
        }
    }

    /// DefineSound char for one library sound item name,
    /// deduped by name; `None` gates (no resolver, missing or
    /// unsupported bytes). Returns (id, sample rate Hz).
    /// Resolve one library sound item's bytes to
    /// (format, num_samples, payload, rate_hz): registered
    /// `soundDataHRef` first, then `href`, then the name
    /// verbatim, through the file resolver. `None` gates.
    pub(crate) fn resolve_sound(
        &self,
        name: &str,
    ) -> Option<(swf::SoundFormat, u32, Vec<u8>, u32)> {
        let resolver = self.file_resolver.as_ref()?;
        let source = self.sound_sources.get(name).cloned();
        let mut candidates = Vec::new();
        if let Some(src) = &source {
            if let Some(d) = &src.data_href {
                candidates.push(d.clone());
            }
            if let Some(h) = &src.href {
                candidates.push(h.clone());
            }
        }
        candidates.push(name.to_string());
        for candidate in &candidates {
            let Some(bytes) = resolver(candidate) else {
                continue;
            };
            if let Some(built) = build_sound(&bytes, source.as_ref()) {
                return Some(built);
            }
        }
        None
    }

    pub(crate) fn sound_char(&mut self, name: &str) -> Option<(u16, u32)> {
        if let Some(hit) = self.sound_chars.get(name) {
            return Some(*hit);
        }
        let (format, num_samples, payload, rate_hz) = self.resolve_sound(name)?;
        let id = self.alloc()?;
        let data: &'a [u8] = Box::leak(payload.into_boxed_slice());
        self.defs.push(swf::Tag::DefineSound(swf::Sound {
            id,
            format,
            num_samples,
            data,
        }));
        self.sound_chars.insert(name.to_string(), (id, rate_hz));
        Some((id, rate_hz))
    }

    /// `DefineButtonSound` slots: Up->roll-out, Over->roll-over,
    /// Down->press; release-inside has no authoring frame (stays
    /// empty). Hit/later-frame, conflicting, guide-layer sounds
    /// and gated syncs/bytes gate; sync handling reuses `sound_info`.
    pub(crate) fn button_sounds(&mut self, timeline: &Timeline) -> Option<swf::ButtonSounds> {
        if guide_layer_has_sound(&timeline.layers) {
            return None;
        }
        let mut sounds = swf::ButtonSounds {
            id: 0,
            over_to_up_sound: None,
            up_to_over_sound: None,
            over_to_down_sound: None,
            down_to_over_sound: None,
        };
        let mut layers: Vec<&Layer> = Vec::new();
        crate::xfl_place::flatten_layers(&timeline.layers, &mut layers, 0)?;
        for layer in layers {
            for frame in &layer.frames {
                let Some(name) = frame.raw_attrs.get("soundName") else {
                    continue;
                };
                let slot = match frame.index {
                    0 => &mut sounds.over_to_up_sound,
                    1 => &mut sounds.up_to_over_sound,
                    2 => &mut sounds.over_to_down_sound,
                    _ => return None,
                };
                if slot.is_some() {
                    return None;
                }
                let (id, rate_hz) = self.sound_char(name)?;
                *slot = Some((id, sound_info(frame, rate_hz)?));
            }
        }
        Some(sounds)
    }

    /// StartSound tags by frame index for one timeline's flat
    /// layers, in layer order. Any gated sound (stream sync,
    /// unknown attrs, missing bytes) gates the timeline.
    pub(crate) fn frame_starts(
        &mut self,
        layers: &[&Layer],
    ) -> Option<HashMap<usize, Vec<swf::Tag<'a>>>> {
        let mut by_frame: HashMap<usize, Vec<swf::Tag<'a>>> = HashMap::new();
        for layer in layers {
            for frame in &layer.frames {
                let Some(name) = frame.raw_attrs.get("soundName") else {
                    continue;
                };
                // Stream-sync frames are sliced as
                // SoundStreamBlock runs (xfl_stream), not starts.
                if frame.raw_attrs.get("soundSync").map(String::as_str) == Some("stream") {
                    continue;
                }
                let (id, rate_hz) = self.sound_char(name)?;
                let info = sound_info(frame, rate_hz)?;
                by_frame
                    .entry(frame.index)
                    .or_default()
                    .push(swf::Tag::StartSound(swf::StartSound {
                        id,
                        sound_info: Box::new(info),
                    }));
            }
        }
        Some(by_frame)
    }
}
