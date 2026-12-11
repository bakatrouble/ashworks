//! `switch` codegen shape (reference `CodeGenerator.evaluate(SwitchStatementNode)`):
//! case bodies behind a leading jump, the case-index dispatch chain with
//! `lookupswitch`, and the temp killed before the table.

use super::emitter_helpers::ruffle_abc;
use abc::{AbcFile, Emitter};

/// `tests/fabricated/as3/cases/as3-v-switch-00` (string and int switches,
/// fallthrough labels, explicit and implicit defaults).
const SWITCH_SRC: &str = r#"package {
import flash.display.Sprite;
public class As3vswitch00 extends Sprite {
public function As3vswitch00() {
var s:String = "c";
var r:int = 0;
switch (s) {
case "a": r = 1; break;
case "b": case "c": r = 2; break;
default: r = 9;
}
switch (2) { case 1: r += 10; break; default: r += 100; }
trace(r);
}
}
}"#;

/// Constructor body code from the reference `-optimize=false` compile of
/// `as3-v-switch-00` (186 bytes), taken from its `DoAbc2` payload.
const REFERENCE_CTOR: &[u8] = &[
    0xd0, 0x30, 0xd0, 0x49, 0x00, 0x2c, 0x03, 0x85, 0xd5, 0x24, 0x00, 0x73, 0xd6, 0x10, 0x1b, 0x00,
    0x00, 0x09, 0x24, 0x01, 0x73, 0xd6, 0x10, 0x5b, 0x00, 0x00, 0x09, 0x24, 0x02, 0x73, 0xd6, 0x10,
    0x52, 0x00, 0x00, 0x09, 0x24, 0x09, 0x73, 0xd6, 0x10, 0x49, 0x00, 0x00, 0xd1, 0xd7, 0x2c, 0x04,
    0xd3, 0x1a, 0x06, 0x00, 0x00, 0x25, 0x00, 0x10, 0x27, 0x00, 0x00, 0x2c, 0x05, 0xd3, 0x1a, 0x06,
    0x00, 0x00, 0x25, 0x01, 0x10, 0x1a, 0x00, 0x00, 0x2c, 0x03, 0xd3, 0x1a, 0x06, 0x00, 0x00, 0x25,
    0x02, 0x10, 0x0d, 0x00, 0x00, 0x27, 0x12, 0x06, 0x00, 0x00, 0x25, 0x03, 0x10, 0x02, 0x00, 0x00,
    0x25, 0x03, 0x08, 0x03, 0x1b, 0xbf, 0xff, 0xff, 0x03, 0xad, 0xff, 0xff, 0xb6, 0xff, 0xff, 0xb6,
    0xff, 0xff, 0xbf, 0xff, 0xff, 0x10, 0x16, 0x00, 0x00, 0x09, 0xd2, 0x24, 0x0a, 0xa0, 0x73, 0xd6,
    0x10, 0x35, 0x00, 0x00, 0x09, 0xd2, 0x24, 0x64, 0xa0, 0x73, 0xd6, 0x10, 0x2a, 0x00, 0x00, 0x24,
    0x02, 0xd7, 0x24, 0x01, 0xd3, 0x1a, 0x06, 0x00, 0x00, 0x25, 0x00, 0x10, 0x0d, 0x00, 0x00, 0x27,
    0x12, 0x06, 0x00, 0x00, 0x25, 0x01, 0x10, 0x02, 0x00, 0x00, 0x25, 0x01, 0x08, 0x03, 0x1b, 0xd6,
    0xff, 0xff, 0x01, 0xcb, 0xff, 0xff, 0xd6, 0xff, 0xff, 0x47,
];

/// Code of the method whose debug name is `name`.
fn body_code_named(file: &swf::avm2::types::AbcFile, name: &str) -> Option<Vec<u8>> {
    let pool = &file.constant_pool;
    file.method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == name
        })
        .map(|body| body.code.clone())
}

#[test]
fn switch_body_matches_reference_bytes() {
    let prog = asc_frontend::parser::parse(SWITCH_SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let code =
        body_code_named(&file, "As3vswitch00/As3vswitch00").expect("constructor body present");
    assert_eq!(code, REFERENCE_CTOR, "switch shape differs from reference");
}

/// Lookupswitch case-offset counts of a body, in order.
fn switch_tables(code: &[u8]) -> Vec<usize> {
    let mut r = swf::avm2::read::Reader::new(code);
    let mut tables = Vec::new();
    while let Ok(op) = r.read_op() {
        if let swf::avm2::types::Op::LookupSwitch(t) = op {
            tables.push(t.case_offsets.len());
        }
    }
    tables
}

/// The default (merged) pipeline rebases lookupswitch tables: the switch
/// body must still decode completely after `merge_abcs`, with both tables
/// (4 and 2 case offsets) intact.
#[test]
fn merged_switch_body_decodes_with_both_tables() {
    let prog = asc_frontend::parser::parse(SWITCH_SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let unit = em.finish();
    let merged = abc::merge_abcs(&[&unit[..]], &abc::MergeOptions::default())
        .expect("single-unit merge must succeed");
    let file = ruffle_abc(&merged);
    assert!(
        file.method_bodies
            .iter()
            .any(|body| switch_tables(&body.code) == [4, 2]),
        "merged constructor keeps both lookupswitch tables"
    );
}
