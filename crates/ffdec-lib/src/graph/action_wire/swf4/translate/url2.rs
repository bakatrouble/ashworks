// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `ActionGetURL2.translate` (long overload)
//! ported: loadVariables/loadTarget flags, `_levelN`
//! targets, print/fscommand URL schemes.

use crate::graph::action_model::direct_value_action_item::DirectValueActionItem;
use crate::graph::action_model::operations::StringAddActionItem;
use crate::graph::action_wire::swf4::field::ActionGetURL2;
use crate::graph::action_wire::swf4::push::PushValue;
use crate::graph::eval_value::EcmaValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_enum::GraphItem;

use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::{must_current_arena, must_rc};

/// Java `ActionGetURL2.translate` dispatch
/// (loadVariables/loadTarget flags, `_levelN` targets,
/// print/fscommand URL schemes).
pub fn get_url2(
    action: &ActionGetURL2,
    src: Option<SourceId>,
    line: Option<SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    use crate::graph::action_model::{
        LoadMovieActionItem, LoadVariablesActionItem, LoadVariablesNumActionItem,
        UnLoadMovieActionItem,
    };

    let target_string = pop_required(stack);
    let url_string = pop_required(stack);
    let num = get_url2_level(target_string);
    let method = action.send_vars_method;
    if action.load_variables_flag {
        if let Some(level) = num {
            stack.add_to_output(alloc_current(Box::new(LoadVariablesNumActionItem::new(
                src, line, url_string, level, method,
            ))));
        } else {
            stack.add_to_output(alloc_current(Box::new(LoadVariablesActionItem::new(
                src,
                line,
                url_string,
                target_string,
                method,
            ))));
        }
        return;
    }
    if action.load_target_flag {
        let empty_url = must_rc(url_string)
            .as_item::<DirectValueActionItem>()
            .is_some_and(
                |item| matches!(item.get_result(), Some(EcmaValue::Str(text)) if text.is_empty()),
            );
        if empty_url {
            stack.add_to_output(alloc_current(Box::new(UnLoadMovieActionItem::new(
                src,
                line,
                target_string,
            ))));
        } else {
            stack.add_to_output(alloc_current(Box::new(LoadMovieActionItem::new(
                src,
                line,
                url_string,
                target_string,
                method,
            ))));
        }
        return;
    }
    let scheme = url_scheme(url_string);
    get_url2_scheme_dispatch(
        &mut *stack,
        Url2SchemeInputs {
            src,
            line,
            url_string,
            target_string,
            num,
            scheme,
            method,
        },
    );
}

/// Arguments for [`get_url2_scheme_dispatch`].
struct Url2SchemeInputs {
    src: Option<SourceId>,
    line: Option<SourceId>,
    url_string: ItemId,
    target_string: ItemId,
    num: Option<ItemId>,
    scheme: UrlScheme,
    method: i32,
}

/// Scheme dispatch of [`get_url2`].
fn get_url2_scheme_dispatch(stack: &mut TranslateStack, args: Url2SchemeInputs) {
    use crate::graph::action_model::{
        FSCommandActionItem, GetURL2ActionItem, LoadMovieNumActionItem, PrintActionItem,
        PrintAsBitmapActionItem, PrintAsBitmapNumActionItem, PrintNumActionItem,
        UnLoadMovieNumActionItem,
    };

    let Url2SchemeInputs {
        src,
        line,
        url_string,
        target_string,
        num,
        scheme,
        method,
    } = args;
    if let Some(level) = num {
        if scheme.do_unload() {
            stack.add_to_output(alloc_current(Box::new(UnLoadMovieNumActionItem::new(
                src, line, level,
            ))));
        } else if scheme.do_print() {
            stack.add_to_output(alloc_current(Box::new(PrintNumActionItem::new(
                src,
                line,
                level,
                scheme.print_type.unwrap_or_else(|| {
                    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Null)))
                }),
            ))));
        } else if scheme.do_print_bitmap() {
            stack.add_to_output(alloc_current(Box::new(PrintAsBitmapNumActionItem::new(
                src,
                line,
                level,
                scheme.print_type.unwrap_or_else(|| {
                    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Null)))
                }),
            ))));
        } else {
            stack.add_to_output(alloc_current(Box::new(LoadMovieNumActionItem::new(
                src, line, url_string, level, method,
            ))));
        }
    } else if scheme.do_print() {
        stack.add_to_output(alloc_current(Box::new(PrintActionItem::new(
            src,
            line,
            target_string,
            scheme.print_type.unwrap_or_else(|| {
                alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Null)))
            }),
        ))));
    } else if scheme.do_print_bitmap() {
        stack.add_to_output(alloc_current(Box::new(PrintAsBitmapActionItem::new(
            src,
            line,
            target_string,
            scheme.print_type.unwrap_or_else(|| {
                alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Null)))
            }),
        ))));
    } else if scheme.do_fscommand() {
        stack.add_to_output(alloc_current(Box::new(FSCommandActionItem::new(
            src,
            line,
            url_string,
            Some(target_string),
        ))));
    } else {
        stack.add_to_output(alloc_current(Box::new(GetURL2ActionItem::new(
            src,
            line,
            url_string,
            target_string,
            method,
        ))));
    }
}

/// `_levelN` target detection of [`get_url2`].
fn get_url2_level(target_string: ItemId) -> Option<ItemId> {
    let mut num: Option<ItemId> = None;
    if with_item(target_string, GraphItem::is_compile_time).unwrap_or_default()
        && let Some(EcmaValue::Str(tar)) =
            with_item(target_string, GraphItem::get_result).unwrap_or_default()
        && let Some(rest) = tar.strip_prefix("_level")
        && let Ok(level) = rest.parse::<i64>()
    {
        num = Some(alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Int(level),
        ))));
    }
    if num.is_none()
        && let Some(add) = must_rc(target_string).as_item::<StringAddActionItem>()
        && with_item(add.binary_base().left_side, GraphItem::is_compile_time).unwrap_or_default()
        && let Some(EcmaValue::Str(tar)) =
            with_item(add.binary_base().left_side, GraphItem::get_result).unwrap_or_default()
        && tar == "_level"
    {
        num = Some(add.binary_base().right_side);
    }
    num
}

struct UrlScheme {
    print_type: Option<ItemId>,
    flags: u8,
}

impl UrlScheme {
    const PRINT: u8 = 1 << 0;
    const PRINT_BITMAP: u8 = 1 << 1;
    const FSCOMMAND: u8 = 1 << 2;
    const UNLOAD: u8 = 1 << 3;

    fn do_print(&self) -> bool {
        self.flags & Self::PRINT != 0
    }

    fn do_print_bitmap(&self) -> bool {
        self.flags & Self::PRINT_BITMAP != 0
    }

    fn do_fscommand(&self) -> bool {
        self.flags & Self::FSCOMMAND != 0
    }

    fn do_unload(&self) -> bool {
        self.flags & Self::UNLOAD != 0
    }
}

fn url_scheme(url_string: ItemId) -> UrlScheme {
    use crate::graph::action_model::operations::StringAddActionItem;
    use crate::graph::eval_value::EcmaValue;
    use crate::graph::item_enum::GraphItem;

    let url_rc = must_rc(url_string);
    let url_string_item = &*url_rc;
    let replace_url = |item: ItemId| {
        must_current_arena()
            .borrow_mut()
            .share_into(url_string, item);
    };
    let mut scheme = UrlScheme {
        print_type: None,
        flags: 0,
    };
    if url_string_item.is_compile_time()
        && let Some(EcmaValue::Str(url)) = url_string_item.get_result()
    {
        if url.is_empty() {
            scheme.flags |= UrlScheme::UNLOAD;
        } else if let Some(rest) = url.strip_prefix("print:#") {
            scheme.print_type = Some(alloc_current(Box::new(DirectValueActionItem::new_value(
                PushValue::Str(rest.to_string()),
            ))));
            scheme.flags |= UrlScheme::PRINT;
        } else if let Some(rest) = url.strip_prefix("printasbitmap:#") {
            scheme.print_type = Some(alloc_current(Box::new(DirectValueActionItem::new_value(
                PushValue::Str(rest.to_string()),
            ))));
            scheme.flags |= UrlScheme::PRINT_BITMAP;
        } else if let Some(rest) = url.strip_prefix("FSCommand:") {
            replace_url(alloc_current(Box::new(DirectValueActionItem::new_value(
                PushValue::Str(rest.to_string()),
            ))));
            scheme.flags |= UrlScheme::FSCOMMAND;
        } else if url == "print:" {
            scheme.print_type = Some(alloc_current(Box::new(DirectValueActionItem::new_value(
                PushValue::Str("bmovie".to_string()),
            ))));
            scheme.flags |= UrlScheme::PRINT;
        } else if url == "printasbitmap:" {
            scheme.print_type = Some(alloc_current(Box::new(DirectValueActionItem::new_value(
                PushValue::Str("bmovie".to_string()),
            ))));
            scheme.flags |= UrlScheme::PRINT_BITMAP;
        }
    } else if let Some(add) = url_string_item.as_item::<StringAddActionItem>()
        && with_item(add.binary_base().left_side, GraphItem::is_compile_time).unwrap_or_default()
        && let Some(EcmaValue::Str(prefix)) =
            with_item(add.binary_base().left_side, GraphItem::get_result).unwrap_or_default()
    {
        match prefix.as_str() {
            "print:#" => {
                scheme.print_type = Some(add.binary_base().right_side);
                scheme.flags |= UrlScheme::PRINT;
                replace_url(alloc_current(Box::new(DirectValueActionItem::new_value(
                    PushValue::Null,
                ))));
            }
            "printasbitmap:#" => {
                scheme.print_type = Some(add.binary_base().right_side);
                scheme.flags |= UrlScheme::PRINT_BITMAP;
                replace_url(alloc_current(Box::new(DirectValueActionItem::new_value(
                    PushValue::Null,
                ))));
            }
            "FSCommand:" => {
                replace_url(add.binary_base().right_side);
                scheme.flags |= UrlScheme::FSCOMMAND;
            }
            _ => {}
        }
    }
    scheme
}
