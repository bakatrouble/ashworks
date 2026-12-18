// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6d-2 tests: InsBehavior trait/dispatch,
//! arithmetic translate+execute, default verify.

use std::collections::HashSet;
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::{
    behavior_for, multiname_required_stack_size, resolve_multiname_lda,
};
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc, render};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn arithmetic_translate_dispatch() {
    let mut fx = Fixture::new();
    fx.stack.push(int_item(1));
    fx.stack.push(int_item(2));
    fx.translate(avm2_instructions::Add, Vec::new());
    assert_eq!(fx.pop_rendered(), "1 + 2");

    let mut fx = Fixture::new();
    fx.stack.push(int_item(10));
    fx.stack.push(int_item(3));
    fx.translate(avm2_instructions::Divide, Vec::new());
    assert_eq!(fx.pop_rendered(), "10 / 3");

    let mut fx = Fixture::new();
    fx.stack.push(int_item(5));
    fx.translate(avm2_instructions::Negate, Vec::new());
    assert_eq!(fx.pop_rendered(), "-5");

    let mut fx = Fixture::new();
    fx.stack.push(Box::new(
        ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item::new(
            None, None, 3, None, None,
        ),
    ));
    fx.translate(avm2_instructions::Increment, Vec::new());
    assert_eq!(fx.pop_rendered(), "_loc3_ + 1");

    let mut fx = Fixture::new();
    fx.stack
        .push(Box::new(IntegerValueAvm2Item::new(None, None, 1)));
    fx.translate(avm2_instructions::Not, Vec::new());
    assert_eq!(fx.pop_rendered(), "!1");

    // Every ported package registers its opcodes (the
    // last, other/unknown, in slice 6d-13); opcode 0 has
    // no instruction class upstream and stays
    // unregistered.
    assert!(behavior_for(0).is_none());
}

#[test]
fn arithmetic_execute() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Add, Vec::new());

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    lda.operand_stack.push(EcmaValue::Number(2.0));
    let behavior = behavior_for(avm2_instructions::Add).unwrap();
    assert!(behavior.execute(&mut lda, &constants, &ins).unwrap());
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(3.0)]);

    // String concatenation.
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    lda.operand_stack.push(EcmaValue::Str("x".to_string()));
    assert!(behavior.execute(&mut lda, &constants, &ins).unwrap());
    assert_eq!(lda.operand_stack, vec![EcmaValue::Str("1x".to_string())]);

    // Int arithmetic wraps through ToInt32.
    let add_i = behavior_for(avm2_instructions::AddI).unwrap();
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(2_147_483_647.0));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    assert!(add_i.execute(&mut lda, &constants, &ins).unwrap());
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(-2_147_483_648.0)]);

    // NegateI.
    let negate_i = behavior_for(avm2_instructions::NegateI).unwrap();
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(5.0));
    assert!(negate_i.execute(&mut lda, &constants, &ins).unwrap());
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(-5.0)]);

    // Stack counts.
    assert_eq!(behavior.stack_pop_count(&ins, None), 2);
    assert_eq!(behavior.stack_push_count(&ins, None), 1);
    assert_eq!(
        behavior_for(avm2_instructions::Not)
            .unwrap()
            .stack_pop_count(&ins, None),
        1
    );
}

#[test]
fn unknown_opcode_stack_counts_neutral() {
    // FLEX-246: Java `*Ins.getStackPopCount/PushCount` throw
    // UnsupportedOperationException for UNKNOWN_STACK opcodes
    // (e.g. `SweepIns.java:56,61`); the port returns neutral 0
    // so one undocumented opcode cannot abort its body.
    let neutral = [
        avm2_instructions::AbsJump,
        avm2_instructions::Alloc,
        avm2_instructions::CallInterface,
        avm2_instructions::CallSuperId,
        avm2_instructions::CodeGenOp,
        avm2_instructions::Decode,
        avm2_instructions::DelDescendants,
        avm2_instructions::DeletePropertyLate,
        avm2_instructions::DoubleToAtom,
        avm2_instructions::Invalid,
        avm2_instructions::Mark,
        avm2_instructions::Prologue,
        avm2_instructions::SendEnter,
        avm2_instructions::SetPropertyLate,
        avm2_instructions::Sweep,
        avm2_instructions::VerifyOp,
        avm2_instructions::VerifyPass,
        avm2_instructions::Wb,
    ];
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Sweep, Vec::new());
    for code in neutral {
        let behavior = behavior_for(code).expect("unknown opcode dispatched");
        assert_eq!(
            behavior.stack_pop_count(&ins, None),
            0,
            "opcode {code:#x} pop"
        );
        assert_eq!(
            behavior.stack_push_count(&ins, None),
            0,
            "opcode {code:#x} push"
        );
    }
    // The two undocumented opcodes with concrete Java counts
    // (`AddDIns.java`/`ConcatIns.java`: pop 2, push 1) keep them.
    for code in [avm2_instructions::AddD, avm2_instructions::Concat] {
        let behavior = behavior_for(code).expect("unknown opcode dispatched");
        assert_eq!(
            behavior.stack_pop_count(&ins, None),
            2,
            "opcode {code:#x} pop"
        );
        assert_eq!(
            behavior.stack_push_count(&ins, None),
            1,
            "opcode {code:#x} push"
        );
    }
}

#[test]
fn multiname_stack_extra_matches_kinds_without_clone() {
    // FLEX-248: `multiname_stack_extra` used to deep-clone
    // the whole constant pool per call; it now reads the
    // multiname kind directly. Counts must match Java
    // `getMultinameRequiredStackSize` (name/ns runtime
    // operands) for every kind and out-of-range index.
    use abc::constant_pool::{ConstantPool, Multiname};
    use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::executing_helpers::multiname_stack_extra;

    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![Vec::new()],
        namespaces: vec![(0, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::RTQName { name: 1 },
            Multiname::RTQNameA { name: 1 },
            Multiname::RTQNameL,
            Multiname::RTQNameLA,
            Multiname::Multiname { name: 1, ns_set: 1 },
            Multiname::MultinameA { name: 1, ns_set: 1 },
            Multiname::MultinameL { ns_set: 1 },
            Multiname::MultinameLA { ns_set: 1 },
            Multiname::TypeName {
                name: 1,
                params: Vec::new(),
            },
        ],
    };
    let abc = abc::structured::Abc {
        minor: 16,
        major: 46,
        pool,
        methods: Vec::new(),
        metadata: Vec::new(),
        instances: Vec::new(),
        classes: Vec::new(),
        scripts: Vec::new(),
        bodies: Vec::new(),
    };
    let expected = [0, 0, 1, 1, 2, 2, 0, 0, 1, 1, 0];
    for (index, want) in expected.iter().enumerate() {
        assert_eq!(
            multiname_stack_extra(Some(&abc), i32::try_from(index).unwrap_or(-1)),
            *want,
            "multiname index {index}"
        );
    }
    // Dummy slot 0 and out-of-range indexes need nothing.
    assert_eq!(multiname_stack_extra(Some(&abc), 0), 0);
    assert_eq!(multiname_stack_extra(Some(&abc), -1), 0);
    assert_eq!(multiname_stack_extra(Some(&abc), 99), 0);
    assert_eq!(multiname_stack_extra(None, 4), 0);
}

#[test]
fn default_verify_pool_ranges() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);

    // getproperty multiname index 1 is in range (8 multinames).
    let def = ffdec_lib::flash::abc::avm2::instructions::instruction_set_at(
        avm2_instructions::GetProperty,
    )
    .unwrap();
    let lda = LocalDataArea::new();
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::GetProperty, vec![1]);
    ffdec_lib::flash::abc::avm2::instructions::ins_behavior::default_verify(
        def, &lda, &constants, &ins,
    )
    .unwrap();

    let ins_bad = Avm2Instruction::new_with_code(0, avm2_instructions::GetProperty, vec![99]);
    let err = ffdec_lib::flash::abc::avm2::instructions::ins_behavior::default_verify(
        def, &lda, &constants, &ins_bad,
    )
    .unwrap_err();
    assert_eq!(err.code, 1032);
    assert_eq!(err.base.message, "VerifyError: Error #1032");

    // Debug verify includes the message.
    let mut lda_debug = LocalDataArea::new();
    lda_debug.runtime_info = Some(
        ffdec_lib::flash::abc::avm2::avm2_runtime_info::Avm2RuntimeInfo {
            runtime: ffdec_lib::flash::abc::avm2::avm2_runtime::Avm2Runtime::Unknown,
            version: 0,
            debug: true,
        },
    );
    let err = ffdec_lib::flash::abc::avm2::instructions::ins_behavior::default_verify(
        def, &lda_debug, &constants, &ins_bad,
    )
    .unwrap_err();
    assert_eq!(
        err.base.message,
        "VerifyError: Error #1032: Cpool index 99 is out of range 8."
    );

    // Multiname stack helpers: fixture multiname 4 is
    // Multiname("myProp", [ns1]) - needs neither.
    assert_eq!(multiname_required_stack_size(&constants, 4), 0);
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    resolve_multiname_lda(&mut lda, &constants, 4);
    assert_eq!(lda.operand_stack.len(), 1);

    // String operand item unused here; keep import honest.
    let _ = StringAvm2Item::new(None, None, "x".to_string());
    let _used: HashSet<i32> = HashSet::new();
}

#[test]
fn bitwise_comparison_stack_translate() {
    let mut fx = Fixture::new();
    fx.stack.push(int_item(5));
    fx.stack.push(int_item(3));
    fx.translate(avm2_instructions::BitAnd, Vec::new());
    assert_eq!(fx.pop_rendered(), "5 & 3");

    let mut fx = Fixture::new();
    fx.stack.push(int_item(2));
    fx.stack.push(int_item(1));
    fx.translate(avm2_instructions::GreaterThan, Vec::new());
    assert_eq!(fx.pop_rendered(), "2 > 1");

    // Push family renders.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::PushString, vec![1]);
    assert_eq!(fx.pop_rendered(), "\"myProp\"");
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::PushByte, vec![-1]);
    assert_eq!(fx.pop_rendered(), "-1");
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::PushTrue, Vec::new());
    assert_eq!(fx.pop_rendered(), "true");
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::PushNull, Vec::new());
    assert_eq!(fx.pop_rendered(), "null");
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::PushNan, Vec::new());
    assert_eq!(fx.pop_rendered(), "NaN");
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::PushNamespace, vec![0]);
    assert_eq!(fx.pop_rendered(), "*");

    // Dup of a simple value duplicates.
    let mut fx = Fixture::new();
    fx.stack.push(int_item(5));
    fx.translate(avm2_instructions::Dup, Vec::new());
    assert_eq!(fx.pop_rendered(), "5");
    assert_eq!(fx.pop_rendered(), "5");

    // Pop moves the item to output.
    let mut fx = Fixture::new();
    fx.stack.push(int_item(7));
    fx.stack.set_connected_output(0, Vec::new(), None);
    fx.translate(avm2_instructions::Pop, Vec::new());
    let connected = fx.stack.take_connected_output().unwrap_or_default();
    assert_eq!(connected.len(), 1);
    assert_eq!(render(connected[0].as_ref(), &fx.local_data), "7");

    // Swap of simple values exchanges them.
    let mut fx = Fixture::new();
    fx.stack.push(int_item(1));
    fx.stack.push(int_item(2));
    fx.translate(avm2_instructions::Swap, Vec::new());
    assert_eq!(fx.pop_rendered(), "1");
    assert_eq!(fx.pop_rendered(), "2");
}

#[test]
fn bitwise_comparison_stack_execute() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    // Executes.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::BitAnd, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(5.0));
    lda.operand_stack.push(EcmaValue::Number(3.0));
    assert!(
        behavior_for(avm2_instructions::BitAnd)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(1.0)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(-1.0));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    assert!(
        behavior_for(avm2_instructions::URShift)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(2_147_483_647.0)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    lda.operand_stack.push(EcmaValue::Str("1".to_string()));
    assert!(
        behavior_for(avm2_instructions::Equals)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Bool(true)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    lda.operand_stack.push(EcmaValue::Str("1".to_string()));
    assert!(
        behavior_for(avm2_instructions::StrictEquals)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Bool(false)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(f64::NAN));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    assert!(
        behavior_for(avm2_instructions::GreaterEquals)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Bool(false)]);

    // PushInt execute uses getParam.
    let push_int = Avm2Instruction::new_with_code(0, avm2_instructions::PushInt, vec![0]);
    let mut lda = LocalDataArea::new();
    assert!(
        behavior_for(avm2_instructions::PushInt)
            .unwrap()
            .execute(&mut lda, &constants, &push_int)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(0.0)]);

    assert!(ffdec_lib::flash::abc::avm2::instructions::stack::push_integer_type_ins::is_push_integer_type(avm2_instructions::PushInt));
    assert!(!ffdec_lib::flash::abc::avm2::instructions::stack::push_integer_type_ins::is_push_integer_type(avm2_instructions::PushString));
}
