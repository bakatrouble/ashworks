// SPDX-License-Identifier: LGPL-3.0-or-later
//! GraphSourceItemContainer tests: the
//! container trait impls behind `ASMParser` divisions.

use ffdec_lib::flash::action::parser::pcode::flasm_lexer::FlasmLexer;
use ffdec_lib::flash::action::swf5::ActionWith;
use ffdec_lib::flash::action::swf5::field::ActionDefineFunction;
use ffdec_lib::flash::action::swf7::field::{ActionDefineFunction2, DefineFunction2Flags};
use ffdec_lib::flash::action::swf7::try_action::ActionTry;
use ffdec_lib::flash::action::swf7::try_action::ActionTryInputs;
use ffdec_lib::graph::graph_source_item_container::GraphSourceItemContainer;

#[test]
fn container_single_part_division_and_names() {
    // ActionDefineFunction: header = bytes length of
    // "f" + NUL + numParams + codeSize + header bytes.
    let mut df = ActionDefineFunction::new("f", Vec::new(), 0, "UTF-8");
    let header = df.get_header_size();
    assert_eq!(header, 9);
    let mut lexer = FlasmLexer::with_input("");
    assert!(!df.parse_division(header + 10, &mut lexer));
    assert_eq!(df.code_size, 10);
    assert_eq!(df.get_container_sizes(), vec![10]);
    assert_eq!(df.get_name().as_deref(), Some("function"));
    assert!(df.get_reg_names().is_empty());
    assert_eq!(df.get_asm_source_between(0), "");
    df.set_container_size(0, 42).expect("index 0");
    assert_eq!(df.code_size, 42);
    assert_eq!(
        df.set_container_size(1, 1).expect_err("bad index"),
        "Index must be 0."
    );

    let mut with = ActionWith::new(0, "UTF-8");
    let with_header = with.get_header_size();
    assert!(!with.parse_division(with_header + 3, &mut lexer));
    assert_eq!(with.code_size, 3);
    assert_eq!(with.get_name(), None);
}

#[test]
fn container_define_function2_reg_names() {
    let df2 = ActionDefineFunction2::new(
        "g",
        DefineFunction2Flags::PRELOAD_THIS,
        3,
        0,
        vec!["p".to_string()],
        vec![2],
        "UTF-8",
    );
    let names = GraphSourceItemContainer::get_reg_names(&df2);
    assert_eq!(names.get(&2).map(String::as_str), Some("p"));
    assert_eq!(names.get(&1).map(String::as_str), Some("this"));
    assert_eq!(df2.get_name().as_deref(), Some("function"));
}

#[test]
fn container_try_catch_division() {
    // Header: content 8 (no catch name/register payload
    // beyond the flag byte accounting) + 3 header bytes.
    let mut try_action = ActionTry::new(
        8,
        "UTF-8",
        &ActionTryInputs {
            catch_in_register_flag: false,
            finally_block_flag: false,
            catch_block_flag: false,
            catch_name: None,
            catch_register: 0,
            try_size: 0,
            catch_size: 0,
            finally_size: 0,
        },
    );
    let header = try_action.get_header_size();
    assert_eq!(header, 11);
    let mut lexer = FlasmLexer::with_input("Catch {\n");
    // First division at the catch block end: lexer sees
    // the Catch instruction and its block open.
    assert!(try_action.parse_division(100, &mut lexer));
    assert_eq!(try_action.try_size, 100 - header);
    assert!(try_action.catch_block_flag);
    // Second division: next token is EOF-driven pushback
    // path; sizes settle with catch receiving the rest.
    assert!(!try_action.parse_division(160, &mut lexer));
    assert_eq!(try_action.catch_size, 160 - header - (100 - header));
    assert_eq!(
        try_action.get_container_sizes(),
        vec![100 - header, 160 - header - (100 - header)]
    );
    assert_eq!(try_action.get_asm_source_between(0), "Catch {\r\n");
    assert_eq!(try_action.get_asm_source_between(1), "");
    assert_eq!(try_action.get_name(), None);
}

#[test]
fn container_try_finally_only_and_set_size() {
    let mut try_action = ActionTry::new(
        8,
        "UTF-8",
        &ActionTryInputs {
            catch_in_register_flag: false,
            finally_block_flag: false,
            catch_block_flag: false,
            catch_name: None,
            catch_register: 0,
            try_size: 0,
            catch_size: 0,
            finally_size: 0,
        },
    );
    let header = try_action.get_header_size();
    let mut lexer = FlasmLexer::with_input("Finally {\n");
    assert!(try_action.parse_division(50, &mut lexer));
    assert_eq!(try_action.try_size, 50 - header);
    assert!(try_action.finally_block_flag);
    assert!(!try_action.catch_block_flag);
    assert_eq!(try_action.get_asm_source_between(0), "Finally {\r\n");
    // setContainerSize pos-walk: 0=try, 1=finally here.
    try_action.set_container_size(1, 77).expect("finally index");
    assert_eq!(try_action.finally_size, 77);
    assert_eq!(
        try_action.set_container_size(2, 1).expect_err("bad index"),
        "Valid indexes are 0 to 1."
    );
}

#[test]
fn container_try_catch_then_finally_asm_between() {
    let mut both = ActionTry::new(
        8,
        "UTF-8",
        &ActionTryInputs {
            catch_in_register_flag: false,
            finally_block_flag: true,
            catch_block_flag: true,
            catch_name: Some("e".to_string()),
            catch_register: 0,
            try_size: 10,
            catch_size: 20,
            finally_size: 30,
        },
    );
    assert_eq!(both.get_asm_source_between(0), "Catch {\r\n");
    assert_eq!(both.get_asm_source_between(1), "Finally {\r\n");
    assert_eq!(both.get_asm_source_between(2), "");
    both.set_container_size(2, 99).expect("finally index");
    assert_eq!(both.finally_size, 99);
}
