//! Stream loop/envelope/seek-refined trim pins: loops
//! repeat the trimmed segment across the span, PCM
//! envelopes bake per-sample gain (sorted points,
//! duplicate marks last-wins, flat past the ends), MP3
//! in-trims refine through the first block's SeekSamples,
//! MP3 envelopes gate (no re-encode path).

use super::xfl_sound_pkg::{mp3_frames, wav_pcm16_mono};
use super::xfl_sound_stream_pkg::{pcm_stream_package, trim_package};

fn blocks_of<'a>(tags: &'a [swf::Tag<'a>]) -> Vec<&'a [u8]> {
    tags.iter()
        .filter_map(|t| match t {
            swf::Tag::SoundStreamBlock(data) => Some(*data),
            _ => None,
        })
        .collect()
}

fn pcm16_samples(data: &[u8]) -> Vec<i16> {
    data.as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect()
}

#[test]
fn pcm_stream_loop_repeats_trimmed_segment() {
    // 22050 Hz, samples[i]=i (4410). Trim [441,1323) = 882
    // samples, repeat 2 -> sequence 1764 samples. Ideal
    // 918.75/frame: block0 = seq[0..919] (wraps at 882),
    // block1 = seq[919..1764] starting at source 478.
    let samples: Vec<i16> = (0..4410).map(|i| i16::try_from(i).unwrap()).collect();
    let wav = wav_pcm16_mono(22050, &samples);
    let (dir, package, doc) = trim_package(
        "pcm-loop",
        r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
        r#"inPoint44="882" outPoint44="2646" soundLoopMode="repeat" soundLoop="2""#,
        "",
        &[("beep.wav", &wav)],
    );
    let tags =
        flex_media::lower_document_with_package(&doc, &[], &package).expect("loop stream lowers");
    let blocks = blocks_of(&tags);
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].len(), 919 * 2);
    assert_eq!(blocks[1].len(), 845 * 2);
    let seq1 = pcm16_samples(blocks[1]);
    assert_eq!(seq1[0], 478, "second repeat wraps inside block 1");
    assert_eq!(*seq1.last().unwrap(), 1322);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pcm_stream_loop_mode_fills_span() {
    // soundLoopMode="loop" (no count): repeats until the
    // span's ideal total (3 frames * 918.75 = 2756 samples)
    // is filled: blocks 919, 919, 918 samples.
    let samples: Vec<i16> = (0..4410).map(|i| i16::try_from(i).unwrap()).collect();
    let wav = wav_pcm16_mono(22050, &samples);
    let (dir, package, doc) = trim_package(
        "pcm-loopmode",
        r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
        r#"inPoint44="882" outPoint44="2646" soundLoopMode="loop""#,
        "",
        &[("beep.wav", &wav)],
    );
    let tags =
        flex_media::lower_document_with_package(&doc, &[], &package).expect("loop-mode lowers");
    let blocks = blocks_of(&tags);
    let lens: Vec<usize> = blocks.iter().map(|b| b.len() / 2).collect();
    assert_eq!(lens, [919, 919, 918]);
    // Seq index 1838 -> seg 74 -> source 515; last seq
    // index 2755 -> seg 2755 mod 882 = 109 -> source 550.
    let third = pcm16_samples(blocks[2]);
    assert_eq!(third[0], 441 + (1838 - 1764));
    assert_eq!(*third.last().unwrap(), 441 + (2755 % 882));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pcm_stream_envelope_bakes_gain() {
    // Mono constant 1000; envelope ramps silence->full over
    // mark44 0..4410 (= 2205 samples @22050Hz): sample k
    // gain k/2205. First 0, last (k=99) round(1000*99/2205)=45.
    let wav = wav_pcm16_mono(22050, &[1000i16; 100]);
    let (dir, package, doc) = trim_package(
        "pcm-env",
        r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
        "",
        r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="0" level1="0"/><SoundEnvelopePoint mark44="4410" level0="32768" level1="32768"/></SoundEnvelope>"#,
        &[("beep.wav", &wav)],
    );
    let tags =
        flex_media::lower_document_with_package(&doc, &[], &package).expect("envelope lowers");
    let blocks = blocks_of(&tags);
    assert_eq!(blocks.len(), 1);
    let out = pcm16_samples(blocks[0]);
    assert_eq!(out.len(), 100);
    assert_eq!(out[0], 0);
    assert_eq!(out[49], 22);
    assert_eq!(out[99], 45);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pcm_stream_envelope_unsorted_duplicate_points_disposition() {
    // Authored out of order with a duplicate mark: points
    // sort by sample; at duplicate marks the last wins.
    // (4410 full, 0 zero, 0 full) -> sorted deduped starts
    // at full, so the constant signal passes unchanged.
    let wav = wav_pcm16_mono(22050, &[1000i16; 100]);
    let (dir, package, doc) = trim_package(
        "pcm-env-unsorted",
        r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
        "",
        r#"<SoundEnvelope><SoundEnvelopePoint mark44="4410" level0="32768" level1="32768"/><SoundEnvelopePoint mark44="0" level0="0" level1="0"/><SoundEnvelopePoint mark44="0" level0="32768" level1="32768"/></SoundEnvelope>"#,
        &[("beep.wav", &wav)],
    );
    let tags =
        flex_media::lower_document_with_package(&doc, &[], &package).expect("envelope lowers");
    let out = pcm16_samples(blocks_of(&tags)[0]);
    assert!(
        out.iter().all(|v| *v == 1000),
        "full gain throughout: {out:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_envelope_gates() {
    // MP3 payloads cannot be gain-baked without re-encoding
    // (no encoder in this pipeline): envelope on MP3 stream
    // gates loudly.
    let mp3 = mp3_frames(2);
    let (dir, package, doc) = trim_package(
        "mp3-env",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        "",
        r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="32768" level1="32768"/></SoundEnvelope>"#,
        &[("bin/asset0.dat", &mp3)],
    );
    assert!(
        flex_media::lower_document_with_package(&doc, &[], &package).is_none(),
        "mp3 stream envelope gates"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_trim_seek_refines_in_point() {
    // 6 frames @44100. in=576 lands mid frame 0: frame 0 is
    // included with first-block SeekSamples=576 (head
    // LatencySeek mirrors it). out=3456 keeps frames
    // starting < 3456 (idx 0,1,2). Ideal 1837.5/frame:
    // block0 [f0,f1] played 2304-576=1728 <= 1838;
    // block1 [f2] seek = 1838-1728 = 110.
    let mp3 = mp3_frames(6);
    let (dir, package, doc) = trim_package(
        "mp3-seektrim",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        r#"inPoint44="576" outPoint44="3456""#,
        "",
        &[("bin/asset0.dat", &mp3)],
    );
    let tags =
        flex_media::lower_document_with_package(&doc, &[], &package).expect("seek trim lowers");
    let head = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::SoundStreamHead(h) | swf::Tag::SoundStreamHead2(h) => Some(h.clone()),
            _ => None,
        })
        .expect("stream head");
    assert_eq!(head.latency_seek, 576);
    let blocks: Vec<(u16, i16, usize)> = blocks_of(&tags)
        .iter()
        .map(|data| {
            (
                u16::from_le_bytes([data[0], data[1]]),
                i16::from_le_bytes([data[2], data[3]]),
                data.len(),
            )
        })
        .collect();
    assert_eq!(
        blocks,
        [(2304u16, 576i16, 4 + 2 * 417), (1152, 110, 4 + 417)]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_loop_repeats_frames() {
    // 2 frames, repeat 2, no trim: sequence f0 f1 f0 f1.
    // block0 [f0]@0, block1 [f1,f0]@686, block2 [f1]@219.
    let mp3 = mp3_frames(2);
    let (dir, package, doc) = trim_package(
        "mp3-loop",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        r#"soundLoopMode="repeat" soundLoop="2""#,
        "",
        &[("bin/asset0.dat", &mp3)],
    );
    let tags =
        flex_media::lower_document_with_package(&doc, &[], &package).expect("mp3 loop lowers");
    let blocks: Vec<(u16, i16, usize)> = blocks_of(&tags)
        .iter()
        .map(|data| {
            (
                u16::from_le_bytes([data[0], data[1]]),
                i16::from_le_bytes([data[2], data[3]]),
                data.len(),
            )
        })
        .collect();
    assert_eq!(
        blocks,
        [
            (1152u16, 0i16, 4 + 417),
            (2304, 686, 4 + 2 * 417),
            (1152, 219, 4 + 417)
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stream_loop_and_preset_gates() {
    // Malformed/zero loop counts and preset effects without
    // envelope points gate (mirroring the event route).
    let wav = wav_pcm16_mono(22050, &[1i16; 100]);
    for (tag, attrs, inner) in [
        ("loop-banana", r#"soundLoop="banana""#, ""),
        ("loop-zero", r#"soundLoopMode="repeat" soundLoop="0""#, ""),
        ("loop-modebad", r#"soundLoopMode="sideways""#, ""),
        ("stream-preset", r#"soundEffect="fadein""#, ""),
    ] {
        let (dir, package, doc) = trim_package(
            tag,
            r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
            attrs,
            inner,
            &[("beep.wav", &wav)],
        );
        assert!(
            flex_media::lower_document_with_package(&doc, &[], &package).is_none(),
            "{tag} gates"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
    // Unauthored stream span via the plain helper still
    // lowers (loop defaults to once, no envelope).
    let (dir, package, doc) = pcm_stream_package("stream-plain", &wav, 2, "");
    assert!(flex_media::lower_document_with_package(&doc, &[], &package).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
