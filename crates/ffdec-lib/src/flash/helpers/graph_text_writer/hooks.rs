// SPDX-License-Identifier: LGPL-3.0-or-later
//! Writer append hooks split from `graph_text_writer`
//! for the layout limit: plain `append` family
//! (Java `GraphTextWriter.append` overloads).
//!
//! Highlight recording was dropped: the writer carries
//! no highlight spans, so every append is plain text
//! (Java `appendNoHilight`/`appendWithData` differed
//! only in span bookkeeping).

use super::GraphTextWriter;

impl GraphTextWriter {
    /// Appends text (Java `append(String)`).
    pub fn append(&mut self, s: &str) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += s.len();
            return self;
        }
        self.buf.push_str(s);
        self
    }

    /// Appends an integer in decimal (Java `append(int)`).
    pub fn append_int(&mut self, value: i32) -> &mut Self {
        let text = value.to_string();
        self.append(&text)
    }

    /// Appends a long in decimal (Java `append(long)`).
    pub fn append_long(&mut self, value: i64) -> &mut Self {
        let text = value.to_string();
        self.append(&text)
    }
}
