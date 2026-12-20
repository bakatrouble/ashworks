// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `swf4/ActionGetURL2` (split of `field.rs`
//! for the <400-line layout limit; mapping recorded in
//! the port map). `translate` overload ported in
//! 6e-70 (`translate::url2`); `execute`/ASM export /
//! FlasmLexer constructors deferred. Bit-field reads
//! use the ported `read_ub` (Java consumes one byte
//! total across the fields, as does the port).

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::action::{Action, ActionBase};

/// Get URL level 2 (Java `ActionGetURL2`).
#[derive(Debug, Clone)]
pub struct ActionGetURL2 {
    /// Shared action state.
    pub base: ActionBase,
    /// Send-vars method (Java `sendVarsMethod`).
    pub send_vars_method: i32,
    /// Load target flag (Java `loadTargetFlag`).
    pub load_target_flag: bool,
    /// Load variables flag (Java `loadVariablesFlag`).
    pub load_variables_flag: bool,
    /// Reserved bits (Java `reserved`).
    pub reserved: i32,
}

impl ActionGetURL2 {
    /// `GET_VARS_METHOD` constant (Java `GET`).
    pub const GET: i32 = 1;
    /// `POST_VARS_METHOD` constant (Java `POST`).
    pub const POST: i32 = 2;

    /// Constructs the action (Java `(sendVarsMethod,
    /// loadVariablesFlag, loadTargetFlag, charset)`
    /// constructor).
    #[must_use]
    pub fn new(
        send_vars_method: i32,
        load_variables_flag: bool,
        load_target_flag: bool,
        charset: &str,
    ) -> Self {
        Self {
            base: ActionBase::new(0x9A, 1, charset),
            send_vars_method,
            load_target_flag,
            load_variables_flag,
            reserved: 0,
        }
    }

    /// Reads the flags byte (Java `(actionLength, sis,
    /// charset)` constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
        charset: &str,
    ) -> Result<Self, EndOfStreamException> {
        let load_variables_flag = sis.read_ub(1)? == 1;
        let load_target_flag = sis.read_ub(1)? == 1;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 4-bit reserved field"
        )]
        let reserved = sis.read_ub(4)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 2-bit sendVarsMethod field"
        )]
        let send_vars_method = sis.read_ub(2)? as i32;
        Ok(Self {
            base: ActionBase::new(0x9A, action_length, charset),
            send_vars_method,
            load_target_flag,
            load_variables_flag,
            reserved,
        })
    }
}

impl Action for ActionGetURL2 {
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
        2
    }

    fn java_to_string(&self) -> String {
        format!(
            "GetURL2 {}, {}, {}",
            self.load_variables_flag, self.load_target_flag, self.send_vars_method
        )
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        _static_operation: i32,
        _path: &str,
    ) {
        super::translate::url2::get_url2(
            self,
            super::translate::src_of(self),
            super::translate::line_of(local_data),
            stack,
            output,
        );
    }
}
