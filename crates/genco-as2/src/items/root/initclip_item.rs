//! `InitClipItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// An AS2 initialization-clip script block:
///
/// ```text
/// #initclip 500
/// <body>
/// #endinitclip
/// ```
///
/// FFDec wraps `DoInitAction` scripts this way in XFL output, optionally
/// with a numeric priority on the opening line. The body is indented by
/// the standard block rule (`insert_spaces`/`tab_size`); AS2 has no
/// package-indent toggle. Note FFDec's own XFL writer emits the body
/// flush left, so this item's output differs from FFDec XFL in body
/// indentation only.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InitClipItem {
    pub priority: Option<String>,
    pub body: Tokens,
}

impl ItemFormat for InitClipItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut result = Tokens::new();
        let header = match &self.priority {
            Some(priority) => format!("#initclip {priority}"),
            None => "#initclip".to_owned(),
        };
        result.append(header);
        result.push();
        result.indent();
        result.append(&self.body);
        result.unindent();
        result.push();
        result.append("#endinitclip");
        crate::Declaration::tokens(result).format(out, config, format)
    }
}

impl InitClipItem {
    /// Construct an `#initclip` block. `priority` is trusted AS2 source
    /// (typically a decimal integer string) or `None` for a bare directive.
    #[must_use]
    pub fn new(priority: Option<&str>, body: &Tokens) -> Self {
        InitClipItem {
            priority: priority.map(str::to_owned),
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(priority: Option<&str>, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(priority, body));
        result
    }
}
