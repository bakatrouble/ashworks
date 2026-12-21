// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 misc command model items.

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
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
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::simple_value::SimpleValue;

fn render(item: &dyn GraphTargetItem) -> String {
    let local_data = LocalData::new();
    let writer = item.tokens(&local_data).render_as3();
    writer.as_str().to_string()
}

fn int_value(number: i64) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Int(number),
    )))
}

fn str_value(text: &str) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Str(text.to_string()),
    )))
}

#[test]
fn as2_literal_command_items() {
    let next = NextFrameActionItem::new(None, None);
    assert_eq!(render(&next), "nextFrame()");
    assert!(next.has_side_effect());
    assert!(!next.has_return_value());

    let play = PlayActionItem::new(None, None);
    assert_eq!(render(&play), "play()");

    let stop = StopActionItem::new(None, None);
    assert_eq!(render(&stop), "stop()");

    let pop = PopActionItem::new(None, None);
    assert_eq!(render(&pop), "");
    assert!(pop.is_empty());
    assert!(!pop.needs_semicolon());

    let strict = StrictModeActionItem::new(None, None, 1);
    assert_eq!(render(&strict), "#strict");
    assert!(!strict.needs_semicolon());
    let strict2 = StrictModeActionItem::new(None, None, 2);
    assert_eq!(render(&strict2), "§§strict(2)");

    let timer = GetTimeActionItem::new(None, None);
    assert_eq!(render(&timer), "getTimer()");
    match timer.get_result() {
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
    let eval = EvalActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::clone_id(str_value("x")),
    );
    assert_eq!(render(&eval), "eval(\"x\")");
    assert!(eval.has_return_value());

    let trace = TraceActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::clone_id(int_value(5)),
    );
    assert_eq!(render(&trace), "trace(5)");

    let call = CallActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::clone_id(int_value(2)),
    );
    assert_eq!(render(&call), "call(2)");

    let remove = RemoveSpriteActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::clone_id(str_value("mc")),
    );
    assert_eq!(render(&remove), "removeMovieClip(\"mc\")");

    let return_value = ReturnActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(5),
        )),
    );
    assert_eq!(render(&return_value), "return 5");
    assert!(return_value.is_compile_time());
    assert!(return_value.has_side_effect());

    let bare_return = ReturnActionItem::with_optional_value(None, None, None);
    assert_eq!(render(&bare_return), "return");

    let throw = ThrowActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("err"),
        )),
    );
    assert_eq!(render(&throw), "throw \"err\"");
}

#[test]
fn as2_string_and_goto_items() {
    let goto = GotoFrameActionItem::new(None, None, 4);
    assert_eq!(render(&goto), "gotoAndStop(5)");

    let label = GotoLabelActionItem::new(None, None, "frame1".to_string());
    assert_eq!(render(&label), "gotoAndStop(\"frame1\")");

    let goto2 = GotoFrame2ActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(3),
        )),
        true,
        true,
        7,
    );
    assert_eq!(render(&goto2), "gotoAndPlay(7, 3)");

    let url = GetURLActionItem::new(None, None, "http://x".to_string(), String::new());
    assert_eq!(render(&url), "getURL(\"http://x\")");
    let url_target =
        GetURLActionItem::new(None, None, "http://x".to_string(), "_blank".to_string());
    assert_eq!(render(&url_target), "getURL(\"http://x\", \"_blank\")");

    let target = SetTargetActionItem::new(None, None, "mc".to_string());
    assert_eq!(render(&target), "tellTarget(\"mc\")");
}

#[test]
fn as2_load_print_fscommand_items() {
    let get_url2 = GetURL2ActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("u"),
        )),
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("t"),
        )),
        1,
    );
    assert_eq!(render(&get_url2), "getURL(\"u\",\"t\",\"GET\")");

    let load = LoadMovieActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("u"),
        )),
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("t"),
        )),
        2,
    );
    assert_eq!(render(&load), "loadMovie(\"u\",\"t\",\"POST\")");

    let unload = UnLoadMovieNumActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(1),
        )),
    );
    assert_eq!(render(&unload), "unloadMovieNum(1)");

    let print = PrintActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("mc"),
        )),
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("bb"),
        )),
    );
    assert_eq!(render(&print), "print(\"mc\",\"bb\")");

    let clone =
        CloneSpriteActionItem::new(None, None, str_value("src"), str_value("new"), int_value(3));
    assert_eq!(render(&clone), "duplicateMovieClip(\"new\",\"src\",3)");

    let fscommand = FSCommandActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("quit"),
        )),
        None,
    );
    assert_eq!(render(&fscommand), "fscommand(\"quit\")");
    let fscommand2 = FSCommand2ActionItem::new(
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                str_value("a"),
            )),
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(1),
            )),
        ],
    );
    assert_eq!(render(&fscommand2), "fscommand2(\"a\",1)");
}

#[test]
fn as2_define_local_delete_enumerate_items() {
    let define = DefineLocalActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("x"),
        )),
        Some(ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(5)),
        )),
    );
    assert_eq!(render(&define), "var x = 5");
    assert!(define.has_side_effect());
    assert!(is_set_type_action_item(&define));

    let bare = DefineLocalActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("y"),
        )),
        None,
    );
    assert_eq!(render(&bare), "var y");

    let delete = DeleteActionItem::new(None, None, str_value("obj"), str_value("field"));
    assert_eq!(render(&delete), "delete obj.field");
    assert!(delete.has_return_value());

    let enumerate = EnumerateActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("obj"),
        )),
    );
    assert_eq!(render(&enumerate), "§§enumerate(\"obj\")");
    assert!(!enumerate.has_return_value());
}

#[test]
fn as2_misc_items() {
    let cast = CastOpActionItem::new(None, None, str_value("Number"), int_value(5));
    assert_eq!(render(&cast), "Number(5)");
    assert!(cast.has_return_value());

    let extends = ExtendsActionItem::new(None, None, str_value("Sub"), str_value("Base"));
    assert_eq!(render(&extends), "\"Sub\" extends Base");

    let implements = ImplementsOpActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("Sub"),
        )),
        vec![
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                str_value("IA"),
            )),
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                str_value("IB"),
            )),
        ],
    );
    assert_eq!(render(&implements), "\"Sub\" implements \"IA\",\"IB\"");

    let start_drag = StartDragActionItem::new(
        None,
        None,
        str_value("mc"),
        int_value(1),
        int_value(0),
        Some(ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(0)),
        )),
        Some(ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(0)),
        )),
        Some(ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(100)),
        )),
        Some(ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(100)),
        )),
    );
    assert_eq!(render(&start_drag), "startDrag(\"mc\",1)");
}

#[test]
fn as2_misc_placeholder_items() {
    let constant = UnresolvedConstantActionItem::new_index(3);
    assert_eq!(render(&constant), "§§constant(3)");
    assert_eq!(constant.get_result(), Some(EcmaValue::Undefined));
    assert!(constant.is_compile_time());
    assert!(!constant.is_simple_value());

    let unsupported = UnsupportedActionItem::new(None, None, "xyz".to_string());
    assert_eq!(render(&unsupported), "// Unsupported by decompiler:xyz");

    let temp = TemporaryRegister::new(
        4,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(8),
        )),
    );
    assert_eq!(render(&temp), "8");
    assert_eq!(temp.get_result(), Some(EcmaValue::Number(8.0)));
    assert_eq!(temp.get_reg_id(), 4);

    let mark = TemporaryRegisterMark::new(TemporaryRegister::new(
        4,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(8),
        )),
    ));
    assert_eq!(render(&mark), "");
    assert!(mark.is_empty());
}
