//! Synthetic-package button sound tests: sounds authored on
//! button state frames publish as DefineButtonSound transition
//! slots (Up->roll-out, Over->roll-over, Down->press),
//! emitted after the DefineButton2; stream sync gates.

fn wav_pcm16_mono(rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut data = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        data.extend_from_slice(&s.to_le_bytes());
    }
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&u32::try_from(36 + data.len()).unwrap().to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

const RECT_SHAPE: &str = r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>"##;

fn synth_button_package(
    tag: &str,
    sound_layer_frames: &str,
) -> (
    std::path::PathBuf,
    flex_xfl::XflPackage,
    flex_xfl::DomDocument,
    Vec<flex_xfl::SymbolItem>,
) {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-btn-sound-{}-{tag}", std::process::id()))
        .join("BtnSoundPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    for name in ["up.wav", "over.wav", "down.wav"] {
        std::fs::write(dir.join(name), wav_pcm16_mono(22050, &[1, 2, 3, 4])).unwrap();
    }
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <media>
   <DOMSoundItem name="up.wav" href="up.wav"/>
   <DOMSoundItem name="over.wav" href="over.wav"/>
   <DOMSoundItem name="down.wav" href="down.wav"/>
  </media>
  <symbols><Include href="LIBRARY/Btn.xml"/></symbols>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Main"><frames><DOMFrame index="0" duration="1"><elements>
    <DOMSymbolInstance libraryItemName="Btn" name="btn"/>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#;
    let btn_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Btn" symbolType="button">
  <timeline><DOMTimeline name="Btn"><layers>
   <DOMLayer name="Art"><frames>
    <DOMFrame index="0" duration="1"><elements>{RECT_SHAPE}</elements></DOMFrame>
    <DOMFrame index="1" duration="1"><elements>{RECT_SHAPE}</elements></DOMFrame>
    <DOMFrame index="2" duration="1"><elements>{RECT_SHAPE}</elements></DOMFrame>
   </frames></DOMLayer>
   <DOMLayer name="Sound"><frames>{sound_layer_frames}</frames></DOMLayer>
  </layers></DOMTimeline></timeline>
 </DOMSymbolItem>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("LIBRARY/Btn.xml"), btn_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    (dir, package, doc, symbols)
}

fn button_sounds(tags: &[swf::Tag<'_>]) -> (usize, swf::ButtonSounds) {
    for (i, tag) in tags.iter().enumerate() {
        if let swf::Tag::DefineButtonSound(sounds) = tag {
            return (i, sounds.as_ref().clone());
        }
    }
    panic!("no DefineButtonSound tag");
}

#[test]
fn button_state_sounds_emit_define_button_sound() {
    let frames = r#"
    <DOMFrame index="0" duration="1" soundName="up.wav"><elements/></DOMFrame>
    <DOMFrame index="1" duration="1" soundName="over.wav"><elements/></DOMFrame>
    <DOMFrame index="2" duration="1" soundName="down.wav"><elements/></DOMFrame>"#;
    let (dir, package, doc, symbols) = synth_button_package("states", frames);
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &symbols, &package)
        .expect("button sounds lower");
    let (at, sounds) = button_sounds(&tags);
    // Emitted after the DefineButton2 it references.
    let button_at = tags
        .iter()
        .position(|t| matches!(t, swf::Tag::DefineButton2(_)))
        .expect("button def");
    assert!(at > button_at, "DefineButtonSound after DefineButton2");
    // Slot mapping: Up frame -> roll-out, Over -> roll-over,
    // Down -> press; release-inside has no authoring frame.
    let roll_out = sounds.over_to_up_sound.as_ref().expect("roll-out slot");
    let roll_over = sounds.up_to_over_sound.as_ref().expect("roll-over slot");
    let press = sounds.over_to_down_sound.as_ref().expect("press slot");
    assert!(sounds.down_to_over_sound.is_none());
    assert_eq!(roll_out.1.event, swf::SoundEvent::Event);
    assert_ne!(roll_out.0, roll_over.0);
    assert_ne!(roll_over.0, press.0);
    // Roundtrip the owned copy through the swf writer/reader.
    let owned = swf::Tag::DefineButtonSound(Box::new(sounds.clone()));
    let mut buf = Vec::new();
    swf::write::write_tag(&owned, 10, &mut buf).expect("write tag");
    let back = swf::read::Reader::new(&buf, 10)
        .read_tag()
        .expect("read tag");
    let swf::Tag::DefineButtonSound(parsed) = back else {
        panic!("expected DefineButtonSound, got {back:?}");
    };
    assert_eq!(parsed.id, sounds.id);
    assert_eq!(parsed.over_to_up_sound, sounds.over_to_up_sound);
    assert_eq!(parsed.up_to_over_sound, sounds.up_to_over_sound);
    assert_eq!(parsed.over_to_down_sound, sounds.over_to_down_sound);
    assert!(parsed.down_to_over_sound.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn button_stream_sync_gates() {
    let frames = r#"<DOMFrame index="1" duration="1" soundName="over.wav" soundSync="stream"><elements/></DOMFrame>"#;
    let (dir, package, doc, symbols) = synth_button_package("stream", frames);
    assert!(
        flex_xfl_compile::lower_document_with_package(&doc, &symbols, &package).is_none(),
        "stream sync on a button frame gates"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn button_without_sounds_emits_no_define_button_sound() {
    let (dir, package, doc, symbols) = synth_button_package(
        "silent",
        r#"<DOMFrame index="0" duration="1"><elements/></DOMFrame>"#,
    );
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &symbols, &package)
        .expect("silent button lowers");
    assert!(
        tags.iter()
            .all(|t| !matches!(t, swf::Tag::DefineButtonSound(_))),
        "no DefineButtonSound without authored sounds"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
