// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 misc command model items.

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::start_drag_action_item::StartDragActionItemInputs;
use ffdec_lib::flash::action::model::{
    CallActionItem, CastOpActionItem, CloneSpriteActionItem, DefineLocalActionItem,
    DeleteActionItem, EnumerateActionItem, EvalActionItem, ExtendsActionItem, FSCommand2ActionItem,
    FSCommandActionItem, GetTimeActionItem, GetURL2ActionItem, GetURLActionItem,
    GotoFrame2ActionItem, GotoFrameActionItem, GotoLabelActionItem, ImplementsOpActionItem,
    LoadMovieActionItem, NextFrameActionItem, PlayActionItem, PopActionItem, PrintActionItem,
    RemoveSpriteActionItem, ReturnActionItem, SetTargetActionItem, StartDragActionItem,
    StopActionItem, StrictModeActionItem, TemporaryRegister, TemporaryRegisterMark,
    ThrowActionItem, TraceActionItem, UnLoadMovieNumActionItem, UnresolvedConstantActionItem,
    UnsupportedActionItem, is_set_type_action_item,
};
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::clone_id;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::graph::simple_value::SimpleValue;

fn render(item: &GraphItem) -> String {
    let local_data = LocalDataParts::new();
    let writer = item
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    writer.as_str().to_string()
}

fn int_value(number: i64) -> ItemId {
    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Int(
        number,
    ))))
}

fn str_value(text: &str) -> ItemId {
    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
        text.to_string(),
    ))))
}

#[test]
fn as2_literal_command_items() {
    let next = NextFrameActionItem::new(None, None);
    assert_eq!(render(&GraphItem::from(next.arena_copy())), "nextFrame()");
    assert!(GraphItem::from(next.arena_copy()).has_side_effect());
    assert!(!GraphItem::from(next.arena_copy()).has_return_value());

    let play = PlayActionItem::new(None, None);
    assert_eq!(render(&GraphItem::from(play.arena_copy())), "play()");

    let stop = StopActionItem::new(None, None);
    assert_eq!(render(&GraphItem::from(stop.arena_copy())), "stop()");

    let pop = PopActionItem::new(None, None);
    assert_eq!(render(&GraphItem::from(pop.arena_copy())), "");
    assert!(GraphItem::from(pop.arena_copy()).is_empty());
    assert!(!GraphItem::from(pop.arena_copy()).needs_semicolon());

    let strict = StrictModeActionItem::new(None, None, 1);
    assert_eq!(render(&GraphItem::from(strict.arena_copy())), "#strict;");
    assert!(!GraphItem::from(strict.arena_copy()).needs_semicolon());
    let strict2 = StrictModeActionItem::new(None, None, 2);
    assert_eq!(
        render(&GraphItem::from(strict2.arena_copy())),
        "§§strict(2)"
    );

    let timer = GetTimeActionItem::new(None, None);
    assert_eq!(render(&GraphItem::from(timer.arena_copy())), "getTimer()");
    match GraphItem::from(timer.arena_copy()).get_result() {
        Some(EcmaValue::Number(value)) => {
            assert!(
                (1000.0..11000.0).contains(&value),
                "timer out of range: {value}"
            );
        }
        other => panic!("expected number timer result, got {other:?}"),
    }
}

#[test]
fn as2_value_command_items() {
    let eval = EvalActionItem::new(None, None, str_value("x"));
    assert_eq!(render(&GraphItem::from(eval.arena_copy())), "eval(\"x\")");
    assert!(GraphItem::from(eval.arena_copy()).has_return_value());

    let trace = TraceActionItem::new(None, None, int_value(5));
    assert_eq!(render(&GraphItem::from(trace.arena_copy())), "trace(5)");

    let call = CallActionItem::new(None, None, int_value(2));
    assert_eq!(render(&GraphItem::from(call.arena_copy())), "call(2)");

    let remove = RemoveSpriteActionItem::new(None, None, str_value("mc"));
    assert_eq!(
        render(&GraphItem::from(remove.arena_copy())),
        "removeMovieClip(\"mc\")"
    );

    let return_value = ReturnActionItem::new(None, None, alloc_current(clone_id(int_value(5))));
    assert_eq!(
        render(&GraphItem::from(return_value.arena_copy())),
        "return 5;"
    );
    assert!(GraphItem::from(return_value.arena_copy()).is_compile_time());
    assert!(GraphItem::from(return_value.arena_copy()).has_side_effect());

    let bare_return = ReturnActionItem::with_optional_value(None, None, None);
    assert_eq!(
        render(&GraphItem::from(bare_return.arena_copy())),
        "return;"
    );

    let throw = ThrowActionItem::new(None, None, alloc_current(clone_id(str_value("err"))));
    assert_eq!(
        render(&GraphItem::from(throw.arena_copy())),
        "throw \"err\";"
    );
}

#[test]
fn as2_string_and_goto_items() {
    let goto = GotoFrameActionItem::new(None, None, 4);
    assert_eq!(
        render(&GraphItem::from(goto.arena_copy())),
        "gotoAndStop(5)"
    );

    let label = GotoLabelActionItem::new(None, None, "frame1".to_string());
    assert_eq!(
        render(&GraphItem::from(label.arena_copy())),
        "gotoAndStop(\"frame1\")"
    );

    let goto2 = GotoFrame2ActionItem::new(
        None,
        None,
        alloc_current(clone_id(int_value(3))),
        true,
        true,
        7,
    );
    assert_eq!(
        render(&GraphItem::from(goto2.arena_copy())),
        "gotoAndPlay(7, 3)"
    );

    let url = GetURLActionItem::new(None, None, "http://x".to_string(), String::new());
    assert_eq!(
        render(&GraphItem::from(url.arena_copy())),
        "getURL(\"http://x\")"
    );
    let url_target =
        GetURLActionItem::new(None, None, "http://x".to_string(), "_blank".to_string());
    assert_eq!(
        render(&GraphItem::from(url_target.arena_copy())),
        "getURL(\"http://x\", \"_blank\")"
    );

    let target = SetTargetActionItem::new(None, None, "mc".to_string());
    assert_eq!(
        render(&GraphItem::from(target.arena_copy())),
        "tellTarget(\"mc\")"
    );
}

#[test]
fn as2_load_print_fscommand_items() {
    let get_url2 = GetURL2ActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("u"))),
        alloc_current(clone_id(str_value("t"))),
        1,
    );
    assert_eq!(
        render(&GraphItem::from(get_url2.arena_copy())),
        "getURL(\"u\", \"t\",\"GET\")"
    );

    let load = LoadMovieActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("u"))),
        alloc_current(clone_id(str_value("t"))),
        2,
    );
    assert_eq!(
        render(&GraphItem::from(load.arena_copy())),
        "loadMovie(\"u\", \"t\",\"POST\")"
    );

    let unload = UnLoadMovieNumActionItem::new(None, None, alloc_current(clone_id(int_value(1))));
    assert_eq!(
        render(&GraphItem::from(unload.arena_copy())),
        "unloadMovieNum(1)"
    );

    let print = PrintActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("mc"))),
        alloc_current(clone_id(str_value("bb"))),
    );
    assert_eq!(
        render(&GraphItem::from(print.arena_copy())),
        "print(\"mc\", \"bb\")"
    );

    let clone =
        CloneSpriteActionItem::new(None, None, str_value("src"), str_value("new"), int_value(3));
    assert_eq!(
        render(&GraphItem::from(clone.arena_copy())),
        "duplicateMovieClip(\"new\", \"src\", 3)"
    );

    let fscommand =
        FSCommandActionItem::new(None, None, alloc_current(clone_id(str_value("quit"))), None);
    assert_eq!(
        render(&GraphItem::from(fscommand.arena_copy())),
        "fscommand(\"quit\")"
    );
    let fscommand2 = FSCommand2ActionItem::new(
        None,
        None,
        vec![
            alloc_current(clone_id(str_value("a"))),
            alloc_current(clone_id(int_value(1))),
        ],
    );
    assert_eq!(
        render(&GraphItem::from(fscommand2.arena_copy())),
        "fscommand2(\"a\", 1)"
    );
}

#[test]
fn as2_define_local_delete_enumerate_items() {
    let define = DefineLocalActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("x"))),
        Some(int_value(5)),
    );
    assert_eq!(render(&GraphItem::from(define.arena_copy())), "var x = 5");
    assert!(GraphItem::from(define.arena_copy()).has_side_effect());
    assert!(is_set_type_action_item(alloc_current(Box::new(
        define.arena_copy()
    ))));

    let bare =
        DefineLocalActionItem::new(None, None, alloc_current(clone_id(str_value("y"))), None);
    assert_eq!(render(&GraphItem::from(bare.arena_copy())), "var y");

    let delete = DeleteActionItem::new(None, None, str_value("obj"), str_value("field"));
    assert_eq!(
        render(&GraphItem::from(delete.arena_copy())),
        "delete obj.field"
    );
    assert!(GraphItem::from(delete.arena_copy()).has_return_value());

    let enumerate = EnumerateActionItem::new(None, None, alloc_current(clone_id(str_value("obj"))));
    assert_eq!(
        render(&GraphItem::from(enumerate.arena_copy())),
        "§§enumerate(\"obj\")"
    );
    assert!(!GraphItem::from(enumerate.arena_copy()).has_return_value());
}

#[test]
fn as2_misc_items() {
    let cast = CastOpActionItem::new(None, None, str_value("Number"), int_value(5));
    assert_eq!(render(&GraphItem::from(cast.arena_copy())), "Number(5)");
    assert!(GraphItem::from(cast.arena_copy()).has_return_value());

    let extends = ExtendsActionItem::new(None, None, str_value("Sub"), str_value("Base"));
    assert_eq!(
        render(&GraphItem::from(extends.arena_copy())),
        "\"Sub\" extends Base"
    );

    let implements = ImplementsOpActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("Sub"))),
        vec![
            alloc_current(clone_id(str_value("IA"))),
            alloc_current(clone_id(str_value("IB"))),
        ],
    );
    assert_eq!(
        render(&GraphItem::from(implements.arena_copy())),
        "\"Sub\" implements \"IA\",\"IB\""
    );

    let start_drag = StartDragActionItem::new(
        Some(alloc_current(clone_id(int_value(100)))),
        &StartDragActionItemInputs {
            instruction: None,
            line_start_ins: None,
            target: str_value("mc"),
            lock_center: int_value(1),
            constrain: int_value(0),
            x1: Some(alloc_current(clone_id(int_value(0)))),
            y1: Some(alloc_current(clone_id(int_value(0)))),
            x2: Some(alloc_current(clone_id(int_value(100)))),
        },
    );
    assert_eq!(
        render(&GraphItem::from(start_drag.arena_copy())),
        "startDrag(\"mc\", 1)"
    );
}

#[test]
fn as2_misc_placeholder_items() {
    let constant = UnresolvedConstantActionItem::new_index(3);
    assert_eq!(
        render(&GraphItem::from(constant.arena_copy())),
        "§§constant(3)"
    );
    assert_eq!(
        GraphItem::from(constant.arena_copy()).get_result(),
        Some(EcmaValue::Undefined)
    );
    assert!(GraphItem::from(constant.arena_copy()).is_compile_time());
    assert!(!constant.is_simple_value());

    let unsupported = UnsupportedActionItem::new(None, None, "xyz".to_string());
    assert_eq!(
        render(&GraphItem::from(unsupported.arena_copy())),
        "// Unsupported by decompiler:xyz"
    );

    let temp = TemporaryRegister::new(4, alloc_current(clone_id(int_value(8))));
    assert_eq!(render(&GraphItem::from(temp.arena_copy())), "8");
    assert_eq!(
        GraphItem::from(temp.arena_copy()).get_result(),
        Some(EcmaValue::Number(8.0))
    );
    assert_eq!(temp.get_reg_id(), 4);

    let mark = TemporaryRegisterMark::new(TemporaryRegister::new(
        4,
        alloc_current(clone_id(int_value(8))),
    ));
    assert_eq!(render(&GraphItem::from(mark.arena_copy())), "");
    assert!(GraphItem::from(mark.arena_copy()).is_empty());
}
