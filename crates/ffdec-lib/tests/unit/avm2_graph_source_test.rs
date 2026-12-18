// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-3a tests: `Avm2GraphSource`,
//! `Avm2LocalData` copy, `GraphHooks` dispatch.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph_source::Avm2GraphSource;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
use ffdec_lib::flash::base_local_data::BaseLocalData as _;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph::hooks_trait::GraphHooks;
use ffdec_lib::graph::graph::hooks_trait_check::GraphHooksCheck;
use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef};
use ffdec_lib::graph::graph_source::GraphSource as _;
use ffdec_lib::graph::translate_stack::TranslateStack;

use crate::avm2_property_fixture::make_abc;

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
        Rc::new(RefCell::new(code)),
        false,
        0,
        -1,
        Rc::new(RefCell::new(ffdec_lib::graph::fast_hasher::fast_hash_map())),
        Rc::new(make_abc()),
        None,
        HashMap::new(),
        Vec::new(),
        Rc::new(RefCell::new(ffdec_lib::graph::fast_hasher::fast_hash_map())),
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
    // FLEX-240: typed access instead of the Java
    // IndexOutOfBoundsException panic from `get`.
    assert!(source.try_get(0).is_ok());
    assert_eq!(
        source.try_get(99).expect_err("out of range"),
        ffdec_lib::graph::graph_source::GraphSourceError::PositionOutOfRange { pos: 99 }
    );
    assert!(source.try_pos2adr(1).is_ok());
    assert!(source.try_pos2adr(-1).is_err());

    // translate_part through Avm2LocalData produces the
    // returnvoid item for the tail range.
    let mut output: Vec<Box<dyn ffdec_lib::graph::graph_target_item::GraphTargetItem>> = Vec::new();
    let graph = Graph::new(None, None, Vec::new(), 0);
    let part = GraphPart::new(1, 1);
    let cell: Rc<RefCell<dyn ffdec_lib::flash::base_local_data::BaseLocalData>> =
        Rc::new(RefCell::new(Avm2LocalData::new()));
    let mut stack = TranslateStack::new(Some("test".to_string()));
    source
        .translate_part(
            &mut output,
            &graph,
            &part,
            &cell,
            &mut stack,
            1,
            1,
            0,
            Some("test"),
        )
        .expect("translate ok");
    let _ = local_data;
}

struct SwitchHooks;

impl GraphHooksCheck for SwitchHooks {}

impl GraphHooks for SwitchHooks {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn part_is_switch(&self, _graph: &Graph, _part: &GraphPartRef) -> bool {
        true
    }

    fn can_resolve_pops_after_exit_ifs(&self, _graph: &Graph) -> bool {
        true
    }
}

#[test]
fn hooks_dispatch_falls_back_to_base() {
    let plain = Graph::new(None, None, Vec::new(), 0);
    let part = GraphPart::new(1, 1);
    assert!(!plain.part_is_switch(&part));
    assert!(!plain.can_resolve_pops_after_exit_ifs());

    let hooked = Graph::new_with_hooks(None, None, Vec::new(), 0, Rc::new(SwitchHooks));
    assert!(hooked.part_is_switch(&part), "hook override wins");
    assert!(hooked.can_resolve_pops_after_exit_ifs());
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
        ffdec_lib::graph::fast_hasher::fast_hash_set(),
        "no usages recorded"
    );
}
