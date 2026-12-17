// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6d-2 tests: InsBehavior trait/dispatch,
//! arithmetic translate+execute, default verify.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::{
    InsTranslateCtx, behavior_for, multiname_required_stack_size, resolve_multiname_lda,
};
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::graph::translate_stack::TranslateStack;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

struct Fixture {
    local_data: LocalData,
    stack: TranslateStack,
    local_regs: HashMap<i32, Box<dyn GraphTargetItem>>,
    local_reg_types: HashMap<i32, Box<dyn GraphTargetItem>>,
    scope_stack: ScopeStack,
    local_scope_stack: ScopeStack,
    output: Vec<Box<dyn GraphTargetItem>>,
    max_temp_index: i32,
    local_reg_assignment_ips: HashMap<i32, i32>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            local_data: make_local_data(&Rc::new(make_abc())),
            stack: TranslateStack::new(Some("test".to_string())),
            local_regs: HashMap::new(),
            local_reg_types: HashMap::new(),
            scope_stack: ScopeStack::default(),
            local_scope_stack: ScopeStack::default(),
            output: Vec::new(),
            max_temp_index: 0,
            local_reg_assignment_ips: HashMap::new(),
        }
    }

    fn translate(&mut self, code: i32, operands: Vec<i32>) {
        let Some(behavior) = behavior_for(code) else {
            panic!("behavior registered for arithmetic opcode");
        };
        let ins = Rc::new(Avm2Instruction::new_with_code(0, code, operands));
        let mut ctx = InsTranslateCtx {
            local_data: &mut self.local_data,
            stack: &mut self.stack,
            ins,
            output: &mut self.output,
            path: "test",
            line_start_instruction: None,
            local_regs: &mut self.local_regs,
            local_reg_types: &mut self.local_reg_types,
            scope_stack: &mut self.scope_stack,
            local_scope_stack: &mut self.local_scope_stack,
            method_body: None,
            is_static: false,
            ip: 0,
            max_temp_index: &mut self.max_temp_index,
            set_local_pos_to_get_local_pos: Rc::new(RefCell::new(HashMap::new())),
            bottom_set_locals: Rc::new(RefCell::new(Vec::new())),
            this_has_default_to_primitive: false,
            local_reg_assignment_ips: &mut self.local_reg_assignment_ips,
        };
        behavior.translate(&mut ctx);
    }

    fn pop_rendered(&mut self) -> String {
        let Some(item) = self.stack.pop() else {
            panic!("stack item present");
        };
        render(item.as_ref(), &self.local_data)
    }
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
    assert_eq!(fx.pop_rendered(), "reg3 + 1");

    let mut fx = Fixture::new();
    fx.stack
        .push(Box::new(IntegerValueAvm2Item::new(None, None, 1)));
    fx.translate(avm2_instructions::Not, Vec::new());
    assert_eq!(fx.pop_rendered(), "!1");

    // Unregistered opcode has no behavior yet.
    assert!(behavior_for(avm2_instructions::Jump).is_none());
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
