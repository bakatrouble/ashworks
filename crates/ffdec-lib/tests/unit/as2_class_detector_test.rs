// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-75 tests: `ActionScript2ClassDetector` —
//! member-path helpers, variant-1 class detection,
//! empty-guard interface detection, and the
//! `ActionGraph.translate` wiring (inside DoInitAction).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::action::action_graph::translate::{
    TranslateViaGraphParams, translate_via_graph,
};
use ffdec_lib::flash::action::as2::class_detector::ActionScript2ClassDetector;
use ffdec_lib::flash::action::as2::class_detector::path::{
    get_members_path, get_set_members_path, get_without_global,
};
use ffdec_lib::flash::action::model::clauses::class_action_item::ClassActionItem;
use ffdec_lib::flash::action::model::clauses::interface_action_item::InterfaceActionItem;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::extends_implements_items::ExtendsActionItem;
use ffdec_lib::flash::action::model::function_action_item::FunctionActionItem;
use ffdec_lib::flash::action::model::get_member_action_item::GetMemberActionItem;
use ffdec_lib::flash::action::model::get_variable_action_item::GetVariableActionItem;
use ffdec_lib::flash::action::model::new_object_action_item::NewObjectActionItem;
use ffdec_lib::flash::action::model::operand_items::TraceActionItem;
use ffdec_lib::flash::action::model::set_member_action_item::SetMemberActionItem;
use ffdec_lib::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use ffdec_lib::flash::action::model::temporary_register::TemporaryRegister;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::action::swf4::push::{PushValue, RegisterNumber};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::if_item::IfItem;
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

fn guard_if(
    cond_path: &[&str],
    on_true: Vec<Box<dyn GraphTargetItem>>,
) -> Box<dyn GraphTargetItem> {
    Box::new(IfItem::new(
        None,
        None,
        None,
        Box::new(NotItem::new(None, None, None, member_path(cond_path))),
        on_true,
        Vec::new(),
    ))
}

#[test]
fn member_path_helpers() {
    let item = member_path(&["_global", "a", "b"]);
    assert_eq!(
        get_members_path(item.as_ref()),
        Some(vec![
            "_global".to_string(),
            "a".to_string(),
            "b".to_string()
        ])
    );
    let set = set_member(member_path(&["_global", "a"]), "b", dv_str("v"));
    assert_eq!(
        get_set_members_path(set.as_ref()),
        Some(vec![
            "_global".to_string(),
            "a".to_string(),
            "b".to_string()
        ])
    );
    // _global.x -> x (single member), _global.x.y -> x.y.
    let stripped = get_without_global(member_path(&["_global", "a"]).as_ref());
    assert!(
        stripped
            .as_any()
            .downcast_ref::<GetVariableActionItem>()
            .is_some()
    );
    let stripped2 = get_without_global(member_path(&["_global", "a", "b"]).as_ref());
    assert_eq!(
        get_members_path(stripped2.as_ref()),
        Some(vec!["a".to_string(), "b".to_string()])
    );
    // Non-path items are untouched.
    let plain = dv_str("x");
    assert!(
        get_without_global(plain.as_ref())
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some()
    );
}

#[test]
fn variant1_detects_class() {
    // Compiler pattern: _global.My setup guard, then the
    // _global.My.Cls guard whose body registers the
    // constructor, extends, instance/class registers and
    // two traits.
    let setup = guard_if(
        &["_global", "My"],
        vec![set_member(
            get_var("_global"),
            "My",
            Box::new(NewObjectActionItem::new(
                None,
                None,
                dv_str("Object"),
                Vec::new(),
            )),
        )],
    );
    let class_constructor = func("");
    let inner_set = set_member(get_var("My"), "Cls", store_reg(7, func("")));
    let temp_reg = TemporaryRegister::new(7, inner_set);
    let content: Vec<Box<dyn GraphTargetItem>> = vec![
        // _global.My.Cls = <reg 2 = constructor>
        set_member(
            get_member(get_var("_global"), "My"),
            "Cls",
            store_reg(2, class_constructor),
        ),
        // extends Object
        Box::new(ExtendsActionItem::new(
            None,
            None,
            dv_str("ignored"),
            get_var("Object"),
        )),
        // reg1 = tempReg7.prototype
        store_reg(
            1,
            Box::new(GetMemberActionItem::new(
                None,
                None,
                Box::new(temp_reg),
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
    ];
    let class_guard = guard_if(&["_global", "My", "Cls"], content);
    let mut commands: Vec<Box<dyn GraphTargetItem>> = vec![setup, pop_item(), class_guard];

    let variables: HashMap<String, Box<dyn GraphTargetItem>> = HashMap::new();
    ActionScript2ClassDetector::check_class(&HashMap::new(), &mut commands, &variables, "test");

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
    // Constructor first, then the two traits in order.
    assert_eq!(class.traits.len(), 3);
    assert_eq!(class.traits_static, vec![false, true, false]);
    let ctor_key = class.traits[0]
        .0
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .expect("ctor name is direct value");
    assert_eq!(ctor_key.get_as_string().as_deref(), Some("Cls"));
    assert!(class.traits[0].1.is_some());
    let static_key = class.traits[1]
        .0
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .expect("static trait key");
    assert_eq!(static_key.get_as_string().as_deref(), Some("staticMethod"));
}

#[test]
fn variant1_empty_guard_detects_interface() {
    let setup = guard_if(
        &["_global", "My"],
        vec![set_member(
            get_var("_global"),
            "My",
            Box::new(NewObjectActionItem::new(
                None,
                None,
                dv_str("Object"),
                Vec::new(),
            )),
        )],
    );
    let empty_guard = guard_if(&["_global", "My", "MyInterface"], Vec::new());
    let mut commands: Vec<Box<dyn GraphTargetItem>> =
        vec![setup, pop_item(), empty_guard, pop_item()];

    let variables: HashMap<String, Box<dyn GraphTargetItem>> = HashMap::new();
    ActionScript2ClassDetector::check_class(&HashMap::new(), &mut commands, &variables, "test");

    assert_eq!(commands.len(), 1);
    let interface = commands[0]
        .as_any()
        .downcast_ref::<InterfaceActionItem>()
        .expect("interface item detected");
    assert_eq!(
        get_members_path(interface.name.as_ref()),
        Some(vec!["My".to_string(), "MyInterface".to_string()])
    );
    assert!(interface.super_interfaces.is_empty());
}

#[test]
fn no_detection_leaves_commands_unchanged() {
    let mut commands: Vec<Box<dyn GraphTargetItem>> = vec![dv_str("x"), pop_item()];
    let variables: HashMap<String, Box<dyn GraphTargetItem>> = HashMap::new();
    ActionScript2ClassDetector::check_class(&HashMap::new(), &mut commands, &variables, "test");
    assert_eq!(commands.len(), 2);
    assert!(
        commands[0]
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some()
    );
}

#[test]
fn translate_inside_do_init_action_runs_detector_wiring() {
    // Push "x"; Trace; End with insideDoInitAction=true:
    // the detector runs, finds nothing, output keeps Trace.
    let bytes: [u8; 8] = [0x96, 0x03, 0x00, 0x00, b'x', 0x00, 0x26, 0x00];
    let list = read_action_list_from_bytes(&bytes, 4);
    let params = TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action: true,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(list.actions)),
        version: 4,
        static_operation: 0,
        path: "test".to_string(),
        charset: "UTF-8".to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    };
    let ret = match translate_via_graph(&params) {
        Ok((ret, _captured)) => ret,
        Err(failure) => {
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            translate_via_graph(&retry)
                .ok()
                .map_or_else(Vec::new, |(ret, _captured)| ret)
        }
    };
    assert!(ret.iter().any(|item| {
        matches!(item, ffdec_lib::ir::Stmt::Expr(expr) if matches!(&expr.kind, ffdec_lib::ir::ExprKind::Call { callee, .. } if matches!(&callee.kind, ffdec_lib::ir::ExprKind::NameExpr { text, .. } if text.as_ref() == "trace")))
    }));
    assert!(!ret.iter().any(|item| {
        matches!(item, ffdec_lib::ir::Stmt::Expr(expr) if matches!(expr.kind, ffdec_lib::ir::ExprKind::As2Class { .. }))
    }));
}
