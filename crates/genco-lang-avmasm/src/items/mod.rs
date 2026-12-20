//! Language items for ASM/PCode listings.
//!
//! One module per item group; every item renders through
//! its own `ItemFormat` impl, and composite items
//! ([`listing::ListingItem`], [`listing::BlockItem`],
//! [`listing::MethodListingItem`], the header items) build
//! token streams out of the smaller items. There is exactly
//! one rendering path per item shape.

use crate::FormatOptions;
use genco::fmt;

pub mod headers;
pub mod instruction;
pub mod lines;
pub mod listing;

pub use headers::{
    BodyHeaderItem, ClassInfo, MethodHeaderItem, TraitHeaderItem, TraitKind, TraitMetadata,
};
pub use instruction::{InstructionItem, Operand};
pub use lines::{CommentItem, ConstantPoolItem, KeywordLine, LabelItem, TryItem};
pub use listing::{BlockItem, Line, ListingItem, MethodListingItem};

/// Shared signature for ASM language item formatters.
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

/// PCode string escaping: backslash forms for the usual
/// controls, `\"` and `\'`, and `\xHH` for other C0
/// controls. This is the escaping the `Avmasm` lang's
/// `write_quoted` applies, so quoted operands and
/// `quote!` interpolation can never drift apart. It is
/// also the shape the Flasm pcode lexer accepts inside
/// string literals.
pub(crate) fn escape_pcode_into(out: &mut String, value: &str) {
    use core::fmt::Write as _;
    for c in value.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\'' => out.push_str("\\'"),
            c if (c as u32) < 32 => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

/// Quoted, escaped form of a string operand or name
/// (`"..."` with pcode escapes).
pub(crate) fn quoted(value: &str) -> String {
    let mut s = String::with_capacity(value.len() + 2);
    s.push('"');
    escape_pcode_into(&mut s, value);
    s.push('"');
    s
}
