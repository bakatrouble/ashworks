// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.GraphTargetItem`.
//!
//! Java: abstract class holding dialect/src/line-start/precedence
//! state plus tree operations (`appendTo`, `simplify`, visitors,
//! `toSource`, ...), subclassed by every `*Item`.
//!
//! Rust idiom: this module defines the [`GraphTargetItem`] trait
//! and [`TargetBase`] (in `target_base.rs`; shared state embedded
//! as first field via Java `super(...)` arguments). Implemented
//! (Java defaults verified against source): precedence constants
//! and accessors, `isEmpty`/`isCompileTime(Set)` false defaults,
//! `getMoreSrc`/`getNeededSources`, `visit` base semantics (see
//! `visit_children`), `visitRecursively[NoBlock]` and
//! `getAllSubItems[Recursively]` (in `helpers.rs`), and the
//! `toSource` family (default empty). Still deferred: `appendTry`
//! implicit-coerce insertion (needs `ConvertAVM2Item`).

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

/// Primary precedence (Java `PRECEDENCE_PRIMARY`).
pub const PRECEDENCE_PRIMARY: i32 = 0;
/// Postfix precedence (Java `PRECEDENCE_POSTFIX`).
pub const PRECEDENCE_POSTFIX: i32 = 1;
/// Unary precedence (Java `PRECEDENCE_UNARY`).
pub const PRECEDENCE_UNARY: i32 = 2;
/// Multiplicative precedence (Java `PRECEDENCE_MULTIPLICATIVE`).
pub const PRECEDENCE_MULTIPLICATIVE: i32 = 3;
/// Additive precedence (Java `PRECEDENCE_ADDITIVE`).
pub const PRECEDENCE_ADDITIVE: i32 = 4;
/// Bitwise shift precedence (Java `PRECEDENCE_BITWISESHIFT`).
pub const PRECEDENCE_BITWISESHIFT: i32 = 5;
/// Relational precedence (Java `PRECEDENCE_RELATIONAL`).
pub const PRECEDENCE_RELATIONAL: i32 = 6;
/// Equality precedence (Java `PRECEDENCE_EQUALITY`).
pub const PRECEDENCE_EQUALITY: i32 = 7;
/// Bitwise AND precedence (Java `PRECEDENCE_BITWISEAND`).
pub const PRECEDENCE_BITWISEAND: i32 = 8;
/// Bitwise XOR precedence (Java `PRECEDENCE_BITWISEXOR`).
pub const PRECEDENCE_BITWISEXOR: i32 = 9;
/// Bitwise OR precedence (Java `PRECEDENCE_BITWISEOR`).
pub const PRECEDENCE_BITWISEOR: i32 = 10;
/// Logical AND precedence (Java `PRECEDENCE_LOGICALAND`).
pub const PRECEDENCE_LOGICALAND: i32 = 11;
/// Logical OR precedence (Java `PRECEDENCE_LOGICALOR`).
pub const PRECEDENCE_LOGICALOR: i32 = 12;
/// Null-coalesce precedence (Java `PRECEDENCE_NULLCOALESCE`).
pub const PRECEDENCE_NULLCOALESCE: i32 = 13;
/// Conditional precedence (Java `PRECEDENCE_CONDITIONAL`).
pub const PRECEDENCE_CONDITIONAL: i32 = 14;
/// Assignment precedence (Java `PRECEDENCE_ASSIGNMENT`).
pub const PRECEDENCE_ASSIGNMENT: i32 = 15;
/// Comma precedence (Java `PRECEDENCE_COMMA`).
pub const PRECEDENCE_COMMA: i32 = 16;
/// No precedence (Java `NOPRECEDENCE`).
pub const NOPRECEDENCE: i32 = 17;

pub mod target_base;

pub use target_base::TargetBase;

/// Graph target item (Java abstract class `GraphTargetItem`).
pub trait GraphTargetItem: SimpleValue + std::fmt::Debug {
    /// Concrete type as `Any` (supports Java `getClass()` checks in
    /// `equals`/`valueEquals` and downcasts to shared base structs).
    fn as_any(&self) -> &dyn std::any::Any;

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

    /// Additional source positions (Java `getMoreSrc()`; Java
    /// lazily creates the list, here it always exists).
    fn get_more_src(&mut self) -> &mut Vec<GraphSourceItemPos> {
        &mut self.base_mut().more_src
    }

    /// Needed sources (Java `getNeededSources()`): `(src, pos)`,
    /// then `moreSrc`, then the wrapped value's. Java admits a
    /// null-`src` entry; here a missing `src` adds no entry.
    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
        );
        if let Some(value) = &self.base().value {
            ret.extend(value.get_needed_sources());
        }
        ret
    }

    /// Whether a semicolon is needed (Java `needsSemicolon()`,
    /// default true).
    fn needs_semicolon(&self) -> bool {
        true
    }

    /// Whether this item needs a new line (Java `needsNewLine()`,
    /// default false).
    fn needs_new_line(&self) -> bool {
        false
    }

    /// Whether this item handles new lines itself (Java
    /// `handlesNewLine()`, default false).
    fn handles_new_line(&self) -> bool {
        false
    }

    /// Whether this item needs a single newline before and after
    /// (Java `hasSingleNewLineAround()`, default false).
    fn has_single_new_line_around(&self) -> bool {
        false
    }

    /// Whether this item is variable-computed (Java
    /// `isVariableComputed()`, default false).
    fn is_variable_computed(&self) -> bool {
        false
    }

    /// ECMAScript result of static evaluation, `None` for Java
    /// `null` (Java `getResult()`, default null).
    fn get_result(&self) -> Option<crate::flash::EcmaValue> {
        None
    }

    /// Gets through items that cannot be statically computed
    /// (Java `getThroughNotCompilable()`, default `this`; required
    /// here because a trait default cannot unsized-cast `self`).
    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)>;

    /// Gets the line (Java `getLine()`: source item's line, else 0).
    fn get_line(&self) -> i32 {
        self.base().src.as_ref().map_or(0, |src| src.get_line())
    }

    /// Gets the file (Java `getFile()`: source item's file, else null).
    fn get_file(&self) -> Option<String> {
        self.base().src.as_ref().map(|src| src.get_file())
    }

    /// Visits child items (Java `visit(GraphTargetVisitorInterface)`).
    /// Default is the Java base-class body: visit the wrapped
    /// `value` when present. Subclasses whose Java `visit)`
    /// overrides enumerate other fields override this (e.g.
    /// `BlockItem`); subclasses with an empty Java `visit`
    /// (`DuplicateItem`, `TemporaryItem`) override with an empty
    /// body.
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

    /// Gets the item not coerced (Java `getNotCoerced()`, default
    /// this; wrapper items delegate to their value).
    fn get_not_coerced(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Gets the item not coerced, no dup (Java
    /// `getNotCoercedNoDup()`, default this).
    fn get_not_coerced_no_dup(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Gets through register (Java `getThroughRegister()`,
    /// default this).
    fn get_through_register(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Gets through duplicate (Java `getThroughDuplicate()`,
    /// default this).
    fn get_through_duplicate(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    /// Appends ignoring parenthesis (Java `appendNoParenthesis`,
    /// default `appendTo`).
    fn append_no_parenthesis(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_to(writer, local_data);
    }

    /// Appends with implicit-coerce handling (Java `appendTry`).
    /// The implicit-coerce `ConvertAVM2Item` insertion and the
    /// `simplifyExpressions` configuration branch land with the
    /// AVM2 model slice; until then this is `appendTo`.
    fn append_try(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_to(writer, local_data);
    }

    /// Inverts the item (Java `invert(GraphSourceItem)`, default:
    /// wrap in `NotItem`).
    fn invert(&self, src: Option<Rc<dyn GraphSourceItem>>) -> Box<dyn GraphTargetItem> {
        Box::new(crate::graph::model::not_item::NotItem::new(
            self.base().dialect.clone(),
            src,
            self.base().line_start_item.clone(),
            self.clone_box(),
        ))
    }

    /// Simplifies this item (Java `simplify(String)`, default
    /// `simplify_something`).
    fn simplify(&self, implicit_coerce: &str) -> Box<dyn GraphTargetItem> {
        simplify_something(&*self.clone_box(), implicit_coerce)
    }

    /// Visits this item recursively (Java final
    /// `visitRecursively`): each not-yet-visited child is offered
    /// to the visitor and recursed into when it returns true.
    /// Identity is by data pointer (Java `LinkedIdentityHashSet`).
    fn visit_recursively(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        helpers::visit_recursively(&*self.clone_box(), visitor);
    }

    /// Visits recursively without blocks (Java final
    /// `visitRecursivelyNoBlock`); the parent stack holds clones
    /// (Java holds the live items).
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

    /// Converts this item to low-level source (Java `toSource`,
    /// default empty; subclasses override).
    fn to_source(
        &self,
        _local_data: &mut SourceGeneratorLocalData,
        _generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<Rc<dyn GraphSourceItem>>, CompilationException> {
        Ok(Vec::new())
    }

    /// Converts to source ignoring the return value (Java
    /// `toSourceIgnoreReturnValue`).
    fn to_source_ignore_return_value(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<Rc<dyn GraphSourceItem>>, CompilationException> {
        if !self.has_return_value() {
            return self.to_source(local_data, generator);
        }
        // Java passes `this`; trait defaults cannot unsized-cast
        // `self`, so a clone is passed (as in `simplify`).
        generator.generate_discard_value(local_data, &*self.clone_box())
    }

    /// Converts to source with a binary operation (Java
    /// `toSourceBinary`, default empty). Java `protected`; public
    /// here (trait visibility).
    fn to_source_binary(
        &self,
        _op: &dyn BinaryOp,
        _action: Rc<dyn GraphSourceItem>,
    ) -> Vec<Rc<dyn GraphSourceItem>> {
        Vec::new()
    }
}

pub mod helpers;

pub use helpers::{
    append_block, append_commands, objects_value_equals, simplify_something, to_string_semicoloned,
};
