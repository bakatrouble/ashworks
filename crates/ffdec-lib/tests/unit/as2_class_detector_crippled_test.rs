// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-84 tests: `ActionScript2ClassDetectorCrippled`
//! — stripped flat-guard (`!!path`) class detection in
//! both variants, plus the no-match path. Fixture
//! builders mirror `as2_class_detector_test`.

use std::collections::HashMap;

use ffdec_lib::flash::action::as2::class_detector::path::get_members_path;
use ffdec_lib::flash::action::as2::class_detector_crippled::ActionScript2ClassDetectorCrippled;
use ffdec_lib::flash::action::model::clauses::class_action_item::ClassActionItem;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::extends_implements_items::ExtendsActionItem;
use ffdec_lib::flash::action::model::function_action_item::FunctionActionItem;
use ffdec_lib::flash::action::model::get_member_action_item::GetMemberActionItem;
use ffdec_lib::flash::action::model::get_variable_action_item::GetVariableActionItem;
use ffdec_lib::flash::action::model::new_object_action_item::NewObjectActionItem;
use ffdec_lib::flash::action::model::set_member_action_item::SetMemberActionItem;
use ffdec_lib::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use ffdec_lib::flash::action::model::temporary_register::TemporaryRegister;
use ffdec_lib::flash::action::swf4::push::{PushValue, RegisterNumber};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::not_item::NotItem;
use ffdec_lib::graph::model::pop_item::PopItem;

fn dv_str(s: &str) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Str(
        s.to_string(),
    )))
}

fn get_var(name: &str) -> Box<dyn GraphTargetItem> {
    Box::new(GetVariableActionItem::new(None, None, dv_str(name)))
}

fn get_member(object: Box<dyn GraphTargetItem>, name: &str) -> Box<dyn GraphTargetItem> {
    Box::new(GetMemberActionItem::new(None, None, object, dv_str(name)))
}

fn member_path(names: &[&str]) -> Box<dyn GraphTargetItem> {
    let mut item = get_var(names[0]);
    for name in &names[1..] {
        item = get_member(item, name);
    }
    item
}

fn set_member(
    object: Box<dyn GraphTargetItem>,
    name: &str,
    value: Box<dyn GraphTargetItem>,
) -> Box<dyn GraphTargetItem> {
    Box::new(SetMemberActionItem::new(
        None,
        None,
        object,
        dv_str(name),
        value,
    ))
}

fn func(name: &str) -> Box<dyn GraphTargetItem> {
    Box::new(FunctionActionItem::new(
        None,
        None,
        name.to_string(),
        Vec::new(),
        HashMap::new(),
        Vec::new(),
        Vec::new(),
        1,
        Vec::new(),
        Vec::new(),
        false,
        Vec::new(),
        Some(Vec::new()),
    ))
}

fn store_reg(number: i32, value: Box<dyn GraphTargetItem>) -> Box<dyn GraphTargetItem> {
    Box::new(StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(number),
        value,
        false,
    ))
}

fn pop_item() -> Box<dyn GraphTargetItem> {
    Box::new(PopItem::new(None, None, None))
}

fn double_not(item: Box<dyn GraphTargetItem>) -> Box<dyn GraphTargetItem> {
    Box::new(NotItem::new(
        None,
        None,
        None,
        Box::new(NotItem::new(None, None, None, item)),
    ))
}

fn class_content() -> Vec<Box<dyn GraphTargetItem>> {
    vec![
        // _global.My.Cls = <reg 2 = constructor>
        set_member(
            get_member(get_var("_global"), "My"),
            "Cls",
            store_reg(2, func("")),
        ),
        // extends Object
        Box::new(ExtendsActionItem::new(
            None,
            None,
            dv_str("ignored"),
            get_var("Object"),
        )),
        // reg1 = tempReg7.prototype (temp value: My.Cls = reg7 = func)
        store_reg(
            1,
            Box::new(GetMemberActionItem::new(
                None,
                None,
                Box::new(TemporaryRegister::new(
                    7,
                    set_member(get_var("My"), "Cls", store_reg(7, func(""))),
                )),
                dv_str("prototype"),
            )),
        ),
        // static trait on class register 7
        set_member(
            Box::new(TemporaryRegister::new(
                7,
                set_member(get_var("My"), "Cls", store_reg(7, func(""))),
            )),
            "staticMethod",
            func("staticMethod"),
        ),
        // instance trait on register 1
        set_member(
            Box::new(DirectValueActionItem::new_value(PushValue::Register(
                RegisterNumber::new(1),
            ))),
            "instField",
            Box::new(DirectValueActionItem::new_value(PushValue::Int(42))),
        ),
    ]
}

#[allow(clippy::expect_used, reason = "test assertion helper")]
fn assert_detected(commands: &[Box<dyn GraphTargetItem>]) {
    assert_eq!(commands.len(), 1);
    let class = commands[0]
        .as_any()
        .downcast_ref::<ClassActionItem>()
        .expect("class item detected");
    assert_eq!(
        get_members_path(class.class_name.as_ref()),
        Some(vec!["My".to_string(), "Cls".to_string()])
    );
    assert!(class.extends_op.is_some());
    assert_eq!(class.traits.len(), 3);
    assert_eq!(class.traits_static, vec![false, true, false]);
}

#[test]
fn crippled_variant1_detects_class() {
    // Stripped flat shape:
    //   !!_global.My
    //   _global.My = new Object();
    //   §§pop();
    //   !!_global.My.Cls
    //   ..class_content..
    //   §§pop();
    let mut commands: Vec<Box<dyn GraphTargetItem>> = vec![
        double_not(member_path(&["_global", "My"])),
        set_member(
            get_var("_global"),
            "My",
            Box::new(NewObjectActionItem::new(
                None,
                None,
                dv_str("Object"),
                Vec::new(),
            )),
        ),
        pop_item(),
        double_not(member_path(&["_global", "My", "Cls"])),
    ];
    commands.extend(class_content());
    commands.push(pop_item());

    let variables: HashMap<String, Box<dyn GraphTargetItem>> = HashMap::new();
    ActionScript2ClassDetectorCrippled::check_class(
        &HashMap::new(),
        &mut commands,
        &variables,
        "test",
    );
    assert_detected(&commands);
}

#[test]
fn crippled_variant2_detects_class() {
    // Stripped flat shape:
    //   !!My.Cls
    //   !!My
    //   _global.My = new Object();
    //   ..class_content..
    let mut commands: Vec<Box<dyn GraphTargetItem>> = vec![
        double_not(member_path(&["My", "Cls"])),
        double_not(member_path(&["My"])),
        set_member(
            get_var("_global"),
            "My",
            Box::new(NewObjectActionItem::new(
                None,
                None,
                dv_str("Object"),
                Vec::new(),
            )),
        ),
    ];
    commands.extend(class_content());

    let variables: HashMap<String, Box<dyn GraphTargetItem>> = HashMap::new();
    ActionScript2ClassDetectorCrippled::check_class(
        &HashMap::new(),
        &mut commands,
        &variables,
        "test",
    );
    assert_detected(&commands);
}

#[test]
fn crippled_no_match_unchanged() {
    // Double negation over a non-path value matches no
    // variant; the list is left untouched.
    let mut commands: Vec<Box<dyn GraphTargetItem>> = vec![double_not(dv_str("x")), dv_str("y")];
    let variables: HashMap<String, Box<dyn GraphTargetItem>> = HashMap::new();
    ActionScript2ClassDetectorCrippled::check_class(
        &HashMap::new(),
        &mut commands,
        &variables,
        "test",
    );
    assert_eq!(commands.len(), 2);
    assert!(commands[0].as_any().downcast_ref::<NotItem>().is_some());
}
