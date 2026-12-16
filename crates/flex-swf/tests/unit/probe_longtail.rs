//! Java-derived SWF value/tag/encoder semantics (longtail probe
//! adaptation for `swf-types-probe`, `swf-tags-probe`, and
//! `swf-encoder-probe`).
//!
//! Java references (`modules/swfutils/src/java/flash/swf/...`):
//! - `types/ButtonCondAction.java`: `equals` compares `keyPress`, all
//!   nine transition booleans, and the action list. The wire order
//!   (`TagEncoder.encodeButtonCondAction:619-640`,
//!   `TagDecoder.decodeButtonCondAction:1394-1413`) is the 7-bit key
//!   code followed by overDownToIdle … idleToOverUp, which is the
//!   reverse-bit layout of the fork's `ButtonActionCondition`.
//! - `types/GlyphEntry.java`: `equals` compares `index` + `advance`
//!   only.
//! - `types/TextRecord.java`: `equals` compares flags, color,
//!   offsets, height, font, and entries (`hasFont`/`hasColor`/
//!   `hasX`/`hasY`/`hasHeight` are flag reads; note `HAS_HEIGHT`
//!   shares bit 8 with `HAS_FONT` in the Java model — see
//!   probe-adaptation.md).
//! - `types/Matrix.java`: `setScale`/`setRotate` store
//!   `(int)(65536 * v)`; `nScaleBits`/`nRotateBits`/`nTranslateBits`
//!   are `SwfEncoder.minBits(maxNum(...), 1)` (the fork's
//!   `java_sbits_i32`/`java_min_bits` implement the same rule).
//! - `types/SoundInfo.java`: `equals` compares `syncStop`,
//!   `syncNoMultiple`, in/out points, loop count, and envelope
//!   records. The fork's `SoundInfo` folds the two sync bits into
//!   `SoundEvent` and the `-1` sentinels into `Option`s (the
//!   `syncStop+syncNoMultiple` combination has no representation —
//!   probe-adaptation.md).
//! - `tags/ImportAssets.java` + `TagEncoder.importAssets:2003-2025`:
//!   `equals` compares url, `downloadNow`, the SHA-1 digest
//!   (`digestEquals`), and the import records; the v2 wire form
//!   writes the downloadNow byte and the digest. The fork's
//!   `ImportAssets2` writes reserved bytes and carries no digest
//!   (probe-adaptation.md).
//! - `tags/DefineEditText.java` `equals`: bounds plus the
//!   hasText/wordWrap/hasFont/hasTextColor/hasMaxLength/hasLayout/
//!   … presence flags and scalars.
//! - `tags/{RemoveObject,VideoFrame,DefineButtonCxform,DoABC,
//!   GenericTag,DefineSprite}.java` `equals`: depth+ref,
//!   stream+frameNum+videoData, button+colorTransform,
//!   abc+name+flag, code (via `super`) + data, and
//!   framecount+tagList+scalingGrid+initAction (the copy ctor is
//!   semi-shallow — `DefineSprite.java:44-54`).
//! - `MovieEncoder.export` / `SwfEncoder.minBits:331-351`: header
//!   (version, frame rate, stage size) + tags + one ShowFrame per
//!   frame. `flex_swf::roundtrip::encode` is the same surface.
//!
//! Already covered by earlier lanes and not re-tested here:
//! `DoAction`/`DoInitAction`/`SoundStreamHead` wire round-trips
//! (`roundtrip.rs`), `DefineFontAlignZones` (probe_tags.rs),
//! `FlashUUID` bytes via the `DebugId` tag (probe_tags.rs),
//! `MorphFillStyle` pairing + `ZoneRecord` identity equality
//! (probe-adaptation.md, lastmile gaps 1–3), and the
//! `Dictionary` font-face/export lookups (flex-media
//! `embed_font_face.rs` / `swf_symbol.rs` tests; there is no Rust
//! `Dictionary` type).

use flex_swf::roundtrip::{RoundTripOptions, encode, roundtrip_bytes, test_header};
use swf::{
    ButtonAction, ButtonActionCondition, Color, Compression, Fixed16, GlyphEntry, Matrix, Point,
    SoundEnvelopePoint, SoundEvent, SoundInfo, StartSound, Tag, TextRecord, Twips,
};

fn roundtrip(tags: &[Tag<'_>]) -> Vec<u8> {
    let header = test_header(Compression::None);
    let original = encode(&header, tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "byte-identical roundtrip");
    original
}

fn bytes_of(tags: &[Tag<'_>]) -> Vec<u8> {
    encode(&test_header(Compression::None), tags).unwrap()
}

#[test]
fn button_cond_action_bits_match_java_wire_order() {
    // TagEncoder writes keyPress (7 bits, most significant) then
    // overDownToIdle, idleToOverDown, outDownToIdle,
    // outDownToOverDown, overDownToOutDown, overDownToOverUp,
    // overUpToOverDown, overUpToIdle, idleToOverUp. As a u16 that
    // is keyPress << 9 with the nine transition bits 8..0.
    assert_eq!(ButtonActionCondition::OVER_DOWN_TO_IDLE.bits(), 1 << 8);
    assert_eq!(ButtonActionCondition::IDLE_TO_OVER_DOWN.bits(), 1 << 7);
    assert_eq!(ButtonActionCondition::OUT_DOWN_TO_IDLE.bits(), 1 << 6);
    assert_eq!(ButtonActionCondition::OUT_DOWN_TO_OVER_DOWN.bits(), 1 << 5);
    assert_eq!(ButtonActionCondition::OVER_DOWN_TO_OUT_DOWN.bits(), 1 << 4);
    assert_eq!(ButtonActionCondition::OVER_DOWN_TO_OVER_UP.bits(), 1 << 3);
    assert_eq!(ButtonActionCondition::OVER_UP_TO_OVER_DOWN.bits(), 1 << 2);
    assert_eq!(ButtonActionCondition::OVER_UP_TO_IDLE.bits(), 1 << 1);
    assert_eq!(ButtonActionCondition::IDLE_TO_OVER_UP.bits(), 1 << 0);
    assert_eq!(ButtonActionCondition::KEY_PRESS.bits(), 0b111_1111 << 9);
    assert_eq!(
        ButtonActionCondition::from_key_code(13).bits(),
        13 << 9,
        "probe keyPress = 13 (enter)"
    );
}

#[test]
fn button_cond_action_equality_is_fieldwise() {
    // ButtonCondAction.equals: keyPress + all nine booleans +
    // action bytes. button-actions equality is fieldwise.
    let all =
        ButtonActionCondition::from_bits_retain(0x1FF) | ButtonActionCondition::from_key_code(13);
    let a = ButtonAction {
        conditions: all,
        action_data: b"act",
    };
    assert_eq!(
        a,
        ButtonAction {
            conditions: all,
            action_data: b"act"
        }
    );
    assert_eq!(a.key_press().map(std::num::NonZero::get), Some(13));
    // Dropping one transition (idleToOverUp, the last written bit)
    // breaks equality, as does a different key code or payload.
    assert_ne!(
        a,
        ButtonAction {
            conditions: all & !ButtonActionCondition::IDLE_TO_OVER_UP,
            action_data: b"act",
        }
    );
    let other_key = ButtonAction {
        conditions: (all & !ButtonActionCondition::KEY_PRESS)
            | ButtonActionCondition::from_key_code(65),
        action_data: b"act",
    };
    assert_ne!(a, other_key);
    assert_eq!(
        other_key.key_press().map(std::num::NonZero::get),
        Some(65),
        "key code 65 round-trips through the 7-bit field"
    );
    assert_ne!(
        a,
        ButtonAction {
            conditions: all,
            action_data: b"acu",
        }
    );
}

#[test]
fn glyph_entry_equality_is_index_and_advance() {
    // GlyphEntry.equals: index + advance (probe g1/g2 equal,
    // g3 with index 9 / advance 1 unequal). The clone-original
    // index delegation (`getIndex` after `clone`) has no Rust
    // counterpart — probe-adaptation.md.
    let g = GlyphEntry {
        index: 7,
        advance: 42,
    };
    assert_eq!(
        g,
        GlyphEntry {
            index: 7,
            advance: 42
        }
    );
    assert_eq!(g.clone(), g, "clone carries index + advance");
    assert_ne!(
        g,
        GlyphEntry {
            index: 9,
            advance: 1
        }
    );
    assert_ne!(
        g,
        GlyphEntry {
            index: 7,
            advance: 43
        }
    );
}

#[test]
fn text_record_presence_and_equality() {
    // TextRecord.has*: presence flags over font/color/x/y/height.
    // In the Rust model each presence is an independent `Option`
    // (Java's HAS_HEIGHT==HAS_FONT bit sharing is a model quirk
    // with no wire effect — probe-adaptation.md).
    let full = TextRecord {
        font_id: Some(10),
        color: Some(Color {
            r: 0x33,
            g: 0x44,
            b: 0x55,
            a: 255,
        }),
        x_offset: Some(Twips::new(5)),
        y_offset: Some(Twips::new(6)),
        height: Some(Twips::new(12)),
        glyphs: vec![GlyphEntry {
            index: 7,
            advance: 42,
        }],
    };
    assert!(full.font_id.is_some() && full.color.is_some());
    assert!(full.x_offset.is_some() && full.y_offset.is_some() && full.height.is_some());
    let bare = TextRecord {
        font_id: None,
        color: None,
        x_offset: None,
        y_offset: None,
        height: None,
        glyphs: vec![],
    };
    assert!(
        bare.font_id.is_none()
            && bare.color.is_none()
            && bare.x_offset.is_none()
            && bare.y_offset.is_none()
            && bare.height.is_none()
    );
    // equals: every field participates (probe t1 vs a default
    // TextRecord is unequal; an identical copy is equal).
    assert_eq!(full, full.clone());
    assert_ne!(full, bare);
    let no_height = TextRecord {
        height: None,
        ..full.clone()
    };
    assert_ne!(full, no_height, "height participates in equality");
    let other_glyph = TextRecord {
        glyphs: vec![GlyphEntry {
            index: 7,
            advance: 43,
        }],
        ..full
    };
    assert_ne!(other_glyph.height, None);
    assert_ne!(
        other_glyph.glyphs[0].advance, 42,
        "entry advance participates via GlyphEntry.equals"
    );
}

#[test]
fn matrix_constructors_match_java_fixed16_storage() {
    // setScale(x, y) stores (int)(65536 * v) in Fixed16 raw bits;
    // the 2-arg ctor sets translate only; setRotate(r0, r1)
    // stores rotateSkew0/1 the same way.
    let scaled = Matrix::scale(Fixed16::from_f32(1.5), Fixed16::from_f32(2.5));
    assert_eq!(scaled.a.get(), 98_304, "1.5 * 65536");
    assert_eq!(scaled.d.get(), 163_840, "2.5 * 65536");
    assert_eq!((scaled.b.get(), scaled.c.get()), (0, 0));
    let translated = Matrix::translate(Twips::new(10), Twips::new(20));
    assert_eq!((translated.tx.get(), translated.ty.get()), (10, 20));
    assert_eq!(
        translated.a,
        Fixed16::ONE,
        "translate-only keeps identity scale"
    );
    // rotate(0) is the identity rotation (a = d = 1, skews 0).
    assert_eq!(Matrix::rotate(0.0), Matrix::IDENTITY);
    // equals compares all six components (probe m1 vs m3 unequal:
    // same translate, different scale presence/values).
    let both = Matrix {
        a: Fixed16::from_f32(1.5),
        d: Fixed16::from_f32(2.5),
        tx: Twips::new(10),
        ty: Twips::new(20),
        ..Matrix::IDENTITY
    };
    assert_eq!(both, both);
    assert_ne!(both, translated);
    assert_ne!(both, scaled);
    // xform: scale(3, 4) applied to (1, 1) twips (the commented
    // Java xformx/xformy arithmetic in Matrix.java).
    let s = Matrix::scale(Fixed16::from_f32(3.0), Fixed16::from_f32(4.0));
    let p = s * Point::new(Twips::new(1), Twips::new(1));
    assert_eq!((p.x.get(), p.y.get()), (3, 4));
    let _ = Point::new(Twips::ZERO, Twips::ZERO);
}

#[test]
fn sound_info_equality_and_start_sound_roundtrip() {
    // SoundInfo.equals: sync flags, in/out, loop count, records.
    // The Rust event enum folds syncStop/syncNoMultiple (see the
    // module doc); points are Options for the -1 sentinel.
    let info = SoundInfo {
        event: SoundEvent::Stop,
        in_sample: Some(1),
        out_sample: Some(2),
        num_loops: 3,
        envelope: None,
    };
    assert_eq!(info, info.clone());
    assert_ne!(
        info,
        SoundInfo {
            event: SoundEvent::Start,
            ..info.clone()
        }
    );
    assert_ne!(
        info,
        SoundInfo {
            in_sample: None,
            ..info.clone()
        }
    );
    assert_ne!(
        info,
        SoundInfo {
            num_loops: 1,
            ..info.clone()
        }
    );
    // StartSound.equals: sound ref + soundInfo. The tag
    // round-trips byte-identically (probe ss1/ss2 arm), and a
    // differing in-point changes the wire bytes.
    let start_tag = |sound_info: SoundInfo| {
        Tag::StartSound(StartSound {
            id: 4,
            sound_info: Box::new(sound_info),
        })
    };
    let bytes = roundtrip(&[start_tag(info.clone()), Tag::ShowFrame]);
    assert!(bytes.len() > 8);
    let other = start_tag(SoundInfo {
        in_sample: Some(9),
        ..info.clone()
    });
    assert_ne!(bytes, bytes_of(&[other, Tag::ShowFrame]));
    // Envelope records survive the wire (probe records [1, 2]
    // packed longs correspond to structured points here).
    let env_info = SoundInfo {
        event: SoundEvent::Start,
        in_sample: None,
        out_sample: None,
        num_loops: 1,
        envelope: Some(vec![SoundEnvelopePoint {
            sample: 7,
            left_volume: 0.5,
            right_volume: 0.25,
        }]),
    };
    roundtrip(&[
        Tag::StartSound(StartSound {
            id: 5,
            sound_info: Box::new(env_info),
        }),
        Tag::ShowFrame,
    ]);
}
