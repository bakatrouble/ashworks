// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `swf7/ActionTry.java` (split from `field`
//! for the layout gate; mapping in the port map).
//!
//! Documented deviations: `execute`, `translate`
//! (model items), ASM export and FlasmLexer
//! constructors are deferred to later slices (see
//! the `action` module doc). `from_stream`
//! requires `actionLength >= 7` (Java throws
//! `InvalidActionException` below that, which
//! `readAction` converts to a zero-filled
//! `ActionUnknown`; the reader checks the length
//! before dispatching here).

use std::any::Any;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::action_graph_source::{SharedActionItems, SharedRegNames};
use super::super::model::clauses::try_action_item::TryActionItem;
use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::swf4::push::PushValue;
use super::field::ub_i32;
use super::try_catch_parse::{parse_catch_typed, take_part};

/// Try/catch/finally (Java `ActionTry`).
#[derive(Debug, Clone)]
pub struct ActionTry {
    /// Shared action state.
    pub base: ActionBase,
    /// Reserved bits (Java `reserved`).
    pub reserved: i32,
    /// Catch target is a register (Java
    /// `catchInRegisterFlag`).
    pub catch_in_register_flag: bool,
    /// Finally block present (Java `finallyBlockFlag`).
    pub finally_block_flag: bool,
    /// Catch block present (Java `catchBlockFlag`).
    pub catch_block_flag: bool,
    /// Catch variable name (Java `catchName`, when not
    /// in a register).
    pub catch_name: Option<String>,
    /// Catch register (Java `catchRegister`, when in a
    /// register).
    pub catch_register: i32,
    /// Try body size (Java `trySize`).
    pub try_size: i64,
    /// Catch body size (Java `catchSize`).
    pub catch_size: i64,
    /// Finally body size (Java `finallySize`).
    pub finally_size: i64,
    /// SWF version this was read under (Java
    /// `version`).
    pub version: i32,
}

impl ActionTry {
    /// Constructs the action (Java 10-argument
    /// constructor, in Java parameter order).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "Java constructor arity mirrors the upstream signature"
    )]
    pub fn new(
        catch_in_register_flag: bool,
        finally_block_flag: bool,
        catch_block_flag: bool,
        catch_name: Option<String>,
        catch_register: i32,
        try_size: i64,
        catch_size: i64,
        finally_size: i64,
        version: i32,
        charset: &str,
    ) -> Self {
        Self {
            base: ActionBase::new(0x8F, 0, charset),
            reserved: 0,
            catch_in_register_flag,
            finally_block_flag,
            catch_block_flag,
            catch_name,
            catch_register,
            try_size,
            catch_size,
            finally_size,
            version,
        }
    }

    /// Reads the header (Java `(actionLength, sis,
    /// version)` constructor); requires
    /// `action_length >= 7` (see module doc). Bodies
    /// are not consumed here.
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
        version: i32,
    ) -> Result<Self, EndOfStreamException> {
        let reserved = ub_i32(sis, 5)?;
        let catch_in_register_flag = sis.read_ub(1)? == 1;
        let finally_block_flag = sis.read_ub(1)? == 1;
        let catch_block_flag = sis.read_ub(1)? == 1;
        let try_size = i64::from(sis.read_ui16()?);
        let catch_size = i64::from(sis.read_ui16()?);
        let finally_size = i64::from(sis.read_ui16()?);
        let (catch_name, catch_register) = if catch_in_register_flag {
            (None, sis.read_ui8()?)
        } else {
            (Some(sis.read_string()?), 0)
        };
        Ok(Self {
            base: ActionBase::new(0x8F, action_length, UTF8_CHARSET),
            reserved,
            catch_in_register_flag,
            finally_block_flag,
            catch_block_flag,
            catch_name,
            catch_register,
            try_size,
            catch_size,
            finally_size,
            version,
        })
    }

    /// Container sizes (Java `getContainerSizes`:
    /// try size, then catch/finally sizes when their
    /// flags are set).
    #[must_use]
    pub fn get_container_sizes(&self) -> Vec<i64> {
        let mut ret = vec![self.try_size];
        if self.catch_block_flag {
            ret.push(self.catch_size);
        }
        if self.finally_block_flag {
            ret.push(self.finally_size);
        }
        ret
    }

    /// Total declared body bytes (sum of all three
    /// sizes; the minimal reader's skip amount).
    #[must_use]
    pub fn total_body_size(&self) -> i64 {
        self.try_size + self.catch_size + self.finally_size
    }
}

impl Action for ActionTry {
    fn action_container_window(&self) -> Option<(i64, Vec<i64>)> {
        Some((
            i64::from(
                self.base
                    .bytes_length_for(Action::content_bytes_length(self)),
            ),
            self.get_container_sizes(),
        ))
    }

    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_box(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn action_translate_container(
        &self,
        mut content: Vec<Vec<crate::ir::Stmt>>,
        _line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _reg_names: &SharedRegNames,
        _variables: &SharedActionItems,
        _functions: &SharedActionItems,
    ) {
        // Java translateContainer (typed-catch parsing in
        // `parse_catch_typed` below). Step-7 flip: the
        // try statement is emitted as a recorded-IR
        // carrier (converted verbatim downstream).
        let try_commands = take_part(&mut content, 0);
        let mut catch_names: Vec<crate::ir::ExprRef> = Vec::new();
        let mut catch_types: Vec<Option<crate::ir::ExprRef>> = Vec::new();
        let mut catch_commands: Vec<Vec<crate::ir::Stmt>> = Vec::new();
        let mut p = 0usize;
        if self.catch_block_flag {
            p += 1;
            let body = take_part(&mut content, p);
            if self.catch_in_register_flag {
                parse_catch_typed(
                    body,
                    self.catch_register,
                    &mut catch_names,
                    &mut catch_types,
                    &mut catch_commands,
                );
            } else {
                catch_names.push(crate::ir::Expr::new(crate::ir::ExprKind::Lit(
                    crate::ir::Lit::Str(std::rc::Rc::from(
                        self.catch_name.clone().unwrap_or_default().as_str(),
                    )),
                )));
                catch_types.push(None);
                catch_commands.push(body);
            }
        }
        let finally_commands = if self.finally_block_flag {
            p += 1;
            take_part(&mut content, p)
        } else {
            Vec::new()
        };
        fn expr_text(expr: &crate::ir::ExprRef) -> String {
            match &expr.kind {
                crate::ir::ExprKind::NameExpr { text, .. } => text.to_string(),
                crate::ir::ExprKind::Lit(crate::ir::Lit::Str(text)) => text.to_string(),
                crate::ir::ExprKind::GetVariable { name, .. } => match &name.kind {
                    crate::ir::ExprKind::Lit(crate::ir::Lit::Str(text)) => text.to_string(),
                    _ => String::new(),
                },
                _ => String::new(),
            }
        }
        let catches: Vec<crate::ir::Catch> = catch_names
            .iter()
            .enumerate()
            .map(|(index, name_expr)| {
                let name_text = expr_text(name_expr);
                let var = if name_text.is_empty() {
                    TryActionItem::DEFAULT_EXCEPTION_NAME.to_string()
                } else if !super::super::model::action_item::is_valid_name(&name_text, &[]) {
                    super::super::model::action_item::print_identifier(&name_text)
                } else {
                    name_text
                };
                let ty = catch_types
                    .get(index)
                    .and_then(|t| t.as_ref())
                    .map(|t| expr_text(t))
                    .unwrap_or_default();
                crate::ir::Catch {
                    var,
                    ty,
                    body: catch_commands.get(index).cloned().unwrap_or_default(),
                }
            })
            .collect();
        stack.add_to_output(Box::new(
            crate::graph::model::ir_only_item::IrOnlyItem::new_stmts(vec![crate::ir::Stmt::Try {
                body: try_commands,
                catches,
                finally: Some(finally_commands),
            }]),
        ));
    }

    fn content_bytes_length(&self) -> i32 {
        // Java: 8 (+ name length, no NUL, when the
        // catch target is a name; the +1 in the base 8
        // accounts for the register byte or the NUL).
        let mut res: i32 = 8;
        if !self.catch_in_register_flag {
            let name_len = self.catch_name.as_ref().map_or(0, String::len);
            res += i32::try_from(name_len).unwrap_or(i32::MAX);
        }
        res
    }
}
