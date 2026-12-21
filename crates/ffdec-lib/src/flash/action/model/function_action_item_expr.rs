// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR function-expression builder for
//! `FunctionActionItem` (split of
//! `function_action_item.rs` for the layout limit;
//! step-7 flip container bridge).

use std::rc::Rc;

use crate::flash::action::swf4::push::RegisterNumber;
use crate::graph::item_arena::current_arena;
use crate::graph::model::local_data::LocalData;

use super::action_item::{is_valid_name, print_identifier, to_string_no_quotes_text};

use super::function_action_item::FunctionActionItem;

impl FunctionActionItem {
    /// Builds the IR function expression for this item
    /// over an already-converted body (step-7 flip:
    /// mirrors `ir::convert`'s `convert_function`
    /// naming rules without a conversion context; the
    /// class-member scoping of the converter is not
    /// re-applied because the body is already IR).
    #[must_use]
    pub fn as2_function_expr(&self, body: Vec<crate::ir::Stmt>, line: i32) -> crate::ir::ExprRef {
        use super::action_item::{is_valid_name, print_identifier};

        let mut fname = match &self.calculated_function_name {
            Some(id) => crate::graph::item_arena::current_arena().map_or_else(
                || self.function_name.clone(),
                |arena| {
                    let text = crate::flash::abc::avm2::model::avm2_item::render_item_empty(
                        arena.borrow().get(*id),
                    );
                    text.trim_matches('"').to_string()
                },
            ),
            None => self.function_name.clone(),
        };
        if self.is_getter && fname.starts_with("__get__") {
            fname = fname[7..].to_string();
        }
        if self.is_setter && fname.starts_with("__set__") {
            fname = fname[7..].to_string();
        }
        let has_name = self.calculated_function_name.is_some() || !self.function_name.is_empty();
        let name = has_name.then(|| {
            Rc::from(
                if is_valid_name(&fname, &[]) {
                    fname.clone()
                } else {
                    print_identifier(&fname)
                }
                .as_str(),
            )
        });
        let params: Vec<Rc<str>> = self
            .param_names
            .iter()
            .enumerate()
            .map(|(index, pname)| {
                let resolved = if pname.is_empty() {
                    match &self.param_registers {
                        Some(registers) => registers
                            .get(index)
                            .map_or_else(String::new, |reg| RegisterNumber::new(*reg).translate()),
                        None => RegisterNumber::new(
                            self.reg_start + i32::try_from(index).unwrap_or(i32::MAX),
                        )
                        .translate(),
                    }
                } else {
                    pname.clone()
                };
                let text = if is_valid_name(&resolved, &[]) {
                    resolved
                } else {
                    print_identifier(&resolved)
                };
                Rc::from(text.as_str())
            })
            .collect();
        crate::ir::Expr::at(
            crate::ir::ExprKind::As2Function {
                name,
                getter: self.is_getter,
                setter: self.is_setter,
                params,
                body,
            },
            line,
        )
    }
    pub(super) fn printed_name(&self, local_data: &LocalData) -> String {
        match &self.calculated_function_name {
            Some(id) => current_arena().map_or_else(
                || self.function_name.clone(),
                |arena| to_string_no_quotes_text(arena.borrow().get(*id), local_data),
            ),
            None => self.function_name.clone(),
        }
    }

    pub(super) fn function_name_tokens(
        &self,
        local_data: &LocalData,
    ) -> crate::graph::item_tokens::ItemTokens {
        let mut fname = match &self.calculated_function_name {
            Some(id) => current_arena().map_or_else(
                || self.function_name.clone(),
                |arena| to_string_no_quotes_text(arena.borrow().get(*id), local_data),
            ),
            None => self.function_name.clone(),
        };
        if self.is_getter && fname.starts_with("__get__") {
            fname = fname[7..].to_string();
        }
        if self.is_setter && fname.starts_with("__set__") {
            fname = fname[7..].to_string();
        }
        let text = if is_valid_name(&fname, &[]) {
            fname
        } else {
            print_identifier(&fname)
        };
        crate::graph::item_tokens::ItemTokens::literal_as2(&format!(" {text}"))
    }
}
