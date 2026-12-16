//! `Import` language item.

use crate::FormatOptions;
use crate::items::ItemFormat;
use core::fmt::Write as _;
use genco::fmt;

/// An AS3 import directive. The qualified name is trusted AS3 source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Import(pub String);

impl ItemFormat for Import {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        out.write_str("import ")?;
        out.write_str(&self.0)?;
        out.write_str(config.semicolon())
    }
}
