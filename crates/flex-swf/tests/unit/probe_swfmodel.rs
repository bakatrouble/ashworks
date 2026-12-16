//! Java-derived SWF action/button/morph semantics (swfmodel probe
//! adaptation).
//!
//! Java references (`modules/swfutils/src/java/flash/swf/...` for the
//! action/tag probes, `flash/util/...` for the decoder bits):
//! - `Action.java:44-145` (`visit` dispatch) + `ActionConstants.java`:
//!   each opcode byte names one handler; `Action.equals` is code
//!   equality (`Action.java:147-160`), `hashCode` is the code.
//! - `tags/DefineButton.java:35-112`: codes 7/34 dispatch
//!   `defineButton`/`defineButton2`; `equals` covers records,
//!   sounds, cxform (separate tags), `trackAsMenu`, cond actions.
//! - `types/ButtonRecord.java:34-79`: equals covers hitTest/down/
//!   over/up, blendMode, filters, character ref, depth, matrix,
//!   color transform.
//! - `tags/DefineButtonSound.java:38-94`: references are the button
//!   plus each non-null sound; `equals` covers the four sound/info
//!   pairs and deliberately not the button.
//! - `tags/DefineMorphShape.java:36-118`: codes 46/84 dispatch
//!   morph1/morph2; references walk start+end edge styles and
//!   bitmap fill styles; code-2 `equals` adds edge bounds and the
//!   two stroke-scaling flags. `types/MorphFillStyle.java:32-46`
//!   pairs a single bitmap with start/end bitmap matrices (and
//!   start/end colors), which is the wire shape the start/end
//!   `MorphShape` fill styles carry here.
//! - `types/StyleChangeRecord.java:52-187`: constructors only set
//!   a style/move field when the index/delta is non-zero; setters
//!   toggle the matching state flag (`None` in Rust is the unset
//!   state); `equals` covers flags, deltas, indices, and the
//!   new-styles lists.
//! - `MovieDecoder.java` frame/control callbacks and
//!   `SwfDecoder.java` string rules are exercised at the wire
//!   level the Rust tag stream defines (see the gap ledger in
//!   `docs/workflow/probe-adaptation.md` for the visitor-model
//!   surface with no Rust counterpart).

use flex_swf::roundtrip::{encode, test_header};
use swf::avm1::read::Reader as Avm1Reader;
use swf::avm1::types::Action;
use swf::avm1::write::Writer as Avm1Writer;
use swf::{Color, Compression, Rectangle, SoundEnvelopePoint, SoundEvent, SoundInfo, Tag, Twips};

pub(super) fn rect(x_max: f64, y_max: f64) -> Rectangle<Twips> {
    Rectangle {
        x_min: Twips::ZERO,
        x_max: Twips::from_pixels(x_max),
        y_min: Twips::ZERO,
        y_max: Twips::from_pixels(y_max),
    }
}

pub(super) fn with_parsed(tags: &[Tag<'_>], check: impl FnOnce(&[Tag<'_>])) {
    let bytes = encode(&test_header(Compression::None), tags).expect("encode");
    let buf = flex_swf::limits::decompress_swf_checked(&bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    check(&movie.tags);
}

pub(super) fn bytes_of(tags: &[Tag<'_>]) -> Vec<u8> {
    encode(&test_header(Compression::None), tags).expect("encode")
}

pub(super) fn color(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

pub(super) fn sound_info(event: SoundEvent, loops: u16) -> SoundInfo {
    SoundInfo {
        event,
        in_sample: Some(10),
        out_sample: Some(20),
        num_loops: loops,
        envelope: Some(vec![SoundEnvelopePoint {
            sample: 5,
            left_volume: 0.5,
            right_volume: 0.25,
        }]),
    }
}

/// Payload-less opcodes the Java `Action.visit` switch dispatches
/// (`Action.java:54-60,68,74,82-110`): Add 0x0A, Subtract 0x0B,
/// Play 0x06, Stop 0x07, Trace 0x26, Pop 0x17, Equals 0x0E, and the
/// terminating End 0x00 (`sactionNone`). Each byte decodes to the
/// action of that name (`Action.equals` is code equality).
#[test]
fn avm1_payload_less_opcodes_decode_to_java_action_codes() {
    let bytes: &[u8] = &[0x0A, 0x0B, 0x06, 0x07, 0x26, 0x17, 0x0E, 0x00];
    let mut reader = Avm1Reader::new(bytes);
    let mut decoded = Vec::new();
    while let Ok(action) = reader.read_action() {
        let done = matches!(action, Action::End);
        decoded.push(action);
        if done {
            break;
        }
    }
    assert_eq!(
        decoded,
        [
            Action::Add,
            Action::Subtract,
            Action::Play,
            Action::Stop,
            Action::Trace,
            Action::Pop,
            Action::Equals,
            Action::End,
        ]
    );
    assert!(reader.get_ref().is_empty(), "whole stream consumed");
    // Differing codes are different actions (the Java equals arm).
    assert_ne!(Action::Add, Action::Subtract);
    assert_ne!(Action::Equals, Action::End);
}

/// The writer emits the same single opcode byte the Java constants
/// name (`ActionConstants.java`: `sactionAdd = 0x0A` etc.).
#[test]
fn avm1_writer_emits_java_opcode_bytes() {
    for (action, want) in [
        (Action::Add, 0x0Au8),
        (Action::Subtract, 0x0B),
        (Action::Play, 0x06),
        (Action::Stop, 0x07),
        (Action::Trace, 0x26),
        (Action::Pop, 0x17),
        (Action::Equals, 0x0E),
        (Action::End, 0x00),
    ] {
        let mut out = Vec::new();
        Avm1Writer::new(&mut out)
            .write_action(&action)
            .expect("write action");
        assert_eq!(out, [want], "{action:?} opcode byte");
    }
}
