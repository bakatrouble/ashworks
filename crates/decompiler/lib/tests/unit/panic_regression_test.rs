// SPDX-License-Identifier: LGPL-3.0-or-later
//! Synthetic regression tests for malformed-input panic
//! hardening in the decompiler crates: crafted byte
//! streams that previously panicked (indexing, slicing,
//! capacity allocation, arithmetic) must surface typed
//! errors or clamped results instead. No corpus files.

use std::sync::Arc;

use ffdec_swf::amf::amf3::amf3_input_stream::{Amf3InputStream, Amf3ReadError};
use ffdec_swf::amf::amf3::marker;
use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
use ffdec_swf::swf_input_stream::SwfInputStream;
use ffdec_swf::types::gfx::font_type::FontType;
use ffdec_swf::types::gfx::gfx_input_stream::GFxInputStream;

#[test]
fn amf3_string_reference_out_of_range_is_error() {
    // STRING marker, inline-bit clear, string index 5
    // with an empty string table.
    let mut input = Amf3InputStream::new(&[marker::STRING, 5 << 1]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn amf3_object_reference_out_of_range_is_error() {
    // XML_DOC marker, inline-bit clear, object index 3
    // with an empty object table.
    let mut input = Amf3InputStream::new(&[marker::XML_DOC, 3 << 1]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn amf3_traits_reference_out_of_range_is_error() {
    // OBJECT marker, inline object with traits-reference
    // index 2 and an empty traits table.
    let mut input = Amf3InputStream::new(&[marker::OBJECT, 0b0000_1001]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn amf3_vector_huge_count_short_payload_is_error() {
    // VECTOR_INT with inline count 0x0fff_ffff (U29 all
    // ones) and a fixed flag, then EOF: the element loop
    // must error on the first missing element without
    // trying to allocate for the declared count.
    let mut input = Amf3InputStream::new(&[marker::VECTOR_INT, 0xff, 0xff, 0xff, 0xff, 1]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn gfx_font_huge_glyph_count_short_payload_is_error() {
    // Empty font name, zeroed flags/sizes, declared
    // glyph count u32::MAX, zero glyph bytes, then EOF.
    let mut data = vec![0u8];
    data.extend_from_slice(&[0u8; 10]);
    data.extend_from_slice(&u32::MAX.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    let mut stream = GFxInputStream::from_array(Arc::from(data));
    assert!(FontType::from_data(&mut stream).is_err());
}

#[test]
fn swf_stream_available_after_skip_past_end_is_zero() {
    let mut stream = SwfInputStream::new(&[1, 2, 3]);
    assert!(stream.skip_bytes_ex(10).is_err());
    assert_eq!(stream.available(), 0);
}

#[test]
fn byte_array_range_windows_clamp_to_backing_array() {
    let array: Arc<[u8]> = Arc::from(vec![1, 2, 3]);
    let range = ByteArrayRange::range(array.clone(), 10, 5);
    assert!(range.get_range_data().is_empty());
    let whole = ByteArrayRange::new(array);
    let sub = whole.get_sub_range(2, 100);
    assert_eq!(sub.get_range_data(), vec![3]);
    let beyond = whole.get_sub_range(100, 4);
    assert!(beyond.get_range_data().is_empty());
}

#[test]
fn eval_mod_fractional_divisor_declines_fold() {
    use ffdec_graph::eval_value::EcmaValue;
    use ffdec_graph::ir::eval::eval_const;
    use ffdec_graph::ir::eval_ctx::EvalCtx;
    use ffdec_graph::ir::{BinOp, Expr, ExprKind, ExprRef, Lit};

    fn number(value: f64) -> ExprRef {
        Expr::new(ExprKind::Lit(Lit::Number(value)))
    }
    fn modulo(left: ExprRef, right: ExprRef) -> ExprRef {
        Expr::new(ExprKind::Binary {
            op: BinOp::Mod,
            left,
            right,
            coerce_left: None,
            coerce_right: None,
        })
    }

    let mut ctx = EvalCtx::new();
    // sat_i64(0.5) == 0 made wrapping_rem panic pre-fix.
    let fractional = modulo(number(5.0), number(0.5));
    assert!(eval_const(&fractional, &mut ctx).is_none());
    let integral = modulo(number(5.0), number(2.0));
    assert!(matches!(
        eval_const(&integral, &mut ctx),
        Some(EcmaValue::Number(v)) if v == 1.0
    ));
}

#[test]
fn offset_edit_out_of_range_positions_are_noops() {
    use ffdec_avm2::abc::avm2::avm2_code::Avm2Code;
    use ffdec_avm2::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use ffdec_avm2::abc::avm2::instructions::avm2_instructions;

    let mut code = Avm2Code::new();
    code.code = vec![Avm2Instruction::new_with_code(
        0,
        avm2_instructions::Nop,
        Vec::new(),
    )];
    code.mark_offsets();
    code.remove_instruction(99, None);
    code.remove_instruction(-1, None);
    code.update_instruction_byte_count(99, 3, None);
    code.replace_instruction(
        99,
        Avm2Instruction::new_with_code(0, avm2_instructions::Nop, Vec::new()),
        None,
    );
    assert_eq!(code.code.len(), 1);
}

#[test]
fn offset_exception_values_saturate_instead_of_overflowing() {
    use ffdec_avm2::abc::avm2::avm2_code::Avm2Code;
    use ffdec_avm2::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use ffdec_avm2::abc::avm2::instructions::avm2_instructions;

    let mut code = Avm2Code::new();
    code.code = vec![
        Avm2Instruction::new_with_code(0, avm2_instructions::Jump, vec![1]),
        Avm2Instruction::new_with_code(0, avm2_instructions::Nop, Vec::new()),
    ];
    code.mark_offsets();
    let mut body = ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: vec![ash_abc_core::structured::Exception {
            from_offset: u32::MAX,
            to_offset: u32::MAX,
            target_offset: u32::MAX,
            type_name: 0,
            variable_name: 0,
        }],
        traits: Vec::new(),
    };
    // i32::MAX + 5 overflowed in debug builds pre-fix.
    code.update_instruction_byte_count_by_addr(0, 5, Some(&mut body));
    assert_eq!(
        body.exceptions[0].from_offset,
        u32::try_from(i32::MAX).unwrap_or(0)
    );
}

fn run_as2_action(
    action: &dyn ffdec_avm1::action::action::Action,
    stack: &mut ffdec_graph::translate_stack::TranslateStack,
    output: &mut Vec<ffdec_graph::item_arena::ItemId>,
) {
    use std::collections::{HashMap, HashSet};

    use ffdec_avm1::action::action_local_data::ActionLocalData;
    use ffdec_graph::ir::node::Node;

    let mut data = ActionLocalData::new(
        None,
        false,
        HashMap::new(),
        HashSet::new(),
        Vec::new(),
        Vec::new(),
    );
    let taken = std::mem::take(output)
        .into_iter()
        .map(Node::from_id)
        .collect();
    stack.set_connected_output(0, taken, None);
    action.action_translate(&mut data, stack, output, 0, "");
    let mut all = stack.take_connected_output().unwrap_or_default();
    all.extend(std::mem::take(output).into_iter().map(Node::from_id));
    all.append(&mut stack.output_queue);
    *output = all.into_iter().map(Node::into_id).collect();
}

fn push_direct(
    stack: &mut ffdec_graph::translate_stack::TranslateStack,
    value: ffdec_avm1::action::swf4::push::PushValue,
) {
    use ffdec_avm1::action::model::direct_value_action_item::DirectValueActionItem;
    use ffdec_graph::item_arena::alloc_current;

    stack.push(alloc_current(Box::new(DirectValueActionItem::new_value(
        value,
    ))));
}

#[test]
fn as2_init_array_huge_count_missing_operands_is_typed_panic() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use ffdec_avm1::action::swf4::push::PushValue;
    use ffdec_avm1::action::swf5::ActionInitArray;
    use ffdec_graph::item_arena::ItemId;
    use ffdec_graph::translate_stack::TranslateStack;

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ItemId> = Vec::new();
    push_direct(&mut stack, PushValue::Double(1.0e18));
    let result = catch_unwind(AssertUnwindSafe(|| {
        run_as2_action(&ActionInitArray::new(), &mut stack, &mut output);
    }));
    let payload = result.expect_err("huge missing-operand InitArray must fail typed");
    let message = payload
        .downcast_ref::<Box<dyn std::error::Error + Send + Sync>>()
        .map_or_else(String::new, |e| e.to_string());
    assert!(
        message.contains("Missing stack operands for ActionInitArray with"),
        "unexpected panic payload: {message}"
    );
}

#[test]
fn as2_call_function_huge_count_truncates_fallback_args() {
    use ffdec_avm1::action::swf4::push::PushValue;
    use ffdec_avm1::action::swf5::ActionCallFunction;
    use ffdec_graph::item_arena::ItemId;
    use ffdec_graph::translate_stack::TranslateStack;

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ItemId> = Vec::new();
    push_direct(&mut stack, PushValue::Double(1.0e12));
    push_direct(&mut stack, PushValue::Str("f".to_string()));
    // Completing at all is the regression (pre-fix looped
    // on missing operands up to the declared count).
    run_as2_action(&ActionCallFunction::new(), &mut stack, &mut output);
    assert!(stack.peek_ref_rc().is_some());
}

fn translate_as2_bytes(bytes: &[u8], version: i32) -> Vec<ffdec_graph::ir::Stmt> {
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;

    use ffdec_avm1::action::action_graph::translate::{
        TranslateViaGraphParams, translate_via_graph,
    };
    use ffdec_avm1::action::reader::read_action_list_from_bytes;

    let list = read_action_list_from_bytes(bytes, version);
    let params = TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action: false,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(list.actions)),
        version,
        static_operation: 0,
        path: "test".to_string(),
        charset: "UTF-8".to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    };
    match translate_via_graph(&params) {
        Ok((ret, _captured)) => ret,
        Err(failure) => {
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            translate_via_graph(&retry)
                .ok()
                .map_or_else(Vec::new, |(ret, _captured)| ret)
        }
    }
}

#[test]
fn as2_telltarget_without_closing_settarget2_restructures() {
    // Push "/mc"; SetTarget2; Push "x"; Trace; End.
    // No closing empty SetTarget2: the fallback scan
    // spliced start..=len, panicking on the inclusive
    // range end at the list end.
    let bytes: [u8; 18] = [
        0x96, 0x05, 0x00, 0x00, b'/', b'm', b'c', 0x00, 0x20, 0x96, 0x03, 0x00, 0x00, b'x', 0x00,
        0x26, 0x00, 0x00,
    ];
    let ret = translate_as2_bytes(&bytes, 4);
    assert!(
        ret.iter()
            .any(|item| matches!(item, ffdec_graph::ir::Stmt::As2TellTarget { .. })),
        "expected restructured telltarget, got {ret:?}"
    );
}

#[test]
fn as2_define_function_oversized_code_size_does_not_panic() {
    // DefineFunction "f" with declared codeSize far past
    // the available bytes, then a trace at top level.
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&[0x9B, 0x06, 0x00]);
    bytes.extend_from_slice(b"f\0");
    bytes.extend_from_slice(&[0x00, 0x00]);
    bytes.extend_from_slice(&[0x60, 0xEA]);
    bytes.extend_from_slice(&[0x96, 0x04, 0x00, 0x00, b'i', b'n', 0x00]);
    bytes.push(0x3E);
    bytes.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, b'o', 0x00]);
    bytes.push(0x26);
    bytes.push(0x00);
    // Completion is the regression assertion (pre-fix
    // asserted on the invalid container range).
    let _ret = translate_as2_bytes(&bytes, 5);
}

#[test]
fn avm2_execute_huge_arg_count_on_empty_stack_completes() {
    use std::rc::Rc;

    use ffdec_avm2::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use ffdec_avm2::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use ffdec_avm2::abc::avm2::instructions::avm2_instructions;
    use ffdec_avm2::abc::avm2::instructions::ins_behavior::behavior_for;
    use ffdec_avm2::abc::avm2::local_data_area::LocalDataArea;

    use crate::avm2_property_fixture::make_abc;

    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins =
        Avm2Instruction::new_with_code(0, avm2_instructions::CallSuper, vec![0, 1_000_000_000]);
    let mut lda = LocalDataArea::new();
    assert!(
        behavior_for(avm2_instructions::CallSuper)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.operand_stack.len(), 1);

    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::ApplyType, vec![1_000_000_000]);
    let mut lda = LocalDataArea::new();
    assert!(
        !behavior_for(avm2_instructions::ApplyType)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
}
