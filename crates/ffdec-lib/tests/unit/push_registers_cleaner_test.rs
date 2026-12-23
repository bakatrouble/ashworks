// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionDefineFunctionPushRegistersCleaner`
//! over hand-built Java shapes (the FFDec test
//! compiles AS2 source with the AS2 compiler and
//! executes it under `LocalDataArea`; neither exists
//! here, so the equivalent action shapes
//! are built directly and the cleaned list shape
//! is asserted).

use ffdec_lib::flash::action::action::{Action, ActionBase};
use ffdec_lib::flash::action::action_list::ActionList;
use ffdec_lib::flash::action::cleaners::ActionDefineFunctionPushRegistersCleaner;
use ffdec_lib::flash::action::special::ActionEnd;
use ffdec_lib::flash::action::swf4::ActionPop;
use ffdec_lib::flash::action::swf4::ActionTrace;
use ffdec_lib::flash::action::swf4::jump_if::ActionJump;
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue, RegisterNumber};
use ffdec_lib::flash::action::swf5::ActionStackSwap;
use ffdec_lib::flash::action::swf5::field::ActionDefineFunction;
use ffdec_lib::flash::action::swf5::register::{ActionReturn, ActionStoreRegister};
use ffdec_lib::flash::action::swf7::try_action::ActionTry;
use ffdec_lib::flash::action::swf7::try_action::ActionTryInputs;

fn push(values: Vec<PushValue>) -> Box<dyn Action> {
    let content: i32 = values.iter().map(PushValue::content_bytes_length).sum();
    Box::new(ActionPush {
        base: ActionBase::new(0x96, content, "UTF-8"),
        values: std::rc::Rc::from(values),
        replacement: None,
        constant_pool: None,
    })
}

fn reg_push(regs: &[i32]) -> Box<dyn Action> {
    push(
        regs.iter()
            .map(|n| PushValue::Register(RegisterNumber::new(*n)))
            .collect(),
    )
}

fn str_push(text: &str) -> Box<dyn Action> {
    push(vec![PushValue::Str(text.to_string())])
}

fn store_register(number: i32) -> Box<dyn Action> {
    Box::new(ActionStoreRegister::new(number, "UTF-8"))
}

fn finish(actions: &mut Vec<Box<dyn Action>>) {
    let mut address: i64 = 0;
    for action in actions.iter_mut() {
        action.set_address(address);
        address += i64::from(action.get_total_action_length());
    }
}

/// Wraps body actions in a DefineFunction + End
/// with cumulative addresses (DF `code_size` is
/// the body byte count).
fn wrap_function(body: Vec<Box<dyn Action>>) -> ActionList {
    let code_size: i32 = body.iter().map(|a| a.get_total_action_length()).sum();
    let mut df = ActionDefineFunction::new("f", Vec::new(), code_size, "UTF-8");
    df.base.action_length = 6; // "f" + 5 (Java content length)
    let mut actions: Vec<Box<dyn Action>> = vec![Box::new(df)];
    actions.extend(body);
    actions.push(Box::new(ActionEnd::new()));
    finish(&mut actions);
    ActionList {
        actions,
        charset: "UTF-8".to_string(),
        version: 5,
        deobfuscation_mode: 0,
        file_data: Vec::new(),
    }
}

fn is_push_with(list: &ActionList, index: usize, expected: &[PushValue]) -> bool {
    list.actions
        .get(index)
        .and_then(|a| a.as_any().downcast_ref::<ActionPush>())
        .is_some_and(|push| &push.values[..] == expected)
}

fn count_type<T: 'static>(list: &ActionList) -> usize {
    list.actions
        .iter()
        .filter(|a| a.as_any().downcast_ref::<T>().is_some())
        .count()
}

fn has_register_push_of(list: &ActionList, number: i32) -> bool {
    list.actions.iter().any(|a| {
        a.as_any().downcast_ref::<ActionPush>().is_some_and(|push| {
            push.values
                .iter()
                .any(|v| matches!(v, PushValue::Register(rn) if rn.number == number))
        })
    })
}

fn has_register_push(list: &ActionList) -> bool {
    list.actions.iter().any(|a| {
        a.as_any().downcast_ref::<ActionPush>().is_some_and(|push| {
            push.values
                .iter()
                .any(|v| matches!(v, PushValue::Register(_)))
        })
    })
}

#[test]
fn straight_line_return_shape_cleaned() {
    // Push regs 1,2; Push "x"; Trace; SR0; Pop; SR2;
    // Pop; SR1; Pop; Push reg0; Return (Java shape).
    let body = vec![
        reg_push(&[1, 2]),
        str_push("x"),
        Box::new(ActionTrace::new()),
        store_register(0),
        Box::new(ActionPop::new()),
        store_register(2),
        Box::new(ActionPop::new()),
        store_register(1),
        Box::new(ActionPop::new()),
        reg_push(&[0]),
        Box::new(ActionReturn::new()),
    ];
    let mut list = wrap_function(body);
    ActionDefineFunctionPushRegistersCleaner.action_list_parsed(&mut list);
    // DF, Push "x", Trace, Return, End.
    assert_eq!(list.actions.len(), 5);
    assert!(is_push_with(&list, 1, &[PushValue::Str("x".to_string())]));
    assert!(
        list.actions[3]
            .as_any()
            .downcast_ref::<ActionReturn>()
            .is_some()
    );
    assert!(!has_register_push(&list));
    assert_eq!(count_type::<ActionStoreRegister>(&list), 0);
}

#[test]
fn void_function_shape_cleaned() {
    // Push regs 1,2; Push "x"; Trace; SR2; Pop; SR1; Pop.
    let body = vec![
        reg_push(&[1, 2]),
        str_push("x"),
        Box::new(ActionTrace::new()),
        store_register(2),
        Box::new(ActionPop::new()),
        store_register(1),
        Box::new(ActionPop::new()),
    ];
    let mut list = wrap_function(body);
    ActionDefineFunctionPushRegistersCleaner.action_list_parsed(&mut list);
    assert_eq!(list.actions.len(), 4);
    assert!(is_push_with(&list, 1, &[PushValue::Str("x".to_string())]));
    assert_eq!(count_type::<ActionReturn>(&list), 0);
    assert!(!has_register_push(&list));
}

#[test]
fn stackswap_return_shape_cleaned() {
    // Push reg1; Push "x"; Trace; StackSwap; SR1; Pop; Return.
    let body = vec![
        reg_push(&[1]),
        str_push("x"),
        Box::new(ActionTrace::new()),
        Box::new(ActionStackSwap::new()),
        store_register(1),
        Box::new(ActionPop::new()),
        Box::new(ActionReturn::new()),
    ];
    let mut list = wrap_function(body);
    ActionDefineFunctionPushRegistersCleaner.action_list_parsed(&mut list);
    assert_eq!(list.actions.len(), 5);
    assert_eq!(count_type::<ActionStackSwap>(&list), 0);
    assert_eq!(count_type::<ActionReturn>(&list), 1);
    assert!(!has_register_push(&list));
}

#[test]
fn try_finally_shape_cleaned() {
    // Push reg1; Try { Push "x"; Trace } finally
    // { SR1; Pop } (5 finally bytes: 4-byte
    // StoreRegister + 1-byte Pop).
    let mut try_action = ActionTry::new(
        7,
        "UTF-8",
        &ActionTryInputs {
            catch_in_register_flag: false,
            finally_block_flag: true,
            catch_block_flag: false,
            catch_name: None,
            catch_register: 0,
            try_size: 7,
            catch_size: 0,
            finally_size: 5,
        },
    );
    try_action.base.action_length = 8;
    let body = vec![
        reg_push(&[1]),
        Box::new(try_action),
        str_push("x"),
        Box::new(ActionTrace::new()),
        store_register(1),
        Box::new(ActionPop::new()),
    ];
    let mut list = wrap_function(body);
    ActionDefineFunctionPushRegistersCleaner.action_list_parsed(&mut list);
    // DF, Push "x", Trace, End.
    assert_eq!(list.actions.len(), 4);
    assert_eq!(count_type::<ActionTry>(&list), 0);
    assert_eq!(count_type::<ActionStoreRegister>(&list), 0);
    assert_eq!(count_type::<ActionPop>(&list), 0);
    assert!(!has_register_push(&list));
}

#[test]
fn jump_separated_shape_cleaned() {
    // Push reg1; Jump -> Push reg2; Jump -> Push "x";
    // Trace; SR0; Pop; SR2; Pop; SR1; Pop; Push reg0;
    // Return (prologue shuffled through jumps).
    let body = vec![
        reg_push(&[1]),
        Box::new(ActionJump::new(0, "UTF-8")),
        Box::new(ActionJump::new(0, "UTF-8")),
        reg_push(&[2]),
        str_push("x"),
        Box::new(ActionTrace::new()),
        store_register(0),
        Box::new(ActionPop::new()),
        store_register(2),
        Box::new(ActionPop::new()),
        store_register(1),
        Box::new(ActionPop::new()),
        reg_push(&[0]),
        Box::new(ActionReturn::new()),
    ];
    let mut list = wrap_function(body);
    // Link jumps: body[1] -> body[3], body[2] -> body[4]
    // (list indices +1 for the DefineFunction).
    for (from, to) in [(2usize, 4usize), (3usize, 5usize)] {
        let target = list.actions[to].get_address();
        let jump = list.actions[from]
            .as_any_mut()
            .downcast_mut::<ActionJump>()
            .expect("jump fixture");
        let offset =
            i32::try_from(target - jump.base.address - i64::from(jump.get_total_action_length()))
                .unwrap_or(i32::MAX);
        jump.set_jump_offset(offset);
    }
    ActionDefineFunctionPushRegistersCleaner.action_list_parsed(&mut list);
    // Two returns (original + entry replacement), no
    // register pushes left, body push retained.
    assert_eq!(count_type::<ActionReturn>(&list), 2);
    // Prologue register pushes gone; the epilogue's
    // Push reg0 stays as unreachable restore code.
    assert!(!has_register_push_of(&list, 1));
    assert!(!has_register_push_of(&list, 2));
    assert!(has_register_push_of(&list, 0));
    assert!(list.actions.iter().any(|a| {
        a.as_any().downcast_ref::<ActionPush>().is_some_and(|push| {
            push.values == std::rc::Rc::from(vec![PushValue::Str("x".to_string())])
        })
    }));
}

#[test]
fn mismatched_body_left_alone() {
    // No register prologue: cleaner must not modify.
    let body = vec![
        str_push("x"),
        Box::new(ActionTrace::new()),
        Box::new(ActionReturn::new()),
    ];
    let mut list = wrap_function(body);
    let before = list.actions.len();
    ActionDefineFunctionPushRegistersCleaner.action_list_parsed(&mut list);
    assert_eq!(list.actions.len(), before);
    assert!(is_push_with(&list, 1, &[PushValue::Str("x".to_string())]));
    assert_eq!(count_type::<ActionReturn>(&list), 1);
}
