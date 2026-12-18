// SPDX-License-Identifier: LGPL-3.0-or-later
//! Writer hook ports split from
//! `graph_text_writer` for the layout gate:
//! `appendNoHilight` / `appendWithData` /
//! `spaceBeforeCallParenthesis` /
//! `addCurrentMethodData` (Java
//! `GraphTextWriter` abstract/concrete hooks).
//!
//! Span behavior (FLEX-223): `append_with_data`
//! records an instruction span merging frame +
//! call data (Java `HighlightedTextWriter`);
//! `append_no_hilight` never records (Java
//! `appendNoHilight` bypass). The plain-writer
//! text is identical either way.
//! `spaceBeforeCallParenthesis` reads the
//! shipped `CodeFormatting` defaults (both
//! false, CodeFormatting.java:46/51; the port
//! writer carries no formatting state — see the
//! parent module doc), so it is a no-op in text
//! until a formatting-aware writer lands.

use std::cell::RefCell;
use std::rc::Rc;

use super::{GraphTextWriter, HighlightedSpan};
use crate::flash::helpers::hilight::highlight_data::HighlightData;

/// `CodeFormatting.spaceBeforeParenthesesMethodCallParentheses`
/// shipped default (CodeFormatting.java:46).
const SPACE_BEFORE_METHOD_CALL_PARENTHESES: bool = false;
/// `CodeFormatting.spaceBeforeParenthesesMethodCallEmptyParentheses`
/// shipped default (CodeFormatting.java:51).
const SPACE_BEFORE_METHOD_CALL_EMPTY_PARENTHESES: bool = false;

impl GraphTextWriter {
    /// Append without highlight tracking (Java
    /// `appendNoHilight(String)`, GraphTextWriter.java:373):
    /// never records a span.
    pub fn append_no_hilight(&mut self, s: &str) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += s.len();
            return self;
        }
        self.buf.push_str(s);
        self
    }

    /// Append an integer without highlight tracking
    /// (Java `appendNoHilight(int)`, GraphTextWriter.java:366).
    pub fn append_no_hilight_int(&mut self, value: i32) -> &mut Self {
        let text = value.to_string();
        self.append_no_hilight(&text)
    }

    /// Append text carrying highlight data (Java
    /// `appendWithData`, GraphTextWriter.java:299):
    /// records a span merging offset-frame data
    /// with `data` when a frame is active.
    pub fn append_with_data(&mut self, s: &str, data: &HighlightData) -> &mut Self {
        self.append_recorded(s, Some(data))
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

impl GraphTextWriter {
    /// Shared append core (Java `append(String)` →
    /// highlighted `appendWithData`): records an
    /// instruction span when an offset frame is
    /// active (merged frame data + `extra`),
    /// mirroring `HighlightedTextWriter.appendWithData`.
    pub(super) fn append_recorded(&mut self, s: &str, extra: Option<&HighlightData>) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += s.len();
            return self;
        }
        let start = self.buf.len();
        self.buf.push_str(s);
        self.record_span(start, s.len(), extra);
        self
    }

    /// Records one instruction span if an offset
    /// frame is active (Java `appendWithData`
    /// span creation with merged data).
    pub(super) fn record_span(&mut self, start: usize, len: usize, extra: Option<&HighlightData>) {
        if let Some(frame) = self.offset_stack.last() {
            let mut data = frame.borrow().clone().unwrap_or_default();
            if let Some(extra) = extra {
                data.merge(extra);
            }
            self.spans.push(HighlightedSpan { start, len, data });
        }
    }

    /// Appends text (Java `append(String)`).
    pub fn append(&mut self, s: &str) -> &mut Self {
        self.append_recorded(s, None)
    }

    /// Appends a character (Java `append(char)` →
    /// `append(String)`; NulWriter counts 1 per char).
    pub fn append_char(&mut self, c: char) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += 1;
            return self;
        }
        let start = self.buf.len();
        self.buf.push(c);
        self.record_span(start, c.len_utf8(), None);
        self
    }

    /// Appends an integer in decimal (Java `append(int)` →
    /// `append(String)`).
    pub fn append_int(&mut self, value: i32) -> &mut Self {
        let text = value.to_string();
        self.append_recorded(&text, None)
    }

    /// Appends a long in decimal (Java `append(long)` →
    /// `append(String)`).
    pub fn append_long(&mut self, value: i64) -> &mut Self {
        let text = value.to_string();
        self.append_recorded(&text, None)
    }

    /// Pushes an offset frame (Java
    /// `HighlightedTextWriter.startOffset`): shared
    /// src-data cell read live at each append, so
    /// `appendTo` mutations are reflected (Java
    /// passes the `HighlightData` by reference).
    pub fn start_offset(&mut self, data: Rc<RefCell<Option<HighlightData>>>) -> &mut Self {
        self.offset_stack.push(data);
        self
    }

    /// Pops the offset frame (Java `endOffset`).
    pub fn end_offset(&mut self) -> &mut Self {
        self.offset_stack.pop();
        self
    }

    /// Recorded instruction spans (Java
    /// `instructionHilights`), in append order.
    #[must_use]
    pub fn highlight_spans(&self) -> &[HighlightedSpan] {
        &self.spans
    }
}
