// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (block_item) — FLEX-264 S4 shard of
//! `items::root`; each inline module is one former per-item file.

pub mod block_item {
    //! `BlockItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A braced construct with a trusted source header.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BlockItem {
        pub header: String,
        pub body: Tokens,
    }

    impl ItemFormat for BlockItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append(self.header.clone());
            if config.collapse_empty_blocks && self.body.is_empty() {
                if config.open_brace_new_line {
                    tokens.push();
                    tokens.append("{}");
                } else {
                    tokens.append(" {}");
                }
            } else {
                if config.open_brace_new_line {
                    tokens.push();
                    tokens.append("{");
                } else {
                    tokens.append(" {");
                }
                tokens.indent();
                tokens.append(&self.body);
                tokens.unindent();
                tokens.append("}");
            }
            tokens.format(out, config, format)
        }
    }

    impl BlockItem {
        /// Construct a braced declaration or statement around an already-built body.
        ///
        /// `header` is trusted AS3 source, for example `public class Widget` or
        /// `function run():void`. The body is a token stream, not a quoted string.
        #[must_use]
        pub fn new(header: &str, body: &Tokens) -> Self {
            BlockItem {
                header: header.to_owned(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(header: &str, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(header, body));
            result
        }
    }
}
