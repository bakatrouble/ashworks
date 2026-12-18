// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (include_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod include_item {
    //! `IncludeItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An AS2 `#include "file.as"` directive. The path is emitted in double
    /// quotes with `\` and `"` escaped; it is not validated as a filesystem path.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct IncludeItem {
        pub path: String,
    }

    impl ItemFormat for IncludeItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut text = String::from("#include \"");
            for ch in self.path.chars() {
                match ch {
                    '"' => text.push_str("\\\""),
                    '\\' => text.push_str("\\\\"),
                    c => text.push(c),
                }
            }
            text.push('"');
            let mut result = Tokens::new();
            result.append(text);
            crate::Declaration::tokens(result).format(out, config, format)
        }
    }

    impl IncludeItem {
        /// Construct an `#include` directive for `path` (without quotes).
        #[must_use]
        pub fn new(path: &str) -> Self {
            IncludeItem {
                path: path.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(path: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(path));
            result
        }
    }
}
