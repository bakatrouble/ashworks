// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helper functions of `GraphTargetItem` (split of
//! `GraphTargetItem.java` at the free-function seam):
//! `simplifySomething`, `objectsValueEquals`, `appendCommands` /
//! `appendBlock`, `toStringSemicoloned`.

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;

/// Java `GraphTargetItem.objectsValueEquals` for two items
/// (null handling at call sites via `Option`).
pub fn objects_value_equals(a: &dyn GraphTargetItem, b: &dyn GraphTargetItem) -> bool {
    a.value_equals(b)
}

/// Whether two item references denote the same object
/// (Java `==`): data-pointer compare (see the AVM2
/// identity-walk note on fat pointers).
#[must_use]
pub fn same_item_object(a: &dyn GraphTargetItem, b: &dyn GraphTargetItem) -> bool {
    std::ptr::from_ref(a).cast::<()>() == std::ptr::from_ref(b).cast::<()>()
}

/// Java `GraphTargetItem.checkDup`.
pub fn check_dup(
    stack: &mut crate::graph::translate_stack::TranslateStack,
    output: &mut Vec<Box<dyn GraphTargetItem>>,
    dup_source: &dyn GraphTargetItem,
    dup: &dyn GraphTargetItem,
) {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;

    if output.is_empty() {
        return;
    }
    if output
        .last()
        .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())
        .is_none()
    {
        return;
    }
    let dup_source = super::target_base::not_coerced_no_dup_ref(dup_source);
    let Some(ds) = dup_source.as_any().downcast_ref::<DuplicateSourceItem>() else {
        return;
    };
    let dup = super::target_base::not_coerced_no_dup_ref(dup);
    let Some(d) = dup.as_any().downcast_ref::<DuplicateItem>() else {
        return;
    };
    let Some(st) = output
        .last()
        .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())
    else {
        return;
    };
    if ds.temp_index != d.temp_index || d.temp_index != st.temp_index {
        return;
    }
    output.pop();
    stack.move_to_stack(output);
}

/// Java `GraphTargetItem.checkDup2`: `-2` no duplicate,
/// `-1` identical items, otherwise the temp index.
pub fn check_dup2(
    item1: &dyn GraphTargetItem,
    item2: &dyn GraphTargetItem,
    output: &mut Vec<Box<dyn GraphTargetItem>>,
    stack: &mut crate::graph::translate_stack::TranslateStack,
) -> i32 {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::has_temp_index::temp_index_of;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;

    if same_item_object(item1, item2) {
        return -1;
    }
    let pair = (
        item1
            .as_any()
            .downcast_ref::<DuplicateSourceItem>()
            .is_some()
            && item2.as_any().downcast_ref::<DuplicateItem>().is_some(),
        item1.as_any().downcast_ref::<DuplicateItem>().is_some()
            && item2
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .is_some(),
    );
    if !pair.0 && !pair.1 {
        return -2;
    }
    let Some(temp) = temp_index_of(item1) else {
        return -2;
    };
    if temp_index_of(item2) != Some(temp) {
        return -2;
    }
    if let Some(st) = output
        .last()
        .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())
        && st.temp_index == temp
    {
        output.pop();
        stack.move_to_stack(output);
    }
    temp
}

/// Java `GraphTargetItem.simplifySomething`: simplifies a
/// compile-time item to its dialect's literal item under the
/// implicit coerce. Null dialect or null result keeps the item
/// (Java `valToItem(null)` outcomes are dialect-specific and land
/// with the dialect impls).
#[allow(
    clippy::nonminimal_bool,
    reason = "Java condition ported as written (simplifySomething)"
)]
pub fn simplify_something(
    item: &dyn GraphTargetItem,
    implicit_coerce: &str,
) -> Box<dyn GraphTargetItem> {
    // FLEX-265: delegate to the owned core (one
    // clone total instead of trait-default clone +
    // keep-path clone).
    simplify_owned(item.clone_box(), implicit_coerce)
}

/// Owned core of `simplify_something`: keep-item
/// paths return the box unchanged (no clone).
#[allow(
    clippy::nonminimal_bool,
    reason = "Java condition ported as written (simplifySomething)"
)]
#[must_use]
pub fn simplify_owned(
    item: Box<dyn GraphTargetItem>,
    implicit_coerce: &str,
) -> Box<dyn GraphTargetItem> {
    use crate::flash::EcmaValue;
    if item.is_simple_value() && implicit_coerce.is_empty() {
        return item;
    }
    if !item.is_compile_time() && !(!implicit_coerce.is_empty() && item.is_converted_compile_time())
    {
        return item;
    }
    let Some(result) = item.get_result() else {
        return item;
    };
    let converted = match implicit_coerce {
        "String" => EcmaValue::Str(result.to_string_value()),
        "Number" => EcmaValue::Number(result.to_number()),
        "int" => EcmaValue::Number(f64::from(result.to_int32())),
        "Boolean" => EcmaValue::Bool(result.to_boolean()),
        _ => result,
    };
    match &item.base().dialect {
        Some(dialect) => {
            let converted_item = dialect.val_to_item(&converted);
            dialect.copy_coerce(&*item, converted_item)
        }
        None => item,
    }
}

/// Java `GraphTargetItem.toStringSemicoloned` core: `appendTry`
/// plus `;` when needed (offset/highlight bracketing deferred
/// with the highlighted-writer slice).
pub fn to_string_semicoloned(
    item: &dyn GraphTargetItem,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
) {
    item.to_string_with(writer, local_data, "", false);
    if item.needs_semicolon() {
        writer.append(";");
    }
}

/// Java `GraphTargetItem.appendCommands` (line-info placement is
/// disabled in Java — `useLineInfo = false` — ported as written).
#[allow(
    clippy::nonminimal_bool,
    reason = "Java condition ported as written (appendCommands, useLineInfo=false)"
)]
pub fn append_commands(
    prev_line_item: Option<&dyn GraphTargetItem>,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
    commands: &[Box<dyn GraphTargetItem>],
    as_block: bool,
) {
    let use_line_info = false;
    let mut prev_line = prev_line_item.map_or(0, GraphTargetItem::get_line);
    if as_block {
        writer.start_block();
    }
    let mut first = true;
    let mut prev_comment = String::new();
    for ti in commands {
        if !ti.is_empty() {
            let ti_line = ti.get_line();
            if !first
                && (!use_line_info
                    || ti_line < 1
                    || prev_line < 1
                    || (prev_line >= 1 && prev_line != ti_line))
            {
                if !prev_comment.is_empty() {
                    writer.append(" //");
                    writer.append(&prev_comment);
                }
                writer.new_line();
            } else if !prev_comment.is_empty() {
                let comment = format!(" /*{prev_comment} */ ");
                writer.append(&comment);
            }
            prev_line = ti_line;
            first = false;
            to_string_semicoloned(ti.as_ref(), writer, local_data);
            prev_comment.clone_from(&ti.base().comment);
        }
    }
    if !prev_comment.is_empty() {
        writer.append(" //");
        writer.append(&prev_comment);
    }
    if as_block {
        if !first {
            writer.new_line();
        }
        writer.end_block();
    }
}

/// Java `GraphTargetItem.appendBlock`.
pub fn append_block(
    prev_line_item: Option<&dyn GraphTargetItem>,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
    commands: &[Box<dyn GraphTargetItem>],
) {
    append_commands(prev_line_item, writer, local_data, commands, true);
}

/// Identity key of a target item (Java `LinkedIdentityHashSet`
/// membership): the data pointer of the trait object.
fn item_data_key(item: &dyn GraphTargetItem) -> usize {
    std::ptr::addr_of!(*item).cast::<()>() as usize
}

/// Visitor adapter for `visit_recursively` (Java anonymous
/// `AbstractGraphTargetVisitor` in `visitRecursively`).
struct RecursiveRec<'a> {
    visitor: &'a mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    visited: Vec<usize>,
}

impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface
    for RecursiveRec<'_>
{
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        let key = item_data_key(item);
        if !self.visited.contains(&key) {
            self.visited.push(key);
            if self.visitor.visit(item) {
                item.visit_children(self);
            }
        }
        true
    }
}

/// Java final `visitRecursively`: `this` itself is not offered to
/// the visitor (only descendants, via `visit`); an item is
/// recursed into only when the visitor returns true.
pub fn visit_recursively(
    item: &dyn GraphTargetItem,
    visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
) {
    let mut rec = RecursiveRec {
        visitor,
        visited: Vec::new(),
    };
    item.visit_children(&mut rec);
}

/// Visitor adapter for `visit_recursively_no_block` (Java
/// anonymous visitor maintaining the parent stack there).
struct NoBlockRec<'a> {
    visitor: &'a mut dyn crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface,
    visited: Vec<usize>,
    stack: Vec<Box<dyn GraphTargetItem>>,
}

impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for NoBlockRec<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        let key = item_data_key(item);
        if !self.visited.contains(&key) {
            self.visited.push(key);
            self.visitor.visit(item, &self.stack);
            self.stack.push(item.clone_box());
            item.visit_children_no_block(self);
            self.stack.pop();
        }
        true
    }
}

/// Java final `visitRecursivelyNoBlock`: parent stack starts as
/// `[this]` (here a clone of it; Java holds the live item) and
/// tracks the current ancestor chain.
pub fn visit_recursively_no_block(
    item: &dyn GraphTargetItem,
    visitor: &mut dyn crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface,
) {
    let mut rec = NoBlockRec {
        visitor,
        visited: Vec::new(),
        stack: vec![item.clone_box()],
    };
    item.visit_children_no_block(&mut rec);
}

/// Java `getAllSubItems`: every item `visit` reaches, clones
/// collected in visit order (duplicates kept, as Java's list).
pub fn get_all_sub_items(item: &dyn GraphTargetItem) -> Vec<Box<dyn GraphTargetItem>> {
    struct Collect(Vec<Box<dyn GraphTargetItem>>);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Collect {
        fn visit(&mut self, visited: &dyn GraphTargetItem) -> bool {
            self.0.push(visited.clone_box());
            true
        }
    }
    let mut collect = Collect(Vec::new());
    item.visit_children(&mut collect);
    collect.0
}

/// Java `getAllSubItemsRecursively`: identity-deduplicated
/// descendants in first-visit order (Java `Set`).
pub fn get_all_sub_items_recursively(item: &dyn GraphTargetItem) -> Vec<Box<dyn GraphTargetItem>> {
    struct Collect(Vec<Box<dyn GraphTargetItem>>);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Collect {
        fn visit(&mut self, visited: &dyn GraphTargetItem) -> bool {
            self.0.push(visited.clone_box());
            true
        }
    }
    let mut collect = Collect(Vec::new());
    visit_recursively(item, &mut collect);
    collect.0
}

/// One merge input for `to_source_merge` (Java `Object... tar`
/// adapter: a target item, a source item, or a homogeneous list
/// of either — Java also admits mixed lists; split those at the
/// call site).
pub enum ToSourceInput<'a> {
    /// Single target item.
    Item(&'a dyn GraphTargetItem),
    /// Single source item.
    Source(std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>),
    /// List of target items.
    Items(&'a [Box<dyn GraphTargetItem>]),
    /// List of source items.
    Sources(&'a [std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>]),
}

/// Java static `GraphTargetItem.toSourceMerge`.
pub fn to_source_merge(
    local_data: &mut crate::flash::source_generator_local_data::SourceGeneratorLocalData,
    generator: &mut dyn crate::graph::source_generator::SourceGenerator,
    inputs: &[ToSourceInput<'_>],
) -> Result<
    Vec<std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
    crate::graph::compilation_exception::CompilationException,
> {
    let mut ret: Vec<std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>> =
        Vec::new();
    for input in inputs {
        match input {
            ToSourceInput::Item(item) => {
                ret.extend(item.to_source(local_data, generator)?);
            }
            ToSourceInput::Source(source) => {
                ret.push(source.clone());
            }
            ToSourceInput::Items(items) => {
                for item in *items {
                    ret.extend(item.to_source(local_data, generator)?);
                }
            }
            ToSourceInput::Sources(sources) => {
                ret.extend(sources.iter().cloned());
            }
        }
    }
    Ok(ret)
}
