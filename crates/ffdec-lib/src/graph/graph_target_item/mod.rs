// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.GraphTargetItem`.
//!
//! Java: abstract class holding dialect/src/line-start/precedence
//! state plus tree operations (`appendTo`, `simplify`, visitors,
//! `toSource`, ...), subclassed by every `*Item`.
//!
//! Rust idiom: this module defines the [`GraphTargetItem`] trait
//! and [`TargetBase`] (in `target_base.rs`). Implemented (Java
//! defaults verified): precedence/accessors, `isEmpty`/
//! `isCompileTime(Set)` false, `getMoreSrc`/`getNeededSources`,
//! `visit` base semantics, recursive-visit/sub-item helpers, and
//! the `toSource` family, `appendTry` coerce insertion
//! (`append_try_coerce`, 6e-106) on the span-recording
//! funnel (`append_try_with`/`defaults`, FLEX-223).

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

pub use precedence::*;

pub use target_base::TargetBase;

/// Graph target item (Java abstract class `GraphTargetItem`).
pub trait GraphTargetItem: SimpleValue + std::fmt::Debug {
    /// Concrete type as `Any` (supports Java `getClass()` checks in
    /// `equals`/`valueEquals` and downcasts to shared base structs).
    fn as_any(&self) -> &dyn std::any::Any;

    /// Concrete type as mutable `Any` (required: trait defaults
    /// cannot unsized-cast `self`, as with `clone_box`).
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Whether this item has side effects (Java `hasSideEffect()`
    /// default: no child reports one; container items override by
    /// OR-ing their children's, as Java subclasses do via
    /// `visit` + the static helper).
    fn has_side_effect(&self) -> bool {
        false
    }

    /// First graph part (Java `getFirstPart()`, default the base
    /// `firstPart` field).
    fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
        // Java: value == null ? firstPart : value.getFirstPart()
        // (falling back to firstPart when that is null).
        match &self.base().value {
            Some(value) => value
                .get_first_part()
                .or_else(|| self.base().first_part.clone()),
            None => self.base().first_part.clone(),
        }
    }

    /// Java `equals` (default: identity, i.e. false for distinct
    /// items; value items override).
    fn item_equals(&self, _other: &dyn GraphTargetItem) -> bool {
        false
    }

    /// Java `valueEquals` (default delegates to `equals`).
    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        self.item_equals(other)
    }

    /// Shared base state (Java base-class fields).
    fn base(&self) -> &TargetBase;
    /// Mutable shared base state.
    fn base_mut(&mut self) -> &mut TargetBase;

    /// Appends this item to the writer (Java abstract `appendTo`).
    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData);

    /// Whether this item has a return value (Java abstract
    /// `hasReturnValue`).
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

    /// Whether this item can be evaluated statically given the
    /// dependency set (Java `isCompileTime(Set)`, default false).
    fn is_compile_time(&self) -> bool {
        false
    }

    /// Java `isConvertedCompileTime(Set)` default: delegates to
    /// `isCompileTime()`.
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

    /// Boolean static evaluation (Java `getResultAsBoolean`,
    /// GraphTargetItem.java:760-762; body in `append_try.rs`).
    fn get_result_as_boolean(&self) -> bool {
        append_try::result_as_boolean(self)
    }

    /// String static evaluation (Java `getResultAsString`,
    /// GraphTargetItem.java:751-753; body in `append_try.rs`).
    fn get_result_as_string(&self) -> String {
        append_try::result_as_string(self)
    }

    /// Long value of static evaluation (Java `getAsLong()`, default 0).
    fn get_as_long(&self) -> i64 {
        0
    }

    /// Through non-compilable (default `this`; required here
    /// because trait defaults cannot unsized-cast `self`).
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
        if let Some(value) = &self.base().value {
            visitor.visit(value.as_ref());
        }
    }

    /// Visits child items excluding blocks (Java `visitNoBlock`,
    /// default: same as `visit_children`).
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

    /// Appends with implicit-coerce handling (Java 2-arg
    /// `appendTry`): delegates to the 4-arg funnel so
    /// per-item `append_try_with` overrides fire.
    fn append_try(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_try_with(writer, local_data, "", false);
    }

    /// Appends with implicit-coerce insertion (Java
    /// `appendTry` 4-arg, GraphTargetItem.java:551-582):
    /// default delegates to `append_try_with` (the
    /// span-recording funnel in `defaults`). Items with
    /// a Java `toString` override (e.g. `NotItem`
    /// elision) override both hooks.
    fn append_try_coerce(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        self.append_try_with(writer, local_data, implicit_coerce, no_parenthesis);
    }

    /// Full `appendTry` funnel (body in `defaults`
    /// submodule, FLEX-223): AS3 coerce insertion +
    /// optional simplify (inert at shipped default
    /// false) + `appendTo`. The uncloned common path
    /// matters: items carry `Cell` label flags Java
    /// mutates on `this`.
    fn append_try_with(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        defaults::append_try_with(self, writer, local_data, implicit_coerce, no_parenthesis);
    }

    /// Printing funnel (Java `toString` 4-arg): offset
    /// frame around the virtual `append_try_with`.
    fn to_string_with(
        &self,
        writer: &mut GraphTextWriter,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) {
        writer.start_offset(self.base().src_data.clone());
        self.append_try_with(writer, local_data, implicit_coerce, no_parenthesis);
        writer.end_offset();
    }

    /// Printing entry without coerce (Java
    /// `toString(writer, localData)`, :489-491).
    fn to_string_entry(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.to_string_with(writer, local_data, "", false);
    }

    /// Appends as Boolean (Java final `toStringBoolean`,
    /// GraphTargetItem.java:410-412; dispatches via the
    /// `append_try_coerce` virtual in `append_try.rs` so
    /// per-item overrides fire — the ONE definition,
    /// 6e-106).
    fn to_string_boolean(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        append_try::to_string_boolean(self, writer, local_data);
    }

    /// Invert (Java `invert`, default wraps in `NotItem`).
    fn invert(&self, src: Option<Rc<dyn GraphSourceItem>>) -> Box<dyn GraphTargetItem> {
        defaults::invert(self.clone_box().as_ref(), src)
    }

    /// Simplify (Java `simplify(String)`).
    /// FLEX-265: owned core — exactly one clone
    /// total (the pre-clone plus keep-path clone
    /// deep-cloned every tree twice per simplify
    /// call in deobfuscator execute walks).
    fn simplify(&self, implicit_coerce: &str) -> Box<dyn GraphTargetItem> {
        simplify_owned(self.clone_box(), implicit_coerce)
    }

    /// Recursive visit (Java `visitRecursively`, identity by pointer).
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

    /// All sub items recursively, identity-deduplicated (Java
    /// `getAllSubItemsRecursively` returning a `Set`).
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
