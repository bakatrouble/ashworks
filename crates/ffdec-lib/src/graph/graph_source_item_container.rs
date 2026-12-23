// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphSourceItemContainer`:
//! container source items whose bodies are sub-ranges of the
//! action list (Java interface, `GraphSourceItemContainer.java:28-96`).
//!
//! Java implementors are the four AS1/2 container actions
//! (`ActionDefineFunction`, `ActionWith`,
//! `ActionDefineFunction2`, `ActionTry`); their impls live
//! on the dialect side (`flash::action::container_impls` /
//! `container_try`) over this graph-defined trait. Until the
//! pcode port, the header/sizes half of this interface was
//! reached only through the `GraphSourceItem::container_window`
//! hook and `Action::action_container_window` /
//! `action_translate_container`; the remaining Java methods
//! (`parseDivision` consuming the `FlasmLexer`, container
//! size setters, ASM-between text, register names, container
//! name) are ported in full there.
//!
//! Documented deviations:
//! - `setContainerSize`'s Java `IllegalArgumentException`
//!   ports as `Err(String)` with the upstream message.
//! - `translateContainer`'s Java `HashMap` arguments port
//!   as the shared-cell types already used by
//!   `Action::action_translate_container` (slice 6e-62),
//!   and the method delegates to it.
//! - `getName`'s Java `null` ports as `None`.
//! - The trait is also the dispatch surface for
//!   `ASMParser`: `parse_division_for_action` (dialect side)
//!   downcasts a boxed action to its container impl.

use std::collections::HashMap;

use crate::graph::action_graph_source::{SharedActionItems, SharedRegNames};
use crate::graph::flasm_lexer::FlasmLexer;
use crate::graph::ir::Stmt;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::translate_stack::TranslateStack;

/// Arguments for
/// [`GraphSourceItemContainer::translate_container`] and
/// `Action::action_translate_container` (identical
/// working sets; the container trait delegates).
pub struct TranslateContainerInputs<'a> {
    pub contents: Vec<Vec<Stmt>>,
    pub line_start_item: Option<SourceId>,
    pub stack: &'a mut TranslateStack,
    pub output: &'a mut Vec<ItemId>,
    pub reg_names: &'a SharedRegNames,
    pub variables: &'a SharedActionItems,
    pub functions: &'a SharedActionItems,
}

/// Container for source items (Java
/// `GraphSourceItemContainer` interface).
pub trait GraphSourceItemContainer: std::fmt::Debug {
    /// Header size in bytes (Java `getHeaderSize`,
    /// `GraphSourceItemContainer.java:35`).
    fn get_header_size(&self) -> i64;
    /// Container part sizes (Java `getContainerSizes`, `:42`).
    fn get_container_sizes(&self) -> Vec<i64>;
    /// Sets a container part size (Java `setContainerSize`,
    /// `:50`); `Err` carries the Java
    /// `IllegalArgumentException` message.
    fn set_container_size(&mut self, index: i32, size: i64) -> Result<(), String>;
    /// ASM source between parts (Java
    /// `getASMSourceBetween`, `:58`).
    fn get_asm_source_between(&self, pos: i32) -> String;
    /// Parses a division at a block end (Java
    /// `parseDivision`, `:67`): records part sizes from the
    /// total `size` and the lexer; `true` keeps the
    /// container open for another division (ActionTry
    /// catch/finally), `false` closes it.
    fn parse_division(&mut self, size: i64, lexer: &mut FlasmLexer) -> bool;
    /// Register names (Java `getRegNames`, `:75`).
    fn get_reg_names(&self) -> HashMap<i32, String>;
    /// Translates the container (Java `translateContainer`,
    /// `:88`); delegates to `Action::action_translate_container`.
    fn translate_container(&self, args: TranslateContainerInputs);
    /// Container name (Java `getName`, `:95`); Java `null`
    /// ports as `None`.
    fn get_name(&self) -> Option<String>;
}
