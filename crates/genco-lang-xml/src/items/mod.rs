//! One module per XML language item.

use crate::FormatOptions;
use genco::fmt;

/// Shared signature for XML language item formatters.
pub(crate) trait ItemFormat {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "matches Genco's LangItem formatter signature"
    )]
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result;
}

pub(crate) mod nodes;
pub use nodes::*;
