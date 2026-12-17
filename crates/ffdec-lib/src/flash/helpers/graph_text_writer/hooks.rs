// SPDX-License-Identifier: LGPL-3.0-or-later
//! Writer hook ports split from
//! `graph_text_writer` for the layout gate:
//! `appendNoHilight` / `appendWithData` /
//! `spaceBeforeCallParenthesis` /
//! `addCurrentMethodData` (Java
//! `GraphTextWriter` abstract/concrete hooks).
//!
//! Plain-core behavior: highlight spans are
//! dropped (text kept) throughout the port
//! writer, so the no-hilight/data variants append
//! exactly like `append` (Java
//! `StringBuilderTextWriter` impls do the same).
//! `spaceBeforeCallParenthesis` reads the
//! shipped `CodeFormatting` defaults (both
//! false, CodeFormatting.java:46/51; the port
//! writer carries no formatting state — see the
//! parent module doc), so it is a no-op in text
//! until a formatting-aware writer lands.

use super::GraphTextWriter;
use crate::flash::helpers::hilight::highlight_data::HighlightData;

/// `CodeFormatting.spaceBeforeParenthesesMethodCallParentheses`
/// shipped default (CodeFormatting.java:46).
const SPACE_BEFORE_METHOD_CALL_PARENTHESES: bool = false;
/// `CodeFormatting.spaceBeforeParenthesesMethodCallEmptyParentheses`
/// shipped default (CodeFormatting.java:51).
const SPACE_BEFORE_METHOD_CALL_EMPTY_PARENTHESES: bool = false;

impl GraphTextWriter {
    /// Append without highlight tracking (Java
    /// `appendNoHilight(String)`, GraphTextWriter.java:373).
    pub fn append_no_hilight(&mut self, s: &str) -> &mut Self {
        self.append(s)
    }

    /// Append an integer without highlight tracking
    /// (Java `appendNoHilight(int)`, GraphTextWriter.java:366).
    pub fn append_no_hilight_int(&mut self, value: i32) -> &mut Self {
        self.append_int(value)
    }

    /// Append text carrying highlight data (Java
    /// `appendWithData`, GraphTextWriter.java:299;
    /// plain-core impl appends the text only).
    pub fn append_with_data(&mut self, s: &str, _data: &HighlightData) -> &mut Self {
        self.append(s)
    }

    /// Register current-method highlight data (Java
    /// base `addCurrentMethodData`, GraphTextWriter.java:519:
    /// no-op; the highlighted-writer override is not
    /// ported).
    pub fn add_current_method_data(&mut self, _data: HighlightData) -> &mut Self {
        self
    }

    /// Space before a call parenthesis (Java
    /// `spaceBeforeCallParenthesis`, GraphTextWriter.java:503-512).
    pub fn space_before_call_parenthesis(&mut self, arg_count: usize) -> &mut Self {
        if arg_count > 0 {
            if SPACE_BEFORE_METHOD_CALL_PARENTHESES {
                self.append(" ");
            }
        } else if SPACE_BEFORE_METHOD_CALL_EMPTY_PARENTHESES {
            self.append(" ");
        }
        self
    }
}
