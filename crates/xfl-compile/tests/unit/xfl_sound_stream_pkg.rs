//! Stream-sync package tests: PCM cumulative-ideal slicing
//! and MP3 whole-frame distribution with SeekSamples
//! (SWF19 frame subdivision), plus overlap gates
//! (loop/envelope/seek pins: `xfl_sound_stream_loop`).

use ash_xfl_compile::lower_document_with_package;

use super::xfl_sound_pkg::{mp3_frames, wav_pcm16_mono};

fn stream_tag_kinds(tags: &[swf::Tag<'_>]) -> Vec<String> {
    tags.iter()
        .map(|t| match t {
            swf::Tag::SoundStreamHead(_) | swf::Tag::SoundStreamHead2(_) => "head".to_string(),
            swf::Tag::SoundStreamBlock(_) => "block".to_string(),
            swf::Tag::ShowFrame => "show".to_string(),
            swf::Tag::DefineSound(_) => "def".to_string(),
            swf::Tag::StartSound(_) => "start".to_string(),
            _ => "other".to_string(),
        })
        .collect()
}

pub(super) fn pcm_stream_package(
    tag: &str,
    wav: &[u8],
    duration: u32,
    extra_layers: &str,
) -> (
    std::path::PathBuf,
    ash_xfl::XflPackage,
    ash_xfl::DomDocument,
) {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-sound-pkg-{}-{tag}", std::process::id()))
        .join("SoundPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("beep.wav"), wav).unwrap();
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <media><DOMSoundItem name="beep.wav" href="beep.wav"/></media>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Sound"><frames><DOMFrame index="0" duration="{duration}" soundName="beep.wav" soundSync="stream"><elements/></DOMFrame></frames></DOMLayer>
   {extra_layers}
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = ash_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    (dir, package, doc)
}

#[test]
fn pcm_stream_slices_by_cumulative_ideal_samples() {
    // 22050 Hz at default 24 fps: ideal 918.75/frame. Cumulative
    // targets round(k*918.75): 919, 1838, 2756... 2205 samples
    // exhaust during frame 2 -> blocks 919, 919, 367, then none.
    let wav = wav_pcm16_mono(22050, &vec![7i16; 2205]);
    let (dir, package, doc) = pcm_stream_package("pcm-stream", &wav, 4, "");
    let tags = lower_document_with_package(&doc, &[], &package).expect("stream lowers");
    let kinds = stream_tag_kinds(&tags);
    // Head once before first block; no blocks after exhaustion;
    // no StartSound for stream sync.
    assert_eq!(
        kinds.iter().filter(|k| k.as_str() == "head").count(),
        1,
        "{kinds:?}"
    );
    assert_eq!(
        kinds.iter().filter(|k| k.as_str() == "block").count(),
        3,
        "{kinds:?}"
    );
    assert!(!kinds.iter().any(|k| k == "start"), "{kinds:?}");
    let head = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::SoundStreamHead(h) | swf::Tag::SoundStreamHead2(h) => Some(h.clone()),
            _ => None,
        })
        .expect("stream head");
    assert_eq!(
        head.stream_format.compression,
        swf::AudioCompression::Uncompressed
    );
    assert_eq!(head.stream_format.sample_rate, 22050);
    assert_eq!(head.num_samples_per_block, 919);
    assert_eq!(head.latency_seek, 0);
    let blocks: Vec<usize> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::SoundStreamBlock(data) => Some(data.len()),
            _ => None,
        })
        .collect();
    // Mono 16-bit: 2 bytes per sample frame.
    assert_eq!(blocks, [919 * 2, 919 * 2, 367 * 2]);
    // Roundtrip head through the swf writer/reader.
    let owned = swf::Tag::SoundStreamHead2(head.clone());
    let mut buf = Vec::new();
    swf::write::write_tag(&owned, 10, &mut buf).expect("write head");
    let back = swf::read::Reader::new(&buf, 10)
        .read_tag()
        .expect("read head");
    match back {
        swf::Tag::SoundStreamHead2(parsed) | swf::Tag::SoundStreamHead(parsed) => {
            assert_eq!(parsed, head);
        }
        other => panic!("expected stream head, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn mp3_stream_package() -> (
    std::path::PathBuf,
    ash_xfl::XflPackage,
    ash_xfl::DomDocument,
) {
    let dir = std::env::temp_dir()
        .join(format!(
            "flex-media-sound-pkg-{}-mp3-stream",
            std::process::id()
        ))
        .join("SoundPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("bin/asset0.dat"), mp3_frames(6)).unwrap();
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008" frameRate="24">
  <media><DOMSoundItem name="song.mp3" soundDataHRef="bin/asset0.dat"/></media>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Sound"><frames><DOMFrame index="0" duration="3" soundName="song.mp3" soundSync="stream"><elements/></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#;
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = ash_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    (dir, package, doc)
}

#[test]
fn mp3_stream_distributes_whole_frames_with_seek_samples() {
    // 44100 Hz at 24 fps: ideal cumulative targets 1838, 3675,
    // 5513. Whole 1152-sample MP3 frames without exceeding:
    // [1 @seek0][2 @seek686][1 @seek219]; rest past span end.
    let (dir, package, doc) = mp3_stream_package();
    let tags = lower_document_with_package(&doc, &[], &package).expect("mp3 stream lowers");
    let head = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::SoundStreamHead(h) | swf::Tag::SoundStreamHead2(h) => Some(h.clone()),
            _ => None,
        })
        .expect("stream head");
    assert_eq!(head.stream_format.compression, swf::AudioCompression::Mp3);
    assert_eq!(head.stream_format.sample_rate, 44100);
    assert_eq!(head.num_samples_per_block, 1838);
    assert_eq!(head.latency_seek, 0);
    let blocks: Vec<(u16, i16, usize)> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::SoundStreamBlock(data) => {
                let count = u16::from_le_bytes([data[0], data[1]]);
                let seek = i16::from_le_bytes([data[2], data[3]]);
                Some((count, seek, data.len()))
            }
            _ => None,
        })
        .collect();
    // 417-byte frames: block = 4 header bytes + n*417.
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
fn overlapping_stream_sounds_gate() {
    let wav = wav_pcm16_mono(22050, &[1, 2, 3, 4]);
    // Two simultaneous stream layers overlap.
    let extra = r#"<DOMLayer name="Sound2"><frames><DOMFrame index="1" duration="2" soundName="beep.wav" soundSync="stream"><elements/></DOMFrame></frames></DOMLayer>"#;
    let (dir, package, doc) = pcm_stream_package("overlap", &wav, 4, extra);
    assert!(
        lower_document_with_package(&doc, &[], &package).is_none(),
        "overlapping streams gate"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

pub(super) fn trim_package(
    tag: &str,
    media_item: &str,
    frame_attrs: &str,
    frame_inner: &str,
    files: &[(&str, &[u8])],
) -> (
    std::path::PathBuf,
    ash_xfl::XflPackage,
    ash_xfl::DomDocument,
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
   <DOMLayer name="Sound"><frames><DOMFrame index="0" duration="3" soundName="beep.wav" soundSync="stream" {frame_attrs}><elements/>{frame_inner}</DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = ash_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    (dir, package, doc)
}

#[test]
fn pcm_stream_trim_slices_sample_accurate() {
    // 22050 Hz WAV, samples[i] = i. Marks are 44.1 kHz units:
    // in 882 -> sample 441, out 2646 -> sample 1323. Trimmed
    // length 882 samples < one ideal frame (918.75): one block.
    let samples: Vec<i16> = (0..4410).map(|i| i16::try_from(i).unwrap()).collect();
    let wav = wav_pcm16_mono(22050, &samples);
    let (dir, package, doc) = trim_package(
        "pcm-trim",
        r#"<DOMSoundItem name="beep.wav" href="beep.wav"/>"#,
        r#"inPoint44="882" outPoint44="2646""#,
        "",
        &[("beep.wav", &wav)],
    );
    let tags = lower_document_with_package(&doc, &[], &package).expect("trim lowers");
    let blocks: Vec<&[u8]> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::SoundStreamBlock(data) => Some(*data),
            _ => None,
        })
        .collect();
    assert_eq!(blocks.len(), 1, "one block: trimmed sound fits frame 0");
    assert_eq!(blocks[0].len(), 882 * 2);
    // Sample-accurate: first sample in block is source sample 441.
    let first = i16::from_le_bytes([blocks[0][0], blocks[0][1]]);
    let last_at = blocks[0].len() - 2;
    let last = i16::from_le_bytes([blocks[0][last_at], blocks[0][last_at + 1]]);
    assert_eq!((first, last), (441, 1322));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_trim_drops_whole_frames_before_in_point() {
    // 6 MP3 frames @44100 (1152 samples each). in=1152 drops
    // frame 0 whole; out=3456 keeps frames starting < 3456
    // (idx 1,2). Blocks: [1@0][1@686], span frame 2 exhausted.
    let mp3 = mp3_frames(6);
    let (dir, package, doc) = trim_package(
        "mp3-trim",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        r#"inPoint44="1152" outPoint44="3456""#,
        "",
        &[("bin/asset0.dat", &mp3)],
    );
    let tags = lower_document_with_package(&doc, &[], &package).expect("mp3 trim lowers");
    let blocks: Vec<(u16, i16, usize)> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::SoundStreamBlock(data) => {
                let count = u16::from_le_bytes([data[0], data[1]]);
                let seek = i16::from_le_bytes([data[2], data[3]]);
                Some((count, seek, data.len()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(blocks, [(1152u16, 0i16, 4 + 417), (1152, 686, 4 + 417)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// (head index, block indexes) of stream tags in one sprite def.
/// A dry single-shape variant flattens to its shape character,
/// which carries no stream tags.
fn sprite_stream_tags(tags: &[swf::Tag<'_>], sprite_id: u16) -> (Vec<usize>, Vec<usize>) {
    let Some(sprite) = tags.iter().find_map(|t| match t {
        swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
        _ => None,
    }) else {
        return (Vec::new(), Vec::new());
    };
    let mut heads = Vec::new();
    let mut blocks = Vec::new();
    for (i, tag) in sprite.tags.iter().enumerate() {
        match tag {
            swf::Tag::SoundStreamHead(_) | swf::Tag::SoundStreamHead2(_) => heads.push(i),
            swf::Tag::SoundStreamBlock(_) => blocks.push(i),
            _ => {}
        }
    }
    (heads, blocks)
}

#[test]
fn pcm_stream_symbol_bakes_per_frame_chunks() {
    use super::xfl_graphic::{root_sequence, sound_doc_lower};
    let stream: &[(&str, &str)] = &[("soundSync", "stream")];
    // Play once: frame-0 variant carries head+its block
    // (head first); frame-1 variant silently held (same
    // char on frame 3: no re-instantiation, no replay).
    let tags =
        sound_doc_lower(&[(0, stream)], &[("loop", "play once")], false).expect("pcm stream bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[1], "held variant: no replay");
    let (heads, blocks) = sprite_stream_tags(&tags, sequence[0]);
    assert_eq!(heads.len(), 1, "frame-0 variant head");
    assert_eq!(blocks.len(), 1, "frame-0 variant block");
    assert!(heads[0] < blocks[0], "head precedes block");
    let (heads, blocks) = sprite_stream_tags(&tags, sequence[1]);
    assert!(heads.is_empty() && blocks.is_empty(), "frame-1 variant dry");
    // Loop from firstFrame=1: wrap re-shows frame 0 (its
    // chunk restarts there); frame-1 variant stays dry.
    let tags = sound_doc_lower(
        &[(0, stream)],
        &[("loop", "loop"), ("firstFrame", "1")],
        false,
    )
    .expect("pcm stream wrap bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[0], "wrap re-shows frame 1");
    let (heads, blocks) = sprite_stream_tags(&tags, sequence[1]);
    assert_eq!(
        (heads.len(), blocks.len()),
        (1, 1),
        "frame-0 variant at wrap"
    );
    let (heads, blocks) = sprite_stream_tags(&tags, sequence[0]);
    assert!(heads.is_empty() && blocks.is_empty(), "frame-1 variant dry");
}

#[test]
fn mp3_stream_symbol_bakes_per_frame_chunks() {
    use super::xfl_graphic::{root_sequence, sound_doc_lower};
    // Follow-up 73 re-probe: the MP3 StreamTagReader
    // runs over a slice bounded to the clip's own tag
    // stream (Ruffle movie_clip.rs sound_stream_block)
    // and ends at slice EOF (decoders.rs), so a 1-frame
    // variant's chunk plays once per instantiation
    // exactly like PCM. Structure mirrors the PCM pin.
    let stream: &[(&str, &str)] = &[("soundSync", "stream")];
    let tags =
        sound_doc_lower(&[(0, stream)], &[("loop", "play once")], true).expect("mp3 stream bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[1], "held variant: no replay");
    let (heads, blocks) = sprite_stream_tags(&tags, sequence[0]);
    assert_eq!(heads.len(), 1, "frame-0 variant head");
    assert_eq!(blocks.len(), 1, "frame-0 variant block");
    assert!(heads[0] < blocks[0], "head precedes block");
    let (heads, blocks) = sprite_stream_tags(&tags, sequence[1]);
    assert!(heads.is_empty() && blocks.is_empty(), "frame-1 variant dry");
    // Wrap restarts the frame-0 chunk (loop+firstFrame=1).
    let tags = sound_doc_lower(
        &[(0, stream)],
        &[("loop", "loop"), ("firstFrame", "1")],
        true,
    )
    .expect("mp3 stream wrap bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence[2], sequence[0], "wrap re-shows frame 1");
    let (heads, blocks) = sprite_stream_tags(&tags, sequence[1]);
    assert_eq!(
        (heads.len(), blocks.len()),
        (1, 1),
        "frame-0 variant at wrap"
    );
    assert!(
        sound_doc_lower(&[(0, stream)], &[], true).is_some(),
        "plain lowers"
    );
}
