// SPDX-License-Identifier: LGPL-3.0-or-later
//! P-code (FlasmAsm) lexer/parser tests: ports of the
//! lexer/parser-level cases exercised by FFDec's
//! `ActionScript2AssemblerTest` (no lexer-only TestNG
//! test exists upstream; the assembler test drives
//! `ASMParser.parse` end to end).

use ffdec_lib::flash::action::parser::pcode::ASMParser;
use ffdec_lib::flash::action::parser::pcode::action_parse_exception::ActionParseException;
use ffdec_lib::flash::action::parser::pcode::asm_parsed_symbol::{ASMParsedSymbol, AsmSymbolValue};
use ffdec_lib::flash::action::parser::pcode::asm_parser::SwfProfile;
use ffdec_lib::flash::action::parser::pcode::flasm_lexer::FlasmLexer;
use ffdec_lib::flash::action::special::{ActionEnd, ActionNop, ActionUnknown};
use ffdec_lib::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use ffdec_lib::flash::action::swf4::push::{ActionPush, ConstantIndex, PushValue, RegisterNumber};
use ffdec_lib::flash::action::swf4::url::ActionGetURL2;
use ffdec_lib::flash::action::swf5::field::{ActionConstantPool, ActionDefineFunction, ActionWith};
use ffdec_lib::flash::action::swf7::field::ActionDefineFunction2;
use ffdec_lib::flash::action::swf7::try_action::ActionTry;
use ffdec_lib::graph::graph_source_item_container::GraphSourceItemContainer;

#[allow(
    clippy::expect_used,
    reason = "test lexer driver: lex errors fail the test"
)]
fn lex_all(input: &str) -> Vec<ASMParsedSymbol> {
    let mut lexer = FlasmLexer::with_input(input);
    let mut out = Vec::new();
    loop {
        let symb = lexer.lex().expect("lex token");
        let is_eof = symb.typ == ASMParsedSymbol::TYPE_EOF;
        out.push(symb);
        if is_eof {
            return out;
        }
    }
}

fn types(tokens: &[ASMParsedSymbol]) -> Vec<i32> {
    tokens.iter().map(|t| t.typ).collect()
}

#[test]
fn lexer_instruction_params_and_eol() {
    let tokens = lex_all("Push \"ok\", 1\n");
    assert_eq!(
        types(&tokens),
        vec![
            ASMParsedSymbol::TYPE_INSTRUCTION_NAME,
            ASMParsedSymbol::TYPE_STRING,
            ASMParsedSymbol::TYPE_COMMA,
            ASMParsedSymbol::TYPE_INTEGER,
            ASMParsedSymbol::TYPE_EOL,
            ASMParsedSymbol::TYPE_EOF,
        ]
    );
    assert_eq!(tokens[0].as_str(), Some("Push"));
    assert_eq!(tokens[0].pos, 0);
    // String pos is the opening-quote offset (stringStartPos).
    assert_eq!(tokens[1].as_str(), Some("ok"));
    assert_eq!(tokens[1].pos, 5);
    assert_eq!(tokens[3].as_integer(), Some(1));
    assert_eq!(tokens[4].pos, 12);
}

#[test]
fn lexer_label_and_block_tokens() {
    let tokens = lex_all("loc001f:DefineFunction \"f\", 0 {\nPush 1\n}\n");
    assert_eq!(tokens[0].typ, ASMParsedSymbol::TYPE_LABEL);
    assert_eq!(tokens[0].as_str(), Some("loc001f"));
    assert_eq!(tokens[1].as_str(), Some("DefineFunction"));
    // Block start returns to YYINITIAL, so the newline after
    // `{` is fallback-skipped and `Push` is a fresh
    // instruction; `}` in YYINITIAL is a block end.
    assert!(types(&tokens).contains(&ASMParsedSymbol::TYPE_BLOCK_START));
    assert!(types(&tokens).contains(&ASMParsedSymbol::TYPE_BLOCK_END));
    assert!(types(&tokens).contains(&ASMParsedSymbol::TYPE_EOL));
    let push_idx = tokens
        .iter()
        .position(|t| t.as_str() == Some("Push"))
        .expect("Push instruction");
    assert_eq!(tokens[push_idx - 1].typ, ASMParsedSymbol::TYPE_BLOCK_START);
}

#[test]
fn lexer_number_literals() {
    let tokens = lex_all("Push 0x1F, 0Xff, -5, 1.5, 1e3, 5, 5f, 5., .5, -0.25f, 0x10f\n");
    let params: Vec<&ASMParsedSymbol> = tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.typ,
                ASMParsedSymbol::TYPE_INSTRUCTION_NAME
                    | ASMParsedSymbol::TYPE_COMMA
                    | ASMParsedSymbol::TYPE_EOL
                    | ASMParsedSymbol::TYPE_EOF
            )
        })
        .collect();
    let values: Vec<AsmSymbolValue> = params.iter().map(|t| t.value.clone()).collect();
    assert_eq!(
        values,
        vec![
            AsmSymbolValue::Integer(31),
            AsmSymbolValue::Integer(255),
            AsmSymbolValue::Integer(-5),
            AsmSymbolValue::Double(1.5),
            AsmSymbolValue::Double(1000.0),
            // Plain digits: int rule wins the tie over FLit3.
            AsmSymbolValue::Integer(5),
            AsmSymbolValue::Float(5.0),
            AsmSymbolValue::Double(5.0),
            AsmSymbolValue::Double(0.5),
            AsmSymbolValue::Float(-0.25),
            // `f` is a hex digit here, so hex wins longest.
            AsmSymbolValue::Integer(0x10f),
        ]
    );
}

#[test]
fn lexer_float_specials() {
    let tokens = lex_all("Push NaN, Infinity, -Infinity, NaNf\n");
    let params: Vec<&ASMParsedSymbol> = tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.typ,
                ASMParsedSymbol::TYPE_INSTRUCTION_NAME
                    | ASMParsedSymbol::TYPE_COMMA
                    | ASMParsedSymbol::TYPE_EOL
                    | ASMParsedSymbol::TYPE_EOF
            )
        })
        .collect();
    assert_eq!(params.len(), 4);
    assert!(matches!(params[0].value, AsmSymbolValue::Double(v) if v.is_nan()));
    assert_eq!(params[1].value, AsmSymbolValue::Double(f64::INFINITY));
    assert_eq!(params[2].value, AsmSymbolValue::Double(f64::NEG_INFINITY));
    assert!(matches!(params[3].value, AsmSymbolValue::Float(v) if v.is_nan()));
    assert_eq!(params[3].typ, ASMParsedSymbol::TYPE_FLOAT);
}

#[test]
fn lexer_hex_overflow_is_parse_error() {
    let mut lexer = FlasmLexer::with_input("Push 0xFFFFFFFFFFFFFFFFFF\n");
    let _ = lexer.lex().expect("instruction");
    let err = lexer.lex().expect_err("hex overflow");
    assert_eq!(err.text, "Hexadecimal integer is too large");
    assert_eq!(err.line, 1);
}

#[test]
fn lexer_keywords_register_constant_identifier() {
    let tokens = lex_all("Push true, false, null, undefined, register2, constant3, myIdent\n");
    let params: Vec<&ASMParsedSymbol> = tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.typ,
                ASMParsedSymbol::TYPE_INSTRUCTION_NAME
                    | ASMParsedSymbol::TYPE_COMMA
                    | ASMParsedSymbol::TYPE_EOL
                    | ASMParsedSymbol::TYPE_EOF
            )
        })
        .collect();
    assert_eq!(params.len(), 7);
    assert_eq!(params[0].value, AsmSymbolValue::Bool(true));
    assert_eq!(params[1].value, AsmSymbolValue::Bool(false));
    assert_eq!(params[2].value, AsmSymbolValue::Null);
    assert_eq!(params[2].typ, ASMParsedSymbol::TYPE_NULL);
    assert_eq!(params[3].value, AsmSymbolValue::Undefined);
    assert_eq!(
        params[4].value,
        AsmSymbolValue::Register(RegisterNumber::new(2))
    );
    assert_eq!(
        params[5].value,
        AsmSymbolValue::Constant(ConstantIndex::new(3))
    );
    assert_eq!(params[6].value, AsmSymbolValue::Str("myIdent".to_string()));
    assert_eq!(params[6].typ, ASMParsedSymbol::TYPE_IDENTIFIER);
}

#[test]
fn lexer_longest_match_beats_keywords() {
    // `truex`/`register2x`/`register01` are identifiers:
    // the identifier match is longer than the keyword /
    // register / constant matches (JFlex longest-match).
    let tokens = lex_all("Push truex, register2x, register01\n");
    let params: Vec<&ASMParsedSymbol> = tokens
        .iter()
        .filter(|t| t.typ == ASMParsedSymbol::TYPE_IDENTIFIER)
        .collect();
    assert_eq!(params.len(), 3);
    assert_eq!(params[0].as_str(), Some("truex"));
    assert_eq!(params[1].as_str(), Some("register2x"));
    assert_eq!(params[2].as_str(), Some("register01"));
}

#[test]
fn lexer_string_escapes_and_repeat() {
    let tokens = lex_all("Push \"a\\tb\\n\\x41\\u00e9\\{3}x\"\n");
    let string_token = tokens
        .iter()
        .find(|t| t.typ == ASMParsedSymbol::TYPE_STRING)
        .expect("string token");
    assert_eq!(string_token.as_str(), Some("a\tb\nA\u{00e9}xxx"));
}

#[test]
fn lexer_string_repeat_zero() {
    let tokens = lex_all("Push \"\\{0}ab\"\n");
    let string_token = tokens
        .iter()
        .find(|t| t.typ == ASMParsedSymbol::TYPE_STRING)
        .expect("string token");
    assert_eq!(string_token.as_str(), Some("b"));
}

#[test]
fn lexer_string_escapes_all_simple_forms() {
    let tokens = lex_all("Push \"\\b\\f\\r\\\"\\'\\\\\\§\"\n");
    let string_token = tokens
        .iter()
        .find(|t| t.typ == ASMParsedSymbol::TYPE_STRING)
        .expect("string token");
    assert_eq!(
        string_token.as_str(),
        Some("\u{0008}\u{000C}\r\"'\\\u{00A7}")
    );
}

#[test]
fn lexer_illegal_escape_error() {
    let mut lexer = FlasmLexer::with_input("Push \"a\\q\"\n");
    let _ = lexer.lex().expect("instruction");
    let err = lexer.lex().expect_err("illegal escape");
    assert_eq!(err.text, "Illegal escape sequence \"\\q\"");
    assert_eq!(err.line, 1);
}

#[test]
fn lexer_unterminated_string_error() {
    let mut lexer = FlasmLexer::with_input("Push \"abc\nTrace\n");
    let _ = lexer.lex().expect("instruction");
    let err = lexer.lex().expect_err("unterminated string");
    assert_eq!(err.text, "Unterminated string at end of line");
    assert_eq!(err.line, 1);
}

#[test]
fn lexer_comment_token() {
    let tokens = lex_all("Push 1 ;hello world\n");
    let comment = tokens
        .iter()
        .find(|t| t.typ == ASMParsedSymbol::TYPE_COMMENT)
        .expect("comment token");
    // Value excludes the leading ';' (.flex:178).
    assert_eq!(comment.as_str(), Some("hello world"));
}

#[test]
fn lexer_pushback_and_last() {
    let mut lexer = FlasmLexer::with_input("Push 1\n");
    let first = lexer.lex().expect("instruction");
    assert_eq!(first.as_str(), Some("Push"));
    assert!(lexer.last().is_some());
    lexer.pushback(first.clone());
    assert!(lexer.last().is_none());
    let again = lexer.lex().expect("pushed back");
    assert_eq!(again, first);
    assert!(lexer.last().is_some());
}

#[test]
fn lexer_lines_track_eol_tokens() {
    let mut lexer = FlasmLexer::with_input("Push 1\nPush 2\n");
    assert_eq!(lexer.yyline(), 1);
    let _ = lexer.lex().expect("Push");
    let _ = lexer.lex().expect("1");
    let eol = lexer.lex().expect("eol");
    assert_eq!(eol.typ, ASMParsedSymbol::TYPE_EOL);
    // yyline() reports the line at the token start.
    assert_eq!(lexer.yyline(), 1);
    let second = lexer.lex().expect("second Push");
    assert_eq!(second.as_str(), Some("Push"));
    assert_eq!(lexer.yyline(), 2);
}

#[test]
fn lexer_initial_fallback_skips_garbage() {
    // Digits have no YYINITIAL rule: the [^] fallback skips
    // them one char at a time until the instruction name.
    let tokens = lex_all("123Push 1\n");
    assert_eq!(tokens[0].as_str(), Some("Push"));
    assert_eq!(tokens[0].pos, 3);
}

#[test]
fn lexer_crlf_is_one_eol() {
    let tokens = lex_all("Push 1\r\nPush 2\r\n");
    let eols = tokens
        .iter()
        .filter(|t| t.typ == ASMParsedSymbol::TYPE_EOL)
        .count();
    assert_eq!(eols, 2);
}

#[test]
fn lexer_sample_pcode_snippet() {
    // Shape of FFDec's own pcode samples (labels glued to
    // instructions, constant operands, jumps).
    let tokens = lex_all("loc0005:Push constant0\nPush 1\nSetVariable\nJump loc0005\n");
    assert_eq!(
        types(&tokens),
        vec![
            ASMParsedSymbol::TYPE_LABEL,
            ASMParsedSymbol::TYPE_INSTRUCTION_NAME,
            ASMParsedSymbol::TYPE_CONSTANT,
            ASMParsedSymbol::TYPE_EOL,
            ASMParsedSymbol::TYPE_INSTRUCTION_NAME,
            ASMParsedSymbol::TYPE_INTEGER,
            ASMParsedSymbol::TYPE_EOL,
            ASMParsedSymbol::TYPE_INSTRUCTION_NAME,
            ASMParsedSymbol::TYPE_EOL,
            ASMParsedSymbol::TYPE_INSTRUCTION_NAME,
            ASMParsedSymbol::TYPE_IDENTIFIER,
            ASMParsedSymbol::TYPE_EOL,
            ASMParsedSymbol::TYPE_EOF,
        ]
    );
    assert_eq!(tokens[0].as_str(), Some("loc0005"));
    assert_eq!(
        tokens[2].value,
        AsmSymbolValue::Constant(ConstantIndex::new(0))
    );
    assert_eq!(tokens[10].as_str(), Some("loc0005"));
}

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
        false,
        false,
        false,
        false,
        false,
        false,
        false,
        true,
        false,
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
    let mut try_action = ActionTry::new(false, false, false, None, 0, 0, 0, 0, 8, "UTF-8");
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
    let mut try_action = ActionTry::new(false, false, false, None, 0, 0, 0, 0, 8, "UTF-8");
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
        false,
        true,
        true,
        Some("e".to_string()),
        0,
        10,
        20,
        30,
        8,
        "UTF-8",
    );
    assert_eq!(both.get_asm_source_between(0), "Catch {\r\n");
    assert_eq!(both.get_asm_source_between(1), "Finally {\r\n");
    assert_eq!(both.get_asm_source_between(2), "");
    both.set_container_size(2, 99).expect("finally index");
    assert_eq!(both.finally_size, 99);
}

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
    assert_eq!(push.values, vec![PushValue::Double(-0.25)]);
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
        vec![
            PushValue::Constant(ConstantIndex::new(0)),
            PushValue::Bool(false)
        ]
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
    assert!(!df2.preload_parent_flag);
    assert!(df2.preload_root_flag);
    assert!(df2.suppress_super_flag);
    assert!(!df2.preload_super_flag);
    assert!(df2.suppress_arguments_flag);
    assert!(!df2.preload_arguments_flag);
    assert!(df2.suppress_this_flag);
    assert!(!df2.preload_this_flag);
    assert!(!df2.preload_global_flag);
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
    let read = |list: &ffdec_lib::flash::action::action_list::ActionList| {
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
    ) -> Result<Option<Box<dyn ffdec_lib::flash::action::action::Action>>, ActionParseException>
    {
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

#[test]
fn symbol_java_to_string() {
    let symb = ASMParsedSymbol::new(
        0,
        ASMParsedSymbol::TYPE_INTEGER,
        AsmSymbolValue::Integer(42),
    );
    assert_eq!(symb.java_to_string(), "symbol[type=4, value=42]");
    let bare = ASMParsedSymbol::new_bare(3, ASMParsedSymbol::TYPE_EOL);
    assert_eq!(bare.java_to_string(), "symbol[type=16, value=null]");
}
