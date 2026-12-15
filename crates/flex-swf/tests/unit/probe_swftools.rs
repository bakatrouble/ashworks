//! Java-derived SWF tag-list and AVM1 action-factory semantics
//! (taglist probe adaptation).
//!
//! Java references (`modules/swfutils/src/java/flash/swf/...`):
//! - `types/TagList.java:44-85`: `equals` is list equality over the
//!   collected `tags` (`ArrayLists.equals`, both-null arm included),
//!   `visitTags` dispatches each tag to the handler in list order,
//!   and every collector (`showFrame`, `defineShape`, …) appends its
//!   tag (`TagList.java:87-381`). The Rust port has no `TagList`
//!   type: the collector surface is a `Vec<swf::Tag>` and the
//!   visit/equality rules are asserted at the wire level through
//!   `flex_swf::roundtrip` (stream order = visit order).
//! - `ActionFactory.java:58-160`: flyweight single-byte actions for
//!   codes `0..0x7F` (`createAction(0)` = `sactionNone` 0x00,
//!   `createAction(4)` = `sactionNextFrame` 0x04,
//!   `ActionConstants.java:29,32`), `createCall()` flyweight
//!   (`sactionCall` 0x9E, `:70`), store-register flyweights
//!   (`0x87`, `:85,147-150`), and the `createPush*` factories
//!   whose value kinds `actions/Push.java:66-83` (`getTypeCode`)
//!   maps to push type bytes 0 (string), 1 (float), 2 (null),
//!   3 (undefined), 4 (register), 5 (boolean), 6 (double),
//!   7 (integer), 8 (constant-pool8), 9 (constant-pool16:
//!   the short value's unsigned magnitude decides 8 vs 9).
//!   The double payload is the high 32 bits written first, then
//!   the low 32 bits, each little-endian
//!   (`ActionEncoder.encodePush`, case 6, with
//!   `SwfEncoder.write32:83-90`). The Rust surface is the fork's
//!   `swf::avm1` writer/reader and `Value` kinds.
//! - `WaitForFrame` wire record: opcode 0x8A, length 3, frame
//!   (UI16), then the skip byte patched from the skip-target
//!   label (`ActionEncoder.waitForFrame:476-484`); the Rust model
//!   stores that final skip count directly.
//!
//! Recorded in `docs/workflow/probe-adaptation.md`, not asserted:
//! the `TagList` type/`toString` form, the `ActionHandler`
//! no-op visitor API, the `ActionFactory` instance surface
//! (`setLine`/`setRegister`/`setAction`/`getLabel`,
//! `createActionList` keep/drop-offset merges, `SkipEntry`
//! label resolution), `createPushCpool` flyweight identity for
//! indices >= 256, and `createStrictMode` (opcode 0x89 has no
//! `Action` variant in the Rust AVM1 model).

use flex_swf::roundtrip::{RoundTripOptions, encode, roundtrip_bytes, test_header};
use swf::avm1::read::Reader as Avm1Reader;
use swf::avm1::types::{Action, StoreRegister, Value, WaitForFrame};
use swf::avm1::write::Writer as Avm1Writer;
use swf::{Color, Compression, FileAttributes, FrameLabel, SwfStr, Tag};

fn stream_tags() -> Vec<Tag<'static>> {
    vec![
        Tag::FileAttributes(FileAttributes::IS_ACTION_SCRIPT_3),
        Tag::SetBackgroundColor(Color {
            r: 0x11,
            g: 0x22,
            b: 0x33,
            a: 255,
        }),
        Tag::FrameLabel(FrameLabel {
            label: SwfStr::from_bytes(b"intro"),
            is_anchor: true,
        }),
        Tag::ShowFrame,
    ]
}

#[test]
fn tag_list_equality_and_visit_order_are_stream_positional() {
    // TagList.equals / visitTags: the collected list compares
    // elementwise in order, and visiting replays that order.
    let tags = stream_tags();
    assert_eq!(tags, stream_tags(), "identical lists are equal");
    let mut reordered = stream_tags();
    reordered.swap(1, 2);
    assert_ne!(tags, reordered, "order participates in list equality");

    // The wire form preserves the visit order (tag_names are in
    // stream order) and reordering the list changes the bytes.
    let header = test_header(Compression::None);
    let bytes = encode(&header, &tags).expect("encode");
    let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
    assert_eq!(mem.reencoded, bytes, "byte-identical roundtrip");
    assert_eq!(
        mem.tag_names,
        [
            "FileAttributes",
            "SetBackgroundColor",
            "FrameLabel",
            "ShowFrame"
        ],
        "visit order is the collection order"
    );
    let shuffled = encode(&header, &reordered).expect("encode reordered");
    assert_ne!(bytes, shuffled, "reordered list encodes differently");

    // Two empty lists are equal (the both-null arm); an empty list
    // differs from a populated one.
    let empty_a: Vec<Tag<'_>> = vec![];
    let empty_b: Vec<Tag<'_>> = vec![];
    assert_eq!(empty_a, empty_b);
    assert_ne!(empty_a, tags);
}

#[test]
fn action_factory_single_byte_and_call_opcodes_match_java_constants() {
    // createAction(0) / createAction(4) flyweights and the
    // createCall() flyweight (`sactionCall` 0x9E, a length-
    // prefixed record with length 0).
    for (action, want) in [
        (Action::End, vec![0x00u8]),
        (Action::NextFrame, vec![0x04]),
        (Action::Call, vec![0x9E, 0x00, 0x00]),
    ] {
        let mut out = Vec::new();
        Avm1Writer::new(&mut out)
            .write_action(&action)
            .expect("write action");
        assert_eq!(out, want, "{action:?} wire form");
        let mut reader = Avm1Reader::new(&out);
        let decoded = reader.read_action().expect("read action");
        assert_eq!(decoded, action, "{action:?} wire decode");
    }
    assert_ne!(Action::End, Action::NextFrame);
}

#[test]
fn action_factory_push_kinds_encode_java_type_codes() {
    // One Push record per createPush* factory arm in the probe:
    // opcode 0x96, UI16 length covering the value records, then
    // one type byte + payload per `Push.getTypeCode`.
    let cases: Vec<(Value<'static>, u8, Vec<u8>)> = vec![
        // createPushCpool(0): Short(0) < 256 -> constant8.
        (Value::ConstantPool(0), 8, vec![0]),
        // Same rule above the 8-bit boundary -> constant16.
        (Value::ConstantPool(300), 9, vec![0x2C, 0x01]),
        // createPush("s")
        (Value::Str(SwfStr::from_bytes(b"s")), 0, b"s\0".to_vec()),
        // createPush(1.5f): Float bits little-endian.
        (Value::Float(1.5), 1, vec![0x00, 0x00, 0xC0, 0x3F]),
        // createPushNull() / createPushUndefined(): no payload.
        (Value::Null, 2, vec![]),
        (Value::Undefined, 3, vec![]),
        // createPushRegister(1)
        (Value::Register(1), 4, vec![1]),
        // createPush(true)
        (Value::Bool(true), 5, vec![1]),
        // createPush(2.5): high word first, then low word, each
        // little-endian (2.5 bits 0x4004_0000_0000_0000).
        (
            Value::Double(2.5),
            6,
            vec![0x00, 0x00, 0x04, 0x40, 0, 0, 0, 0],
        ),
        // createPush(7)
        (Value::Int(7), 7, vec![7, 0, 0, 0]),
    ];
    for (value, want_type, want_payload) in cases {
        let mut out = Vec::new();
        Avm1Writer::new(&mut out)
            .write_push(std::slice::from_ref(&value))
            .expect("write push");
        assert_eq!(out[0], 0x96, "sactionPush opcode for {value:?}");
        let len = usize::from(u16::from_le_bytes([out[1], out[2]]));
        assert_eq!(len, out.len() - 3, "record length for {value:?}");
        assert_eq!(out[3], want_type, "push type code for {value:?}");
        assert_eq!(&out[4..], want_payload.as_slice(), "payload for {value:?}");

        // Decode back: the reader yields the same typed value.
        let mut reader = Avm1Reader::new(&out);
        let Action::Push(values) = reader.read_action().expect("read push") else {
            panic!("expected Push action for {value:?}");
        };
        let decoded: Vec<Value<'_>> = values.collect::<Result<_, _>>().expect("push values");
        assert_eq!(decoded, [value], "push value round-trips");
    }
}

#[test]
fn store_register_and_wait_for_frame_wire_shapes() {
    // createStoreRegister(1): opcode 0x87, length 1, register byte.
    let store = Action::StoreRegister(StoreRegister { register: 1 });
    let mut out = Vec::new();
    Avm1Writer::new(&mut out)
        .write_action(&store)
        .expect("write store-register");
    assert_eq!(out, [0x87, 0x01, 0x00, 0x01]);
    let mut reader = Avm1Reader::new(&out);
    assert_eq!(reader.read_action().expect("read"), store);

    // The probe's WaitForFrame(0x8a) record: frame 0 (the Java
    // field default in the probe arm) with a patched skip byte.
    let wait = Action::WaitForFrame(WaitForFrame {
        frame: 0,
        num_actions_to_skip: 3,
    });
    let mut out = Vec::new();
    Avm1Writer::new(&mut out)
        .write_action(&wait)
        .expect("write wait-for-frame");
    assert_eq!(out, [0x8A, 0x03, 0x00, 0x00, 0x00, 0x03]);
    let mut reader = Avm1Reader::new(&out);
    assert_eq!(reader.read_action().expect("read"), wait);
}
