// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.GraphTargetItem`:
//! the [`GraphTargetItem`] trait (Java defaults verified).
//! Tree operations (`appendTry`, visitors, `toSource`) delegate
//! to the `defaults`/`helpers`/`append_try` submodules.

use std::rc::Rc;

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::source_generator::SourceGenerator;

pub mod defaults;
pub mod precedence;
pub mod target_base;
pub mod token_helpers;

pub use precedence::*;

pub use target_base::TargetBase;

/// Graph target item (Java abstract class `GraphTargetItem`).
pub trait GraphTargetItem: SimpleValue + std::fmt::Debug {
    /// Concrete type as `Any` (Java `getClass()` checks).
    fn as_any(&self) -> &dyn std::any::Any;

    /// Concrete type as mutable `Any`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Whether this item has side effects (Java `hasSideEffect()`).
    fn has_side_effect(&self) -> bool {
        false
    }

    /// First graph part (Java `getFirstPart()`).
    fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
        defaults::first_part(self)
    }

    /// Java `equals` (default: identity).
    fn item_equals(&self, _other: &dyn GraphTargetItem) -> bool {
        false
    }

    /// Java `valueEquals` (default delegates to `equals`).
    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        self.item_equals(other)
    }

    /// Whether this item is an `Rc`-shared carrier (`SharedItem`).
    fn is_shared_carrier(&self) -> bool {
        false
    }

    /// Shared pointee `Rc` for carrier flattening.
    fn shared_inner_rc(&self) -> Option<Rc<dyn GraphTargetItem>> {
        None
    }

    /// Shared base state (Java base-class fields).
    fn base(&self) -> &TargetBase;
    /// Mutable shared base state.
    fn base_mut(&mut self) -> &mut TargetBase;

    /// Appends this item to the writer (Java abstract `appendTo`).
    /// Transitional default renders [`Self::tokens`] into the
    /// writer; deleted with the writer in the final slice.
    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        let tokens = self.tokens(local_data);
        writer.append(&tokens.render_as3());
    }

    /// Token tree of this item (bridge via `append_to` until migrated).
    fn tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        let mut writer = GraphTextWriter::new();
        self.append_to(&mut writer, local_data);
        crate::graph::item_tokens::ItemTokens::literal_as3(writer.as_str())
    }

    /// Token tree without parenthesis handling (Java `appendNoParenthesis`).
    fn tokens_no_parenthesis(
        &self,
        local_data: &LocalData,
    ) -> crate::graph::item_tokens::ItemTokens {
        self.tokens(local_data)
    }

    /// Coerce-aware token funnel (Java `appendTry`, body in `defaults`).
    fn tokens_try_with(
        &self,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> crate::graph::item_tokens::ItemTokens {
        defaults::try_with_tokens(self, local_data, implicit_coerce, no_parenthesis)
    }

    /// Coerce-aware token dispatch; default delegates to `tokens_try_with`.
    fn tokens_try_coerce(
        &self,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> crate::graph::item_tokens::ItemTokens {
        self.tokens_try_with(local_data, implicit_coerce, no_parenthesis)
    }

    /// Token tree as Boolean (Java `toStringBoolean`).
    fn tokens_bool(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        self.tokens_try_coerce(local_data, "Boolean", false)
    }

    /// Whether this item has a return value (Java `hasReturnValue`).
    fn has_return_value(&self) -> bool;

    /// Return type of this item (Java abstract `returnType`).
    fn return_type(&self) -> Box<dyn GraphTargetItem>;

    /// Deep copy (Java `clone()`); every item type implements it.
    fn clone_box(&self) -> Box<dyn GraphTargetItem>;

    /// Precedence (Java `getPrecedence()`).
    fn get_precedence(&self) -> i32 {
        self.base().precedence
    }

    /// Whether this item is empty (Java `isEmpty()`, default false).
    fn is_empty(&self) -> bool {
        false
    }

    /// Whether this item can be evaluated statically (Java `isCompileTime(Set)`).
    fn is_compile_time(&self) -> bool {
        false
    }

    /// Java `isConvertedCompileTime(Set)` (delegates to `isCompileTime()`).
    fn is_converted_compile_time(&self) -> bool {
        self.is_compile_time()
    }

    /// Source instruction (Java `getSrc()`).
    fn get_src(&self) -> Option<Rc<dyn GraphSourceItem>> {
        self.base().src.clone()
    }

    /// Line start item (Java `getLineStartItem()`).
    fn get_line_start_item(&self) -> Option<Rc<dyn GraphSourceItem>> {
        self.base().line_start_item.clone()
    }

    /// Position (Java `getPos()`).
    fn get_pos(&self) -> i32 {
        self.base().pos
    }

    /// Sets the position (Java `setPos(int)`).
    fn set_pos(&mut self, pos: i32) {
        self.base_mut().pos = pos;
    }

    /// Additional sources (Java `getMoreSrc()`).
    fn get_more_src(&mut self) -> &mut Vec<GraphSourceItemPos> {
        &mut self.base_mut().more_src
    }

    /// Needed sources (Java `getNeededSources()`).
    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        default_needed_sources(self)
    }

    /// Whether a semicolon is needed (default true).
    fn needs_semicolon(&self) -> bool {
        true
    }

    /// Whether this item needs a new line (Java `needsNewLine()`).
    fn needs_new_line(&self) -> bool {
        false
    }

    /// Whether new lines are self-handled (Java `handlesNewLine()`).
    fn handles_new_line(&self) -> bool {
        false
    }

    /// Single-newline-around flag (default false).
    fn has_single_new_line_around(&self) -> bool {
        false
    }

    /// Variable-computed flag (Java `isVariableComputed()`).
    fn is_variable_computed(&self) -> bool {
        false
    }

    /// Static result, `None` for Java `null` (default null).
    fn get_result(&self) -> Option<crate::flash::EcmaValue> {
        None
    }

    /// Boolean static evaluation (Java `getResultAsBoolean`).
    fn get_result_as_boolean(&self) -> bool {
        append_try::result_as_boolean(self)
    }

    /// String static evaluation (Java `getResultAsString`).
    fn get_result_as_string(&self) -> String {
        append_try::result_as_string(self)
    }

    /// Long value of static evaluation (Java `getAsLong()`, default 0).
    fn get_as_long(&self) -> i64 {
        0
    }

    /// Through non-compilable (default `this`).
    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)>;

    /// Source line (Java `getLine()`).
    fn get_line(&self) -> i32 {
        self.base().src.as_ref().map_or(0, |src| src.get_line())
    }

    /// Source file (Java `getFile()`).
    fn get_file(&self) -> Option<String> {
        self.base().src.as_ref().map(|src| src.get_file())
    }

    /// Visit children (Java `visit` base: wrapped `value`).
    fn visit_children(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        defaults::visit_children(self, visitor);
    }

    /// Visits child items excluding blocks (Java `visitNoBlock`).
    fn visit_children_no_block(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        self.visit_children(visitor);
    }

    /// Item not coerced (Java `getNotCoerced()`, default this).
    fn get_not_coerced(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Item not coerced, no dup (default this).
    fn get_not_coerced_no_dup(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Through register (Java `getThroughRegister()`, default this).
    fn get_through_register(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Through duplicate (Java `getThroughDuplicate()`, default this).
    fn get_through_duplicate(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Append ignoring parenthesis (default `appendTo`).
    fn append_no_parenthesis(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_to(writer, local_data);
    }

    /// Appends with implicit-coerce handling (Java 2-arg `appendTry`).
    fn append_try(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_try_with(writer, local_data, "", false);
    }

    /// Appends with implicit-coerce insertion (Java `appendTry` 4-arg).
    fn append_try_coerce(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        self.append_try_with(writer, local_data, implicit_coerce, no_parenthesis);
    }

    /// Full `appendTry` funnel (body in `defaults`).
    fn append_try_with(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        defaults::append_try_with(self, writer, local_data, implicit_coerce, no_parenthesis);
    }

    /// Printing funnel (Java `toString` 4-arg).
    fn to_string_with(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        self.append_try_with(writer, local_data, implicit_coerce, no_parenthesis);
    }

    /// Printing entry without coerce (Java `toString(writer, localData)`).
    fn to_string_entry(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.to_string_with(writer, local_data, "", false);
    }

    /// Appends as Boolean (Java final `toStringBoolean`).
    fn to_string_boolean(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        append_try::to_string_boolean(self, writer, local_data);
    }

    /// Invert (Java `invert`, default wraps in `NotItem`).
    fn invert(&self, src: Option<Rc<dyn GraphSourceItem>>) -> Box<dyn GraphTargetItem> {
        defaults::invert(self.clone_box().as_ref(), src)
    }

    /// Simplify (Java `simplify(String)`).
    fn simplify(&self, implicit_coerce: &str) -> Box<dyn GraphTargetItem> {
        simplify_owned(self.clone_box(), implicit_coerce)
    }

    /// Recursive visit (Java `visitRecursively`).
    fn visit_recursively(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        helpers::visit_recursively(&*self.clone_box(), visitor);
    }

    /// Recursive visit without blocks (Java `visitRecursivelyNoBlock`).
    fn visit_recursively_no_block(
        &self,
        visitor: &mut dyn crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface,
    ) {
        helpers::visit_recursively_no_block(&*self.clone_box(), visitor);
    }

    /// All direct sub items (Java `getAllSubItems`).
    fn get_all_sub_items(&self) -> Vec<Box<dyn GraphTargetItem>> {
        helpers::get_all_sub_items(&*self.clone_box())
    }

    /// All sub items recursively, identity-deduplicated.
    fn get_all_sub_items_recursively(&self) -> Vec<Box<dyn GraphTargetItem>> {
        helpers::get_all_sub_items_recursively(&*self.clone_box())
    }

    /// Low-level source conversion (Java `toSource`, empty).
    fn to_source(
        &self,
        _local_data: &mut SourceGeneratorLocalData,
        _generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<Rc<dyn GraphSourceItem>>, CompilationException> {
        Ok(Vec::new())
    }

    /// `toSourceIgnoreReturnValue` (body in `defaults`).
    fn to_source_ignore_return_value(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<Rc<dyn GraphSourceItem>>, CompilationException> {
        defaults::to_source_ignore_return_value(self.clone_box().as_ref(), local_data, generator)
    }

    /// Binary-op source conversion (Java `toSourceBinary`, empty).
    fn to_source_binary(
        &self,
        _op: &dyn BinaryOp,
        _action: Rc<dyn GraphSourceItem>,
    ) -> Vec<Rc<dyn GraphSourceItem>> {
        Vec::new()
    }
}

pub mod append_try;
pub mod helpers;
mod needed_sources;
pub mod simplify;

pub use helpers::{append_block, append_commands, objects_value_equals, to_string_semicoloned};
pub use needed_sources::default_needed_sources;
pub use simplify::{simplify_owned, simplify_something};
pub use token_helpers::{block_tokens, commands_tokens, semicoloned_tokens};
