//! Synthetic-package sound tests: DOMSoundItem media (WAV file,
//! MP3/raw-PCM bin `.dat`) lowered to DefineSound, frame
//! soundName placements to StartSound; stream sync, preset
//! effects without envelope points, and missing bytes gate.

pub(super) fn wav_pcm16_mono(rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut data = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        data.extend_from_slice(&s.to_le_bytes());
    }
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&u32::try_from(36 + data.len()).unwrap().to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

/// A real encoded MP3 tone (sine per channel, same phase),
/// via the workspace encoder dependency.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test tone: sample indices and amplitudes are small (callers pass <=22050 samples at <=12000 amplitude), so the f64 math fits exactly"
)]
pub(super) fn mp3_tone(
    rate: u32,
    stereo: bool,
    samples: usize,
    freq_hz: f64,
    amplitude: f64,
) -> Vec<u8> {
    let channels = usize::from(stereo) + 1;
    let mut pcm = Vec::with_capacity(samples * channels * 2);
    for i in 0..samples {
        let value = (amplitude
            * (2.0 * std::f64::consts::PI * freq_hz * i as f64 / f64::from(rate)).sin())
            as i16;
        for _ in 0..channels {
            pcm.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig::default());
    encoder
        .push_pcm_s16le(&pcm, u16::try_from(channels).unwrap(), rate)
        .expect("tone encodes");
    encoder.finish();
    let mut bytes = Vec::new();
    loop {
        match encoder.next_packet() {
            Ok(packet) => bytes.extend_from_slice(&packet),
            Err(rusty_mp3::Error::Eof) => break,
            Err(error) => panic!("tone encode: {error:?}"),
        }
    }
    bytes
}

/// Frame-accurate splice of two encoded MP3s: seg1 bytes
/// plus seg2 frames past its Info/Xing tag (format-changing
/// fixture for the FU80 pins).
pub(super) fn mp3_splice(seg1: &[u8], seg2: &[u8]) -> Vec<u8> {
    let mut out = seg1.to_vec();
    for frame in nanomp3::frames(seg2).skip(1) {
        out.extend_from_slice(frame.data);
    }
    out
}

/// One synthetic MPEG1 Layer-III frame: 128 kbps, 44.1 kHz, stereo.
pub(super) fn mp3_frames(count: usize) -> Vec<u8> {
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    frame[3] = 0x00;
    let mut bytes = Vec::new();
    for _ in 0..count {
        bytes.extend_from_slice(&frame);
    }
    bytes
}

fn synth_sound_package(
    tag: &str,
    media_item: &str,
    frame_attrs: &str,
    frame_inner: &str,
    files: &[(&str, &[u8])],
) -> (
    std::path::PathBuf,
    flex_xfl::XflPackage,
    flex_xfl::DomDocument,
) {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-sound-pkg-{}-{tag}", std::process::id()))
        .join("SoundPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, bytes).unwrap();
    }
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <media>{media_item}</media>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Sound"><frames><DOMFrame index="0" duration="12" {frame_attrs}><elements/>{frame_inner}</DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    (dir, package, doc)
}

fn define_sound(tags: &[swf::Tag<'_>]) -> (u16, swf::SoundFormat, u32, Vec<u8>) {
    for tag in tags {
        if let swf::Tag::DefineSound(sound) = tag {
            return (
                sound.id,
                sound.format.clone(),
                sound.num_samples,
                sound.data.to_vec(),
            );
        }
    }
    panic!("no DefineSound tag");
}

fn start_sounds(tags: &[swf::Tag<'_>]) -> Vec<(usize, u16, swf::SoundInfo)> {
    tags.iter()
        .enumerate()
        .filter_map(|(i, t)| match t {
            swf::Tag::StartSound(start) => Some((i, start.id, start.sound_info.as_ref().clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn wav_event_lowers_define_sound_and_start_sound() {
    let samples: Vec<i16> = (0..220).map(|i| i16::try_from(i).unwrap()).collect();
    let wav = wav_pcm16_mono(22050, &samples);
    let (dir, package, doc) = synth_sound_package(
        "wav-event",
        r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
        r#"soundName="beep.wav""#,
        "",
        &[("beep.wav", &wav)],
    );
    let tags =
        flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("wav lowers");
    let (id, format, num_samples, data) = define_sound(&tags);
    assert_eq!(format.compression, swf::AudioCompression::Uncompressed);
    assert_eq!(format.sample_rate, 22050);
    assert!(format.is_16_bit);
    assert!(!format.is_stereo);
    assert_eq!(num_samples, 220);
    assert_eq!(data.len(), samples.len() * 2);
    let starts = start_sounds(&tags);
    assert_eq!(starts.len(), 1);
    let (at, sound_id, info) = &starts[0];
    assert_eq!(*sound_id, id);
    assert_eq!(info.event, swf::SoundEvent::Event);
    assert_eq!(info.num_loops, 1);
    assert!(info.in_sample.is_none() && info.out_sample.is_none());
    assert!(info.envelope.is_none());
    // StartSound lands on the sound frame, before its ShowFrame.
    let show = tags
        .iter()
        .position(|t| matches!(t, swf::Tag::ShowFrame))
        .expect("showframe");
    assert!(*at < show);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_dat_lowers_define_sound() {
    let mp3 = mp3_frames(2);
    let (dir, package, doc) = synth_sound_package(
        "mp3-dat",
        r#"<DOMSoundItem name="song.mp3" soundDataHRef="bin/asset0.dat"/>"#,
        r#"soundName="song.mp3""#,
        "",
        &[("bin/asset0.dat", &mp3)],
    );
    let tags =
        flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("mp3 lowers");
    let (id, format, num_samples, data) = define_sound(&tags);
    assert_eq!(format.compression, swf::AudioCompression::Mp3);
    assert_eq!(format.sample_rate, 44100);
    assert!(format.is_stereo);
    assert!(format.is_16_bit);
    assert_eq!(num_samples, 2 * 1152);
    // Flash payload: 2-byte skip header + stripped MP3 bytes.
    assert_eq!(&data[..2], &[0, 0]);
    assert_eq!(data.len(), mp3.len() + 2);
    let starts = start_sounds(&tags);
    assert_eq!(starts[0].1, id);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_format_change_event_embeds_first_frame_rate() {
    // Java-parity contrast for the FU80 stream gate: the
    // event route embeds a rate-changing payload verbatim
    // (first-frame rate/type, SoundTranscoder); bin-SDK
    // mxmlc accepts the same splice (rate=3, 38016 samples).
    let seg1 = mp3_tone(44100, true, 22050, 440.0, 12000.0);
    let seg2 = mp3_tone(22050, true, 11025, 440.0, 12000.0);
    let splice = mp3_splice(&seg1, &seg2);
    let rates: Vec<u32> = nanomp3::frames(&splice).map(|f| f.sample_rate).collect();
    assert!(
        rates.contains(&44100) && rates.contains(&22050),
        "{rates:?}"
    );
    let (dir, package, doc) = synth_sound_package(
        "mp3-fmtchange-event",
        r#"<DOMSoundItem name="song.mp3" soundDataHRef="bin/asset0.dat"/>"#,
        r#"soundName="song.mp3""#,
        "",
        &[("bin/asset0.dat", &splice)],
    );
    let tags =
        flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("splice lowers");
    let (id, format, num_samples, data) = define_sound(&tags);
    assert_eq!(format.sample_rate, 44100, "first-frame rate");
    assert!(format.is_stereo);
    assert_eq!(num_samples, 38016, "per-frame-header frame walk");
    assert_eq!(&data[..2], &[0, 0]);
    assert_eq!(data.len(), splice.len() + 2, "verbatim embed");
    assert_eq!(start_sounds(&tags)[0].1, id);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn raw_pcm_dat_uses_format_attr() {
    // .dat payload is raw PCM described by the item's format
    // string + sampleCount (Phoenix real-file observation).
    let pcm = vec![0xAAu8; 400]; // 100 stereo 16-bit samples
    let (dir, package, doc) = synth_sound_package(
        "raw-pcm",
        r#"<DOMSoundItem name="loop.wav" soundDataHRef="bin/asset0.dat" format="22kHz 16bit Stereo" sampleCount="100"/>"#,
        r#"soundName="loop.wav" soundSync="start""#,
        "",
        &[("bin/asset0.dat", &pcm)],
    );
    let tags =
        flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("pcm lowers");
    let (id, format, num_samples, data) = define_sound(&tags);
    assert_eq!(format.compression, swf::AudioCompression::Uncompressed);
    assert_eq!(format.sample_rate, 22050);
    assert!(format.is_stereo);
    assert!(format.is_16_bit);
    assert_eq!(num_samples, 100);
    assert_eq!(data, pcm);
    let starts = start_sounds(&tags);
    assert_eq!(starts[0].1, id);
    assert_eq!(starts[0].2.event, swf::SoundEvent::Start);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn loop_points_and_envelope_map_to_sound_info() {
    let samples = vec![100i16; 4410];
    let wav = wav_pcm16_mono(44100, &samples);
    let envelope = r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="32768" level1="16384"/><SoundEnvelopePoint mark44="4410" level0="0"/></SoundEnvelope>"#;
    let (dir, package, doc) = synth_sound_package(
        "loop-env",
        r#"<DOMSoundItem name="tone.wav" href="tone.wav"/>"#,
        r#"soundName="tone.wav" soundSync="start" soundLoopMode="repeat" soundLoop="3" inPoint44="441" outPoint44="2205""#,
        envelope,
        &[("tone.wav", &wav)],
    );
    let tags =
        flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("env lowers");
    let starts = start_sounds(&tags);
    assert_eq!(starts.len(), 1);
    let info = &starts[0].2;
    assert_eq!(info.event, swf::SoundEvent::Start);
    assert_eq!(info.num_loops, 3);
    assert_eq!(info.in_sample, Some(441));
    assert_eq!(info.out_sample, Some(2205));
    let points = info.envelope.as_ref().expect("envelope");
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].sample, 0);
    assert_eq!(points[0].left_volume, 1.0);
    assert_eq!(points[0].right_volume, 0.5);
    assert_eq!(points[1].sample, 4410);
    assert_eq!(points[1].left_volume, 0.0);
    assert_eq!(points[1].right_volume, 0.0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gated_sound_cases_gate_the_document() {
    // Preset effect without envelope points, and a missing
    // sound file gate loudly (no silent drop). Stream sync
    // lowers via SoundStreamHead/blocks (covered above).
    let wav = wav_pcm16_mono(22050, &[1, 2, 3, 4]);
    for (tag, attrs, files) in [
        (
            "gate-effect",
            r#"soundName="beep.wav" soundEffect="fade in""#,
            vec![("beep.wav", wav.as_slice())],
        ),
        ("gate-missing", r#"soundName="beep.wav""#, vec![]),
    ] {
        let (dir, package, doc) = synth_sound_package(
            tag,
            r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
            attrs,
            "",
            &files,
        );
        assert!(
            flex_xfl_compile::lower_document_with_package(&doc, &[], &package).is_none(),
            "{tag}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
