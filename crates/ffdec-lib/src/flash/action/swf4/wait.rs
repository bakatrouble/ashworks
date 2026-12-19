// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `swf4/ActionWaitForFrame2.java` (split of
//! the `swf4` package module for the <400-line layout
//! gate; mapping recorded in the port map).
//!
//! Documented deviations: `execute` and FlasmLexer
//! construction are deferred to later slices (see the
//! `action` module doc); `translate` landed in 6e-78 via
//! the shared wait-body helper.

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::translate_stack::TranslateStack;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};
use super::super::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem;
use super::super::special::ActionStore;

/// Wait for frame level 2 (Java `ActionWaitForFrame2`):
/// stores the following `skip_count` actions (filled by
/// the full reader; empty until then).
pub struct ActionWaitForFrame2 {
    /// Shared action state.
    pub base: ActionBase,
    /// Number of actions to skip/store (Java
    /// `skipCount`).
    pub skip_count: i32,
    /// Stored actions (Java `skipped`).
    pub skipped: Vec<Box<dyn Action>>,
    /// SWF version this was read under (Java
    /// `swfVersion`).
    pub swf_version: i32,
}

impl std::fmt::Debug for ActionWaitForFrame2 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionWaitForFrame2")
            .field("base", &self.base)
            .field("skip_count", &self.skip_count)
            .field("skipped_count", &self.skipped.len())
            .field("swf_version", &self.swf_version)
            .finish()
    }
}

impl Clone for ActionWaitForFrame2 {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            skip_count: self.skip_count,
            skipped: self.skipped.iter().map(|a| a.clone_box()).collect(),
            swf_version: self.swf_version,
        }
    }
}

impl ActionWaitForFrame2 {
    /// Constructs the action (Java `(skipCount, charset,
    /// swfVersion)` constructor).
    #[must_use]
    pub fn new(skip_count: i32, charset: &str, swf_version: i32) -> Self {
        Self {
            base: ActionBase::new(0x8D, 1, charset),
            skip_count,
            skipped: Vec::new(),
            swf_version,
        }
    }

    /// Reads the action (Java `(actionLength, sis,
    /// swfVersion)` constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
        swf_version: i32,
    ) -> Result<Self, EndOfStreamException> {
        let skip_count = sis.read_ui8()?;
        Ok(Self {
            base: ActionBase::new(0x8D, action_length, UTF8_CHARSET),
            skip_count,
            skipped: Vec::new(),
            swf_version,
        })
    }
}

impl Action for ActionWaitForFrame2 {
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
        1
    }

    fn action_stack_pop_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        static_operation: i32,
        path: &str,
    ) {
        // Step-7 flip: emitted as a recorded-IR carrier
        // statement (converted verbatim downstream).
        let ld = local_data.ir_local_data();
        let frame = stack
            .pop_ir(&ld, crate::ir::Dialect::As2)
            .unwrap_or_else(|| crate::ir::Expr::new(crate::ir::ExprKind::Pop(None, 0)));
        let body = crate::flash::action::action_graph::wait_body::translate_wait_body(
            local_data,
            &self.skipped,
            self.swf_version,
            &self.base.charset.clone(),
            static_operation,
            path,
        );
        stack.add_to_output(Box::new(
            crate::graph::model::ir_only_item::IrOnlyItem::new_stmts(vec![
                crate::ir::Stmt::As2IfFrameLoaded {
                    frame,
                    body,
                    store_size: Some(self.skip_count),
                },
            ]),
        ));
    }

    fn java_to_string(&self) -> String {
        "WaitForFrame2".to_string()
    }
}

impl ActionStore for ActionWaitForFrame2 {
    fn get_store_size(&self) -> i32 {
        self.skip_count
    }

    fn set_store(&mut self, store: Vec<Box<dyn Action>>) {
        self.skip_count = i32::try_from(store.len()).unwrap_or(i32::MAX);
        self.skipped = store;
    }
}
