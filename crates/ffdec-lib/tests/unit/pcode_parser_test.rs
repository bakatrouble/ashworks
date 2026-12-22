// SPDX-License-Identifier: LGPL-3.0-or-later
//! ASMParser tests: parser-level ports of
//! the cases exercised by FFDec's
//! `ActionScript2AssemblerTest` (`ASMParser.parse`).

use ffdec_lib::flash::action::action::Action;
use ffdec_lib::flash::action::action_list::ActionList;
use ffdec_lib::flash::action::parser::pcode::ASMParser;
use ffdec_lib::flash::action::parser::pcode::action_parse_exception::ActionParseException;
use ffdec_lib::flash::action::parser::pcode::asm_parser::SwfProfile;
use ffdec_lib::flash::action::parser::pcode::flasm_lexer::FlasmLexer;
use ffdec_lib::flash::action::special::{ActionEnd, ActionNop, ActionUnknown};
use ffdec_lib::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use ffdec_lib::flash::action::swf4::push::{ActionPush, ConstantIndex, PushValue};
use ffdec_lib::flash::action::swf4::url::ActionGetURL2;
use ffdec_lib::flash::action::swf5::ActionWith;
use ffdec_lib::flash::action::swf5::field::{ActionConstantPool, ActionDefineFunction};
use ffdec_lib::flash::action::swf7::field::ActionDefineFunction2;
use ffdec_lib::flash::action::swf7::try_action::ActionTry;
#[test]
fn parser_negative_float_and_simple_actions() {
    // FFDec ActionScript2AssemblerTest.testNegativeFloatValue
    // exercises "Push -0.25" through ASMParser.parse.
    let list =
        ASMParser::parse(0, true, "Push -0.25\n", 8, false, "UTF-8", None).expect("parse push");
    assert_eq!(list.actions.len(), 2); // Push + appended End
    let push = list.actions[0]
        .as_any()
        .downcast_ref::<ActionPush>()
        .expect("push action");
    assert_eq!(
        push.values,
        std::rc::Rc::from(vec![PushValue::Double(-0.25)])
    );
    assert_eq!(list.actions[0].action_code(), 0x96);
}

#[test]
fn parser_modified_constant_pools_folds_strings() {
    // FFDec testModifiedConstantPools shape: pool strings
    // fold to ConstantIndex in Push, preamble pool action
    // is synthesized, jump offsets resolve.
    let source = "ConstantPool \"ok\"\nJump loc001f\nloc000d:Push \"ok\" false\nSetVariable\nJump loc002f\nloc001f:ConstantPool \"wrong\"\nJump loc000d\nloc002f:";
    let list = ASMParser::parse(0, true, source, 8, false, "UTF-8", None).expect("parse");
    // Preamble ConstantPool("ok") + Jump + Push + SetVariable
    // + Jump + Jump + End; the inline ConstantPool drops.
    let codes: Vec<i32> = list.actions.iter().map(|a| a.action_code()).collect();
    assert_eq!(codes, vec![0x88, 0x99, 0x96, 0x1D, 0x99, 0x99, 0x00]);
    let preamble = list.actions[0]
        .as_any()
        .downcast_ref::<ActionConstantPool>()
        .expect("preamble pool");
    assert_eq!(
        preamble.constant_pool,
        vec!["ok".to_string(), "wrong".to_string()]
    );
    let push = list.actions[2]
        .as_any()
        .downcast_ref::<ActionPush>()
        .expect("push");
    assert_eq!(
        push.values,
        std::rc::Rc::from(vec![
            PushValue::Constant(ConstantIndex::new(0)),
            PushValue::Bool(false)
        ])
    );
    // First Jump at addr 8 (pool total 8), target label at
    // 8+5+6+1=20? offset = target-(8+5).
    let jump = list.actions[1]
        .as_any()
        .downcast_ref::<ActionJump>()
        .expect("jump");
    assert_eq!(jump.identifier.as_deref(), Some("loc001f"));
    let target = jump.get_target_address();
    let expected_label_addr = list.actions[5].get_address();
    assert_eq!(target, expected_label_addr);
}

#[test]
fn parser_define_function_container_size() {
    let source = "DefineFunction \"f\", 0 {\nPush \"F\"\nTrace\n}\n";
    let list = ASMParser::parse(0, true, source, 8, false, "UTF-8", None).expect("parse");
    let df = list.actions[0]
        .as_any()
        .downcast_ref::<ActionDefineFunction>()
        .expect("define function");
    assert_eq!(df.function_name, "f");
    // Body: Push "F" (3 content + 3 header) + Trace (1) = 7.
    assert_eq!(df.code_size, 7);
    // Inner actions start after the header-only total at
    // parse time (Java updateLength excludes the body).
    assert_eq!(list.actions[1].get_address(), 9);
}

#[test]
fn parser_define_function2_header_and_register_catch() {
    // FFDec testDeclaredRegister header shape.
    let source = "DefineFunction2 \"test\" 1 3 false true true false true false true false false 2 \"p\"  {\nPush register2 \"type\"\nGetMember\nStoreRegister 0\nPop\n}\nloc004a:";
    let list = ASMParser::parse(0, true, source, 8, false, "UTF-8", None).expect("parse");
    let df2 = list.actions[0]
        .as_any()
        .downcast_ref::<ActionDefineFunction2>()
        .expect("define function2");
    assert_eq!(df2.function_name, "test");
    assert_eq!(df2.register_count, 3);
    assert!(!df2.preload_parent_flag());
    assert!(df2.preload_root_flag());
    assert!(df2.suppress_super_flag());
    assert!(!df2.preload_super_flag());
    assert!(df2.suppress_arguments_flag());
    assert!(!df2.preload_arguments_flag());
    assert!(df2.suppress_this_flag());
    assert!(!df2.preload_this_flag());
    assert!(!df2.preload_global_flag());
    assert_eq!(df2.param_registers, vec![2]);
    assert_eq!(df2.param_names, vec!["p".to_string()]);
    // Body: Push register2+"type": content (2) + (1+5) = 8,
    // total 11; GetMember (long code, 3); StoreRegister 2;
    // Pop 1 = 17.
    assert_eq!(df2.code_size, 17);
}

#[test]
fn parser_try_catch_finally_divisions() {
    let source =
        "Try \"e\" {\nPush 1\nTrace\n}\nCatch {\nPush 2\nTrace\n}\nFinally {\nPush 3\nTrace\n}\n";
    let list = ASMParser::parse(0, true, source, 8, false, "UTF-8", None).expect("parse");
    let try_action = list.actions[0]
        .as_any()
        .downcast_ref::<ActionTry>()
        .expect("try action");
    assert_eq!(try_action.catch_name.as_deref(), Some("e"));
    assert!(!try_action.catch_in_register_flag);
    assert!(try_action.catch_block_flag);
    assert!(try_action.finally_block_flag);
    // Each body: Push <int> (5 content + 3 header) + Trace = 9.
    assert_eq!(try_action.try_size, 9);
    assert_eq!(try_action.catch_size, 9);
    assert_eq!(try_action.finally_size, 9);
}

#[test]
fn parser_try_register_catch_and_with_container() {
    let source = "Push \"o\"\nWith {\nPush 1\nTrace\n}\nTry register1 {\nPush 2\nTrace\n}\nCatch {\nPush 3\nTrace\n}\n";
    let list = ASMParser::parse(0, true, source, 8, false, "UTF-8", None).expect("parse");
    let with_action = list.actions[1]
        .as_any()
        .downcast_ref::<ActionWith>()
        .expect("with action");
    // Body Push 1 (8) + Trace (1) = 9.
    assert_eq!(with_action.code_size, 9);
    let try_action = list.actions[4]
        .as_any()
        .downcast_ref::<ActionTry>()
        .expect("try action");
    assert!(try_action.catch_in_register_flag);
    assert_eq!(try_action.catch_register, 1);
    assert_eq!(try_action.try_size, 9);
    assert_eq!(try_action.catch_size, 9);
    assert!(try_action.catch_block_flag);
}

#[test]
fn parser_ignore_nops_and_addresses() {
    let ignored = ASMParser::parse(0, true, "Nop\nPush 1\n", 8, false, "UTF-8", None)
        .expect("parse ignoring nops");
    assert_eq!(ignored.actions.len(), 2);
    assert_eq!(ignored.actions[0].get_address(), 0);

    let kept = ASMParser::parse(0, false, "Nop\nPush 1\n", 8, false, "UTF-8", None)
        .expect("parse keeping nops");
    assert_eq!(kept.actions.len(), 3);
    assert!(
        kept.actions[0]
            .as_any()
            .downcast_ref::<ActionNop>()
            .is_some()
    );
    assert_eq!(kept.actions[1].get_address(), 1);
}

#[test]
fn parser_comment_compile_time_flags() {
    let source = "Push 1\nEquals2\nIf loc1 ;compileTimeJump\nloc1:Push 2\nEquals2\nIf loc2 ;compileTimeIgnore\nloc2:Pop\n";
    let list = ASMParser::parse(0, true, source, 8, false, "UTF-8", None).expect("parse");
    let first_if = list
        .actions
        .iter()
        .find_map(|a| a.as_any().downcast_ref::<ActionIf>())
        .expect("first if");
    assert!(!first_if.ignore_used);
    assert!(first_if.jump_used);
    let ifs: Vec<&ActionIf> = list
        .actions
        .iter()
        .filter_map(|a| a.as_any().downcast_ref::<ActionIf>())
        .collect();
    assert_eq!(ifs.len(), 2);
    assert!(!ifs[1].jump_used);
    assert!(ifs[1].ignore_used);
}

#[test]
fn parser_unknown_instruction_and_unknown_code() {
    let err = ASMParser::parse(0, true, "Frobnicate\n", 8, false, "UTF-8", None)
        .expect_err("unknown instruction");
    assert_eq!(err.text, "Unknown instruction name :Frobnicate");
    assert_eq!(err.line, 1);

    let unknown = ASMParser::parse(
        0,
        true,
        "Unknown_FF 1, 2, 255\nPush 1\n",
        8,
        false,
        "UTF-8",
        None,
    )
    .expect("parse Unknown_FF");
    assert_eq!(unknown.actions[0].action_code(), 0xFF);
    let unknown_action = unknown.actions[0]
        .as_any()
        .downcast_ref::<ActionUnknown>()
        .expect("unknown action");
    assert_eq!(
        unknown_action.unknown_data.get_range_data(),
        vec![1, 2, 255]
    );

    let short_err = ASMParser::parse(0, true, "Unknown_05 1\n", 8, false, "UTF-8", None)
        .expect_err("short unknown with data");
    assert_eq!(short_err.text, "Short actions cannot have data");

    // non-hex Unknown_ suffix is a checked
    // parse error, not a NumberFormatException panic.
    let bad_hex_err = ASMParser::parse(0, true, "Unknown_GG 1\n", 8, false, "UTF-8", None)
        .expect_err("non-hex unknown suffix");
    assert_eq!(bad_hex_err.text, "Unknown instruction name :Unknown_GG");
}

#[test]
fn parser_jump_label_not_found_and_offset_range() {
    let err = ASMParser::parse(0, true, "Jump nowhere\n", 8, true, "UTF-8", None)
        .expect_err("target not found");
    assert_eq!(
        err.text,
        "TARGET NOT FOUND - identifier:nowhere addr: ofs0000"
    );
    assert_eq!(err.line, 1);

    let tolerated = ASMParser::parse(0, true, "Jump nowhere\n", 8, false, "UTF-8", None)
        .expect("not-found tolerated");
    let jump = tolerated.actions[0]
        .as_any()
        .downcast_ref::<ActionJump>()
        .expect("jump");
    assert_eq!(jump.get_jump_offset(), 0);

    // Offset beyond i16 when throwing.
    let mut source = String::from("Jump far\n");
    for _ in 0..5000 {
        source.push_str("Push 1\n");
    }
    source.push_str("far:Pop\n");
    let err =
        ASMParser::parse(0, true, &source, 8, true, "UTF-8", None).expect_err("offset too large");
    assert!(
        err.text
            .starts_with("ActionJump offset is too large. offset: ")
    );
    assert!(err.text.contains("target label: far"));
    assert_eq!(err.line, 1);
}

#[test]
fn parser_field_errors() {
    let err = ASMParser::parse(0, true, "Push \"a\",\n", 8, false, "UTF-8", None)
        .expect_err("value expected after comma");
    assert_eq!(err.text, "Value expected");

    let err = ASMParser::parse(0, true, "Push\n", 8, false, "UTF-8", None)
        .expect_err("arguments expected");
    assert_eq!(err.text, "Arguments expected");

    let err = ASMParser::parse(0, true, "GetURL 1, \"x\"\n", 8, false, "UTF-8", None)
        .expect_err("string expected");
    assert_eq!(err.text, "String expected");

    let err = ASMParser::parse(0, true, "}\n", 8, false, "UTF-8", None)
        .expect_err("block end without start");
    assert_eq!(err.text, "Block end without start");
}

#[test]
fn parser_get_url2_both_layouts() {
    let modern = ASMParser::parse(0, true, "GetURL2 2, true, false\n", 8, false, "UTF-8", None)
        .expect("modern layout");
    let legacy = ASMParser::parse(0, true, "GetURL2 true, false, 1\n", 8, false, "UTF-8", None)
        .expect("legacy layout");
    let read = |list: &ActionList| {
        list.actions[0]
            .as_any()
            .downcast_ref::<ActionGetURL2>()
            .expect("geturl2")
            .clone()
    };
    let modern_action = read(&modern);
    assert_eq!(modern_action.send_vars_method, 2);
    assert!(modern_action.load_variables_flag);
    assert!(!modern_action.load_target_flag);
    let legacy_action = read(&legacy);
    assert_eq!(legacy_action.send_vars_method, 1);
    assert!(legacy_action.load_variables_flag);
    assert!(!legacy_action.load_target_flag);
}

struct NopProfile;
impl SwfProfile for NopProfile {
    fn parse_action(
        &self,
        instruction_name: &str,
        _lexer: &mut FlasmLexer,
        _constant_pool: &[String],
        _version: i32,
        _charset: &str,
    ) -> Result<Option<Box<dyn Action>>, ActionParseException> {
        if instruction_name.eq_ignore_ascii_case("MyCustom") {
            Ok(Some(Box::new(ActionNop::new())))
        } else {
            Ok(None)
        }
    }
}

#[test]
fn parser_empty_source_adds_end_and_profile_hook() {
    let list = ASMParser::parse(0, true, "", 8, false, "UTF-8", None).expect("empty");
    assert_eq!(list.actions.len(), 1);
    assert!(
        list.actions[0]
            .as_any()
            .downcast_ref::<ActionEnd>()
            .is_some()
    );
    let list = ASMParser::parse(0, false, "MyCustom\n", 8, false, "UTF-8", Some(&NopProfile))
        .expect("profile action");
    assert_eq!(list.actions.len(), 2);
    assert!(
        list.actions[0]
            .as_any()
            .downcast_ref::<ActionNop>()
            .is_some()
    );
}
