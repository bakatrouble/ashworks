// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphSourceItemContainer` impls for the AS1/2 container
//! actions (`ActionDefineFunction`, `ActionWith`,
//! `ActionDefineFunction2`; `ActionTry` in
//! `container_try`): dialect-side behavior over the
//! graph-defined container trait.

use std::collections::HashMap;

use crate::flash::action::action::Action;
use crate::flash::action::action::ActionBase;
use crate::flash::action::swf5::ActionWith;
use crate::flash::action::swf5::field::ActionDefineFunction;
use crate::flash::action::swf7::field::ActionDefineFunction2;
use crate::flash::action::swf7::try_action::ActionTry;
use crate::graph::flasm_lexer::FlasmLexer;
use crate::graph::graph_source_item_container::GraphSourceItemContainer;
use crate::graph::graph_source_item_container::TranslateContainerInputs;
use crate::numconv::wrap_i32;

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
pub(crate) fn header_size_of(base: &ActionBase, content_length: i32) -> i64 {
    i64::from(base.bytes_length_for(content_length))
}

/// Single-part container `setContainerSize` shared body
/// (Java: index 0 sets `codeSize`, else
/// `IllegalArgumentException("Index must be 0.")`).
fn set_single_size(index: i32, size: i64, code_size: &mut i32) -> Result<(), String> {
    if index == 0 {
        {
            *code_size = wrap_i32(size);
        }
        Ok(())
    } else {
        Err("Index must be 0.".to_string())
    }
}

/// Single-part `parseDivision` shared body (Java:
/// `codeSize = (int) (size - getHeaderSize()); return false`).
fn parse_single_division(size: i64, header: i64, code_size: &mut i32) -> bool {
    {
        *code_size = wrap_i32(size - header);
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

    fn translate_container(&self, args: TranslateContainerInputs) {
        Action::action_translate_container(self, args);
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

    fn translate_container(&self, args: TranslateContainerInputs) {
        Action::action_translate_container(self, args);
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

    fn translate_container(&self, args: TranslateContainerInputs) {
        Action::action_translate_container(self, args);
    }

    fn get_name(&self) -> Option<String> {
        // Java: return "function" (ActionDefineFunction2)
        Some("function".to_string())
    }
}
