//! AVM1 disassembly: hand-built action streams (pool
//! resolution, jumps, containers with absolute nested
//! addresses) and a structural slice of the rascal
//! try_catch fixture.

use ash_avmasm::render_avm1_actions;
use std::path::PathBuf;

#[test]
fn push_trace_end_render() {
    // Push "hi" (0x96 len3: type 0x00 string "hi\0"), Trace, End.
    let bytes = [0x96, 4, 0, 0x00, b'h', b'i', 0, 0x26, 0x00];
    let text = render_avm1_actions(&bytes);
    assert!(text.contains("Push \"hi\""), "push:\n{text}");
    assert!(text.contains("Trace"), "trace:\n{text}");
    assert!(text.contains("End"), "end:\n{text}");
    assert!(
        text.contains("0000 [96 04 00 00 68 69 00]"),
        "cell:\n{text}"
    );
}

#[test]
fn constant_pool_resolves_push() {
    let mut bytes = vec![0x88, 8, 0, 2, 0];
    bytes.extend_from_slice(b"hi\0yo\0");
    // Push constant1, Trace, End
    bytes.extend_from_slice(&[0x96, 3, 0, 0x08, 1, 0, 0x26, 0x00]);
    let text = render_avm1_actions(&bytes);
    assert!(
        text.contains("ConstantPool \"hi\", \"yo\""),
        "pool:\n{text}"
    );
    assert!(text.contains("Push \"yo\""), "resolved push:\n{text}");
}

#[test]
fn jump_target_gets_label() {
    // Jump +1 over Trace to End.
    let bytes = [0x99, 2, 0, 1, 0, 0x26, 0x00];
    let text = render_avm1_actions(&bytes);
    assert!(text.contains("Jump loc0006"), "jump:\n{text}");
    assert!(text.contains("loc0006:"), "label:\n{text}");
}

#[test]
fn try_blocks_recurse_with_absolute_addresses() {
    // Try { Trace End } Catch "e" { Trace } Finally { Trace }
    let try_body = [0x26, 0x00];
    let catch_body = [0x26];
    let finally_body = [0x26];
    let mut payload = vec![0x03]; // flags: catch + finally, var by name
    payload.extend_from_slice(
        &u16::try_from(try_body.len())
            .expect("fixture length fits u16")
            .to_le_bytes(),
    );
    payload.extend_from_slice(
        &u16::try_from(catch_body.len())
            .expect("fixture length fits u16")
            .to_le_bytes(),
    );
    payload.extend_from_slice(
        &u16::try_from(finally_body.len())
            .expect("fixture length fits u16")
            .to_le_bytes(),
    );
    payload.extend_from_slice(b"e\0");
    payload.extend_from_slice(&try_body);
    payload.extend_from_slice(&catch_body);
    payload.extend_from_slice(&finally_body);
    let mut bytes = vec![0x8f];
    bytes.extend_from_slice(
        &u16::try_from(payload.len())
            .expect("fixture length fits u16")
            .to_le_bytes(),
    );
    bytes.extend_from_slice(&payload);
    bytes.push(0x00); // End
    let text = render_avm1_actions(&bytes);
    assert!(text.contains("Try {"), "try header:\n{text}");
    // try body starts at 3 + 1 + 6 + 2 = 12 (0x000c)
    assert!(text.contains("000c"), "nested try addr:\n{text}");
    // catch body at 12 + 2 = 14 (0x000e)
    assert!(text.contains("Catch \"e\" {"), "catch header:\n{text}");
    assert!(text.contains("000e"), "nested catch addr:\n{text}");
    assert!(text.contains("Finally {"), "finally header:\n{text}");
}

#[test]
fn define_function2_block_recurse() {
    // DefineFunction2 "f", 1 param (reg1 "x"), 2 registers,
    // body [Trace, End].
    let mut payload = Vec::new();
    payload.extend_from_slice(b"f\0");
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.push(2); // register count
    payload.extend_from_slice(&0u16.to_le_bytes()); // flags
    payload.push(1); // param register
    payload.extend_from_slice(b"x\0");
    let body = [0x26, 0x00];
    payload.extend_from_slice(
        &u16::try_from(body.len())
            .expect("fixture length fits u16")
            .to_le_bytes(),
    );
    let mut bytes = vec![0x8e];
    bytes.extend_from_slice(
        &u16::try_from(payload.len())
            .expect("fixture length fits u16")
            .to_le_bytes(),
    );
    bytes.extend_from_slice(&payload);
    bytes.extend_from_slice(&body);
    let text = render_avm1_actions(&bytes);
    assert!(
        text.contains("DefineFunction2 \"f\", 1, 2 {"),
        "header:\n{text}"
    );
    // actions offset: 3 + 2 + 2 + 1 + 2 + 3 + 2 = 15 (0x000f)... wait:
    // opcode+len 3, name 2, count 2, regs 1, flags 2, param 3, codelen 2 = 15
    assert!(text.contains("000f"), "nested addr:\n{text}");
}

#[test]
fn with_block_recurse() {
    let bytes = [0x94, 4, 0, 2, 0, 0x26, 0x00];
    let text = render_avm1_actions(&bytes);
    assert!(text.contains("With {"), "with header:\n{text}");
    assert!(text.contains("0005"), "nested addr:\n{text}");
}

#[test]
fn try_catch_fixture_structure() {
    let path: PathBuf =
        crate::manifest_dir().join("../../crates/as2/tests/fixtures/rascal-swf/try_catch.swf");
    if !path.exists() {
        return; // fixture not checked out next to the crate
    }
    let data = std::fs::read(&path).expect("read fixture");
    let stream = swf::decompress_swf(&data[..]).expect("decompress");
    let parsed = swf::parse_swf(&stream).expect("parse");
    let Some(swf::Tag::DoAction(bytes)) = parsed
        .tags
        .iter()
        .find(|t| matches!(t, swf::Tag::DoAction(_)))
    else {
        panic!("fixture has a DoAction tag");
    };
    let text = render_avm1_actions(bytes);
    assert!(text.contains("ConstantPool"), "pool line");
    assert!(text.contains("Try {"), "try block");
    assert!(text.contains("Catch \"e\" {"), "catch block");
    assert!(text.contains("Finally {"), "finally block");
    // First Try sits right after the pool + Push + Trace:
    // pool action is 0x19f bytes (415), Push 5, Trace 1 -> Try at 0x1a5.
    assert!(text.contains("01a5"), "first Try address");
    // Its try body starts at 0x1a5 + 12 = 0x1b1 (var "e" is 2 bytes).
    assert!(text.contains("01b1"), "first nested try-body address");
    // Catch body at 0x1b1 + 26 = 0x1cb.
    assert!(text.contains("01cb"), "first nested catch-body address");
}
