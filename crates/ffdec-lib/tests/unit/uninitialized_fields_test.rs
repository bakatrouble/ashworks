// SPDX-License-Identifier: LGPL-3.0-or-later
//! `UninitializedClassFieldsDetector`
//! path helpers, AS3 short-circuit, and builtin-class
//! static-field detection through `calculate` over a
//! byte-built SWF.

use ffdec_lib::flash::action::as2::uninitialized_class_fields_detector::UninitializedClassFieldsDetector;
use ffdec_lib::flash::action::as2::uninitialized_class_fields_detector::{
    get_full_path, get_members_path,
};
use ffdec_lib::flash::action::model::call_method_action_item::CallMethodActionItem;
use ffdec_lib::flash::action::model::delete_action_item::DeleteActionItem;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::get_member_action_item::GetMemberActionItem;
use ffdec_lib::flash::action::model::get_variable_action_item::GetVariableActionItem;
use ffdec_lib::flash::action::model::set_member_action_item::SetMemberActionItem;
use ffdec_lib::flash::action::swf4::push::{PushValue, RegisterNumber};
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

fn dv_str(s: &str) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Str(
        s.to_string(),
    )))
}

fn get_var(name: &str) -> Box<dyn GraphTargetItem> {
    Box::new(GetVariableActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(dv_str(name)),
    ))
}

fn get_member(object: Box<dyn GraphTargetItem>, name: &str) -> Box<dyn GraphTargetItem> {
    Box::new(GetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(object),
        ffdec_lib::graph::item_arena::alloc_current(dv_str(name)),
    ))
}

#[test]
fn full_path_variants() {
    // this.field through a named this register.
    let this_reg = DirectValueActionItem::new_value(PushValue::Register(RegisterNumber {
        number: 0,
        name: Some("this".to_string()),
    }));
    let this_member = get_member(Box::new(this_reg), "fieldX");
    assert_eq!(
        get_members_path(ffdec_lib::graph::item_arena::alloc_current(this_member)),
        Some(vec!["this".to_string(), "fieldX".to_string()])
    );

    // SetMember gives object path + member.
    let set = SetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(get_var("Array")),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("customThing")),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("1")),
    );
    assert_eq!(
        get_full_path(ffdec_lib::graph::item_arena::alloc_current(Box::new(set))),
        Some(vec!["Array".to_string(), "customThing".to_string()])
    );

    // CallMethod: method name appended to script object path.
    let call = CallMethodActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(get_var("Array")),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("push")),
        Vec::new(),
    );
    assert_eq!(
        get_full_path(ffdec_lib::graph::item_arena::alloc_current(Box::new(call))),
        Some(vec!["Array".to_string(), "push".to_string()])
    );

    // Delete with explicit object.
    let delete = DeleteActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(get_var("Array")),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("push")),
    );
    assert_eq!(
        get_full_path(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            delete
        ))),
        Some(vec!["Array".to_string(), "push".to_string()])
    );

    // Delete without object dequeues to no path.
    let delete_no_object = DeleteActionItem::with_optional_object(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(dv_str("push")),
    );
    assert_eq!(
        get_full_path(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            delete_no_object
        ))),
        None
    );
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::expect_used,
    reason = "test fixture builder; payloads are tiny"
)]
fn write_tag(out: &mut Vec<u8>, id: u32, payload: &[u8]) {
    let len = u32::try_from(payload.len()).expect("small payload");
    if len < 63 {
        let word = ((id << 6) | len) as u16;
        out.extend(word.to_le_bytes());
    } else {
        let word = ((id << 6) | 0x3F) as u16;
        out.extend(word.to_le_bytes());
        out.extend(len.to_le_bytes());
    }
    out.extend(payload);
}

#[expect(clippy::cast_possible_truncation, reason = "test fixture builder")]
fn push_str_action(s: &str) -> Vec<u8> {
    let mut content: Vec<u8> = vec![0x00];
    content.extend(s.bytes());
    content.push(0x00);
    let mut out: Vec<u8> = vec![0x96];
    out.extend((content.len() as u16).to_le_bytes());
    out.extend(content);
    out
}

fn push_int_action(value: i32) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0x96, 0x05, 0x00, 0x07];
    out.extend(value.to_le_bytes());
    out
}

/// `ClassName.member = 1;` script bytes (GetVariable
/// pops the pushed name).
fn static_assign_script(class_name: &str, member: &str) -> Vec<u8> {
    let mut out = push_str_action(class_name);
    out.push(0x1C); // GetVariable
    out.extend(push_str_action(member));
    out.extend(push_int_action(1));
    out.push(0x4F); // SetMember
    out.push(0x00); // End
    out
}

fn build_swf(tags: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    body.push(0x00); // RECT nbits=0
    body.extend(0u16.to_le_bytes()); // frame rate
    body.extend(1u16.to_le_bytes()); // frame count
    for (id, payload) in tags {
        write_tag(&mut body, *id, payload);
    }
    // End tag (id 0, len 0).
    body.extend(0u16.to_le_bytes());
    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(5); // version
    #[expect(clippy::expect_used, reason = "test fixture builder")]
    let file_size = u32::try_from(body.len() + 8).expect("small swf");
    out.extend(file_size.to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn calculate_finds_builtin_static_assignments() {
    let swf_bytes = build_swf(&[
        (12, static_assign_script("Array", "customThing")),
        (12, static_assign_script("Array", "length")),
        (12, static_assign_script("NoSuchClass", "customThing")),
    ]);
    let swf = Swf::from_bytes(&swf_bytes).expect("swf parses");
    let result = UninitializedClassFieldsDetector::calculate_as2_uninitialized_class_traits(&swf);
    let array_traits = result.get("Array").expect("Array entry present");
    // customThing is not a builtin trait: reported static.
    let custom = array_traits
        .get("customThing")
        .expect("customThing reported");
    assert!(custom.is_static());
    assert_eq!(custom.get_class_name(), "Array");
    // length is a builtin Array trait: not reported.
    assert!(!array_traits.contains_key("length"));
    // Unknown classes are not reported.
    assert!(!result.contains_key("NoSuchClass"));
}

#[test]
fn calculate_as3_swf_is_empty() {
    // FileAttributes with the AS3 flag (5th stream bit =
    // 0x08 MSB-first) plus one DoAction script.
    let mut attrs: Vec<u8> = vec![0x08, 0x00, 0x00, 0x00];
    let swf_bytes = build_swf(&[
        (69, std::mem::take(&mut attrs)),
        (12, static_assign_script("Array", "customThing")),
    ]);
    let swf = Swf::from_bytes(&swf_bytes).expect("swf parses");
    let result = UninitializedClassFieldsDetector::calculate_as2_uninitialized_class_traits(&swf);
    assert!(result.is_empty());
}

#[test]
fn calculate_no_scripts_is_empty() {
    let swf_bytes = build_swf(&[]);
    let swf = Swf::from_bytes(&swf_bytes).expect("swf parses");
    let result = UninitializedClassFieldsDetector::calculate_as2_uninitialized_class_traits(&swf);
    assert!(result.is_empty());
}
