// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `swf5/ActionWith.java` (split of the
//! `swf5` package module's `field` file for the
//! <400-line layout gate; mapping in the port map).

use std::any::Any;
use std::rc::Rc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};
use super::super::action_graph_source::{SharedActionItems, SharedRegNames};
use super::super::model::clauses::with_action_item::WithActionItem;

/// With (Java `ActionWith`, a
/// `GraphSourceItemContainer` whose body handling is
/// deferred; see `swf5` module doc).
#[derive(Debug, Clone)]
pub struct ActionWith {
    /// Shared action state.
    pub base: ActionBase,
    /// Body size in bytes (Java `codeSize`).
    pub code_size: i32,
    /// SWF version this was read under (Java
    /// `version`).
    pub version: i32,
}

impl ActionWith {
    /// Constructs the action (Java `(codeSize, charset)`
    /// constructor).
    #[must_use]
    pub fn new(code_size: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x94, 2, charset),
            code_size,
            version: 0,
        }
    }

    /// Reads the header (Java `(actionLength, sis,
    /// version)` constructor); the body is not consumed
    /// here.
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
        version: i32,
    ) -> Result<Self, EndOfStreamException> {
        let code_size = sis.read_ui16()?;
        Ok(Self {
            base: ActionBase::new(0x94, action_length, UTF8_CHARSET),
            code_size,
            version,
        })
    }

    /// Container sizes (Java `getContainerSizes`:
    /// the single body size).
    #[must_use]
    pub fn get_container_sizes(&self) -> Vec<i64> {
        vec![i64::from(self.code_size)]
    }
}

impl Action for ActionWith {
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

    fn content_bytes_length(&self) -> i32 {
        2
    }

    fn action_translate_container(
        &self,
        content: Vec<Vec<crate::ir::Stmt>>,
        _line_start_item: Option<Rc<dyn GraphSourceItem>>,
        stack: &mut crate::graph::translate_stack::TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _reg_names: &SharedRegNames,
        _variables: &SharedActionItems,
        _functions: &SharedActionItems,
    ) {
        // Java translateContainer: with-item over the
        // popped scope object goes to the output.
        // Step-7 flip: emitted as a recorded-IR carrier
        // statement (converted verbatim downstream).
        let ld = crate::graph::model::local_data::LocalData::new();
        let scope = stack
            .pop_ir(&ld, crate::ir::Dialect::As2)
            .unwrap_or_else(|| crate::ir::Expr::new(crate::ir::ExprKind::Pop(None, 0)));
        let body = content.into_iter().next().unwrap_or_default();
        stack.add_to_output(Box::new(
            crate::graph::model::ir_only_item::IrOnlyItem::new_stmts(vec![crate::ir::Stmt::With {
                target: scope,
                body,
            }]),
        ));
    }
}
