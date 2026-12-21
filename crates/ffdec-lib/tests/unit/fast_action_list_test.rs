// SPDX-License-Identifier: LGPL-3.0-or-later
//! `FastActionList` arena list —
//! construction/jump resolution, push expansion,
//! item removal retargeting, zero-jump and unreachable
//! removal, iterator cursor semantics, renumbering.

use ffdec_lib::flash::action::action::ActionBase;
use ffdec_lib::flash::action::action_list::ActionList;
use ffdec_lib::flash::action::fastactionlist::FastActionList;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::action::special::ActionEnd;
use ffdec_lib::flash::action::swf4::ActionPop;
use ffdec_lib::flash::action::swf4::ActionTrace;
use ffdec_lib::flash::action::swf4::jump_if::ActionIf;
use ffdec_lib::flash::action::swf4::jump_if::ActionJump;
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue};

fn push_str(s: &str) -> Vec<u8> {
    let mut content: Vec<u8> = vec![0x00];
    content.extend(s.bytes());
    content.push(0x00);
    let mut out: Vec<u8> = vec![0x96];
    out.extend(
        u16::try_from(content.len())
            .unwrap_or(u16::MAX)
            .to_le_bytes(),
    );
    out.extend(content);
    out
}

fn push_int(v: i32) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0x96, 0x05, 0x00, 0x07];
    out.extend(v.to_le_bytes());
    out
}

fn fast_list(bytes: &[u8], version: i32) -> FastActionList {
    let list = read_action_list_from_bytes(bytes, version);
    FastActionList::new(&list)
}

fn kind_names(list: &FastActionList) -> Vec<String> {
    list.live_indices()
        .iter()
        .map(|index| list.item(*index).action.java_to_string())
        .collect()
}

#[test]
fn construction_resolves_jumps() {
    // Push 1; If +6 -> Pop; Push "a"; Pop; Trace; End.
    let mut bytes = push_int(1);
    bytes.extend_from_slice(&[0x9D, 0x02, 0x00, 0x06, 0x00]);
    bytes.extend(push_str("a"));
    bytes.push(0x17); // Pop
    bytes.push(0x26); // Trace
    bytes.push(0x00);
    let list = fast_list(&bytes, 4);
    assert_eq!(list.size(), 6);
    let indices = list.live_indices();
    assert_eq!(list.first(), Some(indices[0]));
    assert_eq!(list.last(), Some(indices[5]));
    assert_eq!(list.get(0), indices[0]);
    assert_eq!(list.get(5), indices[5]);
    // If at index 1 jumps to Pop at index 3.
    let if_item = list.item(indices[1]);
    assert!(if_item.action.as_any().downcast_ref::<ActionIf>().is_some());
    assert_eq!(if_item.get_jump_target(), Some(indices[3]));
    assert!(list.item(indices[3]).is_jump_target());
    assert_eq!(list.item(indices[3]).jumps_here_size(), 1);
}

#[test]
fn expand_pushes_splits_multi_value_push() {
    // Push "a", "b" (one action); Trace; End.
    let mut bytes: Vec<u8> = vec![0x96, 0x06, 0x00, 0x00];
    bytes.extend(b"a\x00");
    bytes.push(0x00);
    bytes.extend(b"b\x00");
    bytes.push(0x26);
    bytes.push(0x00);
    let mut list = fast_list(&bytes, 5);
    list.expand_pushes();
    assert_eq!(list.size(), 4);
    let indices = list.live_indices();
    let first_push = list
        .item(indices[0])
        .action
        .as_any()
        .downcast_ref::<ActionPush>()
        .expect("first push");
    assert_eq!(
        first_push.values,
        std::rc::Rc::from(vec![PushValue::Str("a".to_string())])
    );
    let second_push = list
        .item(indices[1])
        .action
        .as_any()
        .downcast_ref::<ActionPush>()
        .expect("second push");
    assert_eq!(
        second_push.values,
        std::rc::Rc::from(vec![PushValue::Str("b".to_string())])
    );
}

#[test]
fn remove_item_retargets_jumps() {
    let mut bytes = push_int(1);
    bytes.extend_from_slice(&[0x9D, 0x02, 0x00, 0x06, 0x00]);
    bytes.extend(push_str("a"));
    bytes.push(0x17);
    bytes.push(0x26);
    bytes.push(0x00);
    let mut list = fast_list(&bytes, 4);
    let indices = list.live_indices();
    let pop_index = indices[3];
    let trace_index = indices[4];
    assert!(list.remove_existing(pop_index));
    assert_eq!(list.size(), 5);
    // The If now jumps to the Trace.
    let if_item = list.item(indices[1]);
    assert_eq!(if_item.get_jump_target(), Some(trace_index));
    assert!(list.item(trace_index).is_jump_target());
}

#[test]
fn remove_zero_jumps_and_unknown() {
    // Push 1; Jump +0; <unknown 0xFF len1>; Trace; End.
    let mut bytes = push_int(1);
    bytes.extend_from_slice(&[0x99, 0x02, 0x00, 0x00, 0x00]); // Jump +0
    bytes.extend_from_slice(&[0xFF, 0x01, 0x00, 0xAA]); // unknown payload
    bytes.push(0x26);
    bytes.push(0x00);
    let mut list = fast_list(&bytes, 5);
    assert_eq!(list.size(), 5);
    list.remove_unknown_actions();
    assert_eq!(list.size(), 4);
    list.remove_zero_jumps();
    assert_eq!(list.size(), 3);
    let kinds = kind_names(&list);
    assert!(kinds.iter().any(|k| k.contains("Trace")));
}

fn addressed(
    mut action: Box<dyn ffdec_lib::flash::action::action::Action>,
    address: i64,
) -> Box<dyn ffdec_lib::flash::action::action::Action> {
    action.action_base_mut().address = address;
    action
}

fn push_action(
    values: Vec<PushValue>,
    address: i64,
) -> Box<dyn ffdec_lib::flash::action::action::Action> {
    let content_len: i32 = values.iter().map(PushValue::content_bytes_length).sum();
    addressed(
        Box::new(ActionPush {
            base: ActionBase::new(0x96, content_len, "UTF-8"),
            values: std::rc::Rc::from(values),
            replacement: None,
            constant_pool: None,
        }),
        address,
    )
}

#[test]
fn remove_unreachable_skips_dead_block() {
    // Push 1; Jump -> Trace; Push "a"; Pop; Trace; End
    // (hand-built: the reader itself would skip the dead
    // block, so construct the list directly).
    let actions = ActionList {
        actions: vec![
            push_action(vec![PushValue::Int(1)], 0),
            addressed(Box::new(ActionJump::new(7, "UTF-8")), 8),
            push_action(vec![PushValue::Str("a".to_string())], 13),
            addressed(Box::new(ActionPop::new()), 19),
            addressed(Box::new(ActionTrace::new()), 20),
            addressed(Box::new(ActionEnd::new()), 21),
        ],
        charset: "UTF-8".to_string(),
        version: 4,
        deobfuscation_mode: 0,
        file_data: Vec::new(),
    };
    let mut list = FastActionList::new(&actions);
    assert_eq!(list.size(), 6);
    list.remove_unreachable_actions();
    assert_eq!(list.size(), 4);
    // No Push "a" remains.
    for index in list.live_indices() {
        if let Some(push) = list
            .item(index)
            .action
            .as_any()
            .downcast_ref::<ActionPush>()
        {
            assert_ne!(
                push.values,
                std::rc::Rc::from(vec![PushValue::Str("a".to_string())])
            );
        }
    }
    // Renumbered: Jump offset now lands on the next action.
    let result = list.to_action_list();
    let addresses: Vec<i64> = result.actions.iter().map(|a| a.get_address()).collect();
    assert_eq!(addresses[0], 0);
    assert!(addresses.windows(2).all(|w| w[1] > w[0]));
}

#[test]
fn iterator_cursor_semantics() {
    let mut bytes = push_int(1);
    bytes.push(0x26); // Trace
    bytes.push(0x00);
    let mut list = fast_list(&bytes, 5);
    let indices = list.live_indices();
    {
        let mut it = list.iterator();
        assert!(it.has_next());
        assert_eq!(it.next_item(), indices[0]);
        assert_eq!(it.peek(0), Some(indices[1]));
        assert_eq!(it.prev(), indices[0]);
        // Back at first: iteration restarts (started reset).
        assert!(it.has_next());
        assert_eq!(it.next_item(), indices[0]);
    }
    {
        let it = ffdec_lib::flash::action::fastactionlist::FastActionListIterator::at_index(
            &mut list, 1,
        );
        assert_eq!(it.peek(0), Some(indices[1]));
        assert!(it.peek(0).is_some_and(|i| {
            list.item(i)
                .action
                .as_any()
                .downcast_ref::<ActionTrace>()
                .is_some()
        }));
    }
}
