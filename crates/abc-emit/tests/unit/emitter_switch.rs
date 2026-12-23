//! `switch` codegen shape (reference `CodeGenerator.evaluate(SwitchStatementNode)`):
//! case bodies behind a leading jump, the case-index dispatch chain with
//! `lookupswitch`, and the temp killed before the table. The assertions are
//! on op shapes over synthetic source, not on a frozen reference byte dump.

use super::emitter_fixtures::ruffle_abc;
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;
use swf::avm2::types::AbcFile;
use swf::avm2::types::Op;

/// Synthetic string and int switches with fallthrough labels and both
/// explicit and implicit defaults.
const SWITCH_SRC: &str = r#"package {
import flash.display.Sprite;
public class SwitchShape extends Sprite {
public function SwitchShape() {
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

/// Code of the method whose debug name is `name`.
fn body_code_named(file: &AbcFile, name: &str) -> Option<Vec<u8>> {
    let pool = &file.constant_pool;
    file.method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == name
        })
        .map(|body| body.code.clone())
}

/// General switch-shape rule: case bodies are moved behind a leading jump,
/// dispatch is via `lookupswitch` tables with one slot per case plus the
/// default arm, the dispatch temp is killed before each table, and the
/// chain compares the selector with `ifstrictne`.
#[test]
fn switch_body_uses_dispatch_tables_and_kills_temp() {
    let prog = ash_asc_parser::parser::parse(SWITCH_SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let code = body_code_named(&file, "SwitchShape/SwitchShape").expect("constructor body present");

    let mut reader = swf::avm2::read::Reader::new(&code);
    let mut ops = Vec::new();
    while let Ok(op) = reader.read_op() {
        ops.push(format!("{op:?}"));
    }

    // Lowered case bodies start at labels that sit behind the leading jump.
    let first_jump = ops
        .iter()
        .position(|op| op.starts_with("Jump"))
        .expect("leading jump");
    let first_label = ops
        .iter()
        .position(|op| op == "Label")
        .expect("case-body label");
    assert!(
        first_jump < first_label,
        "case bodies must sit behind the leading jump: {ops:?}"
    );
    assert!(
        ops.iter()
            .skip(first_label + 1)
            .any(|op| op.contains("SetLocal { index: 2 }")),
        "a case body assigns the result local after the label: {ops:?}"
    );

    // One lookupswitch per switch: 3 cases + default, then 1 case + default.
    assert_eq!(switch_tables(&code), [4, 2]);
    let tables = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| op.starts_with("LookupSwitch"))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    assert_eq!(tables.len(), 2);
    for i in tables {
        assert!(
            i > 0 && ops[i - 1].starts_with("Kill"),
            "dispatch temp must be killed before lookupswitch: {ops:?}"
        );
    }
    assert!(
        ops.iter().any(|op| op.starts_with("IfStrictNe")),
        "selector must be compared in a dispatch chain: {ops:?}"
    );
    assert_eq!(ops.last().map(String::as_str), Some("ReturnVoid"));
}

/// Lookupswitch case-offset counts of a body, in order.
fn switch_tables(code: &[u8]) -> Vec<usize> {
    let mut r = swf::avm2::read::Reader::new(code);
    let mut tables = Vec::new();
    while let Ok(op) = r.read_op() {
        if let Op::LookupSwitch(t) = op {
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
    let prog = ash_asc_parser::parser::parse(SWITCH_SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let unit = em.finish();
    let merged = ash_abc_core::merge_abcs(&[&unit[..]], &ash_abc_core::MergeOptions::default())
        .expect("single-unit merge must succeed");
    let file = ruffle_abc(&merged);
    assert!(
        file.method_bodies
            .iter()
            .any(|body| switch_tables(&body.code) == [4, 2]),
        "merged constructor keeps both lookupswitch tables"
    );
}
