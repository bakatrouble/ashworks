// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/swf1/*` (SWF1-era actions):
//! `ActionGotoFrame`, `ActionGetURL`, `ActionNextFrame`,
//! `ActionPrevFrame`, `ActionPlay`, `ActionStop`,
//! `ActionToggleQuality`.
//!
//! Documented deviations: `execute` interpreter bodies,
//! per-subclass `translate` long overloads (model items)
//! and FlasmLexer constructors are deferred to later
//! slices (see `action` module doc); wire reads and Java
//! `toString` forms are ported.

use std::any::Any;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

use super::action::{Action, ActionBase, UTF8_CHARSET};

macro_rules! simple_action {
    ($name:ident, $code:expr, $label:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
        pub struct $name {
            /// Shared action state.
            pub base: ActionBase,
        }

        impl $name {
            /// Constructs the action (Java constructor).
            #[must_use]
            pub fn new() -> Self {
                Self {
                    base: ActionBase::new($code, 0, UTF8_CHARSET),
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl Action for $name {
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

            fn java_to_string(&self) -> String {
                $label.to_string()
            }
        }
    };
}

simple_action!(
    ActionNextFrame,
    0x04,
    "NextFrame",
    "Next frame (Java `ActionNextFrame`)."
);
simple_action!(
    ActionPrevFrame,
    0x05,
    "PrevFrame",
    "Previous frame (Java `ActionPrevFrame`)."
);
simple_action!(ActionPlay, 0x06, "Play", "Play (Java `ActionPlay`).");
simple_action!(ActionStop, 0x07, "Stop", "Stop (Java `ActionStop`).");
simple_action!(
    ActionToggleQuality,
    0x08,
    "ToggleQuality",
    "Toggle quality (Java `ActionToggleQuality`)."
);

/// Goto frame (Java `ActionGotoFrame`).
#[derive(Debug, Clone)]
pub struct ActionGotoFrame {
    /// Shared action state.
    pub base: ActionBase,
    /// Frame number, 0-based (Java `frame`).
    pub frame: i32,
}

impl ActionGotoFrame {
    /// Constructs the action (Java `(frame, charset)`
    /// constructor).
    #[must_use]
    pub fn new(frame: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x81, 2, charset),
            frame,
        }
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let frame = sis.read_ui16()?;
        Ok(Self {
            base: ActionBase::new(0x81, action_length, UTF8_CHARSET),
            frame,
        })
    }
}

impl Action for ActionGotoFrame {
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
        2
    }

    fn java_to_string(&self) -> String {
        format!("GotoFrame {}", self.frame)
    }
}

/// Get URL (Java `ActionGetURL`).
#[derive(Debug, Clone)]
pub struct ActionGetURL {
    /// Shared action state.
    pub base: ActionBase,
    /// URL string (Java `urlString`).
    pub url_string: String,
    /// Target string (Java `targetString`).
    pub target_string: String,
}

impl ActionGetURL {
    /// Constructs the action (Java `(urlString,
    /// targetString, charset)` constructor).
    #[must_use]
    pub fn new(url_string: &str, target_string: &str, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x83, 0, charset),
            url_string: url_string.to_string(),
            target_string: target_string.to_string(),
        }
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let url_string = sis.read_string()?;
        let target_string = sis.read_string()?;
        Ok(Self {
            base: ActionBase::new(0x83, action_length, UTF8_CHARSET),
            url_string,
            target_string,
        })
    }
}

impl Action for ActionGetURL {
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
        // Java: Utf8Helper.getBytesLength(url) +
        // getBytesLength(target) + 2 (UTF-8 stand-in).
        i32::try_from(self.url_string.len() + self.target_string.len() + 2).unwrap_or(i32::MAX)
    }

    fn java_to_string(&self) -> String {
        format!(
            "GetURL \"{}\", \"{}\"",
            escape_action_script_string(&self.url_string),
            escape_action_script_string(&self.target_string)
        )
    }
}
