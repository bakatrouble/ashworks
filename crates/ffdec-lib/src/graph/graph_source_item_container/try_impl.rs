// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphSourceItemContainer` impl for `ActionTry`
//! (split of `graph_source_item_container` for the
//! <400-line layout gate).

use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::action::action::Action;
use crate::flash::action::action_graph_source::{SharedActionItems, SharedRegNames};
use crate::flash::action::parser::pcode::asm_parsed_symbol::ASMParsedSymbol;
use crate::flash::action::parser::pcode::flasm_lexer::FlasmLexer;
use crate::flash::action::swf7::try_action::ActionTry;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_container::GraphSourceItemContainer;
use crate::graph::graph_source_item_container::header_size_of;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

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
