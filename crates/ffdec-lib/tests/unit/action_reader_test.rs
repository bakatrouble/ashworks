// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jump-queue action-list reader,
//! fixActionList, constant-pool propagation, action
//! stores and container nesting.

use ffdec_lib::flash::action::reader::{fix_constant_pools, read_action_list_from_bytes};
use ffdec_lib::flash::action::swf3::ActionWaitForFrame;
use ffdec_lib::flash::action::swf4::jump_if::ActionJump;
use ffdec_lib::flash::action::swf4::push::ActionPush;

#[test]
fn jump_reader_skips_dead_code_and_renumbers() {
    // Jump -> Push("live") -> End; Push("dead") skipped.
    let bytes: [u8; 18] = [
        0x99, 0x02, 0x00, 0x06, 0x00, // Jump +6 (target 11)
        0x96, 0x03, 0x00, 0x00, b'd', 0x00, // Push "dead" (unreached)
        0x96, 0x03, 0x00, 0x00, b'l', 0x00, // Push "live" (11)
        0x00, // End (17)
    ];
    let list = read_action_list_from_bytes(&bytes, 4);
    let codes: Vec<i32> = list.actions.iter().map(|a| a.action_code()).collect();
    assert_eq!(codes, vec![0x99, 0x96, 0x00]);
    let addresses: Vec<i64> = list.actions.iter().map(|a| a.get_address()).collect();
    assert_eq!(addresses, vec![0, 5, 11]);
    let jump = list.actions[0]
        .as_any()
        .downcast_ref::<ActionJump>()
        .expect("jump action");
    assert_eq!(jump.get_target_address(), 5);
}

#[test]
fn if_reader_reads_both_branches() {
    // If -> Push("b"); fallthrough Push("a"); End.
    let bytes: [u8; 18] = [
        0x9D, 0x02, 0x00, 0x06, 0x00, // If +6 (target 11)
        0x96, 0x03, 0x00, 0x00, b'a', 0x00, // Push "a" (5)
        0x96, 0x03, 0x00, 0x00, b'b', 0x00, // Push "b" (11)
        0x00,
    ];
    let list = read_action_list_from_bytes(&bytes, 4);
    let codes: Vec<i32> = list.actions.iter().map(|a| a.action_code()).collect();
    assert_eq!(codes, vec![0x9D, 0x96, 0x96, 0x00]);
    let addresses: Vec<i64> = list.actions.iter().map(|a| a.get_address()).collect();
    assert_eq!(addresses, vec![0, 5, 11, 17]);
}

#[test]
fn constant_pool_propagates_to_push() {
    // ConstantPool ["hello"], Push const 0, End.
    let bytes: [u8; 17] = [
        0x88, 0x08, 0x00, 0x01, 0x00, b'h', b'e', b'l', b'l', b'o', 0x00, 0x96, 0x02, 0x00, 0x08,
        0x00, 0x00,
    ];
    let mut list = read_action_list_from_bytes(&bytes, 5);
    let push = list.actions[1]
        .as_any()
        .downcast_ref::<ActionPush>()
        .expect("push action");
    assert_eq!(
        push.constant_pool,
        Some(std::rc::Rc::from(vec!["hello".to_string()]))
    );
    // fixConstantPools reports no change once set.
    assert!(!fix_constant_pools(&mut list.actions));
}

#[test]
fn wait_for_frame_store_filled() {
    // WaitForFrame(frame=1, skip=1), Push "x", End.
    let bytes: [u8; 13] = [
        0x8A, 0x03, 0x00, 0x01, 0x00, 0x01, // WaitForFrame (6 bytes)
        0x96, 0x03, 0x00, 0x00, b'x', 0x00, // Push "x" (6)
        0x00,
    ];
    let list = read_action_list_from_bytes(&bytes, 4);
    let wait = list.actions[0]
        .as_any()
        .downcast_ref::<ActionWaitForFrame>()
        .expect("wait action");
    assert_eq!(wait.skipped.len(), 1);
    assert_eq!(wait.skipped[0].action_code(), 0x96);
}

#[test]
fn define_function_container_nesting() {
    // DefineFunction "f"  { Push "in"; Return } Push "out" End
    let mut bytes: Vec<u8> = Vec::new();
    // body: Push "in" (7) + Return (1) = 8
    bytes.extend_from_slice(&[0x9B, 0x06, 0x00]); // DefineFunction, header len 6
    bytes.extend_from_slice(b"f\0"); // name
    bytes.extend_from_slice(&[0x00, 0x00]); // numParams 0
    bytes.extend_from_slice(&[0x08, 0x00]); // codeSize 8
    bytes.extend_from_slice(&[0x96, 0x04, 0x00, 0x00, b'i', b'n', 0x00]); // Push "in"
    bytes.push(0x3E); // Return
    bytes.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, b'o', 0x00]); // Push "o" (6)
    bytes.push(0x00); // End
    let list = read_action_list_from_bytes(&bytes, 5);
    let codes: Vec<i32> = list.actions.iter().map(|a| a.action_code()).collect();
    assert_eq!(codes, vec![0x9B, 0x96, 0x3E, 0x96, 0x00]);
}

#[test]
fn truncated_and_empty_reads() {
    let empty = read_action_list_from_bytes(&[], 4);
    assert!(empty.actions.is_empty());
    let just_end = read_action_list_from_bytes(&[0x00], 4);
    assert_eq!(just_end.actions.len(), 1);
    assert_eq!(just_end.actions[0].action_code(), 0);
}
