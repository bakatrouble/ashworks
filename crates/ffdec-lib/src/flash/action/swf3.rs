// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/swf3/*`: `ActionGoToLabel`,
//! `ActionSetTarget`, `ActionWaitForFrame`.
//!
//! Documented deviations: `execute` interpreter bodies,
//! per-subclass `translate` long overloads (model items)
//! and FlasmLexer constructors are deferred to later
//! slices (see `action` module doc). The reader fills
//! `skipped` for `ActionStore` actions only in the full
//! jump-queue reader (later slice); the minimal reader
//! leaves it empty, as Java's read-time state.

use std::any::Any;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::action::{Action, ActionBase, UTF8_CHARSET};
use super::special::ActionStore;
use crate::flash::action::action_graph::wait_body::translate_wait_body;
use crate::graph::item_arena::alloc_current;
use crate::graph::model::ir_only_item::IrOnlyItem;

/// Goto label (Java `ActionGoToLabel`).
#[derive(Debug, Clone)]
pub struct ActionGoToLabel {
    /// Shared action state.
    pub base: ActionBase,
    /// Label (Java `label`).
    pub label: String,
}

impl ActionGoToLabel {
    /// Constructs the action (Java `(label, charset)`
    /// constructor).
    #[must_use]
    pub fn new(label: &str, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x8C, 0, charset),
            label: label.to_string(),
        }
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let label = sis.read_string()?;
        Ok(Self {
            base: ActionBase::new(0x8C, action_length, UTF8_CHARSET),
            label,
        })
    }
}

impl Action for ActionGoToLabel {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn content_bytes_length(&self) -> i32 {
        // Java: Utf8Helper.getBytesLength(label) + 1.
        i32::try_from(self.label.len() + 1).unwrap_or(i32::MAX)
    }

    fn java_to_string(&self) -> String {
        format!("GoToLabel \"{}\"", escape_action_script_string(&self.label))
    }
}

/// Set target (Java `ActionSetTarget`).
#[derive(Debug, Clone)]
pub struct ActionSetTarget {
    /// Shared action state.
    pub base: ActionBase,
    /// Target name (Java `targetName`).
    pub target_name: String,
}

impl ActionSetTarget {
    /// Constructs the action (Java `(targetName,
    /// charset)` constructor).
    #[must_use]
    pub fn new(target_name: &str, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x8B, 0, charset),
            target_name: target_name.to_string(),
        }
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let target_name = sis.read_string()?;
        Ok(Self {
            base: ActionBase::new(0x8B, action_length, UTF8_CHARSET),
            target_name,
        })
    }
}

impl Action for ActionSetTarget {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn content_bytes_length(&self) -> i32 {
        // Java: Utf8Helper.getBytesLength(targetName) + 1.
        i32::try_from(self.target_name.len() + 1).unwrap_or(i32::MAX)
    }

    fn java_to_string(&self) -> String {
        format!(
            "SetTarget \"{}\"",
            escape_action_script_string(&self.target_name)
        )
    }
}

/// Wait for frame (Java `ActionWaitForFrame`): stores
/// the following `skip_count` actions (filled by the
/// full reader; empty until then).
pub struct ActionWaitForFrame {
    /// Shared action state.
    pub base: ActionBase,
    /// Frame number (Java `frame`).
    pub frame: i32,
    /// Number of actions to skip/store (Java
    /// `skipCount`).
    pub skip_count: i32,
    /// Stored actions (Java `skipped`).
    pub skipped: Vec<Box<dyn Action>>,
    /// SWF version this was read under (Java
    /// `swfVersion`).
    pub swf_version: i32,
}

impl std::fmt::Debug for ActionWaitForFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionWaitForFrame")
            .field("base", &self.base)
            .field("frame", &self.frame)
            .field("skip_count", &self.skip_count)
            .field("skipped_count", &self.skipped.len())
            .field("swf_version", &self.swf_version)
            .finish()
    }
}

impl Clone for ActionWaitForFrame {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            frame: self.frame,
            skip_count: self.skip_count,
            skipped: self.skipped.iter().map(|a| a.clone_action()).collect(),
            swf_version: self.swf_version,
        }
    }
}

impl ActionWaitForFrame {
    /// Reads the action (Java `(actionLength, sis,
    /// swfVersion)` constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
        swf_version: i32,
    ) -> Result<Self, EndOfStreamException> {
        let frame = sis.read_ui16()?;
        let skip_count = sis.read_ui8()?;
        Ok(Self {
            base: ActionBase::new(0x8A, action_length, UTF8_CHARSET),
            frame,
            skip_count,
            skipped: Vec::new(),
            swf_version,
        })
    }
}

impl Action for ActionWaitForFrame {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn content_bytes_length(&self) -> i32 {
        3
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        static_operation: i32,
        path: &str,
    ) {
        // Step-7 flip: emitted as a recorded-IR carrier
        // statement (converted verbatim downstream).
        let frame_value = i64::from(self.frame) + 1;
        let frame = crate::ir::Expr::new(crate::ir::ExprKind::Lit(
            match i32::try_from(frame_value) {
                Ok(v) => crate::ir::Lit::Int(v, std::rc::Rc::from(v.to_string().as_str()), false),
                Err(_) =>
                {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "AS3 Number is f64; frame index beyond 2^53 is not representable input"
                    )]
                    crate::ir::Lit::Number(frame_value as f64)
                }
            },
        ));
        let body = translate_wait_body(
            local_data,
            &self.skipped,
            self.swf_version,
            &self.base.charset.clone(),
            static_operation,
            path,
        );
        stack.add_to_output(alloc_current(Box::new(IrOnlyItem::new_stmts(vec![
            crate::ir::Stmt::As2IfFrameLoaded {
                frame,
                body,
                store_size: Some(self.skip_count),
            },
        ]))));
    }

    fn java_to_string(&self) -> String {
        "WaitForFrame".to_string()
    }
}

impl ActionStore for ActionWaitForFrame {
    fn get_store_size(&self) -> i32 {
        self.skip_count
    }

    fn set_store(&mut self, store: Vec<Box<dyn Action>>) {
        self.skip_count = i32::try_from(store.len()).unwrap_or(i32::MAX);
        self.skipped = store;
    }
}
