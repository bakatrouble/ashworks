// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.GraphTargetItem`.
//!
//! Java: abstract class holding dialect/src/line-start/precedence
//! state plus the tree operations (`appendTo`, `simplify`,
//! `isCompileTime`, visitors, `toSource`, ...), subclassed by every
//! `graph/model/*Item` and `flash/abc/avm2/model/*Item`.
//!
//! Rust idiom: this module defines the [`GraphTargetItem`] trait
//! and [`TargetBase`], the shared state every subclass embeds as its
//! first field (Java `super(...)` constructor arguments). Methods
//! whose Java bodies need not-yet-ported model items
//! (`simplify` needs `PushItem`/`PopItem` coercion rules,
//! `toSource` needs `SourceGenerator`, `visit` needs the subclass
//! child enumeration) land in the dedicated GraphTargetItem slice;
//! see the file map (status PARTIAL, methods enumerated here).
//! Implemented now (Java defaults verified against the source):
//! precedence constants and accessors, `isEmpty() = false` default,
//! `isCompileTime(Set) = false` default, `isConvertedCompileTime`
//! delegating to `isCompileTime()`.

use std::rc::Rc;

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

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

/// Shared state every target item carries (Java base-class fields).
pub struct TargetBase {
    /// Dialect (Java `dialect`).
    pub dialect: Option<Rc<dyn GraphTargetDialect>>,
    /// Source instruction (Java `src`, via constructor).
    pub src: Option<Rc<dyn GraphSourceItem>>,
    /// Line start instruction (Java `lineStartItem`).
    pub line_start_item: Option<Rc<dyn GraphSourceItem>>,
    /// Precedence (Java `precedence`).
    pub precedence: i32,
    /// Wrapped value (Java `value`; used e.g. by `PushItem`).
    pub value: Option<Box<dyn GraphTargetItem>>,
    /// First graph part (Java `firstPart`).
    pub first_part: Option<GraphPartRef>,
    /// Position (Java `pos`).
    pub pos: i32,
    /// Output position, -1 when unset (Java `outputPos`).
    pub output_pos: i32,
    /// Line (Java `line`).
    pub line: i32,
    /// Comment (Java `comment`).
    pub comment: String,
}

impl Clone for TargetBase {
    /// Java `clone()` shares sub-objects; here the wrapped value is
    /// deep-cloned via `clone_box`, other fields are shared/cloned
    /// shallowly like Java references.
    fn clone(&self) -> Self {
        Self {
            dialect: self.dialect.clone(),
            src: self.src.clone(),
            line_start_item: self.line_start_item.clone(),
            precedence: self.precedence,
            value: self.value.as_ref().map(|v| v.clone_box()),
            first_part: self.first_part.clone(),
            pos: self.pos,
            output_pos: self.output_pos,
            line: self.line,
            comment: self.comment.clone(),
        }
    }
}

impl Default for TargetBase {
    fn default() -> Self {
        Self::new(None, None, None, NOPRECEDENCE, None)
    }
}

impl TargetBase {
    /// Constructs the base state (Java constructors).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
        value: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            dialect,
            src,
            line_start_item,
            precedence,
            value,
            first_part: None,
            pos: 0,
            output_pos: -1,
            line: 0,
            comment: String::new(),
        }
    }

    /// Base with `NOPRECEDENCE` and no value (common Java
    /// `super(null, null, null, NOPRECEDENCE)` shape).
    #[must_use]
    pub fn noprec(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
    ) -> Self {
        Self::new(dialect, src, line_start_item, NOPRECEDENCE, None)
    }
}

impl std::fmt::Debug for TargetBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TargetBase")
            .field("precedence", &self.precedence)
            .field("pos", &self.pos)
            .field("output_pos", &self.output_pos)
            .field("line", &self.line)
            .field("comment", &self.comment)
            .field("has_dialect", &self.dialect.is_some())
            .field("has_src", &self.src.is_some())
            .field("has_value", &self.value.is_some())
            .finish_non_exhaustive()
    }
}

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

    /// Visits child items (Java `visit(GraphTargetVisitorInterface)`,
    /// default: no children).
    fn visit_children(
        &self,
        _visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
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
}

pub mod helpers;

pub use helpers::{
    append_block, append_commands, objects_value_equals, simplify_something, to_string_semicoloned,
};
