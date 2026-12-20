// SPDX-License-Identifier: LGPL-3.0-or-later
//! `CodeStats.toString` printer
//! (header line, per-instruction evaluation-order
//! quirk, signed delta formatting, empty stats).

use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::code_stats::CodeStats;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;

use crate::avm2_property_fixture::make_abc;

fn ins(address: i64, code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(address, code, operands)
}

/// Java `AVM2Instruction.toString(writer, …)` text:
/// `"%04x %-30s<name><params>"` (comment empty here).
fn ins_text(address: i64, bytes: &str, name: &str, params: &str) -> String {
    format!("{address:04x} {bytes:<30}{name}{params}")
}

#[test]
fn code_stats_to_string_renders_header_and_lines() {
    let abc_rc = Rc::new(make_abc());
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.code.push(ins(1, avm2_instructions::PushByte, vec![5]));
    code.code
        .push(ins(3, avm2_instructions::ReturnVoid, Vec::new()));

    let mut stats = CodeStats::from_code(&code);
    stats.max_stack = 1;
    stats.instruction_stats[2].stack_pos = 1;

    let mut tokens = genco_lang_as3::Tokens::new();
    stats.to_string_into(&mut tokens, &abc_rc, &[]);

    // Each line is instruction text first, then the
    // "i:stackpos+delta,scopepos    " prefix (Java
    // argument-evaluation order, GraphTextWriter
    // toString() == "").
    let expected = format!(
        // Formatting-only diff (token migration): genco
        // push tokens drop the trailing newline.
        "Stats: maxstack=1, maxscope=0, maxlocal=1\n{}0:0+0,0    \n{}1:0+1,0    \n{}2:1+0,0    ",
        ins_text(0, "[02]", "nop", ""),
        ins_text(1, "[24 05]", "pushbyte", " 5"),
        ins_text(3, "[47]", "returnvoid", ""),
    );
    assert_eq!(
        genco_lang_as3::FormatOptions::default()
            .format(&tokens)
            .unwrap_or_default(),
        expected
    );
}

#[test]
fn code_stats_to_string_empty_is_header_only() {
    let abc_rc = Rc::new(make_abc());
    let stats = CodeStats::new();
    let mut tokens = genco_lang_as3::Tokens::new();
    stats.to_string_into(&mut tokens, &abc_rc, &[]);
    assert_eq!(
        genco_lang_as3::FormatOptions::default()
            .format(&tokens)
            .unwrap_or_default(),
        "Stats: maxstack=0, maxscope=0, maxlocal=1"
    );
}
