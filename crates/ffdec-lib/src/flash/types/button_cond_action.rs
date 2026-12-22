// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.BUTTONCONDACTION`.
//! Documented deferrals: SWF/tag back-references
//! and the ASMSource script export (action bytes
//! kept raw).

use crate::flash::helpers::byte_array_range::ByteArrayRange;

/// Button conditional action (Java
/// `BUTTONCONDACTION`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "ButtonCondAction condition byte: the seven transition bits are independent spec fields identifying the button state transition that fires the action"
)]
#[derive(Debug, Clone)]
pub struct ButtonCondAction {
    /// Is last in list (Java `isLast`).
    pub is_last: bool,
    /// Idle→OverDown condition (Java
    /// `condIdleToOverDown`).
    pub cond_idle_to_over_down: bool,
    /// OutDown→Idle condition (Java
    /// `condOutDownToIdle`).
    pub cond_out_down_to_idle: bool,
    /// OutDown→OverDown condition (Java
    /// `condOutDownToOverDown`).
    pub cond_out_down_to_over_down: bool,
    /// OverDown→OutDown condition (Java
    /// `condOverDownToOutDown`).
    pub cond_over_down_to_out_down: bool,
    /// OverDown→OverUp condition (Java
    /// `condOverDownToOverUp`).
    pub cond_over_down_to_over_up: bool,
    /// OverUp→OverDown condition (Java
    /// `condOverUpToOverDown`).
    pub cond_over_up_to_over_down: bool,
    /// OverUp→Idle condition (Java
    /// `condOverUpToIddle` — upstream spelling).
    pub cond_over_up_to_iddle: bool,
    /// Idle→OverUp condition (Java
    /// `condIdleToOverUp`).
    pub cond_idle_to_over_up: bool,
    /// Key press code (Java `condKeyPress`, UB[7]).
    pub cond_key_press: i32,
    /// OverDown→Idle condition (Java
    /// `condOverDownToIdle`).
    pub cond_over_down_to_idle: bool,
    /// Raw action bytes (Java `actionBytes`).
    pub action_bytes: ByteArrayRange,
}

impl ButtonCondAction {
    /// Fresh action (Java `(SWF, tag)` constructor:
    /// `actionBytes` empty, conditions false).
    #[must_use]
    pub fn new() -> Self {
        Self {
            is_last: false,
            cond_idle_to_over_down: false,
            cond_out_down_to_idle: false,
            cond_out_down_to_over_down: false,
            cond_over_down_to_out_down: false,
            cond_over_down_to_over_up: false,
            cond_over_up_to_over_down: false,
            cond_over_up_to_iddle: false,
            cond_idle_to_over_up: false,
            cond_key_press: 0,
            cond_over_down_to_idle: false,
            action_bytes: ByteArrayRange::empty(),
        }
    }
}

impl Default for ButtonCondAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ButtonCondAction {
    /// `on(...)` header text (Java
    /// `BUTTONCONDACTION.getHeader(false)`,
    /// BUTTONCONDACTION.java:310-348).
    #[must_use]
    pub fn header(&self) -> String {
        use super::clip_actions::key_to_string;
        use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;

        let mut events: Vec<String> = Vec::new();
        if self.cond_over_up_to_over_down {
            events.push("press".to_string());
        }
        if self.cond_over_down_to_over_up {
            events.push("release".to_string());
        }
        if self.cond_out_down_to_idle {
            events.push("releaseOutside".to_string());
        }
        if self.cond_idle_to_over_up {
            events.push("rollOver".to_string());
        }
        if self.cond_over_up_to_iddle {
            events.push("rollOut".to_string());
        }
        if self.cond_over_down_to_out_down || self.cond_over_down_to_idle {
            events.push("dragOut".to_string());
        }
        if self.cond_out_down_to_over_down || self.cond_idle_to_over_down {
            events.push("dragOver".to_string());
        }
        if self.cond_key_press > 0 {
            events.push(format!(
                "keyPress \"{}\"",
                escape_action_script_string(&key_to_string(self.cond_key_press))
            ));
        }
        format!("on({})", events.join(", "))
    }
}
