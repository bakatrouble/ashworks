// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphSourceItemContainer`:
//! container source items whose bodies are sub-ranges of the
//! action list (Java interface, `GraphSourceItemContainer.java:28-96`).
//!
//! Java implementors are the four AS1/2 container actions
//! (`ActionDefineFunction`, `ActionWith`,
//! `ActionDefineFunction2`, `ActionTry`); their impls live
//! here (the concrete types live in
//! `flash::action::swf5`/`swf7`). Until the pcode port, the
//! header/sizes half of this interface was reached only
//! through the `GraphSourceItem::container_window` hook and
//! `Action::action_container_window` /
//! `action_translate_container`; the remaining Java methods
//! (`parseDivision` consuming the `FlasmLexer`, container
//! size setters, ASM-between text, register names, container
//! name) are ported here in full.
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
//!   `ASMParser`: [`parse_division_for_action`] downcasts a
//!   boxed action to its container impl.

use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::action::action::Action;
use crate::flash::action::action_graph_source::{SharedActionItems, SharedRegNames};
use crate::flash::action::parser::pcode::asm_parsed_symbol::ASMParsedSymbol;
use crate::flash::action::parser::pcode::flasm_lexer::FlasmLexer;
use crate::flash::action::swf5::field::{ActionDefineFunction, ActionWith};
use crate::flash::action::swf7::field::ActionDefineFunction2;
use crate::flash::action::swf7::try_action::ActionTry;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

/// Container for source items (Java
/// `GraphSourceItemContainer` interface).
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the Java translateContainer signature"
)]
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
    #[allow(
        clippy::too_many_arguments,
        clippy::type_complexity,
        reason = "mirrors the Java translateContainer signature"
    )]
    fn translate_container(
        &self,
        contents: Vec<Vec<Box<dyn GraphTargetItem>>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        reg_names: &SharedRegNames,
        variables: &SharedActionItems,
        functions: &SharedActionItems,
    );
    /// Container name (Java `getName`, `:95`); Java `null`
    /// ports as `None`.
    fn get_name(&self) -> Option<String>;
}

/// Whether the action is a Java `GraphSourceItemContainer`
/// (Java `instanceof GraphSourceItemContainer` checks in
/// `ASMParser`/`Graph`): the ported predicate is the
/// `action_container_window` hook returning `Some`.
#[must_use]
pub fn is_container_action(action: &dyn Action) -> bool {
    action.action_container_window().is_some()
}

/// Header size of a container action, if it is one (Java
/// `GraphSourceItemContainer.getHeaderSize`).
#[must_use]
pub fn container_header_size(action: &dyn Action) -> Option<i64> {
    action.action_container_window().map(|(header, _)| header)
}

/// Calls `parseDivision` on a boxed container action (Java
/// `conatiner.parseDivision(size, lexer)` dispatch in
/// `ASMParser`); non-containers return `false` (Java only
/// calls this on containers).
pub fn parse_division_for_action(
    action: &mut dyn Action,
    size: i64,
    lexer: &mut FlasmLexer,
) -> bool {
    let any = action.as_any_mut();
    if let Some(container) = any.downcast_mut::<ActionDefineFunction>() {
        return container.parse_division(size, lexer);
    }
    if let Some(container) = any.downcast_mut::<ActionWith>() {
        return container.parse_division(size, lexer);
    }
    if let Some(container) = any.downcast_mut::<ActionDefineFunction2>() {
        return container.parse_division(size, lexer);
    }
    if let Some(container) = any.downcast_mut::<ActionTry>() {
        return container.parse_division(size, lexer);
    }
    false
}

/// `getHeaderSize()` shared body (Java: `getBytesLength()`
/// — content bytes plus the action header).
fn header_size_of(base: &crate::flash::action::action::ActionBase, content_length: i32) -> i64 {
    i64::from(base.bytes_length_for(content_length))
}

/// Single-part container `setContainerSize` shared body
/// (Java: index 0 sets `codeSize`, else
/// `IllegalArgumentException("Index must be 0.")`).
fn set_single_size(index: i32, size: i64, code_size: &mut i32) -> Result<(), String> {
    if index == 0 {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the long size"
        )]
        {
            *code_size = size as i32;
        }
        Ok(())
    } else {
        Err("Index must be 0.".to_string())
    }
}

/// Single-part `parseDivision` shared body (Java:
/// `codeSize = (int) (size - getHeaderSize()); return false`).
fn parse_single_division(size: i64, header: i64, code_size: &mut i32) -> bool {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the size difference"
    )]
    {
        *code_size = (size - header) as i32;
    }
    false
}

impl GraphSourceItemContainer for ActionDefineFunction {
    fn get_header_size(&self) -> i64 {
        header_size_of(&self.base, Action::content_bytes_length(self))
    }

    fn get_container_sizes(&self) -> Vec<i64> {
        vec![i64::from(self.code_size)]
    }

    fn set_container_size(&mut self, index: i32, size: i64) -> Result<(), String> {
        set_single_size(index, size, &mut self.code_size)
    }

    fn get_asm_source_between(&self, _pos: i32) -> String {
        String::new()
    }

    fn parse_division(&mut self, size: i64, _lexer: &mut FlasmLexer) -> bool {
        let header = self.get_header_size();
        parse_single_division(size, header, &mut self.code_size)
    }

    fn get_reg_names(&self) -> HashMap<i32, String> {
        HashMap::new()
    }

    fn translate_container(
        &self,
        contents: Vec<Vec<Box<dyn GraphTargetItem>>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        reg_names: &SharedRegNames,
        variables: &SharedActionItems,
        functions: &SharedActionItems,
    ) {
        Action::action_translate_container(
            self,
            contents,
            line_start_item,
            stack,
            output,
            reg_names,
            variables,
            functions,
        );
    }

    fn get_name(&self) -> Option<String> {
        // Java: return "function" (ActionDefineFunction)
        Some("function".to_string())
    }
}

impl GraphSourceItemContainer for ActionWith {
    fn get_header_size(&self) -> i64 {
        header_size_of(&self.base, Action::content_bytes_length(self))
    }

    fn get_container_sizes(&self) -> Vec<i64> {
        vec![i64::from(self.code_size)]
    }

    fn set_container_size(&mut self, index: i32, size: i64) -> Result<(), String> {
        set_single_size(index, size, &mut self.code_size)
    }

    fn get_asm_source_between(&self, _pos: i32) -> String {
        String::new()
    }

    fn parse_division(&mut self, size: i64, _lexer: &mut FlasmLexer) -> bool {
        let header = self.get_header_size();
        parse_single_division(size, header, &mut self.code_size)
    }

    fn get_reg_names(&self) -> HashMap<i32, String> {
        HashMap::new()
    }

    fn translate_container(
        &self,
        contents: Vec<Vec<Box<dyn GraphTargetItem>>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        reg_names: &SharedRegNames,
        variables: &SharedActionItems,
        functions: &SharedActionItems,
    ) {
        Action::action_translate_container(
            self,
            contents,
            line_start_item,
            stack,
            output,
            reg_names,
            variables,
            functions,
        );
    }

    fn get_name(&self) -> Option<String> {
        // Java: return null (ActionWith)
        None
    }
}

impl GraphSourceItemContainer for ActionDefineFunction2 {
    fn get_header_size(&self) -> i64 {
        header_size_of(&self.base, Action::content_bytes_length(self))
    }

    fn get_container_sizes(&self) -> Vec<i64> {
        vec![i64::from(self.code_size)]
    }

    fn set_container_size(&mut self, index: i32, size: i64) -> Result<(), String> {
        set_single_size(index, size, &mut self.code_size)
    }

    fn get_asm_source_between(&self, _pos: i32) -> String {
        String::new()
    }

    fn parse_division(&mut self, size: i64, _lexer: &mut FlasmLexer) -> bool {
        let header = self.get_header_size();
        parse_single_division(size, header, &mut self.code_size)
    }

    fn get_reg_names(&self) -> HashMap<i32, String> {
        // Java getRegNames (param registers + preloads) is
        // ported on the inherent method.
        ActionDefineFunction2::get_reg_names(self)
    }

    fn translate_container(
        &self,
        contents: Vec<Vec<Box<dyn GraphTargetItem>>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        reg_names: &SharedRegNames,
        variables: &SharedActionItems,
        functions: &SharedActionItems,
    ) {
        Action::action_translate_container(
            self,
            contents,
            line_start_item,
            stack,
            output,
            reg_names,
            variables,
            functions,
        );
    }

    fn get_name(&self) -> Option<String> {
        // Java: return "function" (ActionDefineFunction2)
        Some("function".to_string())
    }
}

impl GraphSourceItemContainer for ActionTry {
    fn get_header_size(&self) -> i64 {
        header_size_of(&self.base, Action::content_bytes_length(self))
    }

    fn get_container_sizes(&self) -> Vec<i64> {
        ActionTry::get_container_sizes(self)
    }

    fn set_container_size(&mut self, index: i32, size: i64) -> Result<(), String> {
        // Java setContainerSize pos-walk (ActionTry.java:300-321)
        let mut pos: i32 = 0;
        if pos == index {
            self.try_size = size;
        }
        if self.catch_block_flag {
            pos += 1;
            if pos == index {
                self.catch_size = size;
            }
        }
        if self.finally_block_flag {
            pos += 1;
            if pos == index {
                self.finally_size = size;
            }
        }
        if index > pos {
            return Err(format!("Valid indexes are 0 to {pos}."));
        }
        Ok(())
    }

    fn get_asm_source_between(&self, pos: i32) -> String {
        // Java (ActionTry.java:239-254)
        if pos == 0 {
            if self.catch_block_flag {
                return "Catch {\r\n".to_string();
            }
            if self.finally_block_flag {
                return "Finally {\r\n".to_string();
            }
        }
        if pos == 1 && self.catch_block_flag && self.finally_block_flag {
            return "Finally {\r\n".to_string();
        }
        String::new()
    }

    fn parse_division(&mut self, size: i64, lexer: &mut FlasmLexer) -> bool {
        // Java parseDivision (ActionTry.java:324-366): the
        // whole lexing attempt is inside try/catch and
        // lexer errors are ignored (fall through to the
        // size computation below).
        let header = self.get_header_size();
        if let Ok(symb) = lexer.lex() {
            if symb.typ == ASMParsedSymbol::TYPE_INSTRUCTION_NAME {
                let name = symb.as_str().unwrap_or_default().to_lowercase();
                if name == "catch" {
                    self.try_size = size - header;
                    self.catch_block_flag = true;
                    if lex_block_open_ok(lexer) {
                        return true;
                    }
                } else if name == "finally" {
                    if self.catch_block_flag {
                        self.catch_size = size - header - self.try_size;
                    } else {
                        self.try_size = size - header;
                    }
                    self.finally_block_flag = true;
                    if lex_block_open_ok(lexer) {
                        return true;
                    }
                } else {
                    lexer.pushback(symb);
                }
            } else {
                lexer.pushback(symb);
            }
        }
        if self.finally_block_flag {
            self.finally_size = size - header - self.try_size - self.catch_size;
        } else if self.catch_block_flag {
            self.catch_size = size - header - self.try_size;
        }
        false
    }

    fn get_reg_names(&self) -> HashMap<i32, String> {
        HashMap::new()
    }

    fn translate_container(
        &self,
        contents: Vec<Vec<Box<dyn GraphTargetItem>>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        reg_names: &SharedRegNames,
        variables: &SharedActionItems,
        functions: &SharedActionItems,
    ) {
        Action::action_translate_container(
            self,
            contents,
            line_start_item,
            stack,
            output,
            reg_names,
            variables,
            functions,
        );
    }

    fn get_name(&self) -> Option<String> {
        // Java: return null (ActionTry)
        None
    }
}

/// `lexBlockOpen` as a fallible check (Java
/// `Action.lexBlockOpen`, `Action.java:334-339`): consumes
/// one token; `true` iff it is a block start. On mismatch
/// the token stays consumed (Java throws after lexing).
/// Used only inside ActionTry's error-ignoring
/// `parseDivision`.
fn lex_block_open_ok(lexer: &mut FlasmLexer) -> bool {
    match lexer.lex() {
        Ok(symb) => symb.typ == ASMParsedSymbol::TYPE_BLOCK_START,
        Err(_) => false,
    }
}
