// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Avm2GraphSource`,
//! `Avm2LocalData` copy, `GraphHooks` dispatch.

use ffdec_lib::flash::abc::avm2::graph::avm2_graph_source::Avm2GraphSourceInputs;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph_source::Avm2GraphSource;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
use ffdec_lib::graph::graph::GraphContext;
use ffdec_lib::graph::graph::hooks_trait::GraphHooks;
use ffdec_lib::graph::graph::hooks_trait_check::GraphHooksCheck;
use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef};
use ffdec_lib::graph::graph_source::GraphSource as _;
use ffdec_lib::graph::graph_source::TranslatePartArgs;
use ffdec_lib::graph::translate_stack::TranslateStack;

use crate::avm2_property_fixture::make_abc;
use ffdec_lib::flash::base_local_data::BaseLocalData;
use ffdec_lib::graph::fast_hasher::fast_hash_map;
use ffdec_lib::graph::fast_hasher::fast_hash_set;
use ffdec_lib::graph::graph::hooks::part_is_switch;
use ffdec_lib::graph::graph::new_graph_context;
use ffdec_lib::graph::graph::new_graph_context_with_hooks;
use ffdec_lib::graph::graph_source::GraphSourceError;
use ffdec_lib::graph::item_arena::ItemId;

fn ins(code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(0, code, operands)
}

fn source_with_code() -> (Avm2GraphSource, Rc<Avm2LocalData>) {
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![5]));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let source = Avm2GraphSource::new(
        Vec::new(),
        Rc::new(RefCell::new(fast_hash_map())),
        &Avm2GraphSourceInputs {
            code: Rc::new(RefCell::new(code)),
            is_static: false,
            script_index: 0,
            class_index: -1,
            local_regs: Rc::new(RefCell::new(fast_hash_map())),
            abc: Rc::new(make_abc()),
            body: None,
            local_reg_names: HashMap::new(),
        },
    );
    (source, Rc::new(Avm2LocalData::new()))
}

#[test]
fn graph_source_basics_and_translate_part() {
    let (source, local_data) = source_with_code();
    assert_eq!(source.size(), 2);
    assert!(!source.is_empty());
    assert_eq!(source.pos2adr(1), 2);
    assert_eq!(source.adr2pos(2), 1);
    // Upstream nearest=true regardless of the flag.
    assert_eq!(source.adr2pos_nearest(2, false), 1);
    assert_eq!(source.ins_to_string(0), "pushbyte 5");
    assert_eq!(source.ins_to_string(99), "");
    // typed access instead of the Java
    // IndexOutOfBoundsException panic from `get`.
    assert!(source.try_get(0).is_ok());
    assert_eq!(
        source.try_get(99).expect_err("out of range"),
        GraphSourceError::PositionOutOfRange { pos: 99 }
    );
    assert!(source.try_pos2adr(1).is_ok());
    assert!(source.try_pos2adr(-1).is_err());

    // translate_part through Avm2LocalData produces the
    // returnvoid item for the tail range.
    let mut output: Vec<ItemId> = Vec::new();
    let graph = new_graph_context(None, None, Vec::new(), 0);
    let part = GraphPart::new(1, 1);
    let cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(Avm2LocalData::new()));
    let mut stack = TranslateStack::new(Some("test".to_string()));
    source
        .translate_part(TranslatePartArgs {
            output: &mut output,
            graph: &graph,
            part: &part,
            local_data: &cell,
            stack: &mut stack,
            start: 1,
            end: 1,
            static_operation: 0,
            path: Some("test"),
        })
        .expect("translate ok");
    let _ = local_data;
}

struct SwitchHooks;

impl GraphHooksCheck for SwitchHooks {}

impl GraphHooks for SwitchHooks {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn part_is_switch(&self, _graph: &GraphContext, _part: &GraphPartRef) -> bool {
        true
    }
}

#[test]
fn hooks_dispatch_falls_back_to_base() {
    let plain = new_graph_context(None, None, Vec::new(), 0);
    let part = GraphPart::new(1, 1);
    assert!(!part_is_switch(&plain, &part));

    let hooked = new_graph_context_with_hooks(None, None, Vec::new(), 0, Rc::new(SwitchHooks));
    assert!(part_is_switch(&hooked, &part), "hook override wins");
}

#[test]
fn avm2_local_data_copy_shares_registries() {
    let mut original = Avm2LocalData::new();
    original.is_static = true;
    original.class_index = 7;
    original.base.set_swf_version(11);
    let copy = Avm2LocalData::from_other(&original);
    assert!(copy.is_static);
    assert_eq!(copy.class_index, 7);
    assert_eq!(copy.swf_version(), 11);
    assert!(Rc::ptr_eq(&copy.local_regs, &original.local_regs));
    assert!(Rc::ptr_eq(&copy.scope_stack, &original.scope_stack));
    assert_eq!(
        copy.get_set_local_usages(3),
        fast_hash_set(),
        "no usages recorded"
    );
}
