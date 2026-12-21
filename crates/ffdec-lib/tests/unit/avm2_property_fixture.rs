// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared ABC fixture for the AVM2 property-item tests
//! (`avm2_property_items_test`, `avm2_get_set_items_test`).

use std::cell::RefCell;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, Trait};

use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::graph::translate_stack::TranslateStack;

/// Pool layout:
/// strings 1="myProp", 2="com.example", 3="", 4="Foo", 5="bar"
/// namespaces 1=(package, "com.example"), 2=(namespace, ""),
///   3=(package, "")
/// multinames 1=QName(ns1,"myProp"), 2=QNameA(ns1,"myProp"),
///   3=QName(ns1,"Foo"), 4=Multiname("myProp",[ns1]),
///   5=QName(ns2,"bar"), 6=TypeName(1,[0,1]), 7=QName(ns3,"Foo")
pub fn make_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            Vec::new(),
            b"myProp".to_vec(),
            b"com.example".to_vec(),
            Vec::new(),
            b"Foo".to_vec(),
            b"bar".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 2), (8, 0), (22, 3)],
        ns_sets: vec![Vec::new(), vec![1]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QNameA { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::Multiname { name: 1, ns_set: 1 },
            Multiname::QName { ns: 2, name: 5 },
            Multiname::TypeName {
                name: 1,
                params: vec![0, 1],
            },
            Multiname::QName { ns: 3, name: 4 },
        ],
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![
            Method {
                return_type: 0,
                params: Vec::new(),
                name: 0,
                flags: 0,
                optional: Vec::new(),
                param_names: Vec::new(),
            },
            Method {
                return_type: 0,
                params: Vec::new(),
                name: 0,
                flags: 0,
                optional: Vec::new(),
                param_names: Vec::new(),
            },
        ],
        metadata: Vec::new(),
        instances: vec![Instance {
            name: 3,
            super_name: 0,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: Vec::new(),
            init_method: 0,
            traits: vec![Trait {
                name: 1,
                kind: 0,
                slot_or_disp: 1,
                type_or_target: 0,
                value: 0,
                value_kind: 0,
                metadata: None,
            }],
        }],
        classes: vec![Class {
            init_method: 99,
            traits: Vec::new(),
        }],
        scripts: Vec::new(),
        bodies: Vec::new(),
    }
}

pub fn make_local_data(abc_rc: &Rc<Abc>) -> LocalData {
    let mut local_data = LocalData::new();
    local_data.abc = Some(abc_rc.clone());
    local_data.constants_avm2 = Some(Rc::new(Avm2ConstantPool::new(abc_rc.clone())));
    local_data
}

pub fn render(item: &dyn GraphTargetItem, local_data: &LocalData) -> String {
    let writer = item.tokens(local_data).render_as3();
    writer.as_str().to_string()
}

/// Shared instruction-translation fixture for InsBehavior tests.
pub struct InsFixture {
    pub local_data: LocalData,
    pub stack: TranslateStack,
    pub local_regs:
        ffdec_lib::graph::fast_hasher::FastHashMap<i32, ffdec_lib::graph::item_arena::ItemId>,
    pub local_reg_types:
        ffdec_lib::graph::fast_hasher::FastHashMap<i32, ffdec_lib::graph::item_arena::ItemId>,
    pub scope_stack: ScopeStack,
    pub local_scope_stack: ScopeStack,
    pub output: Vec<ffdec_lib::graph::item_arena::ItemId>,
    pub max_temp_index: i32,
    pub local_reg_assignment_ips: ffdec_lib::graph::fast_hasher::FastHashMap<i32, i32>,
}

impl InsFixture {
    pub fn new() -> Self {
        Self {
            local_data: make_local_data(&Rc::new(make_abc())),
            stack: TranslateStack::new(Some("test".to_string())),
            local_regs: ffdec_lib::graph::fast_hasher::fast_hash_map(),
            local_reg_types: ffdec_lib::graph::fast_hasher::fast_hash_map(),
            scope_stack: ScopeStack::default(),
            local_scope_stack: ScopeStack::default(),
            output: Vec::new(),
            max_temp_index: 0,
            local_reg_assignment_ips: ffdec_lib::graph::fast_hasher::fast_hash_map(),
        }
    }

    pub fn translate(&mut self, code: i32, operands: Vec<i32>) {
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
            set_local_pos_to_get_local_pos: Rc::new(RefCell::new(
                ffdec_lib::graph::fast_hasher::fast_hash_map(),
            )),
            bottom_set_locals: Rc::new(RefCell::new(Vec::new())),
            this_has_default_to_primitive: false,
            local_reg_assignment_ips: &mut self.local_reg_assignment_ips,
            code: None,
        };
        behavior.translate(&mut ctx);
    }

    pub fn pop_rendered(&mut self) -> String {
        let Some(item) = self.stack.pop() else {
            panic!("stack item present");
        };
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(item),
            &self.local_data,
        )
    }
}
