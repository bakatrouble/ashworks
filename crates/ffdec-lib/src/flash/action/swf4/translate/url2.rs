// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `ActionGetURL2.translate` (long overload)
//! ported: loadVariables/loadTarget flags, `_levelN`
//! targets, print/fscommand URL schemes.

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::operations::StringAddActionItem;
use crate::flash::action::swf4::field::ActionGetURL2;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;

/// Java `ActionGetURL2.translate` dispatch
/// (loadVariables/loadTarget flags, `_levelN` targets,
/// print/fscommand URL schemes).
#[expect(
    clippy::too_many_lines,
    reason = "Java translate body ported as written"
)]
pub fn get_url2(
    action: &ActionGetURL2,
    src: Option<Rc<dyn GraphSourceItem>>,
    line: Option<Rc<dyn GraphSourceItem>>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    use crate::flash::action::model::{
        FSCommandActionItem, GetURL2ActionItem, LoadMovieActionItem, LoadMovieNumActionItem,
        LoadVariablesActionItem, LoadVariablesNumActionItem, PrintActionItem,
        PrintAsBitmapActionItem, PrintAsBitmapNumActionItem, PrintNumActionItem,
        UnLoadMovieActionItem, UnLoadMovieNumActionItem,
    };

    let target_string = pop_required(stack);
    let mut url_string = pop_required(stack);
    // `_levelN` target detection.
    let mut num: Option<Box<dyn GraphTargetItem>> = None;
    if target_string.is_compile_time()
        && let Some(EcmaValue::Str(tar)) = target_string.get_result()
        && let Some(rest) = tar.strip_prefix("_level")
        && let Ok(level) = rest.parse::<i64>()
    {
        num = Some(Box::new(DirectValueActionItem::new_value(PushValue::Int(
            level,
        ))));
    }
    if num.is_none()
        && let Some(add) = target_string.as_any().downcast_ref::<StringAddActionItem>()
        && crate::graph::item_arena::with_item(add.binary_base().left_side, |item| {
            item.is_compile_time()
        })
        .unwrap_or_default()
        && let Some(EcmaValue::Str(tar)) =
            crate::graph::item_arena::with_item(add.binary_base().left_side, |item| {
                item.get_result()
            })
            .unwrap_or_default()
        && tar == "_level"
    {
        num = Some(crate::graph::item_arena::clone_id(
            add.binary_base().right_side,
        ));
    }
    let method = action.send_vars_method;
    if action.load_variables_flag {
        if let Some(level) = num {
            stack.add_to_output(Box::new(LoadVariablesNumActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(url_string),
                crate::graph::item_arena::alloc_current(level),
                method,
            )));
        } else {
            stack.add_to_output(Box::new(LoadVariablesActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(url_string),
                crate::graph::item_arena::alloc_current(target_string),
                method,
            )));
        }
        return;
    }
    if action.load_target_flag {
        let empty_url = url_string
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some_and(
                |item| matches!(item.get_result(), Some(EcmaValue::Str(text)) if text.is_empty()),
            );
        if empty_url {
            stack.add_to_output(Box::new(UnLoadMovieActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(target_string),
            )));
        } else {
            stack.add_to_output(Box::new(LoadMovieActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(url_string),
                crate::graph::item_arena::alloc_current(target_string),
                method,
            )));
        }
        return;
    }
    let scheme = url_scheme(&mut url_string);
    if let Some(level) = num {
        if scheme.do_unload {
            stack.add_to_output(Box::new(UnLoadMovieNumActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(level),
            )));
        } else if scheme.do_print {
            stack.add_to_output(Box::new(PrintNumActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(level),
                crate::graph::item_arena::alloc_current(scheme.print_type.unwrap_or_else(|| {
                    Box::new(DirectValueActionItem::new_value(PushValue::Null))
                })),
            )));
        } else if scheme.do_print_bitmap {
            stack.add_to_output(Box::new(PrintAsBitmapNumActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(level),
                crate::graph::item_arena::alloc_current(scheme.print_type.unwrap_or_else(|| {
                    Box::new(DirectValueActionItem::new_value(PushValue::Null))
                })),
            )));
        } else {
            stack.add_to_output(Box::new(LoadMovieNumActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(url_string),
                crate::graph::item_arena::alloc_current(level),
                method,
            )));
        }
    } else if scheme.do_print {
        stack.add_to_output(Box::new(PrintActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(target_string),
            crate::graph::item_arena::alloc_current(
                scheme
                    .print_type
                    .unwrap_or_else(|| Box::new(DirectValueActionItem::new_value(PushValue::Null))),
            ),
        )));
    } else if scheme.do_print_bitmap {
        stack.add_to_output(Box::new(PrintAsBitmapActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(target_string),
            crate::graph::item_arena::alloc_current(
                scheme
                    .print_type
                    .unwrap_or_else(|| Box::new(DirectValueActionItem::new_value(PushValue::Null))),
            ),
        )));
    } else if scheme.do_fscommand {
        stack.add_to_output(Box::new(FSCommandActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(url_string),
            Some(crate::graph::item_arena::alloc_current(target_string)),
        )));
    } else {
        stack.add_to_output(Box::new(GetURL2ActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(url_string),
            crate::graph::item_arena::alloc_current(target_string),
            method,
        )));
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "Java carries the four independent scheme flags as locals"
)]
struct UrlScheme {
    print_type: Option<Box<dyn GraphTargetItem>>,
    do_print: bool,
    do_print_bitmap: bool,
    do_fscommand: bool,
    do_unload: bool,
}

fn url_scheme(url_string: &mut Box<dyn GraphTargetItem>) -> UrlScheme {
    use crate::flash::EcmaValue;
    use crate::flash::action::model::operations::StringAddActionItem;
    let mut scheme = UrlScheme {
        print_type: None,
        do_print: false,
        do_print_bitmap: false,
        do_fscommand: false,
        do_unload: false,
    };
    if url_string.is_compile_time()
        && let Some(EcmaValue::Str(url)) = url_string.get_result()
    {
        if url.is_empty() {
            scheme.do_unload = true;
        } else if let Some(rest) = url.strip_prefix("print:#") {
            scheme.print_type = Some(Box::new(DirectValueActionItem::new_value(PushValue::Str(
                rest.to_string(),
            ))));
            scheme.do_print = true;
        } else if let Some(rest) = url.strip_prefix("printasbitmap:#") {
            scheme.print_type = Some(Box::new(DirectValueActionItem::new_value(PushValue::Str(
                rest.to_string(),
            ))));
            scheme.do_print_bitmap = true;
        } else if let Some(rest) = url.strip_prefix("FSCommand:") {
            *url_string = Box::new(DirectValueActionItem::new_value(PushValue::Str(
                rest.to_string(),
            )));
            scheme.do_fscommand = true;
        } else if url == "print:" {
            scheme.print_type = Some(Box::new(DirectValueActionItem::new_value(PushValue::Str(
                "bmovie".to_string(),
            ))));
            scheme.do_print = true;
        } else if url == "printasbitmap:" {
            scheme.print_type = Some(Box::new(DirectValueActionItem::new_value(PushValue::Str(
                "bmovie".to_string(),
            ))));
            scheme.do_print_bitmap = true;
        }
    } else if let Some(add) = url_string.as_any().downcast_ref::<StringAddActionItem>()
        && crate::graph::item_arena::with_item(add.binary_base().left_side, |item| {
            item.is_compile_time()
        })
        .unwrap_or_default()
        && let Some(EcmaValue::Str(prefix)) =
            crate::graph::item_arena::with_item(add.binary_base().left_side, |item| {
                item.get_result()
            })
            .unwrap_or_default()
    {
        match prefix.as_str() {
            "print:#" => {
                scheme.print_type = Some(crate::graph::item_arena::clone_id(
                    add.binary_base().right_side,
                ));
                scheme.do_print = true;
                *url_string = Box::new(DirectValueActionItem::new_value(PushValue::Null));
            }
            "printasbitmap:#" => {
                scheme.print_type = Some(crate::graph::item_arena::clone_id(
                    add.binary_base().right_side,
                ));
                scheme.do_print_bitmap = true;
                *url_string = Box::new(DirectValueActionItem::new_value(PushValue::Null));
            }
            "FSCommand:" => {
                *url_string = crate::graph::item_arena::clone_id(add.binary_base().right_side);
                scheme.do_fscommand = true;
            }
            _ => {}
        }
    }
    scheme
}
