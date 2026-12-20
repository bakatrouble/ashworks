//! One module per AS2 language item.

use crate::FormatOptions;
use genco::fmt;

/// Shared signature for AS2 language item formatters.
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

pub(crate) mod root;
pub use root::*;
pub(crate) mod declarations;
pub use declarations::*;
pub(crate) mod expressions;
pub use expressions::*;
pub(crate) mod statements;
pub use statements::*;
