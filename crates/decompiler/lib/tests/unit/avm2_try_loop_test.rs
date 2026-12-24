// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop body statements preceding a `checkTry`-assembled try
//! part survive the print tail (connected-output restore on
//! the handled-part path).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_avm2::abc::avm2::avm2_code::Avm2Code;
use ffdec_avm2::abc::avm2::graph::TranslateViaGraphInputs;
use ffdec_avm2::abc::avm2::graph::translate_via_graph;
use ffdec_avm2::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_avm2::abc::avm2::instructions::avm2_instructions;
use ffdec_graph::fast_hasher::fast_hash_map;
use ffdec_graph::scope_stack::ScopeStack;

use crate::avm2_property_fixture::make_abc;

fn ins(code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(0, code, operands)
}

#[test]
fn translate_via_graph_try_in_loop_keeps_body() {
    // ASC shape of a `while` whose body ends in a try/catch
    // refetch (the SDT `Neck` outline loop): the body part's
    // statements precede the try part in the same output list,
    // and the try part is assembled by `checkTry` with the
    // branch tail skipped. The preceding body statements must
    // survive in the loop body (regression: they were trapped
    // in the connected-output checkout and dropped, leaving
    // an empty `while (…) { continue; }`).
    //
    //   pushbyte 1; setlocal1; jump cond
    // body: pushbyte 42; setlocal2
    // try:  pushbyte 7; setlocal2; jump cond
    // catch: newcatch 0; pop; pushbyte 0; setlocal1; jump exit
    // cond: getlocal1; iftrue body
    // exit: returnvoid
    let mut code = Avm2Code::new();
    let push = |code: &mut Avm2Code, op: i32, operands: Vec<i32>| {
        code.code.push(ins(op, operands));
    };
    push(&mut code, avm2_instructions::PushByte, vec![1]); // 0
    push(&mut code, avm2_instructions::SetLocal1, vec![]); // 2
    push(&mut code, avm2_instructions::Jump, vec![20]); // 3 -> cond@27
    push(&mut code, avm2_instructions::PushByte, vec![42]); // 7 body
    push(&mut code, avm2_instructions::SetLocal2, vec![]); // 9
    push(&mut code, avm2_instructions::PushByte, vec![7]); // 10 try
    push(&mut code, avm2_instructions::SetLocal2, vec![]); // 12
    push(&mut code, avm2_instructions::Jump, vec![10]); // 13 -> cond@27
    push(&mut code, avm2_instructions::NewCatch, vec![0]); // 17 catch
    push(&mut code, avm2_instructions::Pop, vec![]); // 19
    push(&mut code, avm2_instructions::PushByte, vec![0]); // 20
    push(&mut code, avm2_instructions::SetLocal1, vec![]); // 22
    push(&mut code, avm2_instructions::Jump, vec![5]); // 23 -> exit@32
    push(&mut code, avm2_instructions::GetLocal1, vec![]); // 27 cond
    push(&mut code, avm2_instructions::IfTrue, vec![-25]); // 28 -> body@7
    push(&mut code, avm2_instructions::ReturnVoid, vec![]); // 32 exit
    code.mark_offsets();

    let abc = Rc::new(make_abc());
    let run = |second_pass| {
        translate_via_graph(TranslateViaGraphInputs {
            used_deobfuscations: HashSet::new(),
            swf_version: 10,
            second_pass_data: second_pass,
            call_stack: Vec::new(),
            abc_index: None,
            path: "test",
            code: Rc::new(RefCell::new(code.dup())),
            abc: abc.clone(),
            body: Some(Rc::new(ash_abc_core::structured::MethodBody {
                method: 0,
                max_stack: 2,
                max_locals: 3,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code: Vec::new(),
                exceptions: vec![ash_abc_core::structured::Exception {
                    from_offset: 10,
                    to_offset: 17,
                    target_offset: 17,
                    type_name: 1,
                    variable_name: 0,
                }],
                traits: Vec::new(),
            })),
            is_static: false,
            script_index: 0,
            class_index: -1,
            local_regs: Rc::new(RefCell::new(fast_hash_map())),
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            local_reg_names: HashMap::new(),
            local_reg_types: Rc::new(RefCell::new(fast_hash_map())),
            fully_qualified_names: Vec::new(),
            static_operation: 0,
            local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
            this_has_default_to_primitive: false,
            seen_methods: HashSet::new(),
        })
    };
    let items = match run(None) {
        Ok((items, _final_data)) => items,
        Err(second_pass) => {
            let data = second_pass.get_data().clone();
            run(Some(data)).expect("second pass ok").0
        }
    };
    let rendered = format!("{items:?}");
    assert!(
        rendered.contains("Try"),
        "try statement present, got {rendered}"
    );
    assert!(
        rendered.contains("42"),
        "loop body statement before the try survives, got {rendered}"
    );
    assert!(rendered.contains("While"), "loop assembled, got {rendered}");
}
