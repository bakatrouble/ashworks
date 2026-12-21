// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reader boolean-context
//! pruning (mode 1) and `ActionDeobfuscator`
//! passes (GetTime folding, fake-function
//! folding, constant-if folding, tree hook)
//! over byte-built scripts.

use ffdec_lib::flash::action::deobfuscation::ActionDeobfuscator;
use ffdec_lib::flash::action::reader::{
    read_action_list_from_bytes, read_action_list_from_bytes_with_mode,
};
use ffdec_lib::flash::action::swf4::ActionGetTime;
use ffdec_lib::flash::action::swf4::jump_if::ActionIf;
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue};
use ffdec_lib::flash::action::swf5::ActionCallFunction;
use ffdec_lib::flash::action::swf5::field::ActionDefineFunction;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::push_item::PushItem;

fn push_strings(list: &ffdec_lib::flash::action::action_list::ActionList) -> Vec<String> {
    list.actions
        .iter()
        .filter_map(|a| a.as_any().downcast_ref::<ActionPush>())
        .filter_map(|push| match &push.values[..] {
            [PushValue::Str(text)] => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn has_type<T: 'static>(list: &ffdec_lib::flash::action::action_list::ActionList) -> bool {
    list.actions
        .iter()
        .any(|a| a.as_any().downcast_ref::<T>().is_some())
}

#[test]
fn boolean_reader_prunes_dead_branch() {
    // Push true; If -> Push "live"; Push "dead";
    // Trace; Push "live"; Trace; End.
    let bytes: Vec<u8> = vec![
        0x96, 0x02, 0x00, 0x05, 0x01, // Push true @0 (5)
        0x9D, 0x02, 0x00, 0x0A, 0x00, // If +10 @5 -> 20
        0x96, 0x06, 0x00, 0x00, b'd', b'e', b'a', b'd', 0x00, // Push "dead" @10 (9)
        0x26, // Trace @19
        0x96, 0x06, 0x00, 0x00, b'l', b'i', b'v', b'e', 0x00, // Push "live" @20 (9)
        0x26, // Trace @29
        0x00, // End @30
    ];
    let plain = read_action_list_from_bytes(&bytes, 5);
    assert!(push_strings(&plain).iter().any(|s| s == "dead"));
    let mode1 = read_action_list_from_bytes_with_mode(&bytes, 5, 1);
    assert!(
        !push_strings(&mode1).iter().any(|s| s == "dead"),
        "boolean reader must prune the provably-dead fallthrough: {:?}",
        push_strings(&mode1)
    );
    assert!(push_strings(&mode1).iter().any(|s| s == "live"));
}

#[test]
fn get_time_if_folded_by_deobfuscator() {
    // Push 1; GetTime; If -> Trace; Push "x"; Trace; End.
    let bytes: Vec<u8> = vec![
        0x96, 0x05, 0x00, 0x07, 0x01, 0x00, 0x00, 0x00, // Push int 1 @0 (8)
        0x34, // GetTime @8
        0x9D, 0x02, 0x00, 0x06, 0x00, // If +6 @9 -> 20
        0x96, 0x03, 0x00, 0x00, b'x', 0x00, // Push "x" @14 (6)
        0x26, // Trace @20
        0x00, // End @21
    ];
    let plain = read_action_list_from_bytes(&bytes, 5);
    assert!(has_type::<ActionGetTime>(&plain));
    assert!(has_type::<ActionIf>(&plain));
    let mode1 = read_action_list_from_bytes_with_mode(&bytes, 5, 1);
    assert!(!has_type::<ActionGetTime>(&mode1));
    assert!(!has_type::<ActionIf>(&mode1));
    assert!(!push_strings(&mode1).iter().any(|s| s == "x"));
}

#[test]
fn fake_function_call_folded() {
    // DefineFunction "\x01"() { Push 1777; Return }
    // Push 0; Push "\x01"; CallFunction; End.
    let bytes: Vec<u8> = vec![
        0x9B, 0x06, 0x00, 0x01, 0x00, 0x00, 0x00, 0x09, 0x00, // DF header (9)
        0x96, 0x05, 0x00, 0x07, 0xF1, 0x06, 0x00, 0x00, // Push 1777 (8)
        0x3E, // Return
        0x96, 0x05, 0x00, 0x07, 0x00, 0x00, 0x00, 0x00, // Push 0
        0x96, 0x03, 0x00, 0x00, 0x01, 0x00, // Push "\x01"
        0x3D, // CallFunction
        0x00, // End
    ];
    let mode1 = read_action_list_from_bytes_with_mode(&bytes, 5, 1);
    assert!(!has_type::<ActionDefineFunction>(&mode1));
    assert!(!has_type::<ActionCallFunction>(&mode1));
    let has_1777 = mode1.actions.iter().any(|a| {
        a.as_any()
            .downcast_ref::<ActionPush>()
            .is_some_and(|push| push.values.contains(&PushValue::Int(1777)))
    });
    assert!(has_1777, "fake call must fold to Push 1777");
}

#[test]
fn constant_not_if_keeps_fallthrough() {
    // Push 1; Not; If -> Push "live"; Push "dead";
    // Push "live"; Trace; End. (Boolean reader
    // cannot decide: Not of a non-bool push.)
    let bytes: Vec<u8> = vec![
        0x96, 0x05, 0x00, 0x07, 0x01, 0x00, 0x00, 0x00, // Push int 1 @0 (8)
        0x12, // Not @8
        0x9D, 0x02, 0x00, 0x09, 0x00, // If +9 @9 -> 23
        0x96, 0x06, 0x00, 0x00, b'd', b'e', b'a', b'd', 0x00, // Push "dead" @14 (9)
        0x96, 0x06, 0x00, 0x00, b'l', b'i', b'v', b'e', 0x00, // Push "live" @23 (9)
        0x26, // Trace @32
        0x00, // End @33
    ];
    let mode1 = read_action_list_from_bytes_with_mode(&bytes, 5, 1);
    assert!(!has_type::<ActionIf>(&mode1));
    assert!(push_strings(&mode1).iter().any(|s| s == "dead"));
    assert!(push_strings(&mode1).iter().any(|s| s == "live"));
}

#[test]
fn action_tree_created_strips_leading_false_push() {
    let mut tree = vec![ffdec_lib::graph::item_arena::alloc_current(Box::new(
        PushItem::new(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            FalseItem::new(None, None, None),
        ))),
    ))];
    ActionDeobfuscator.action_tree_created(&mut tree);
    assert!(tree.is_empty());
    // A non-push first item is kept.
    let mut tree = vec![ffdec_lib::graph::item_arena::alloc_current(Box::new(
        FalseItem::new(None, None, None),
    ))];
    ActionDeobfuscator.action_tree_created(&mut tree);
    assert_eq!(tree.len(), 1);
}
