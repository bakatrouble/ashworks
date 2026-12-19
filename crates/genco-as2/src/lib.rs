//! Genco-based ActionScript 2 source construction.
//!
//! [`Tokens`] and the standard Genco quoting macros can express AS2 constructs
//! beyond the dedicated item helpers in `items`/`helpers`. Names and raw token
//! fragments are caller-provided source, not validated or escaped identifiers.
//! AS1 timeline
//! scripts are the restricted subset of this surface without class/prototype
//! syntax; see `docs/workflow/genco-as2.md`.
//!
//! ```
//! use genco::quote;
//! use genco_as2::{FormatOptions, PrototypeClassItem, PrototypeMethod, helpers};
//!
//! let ctor_expr = helpers::AssignmentItem::tokens(
//!     &quote!(this.x),
//!     "=",
//!     &quote!(1),
//! );
//! let ctor_body = helpers::ExpressionStatementItem::tokens(&ctor_expr);
//! let method_body = helpers::ReturnItem::tokens(Some(&quote!(this.x)));
//! let rendered = PrototypeClassItem::tokens(
//!     "_global.Foo",
//!     None,
//!     &[],
//!     None,
//!     &ctor_body,
//!     &[PrototypeMethod {
//!         name: "getX",
//!         parameters: &[],
//!         return_type: None,
//!         body: &method_body,
//!     }],
//!     &[],
//! );
//! let source = FormatOptions::default().format_file(&rendered)?;
//! assert!(source.contains("_global.Foo = function()"));
//! assert!(source.contains("_global.Foo.prototype.getX = function()"));
//! # Ok::<(), genco::fmt::Error>(())
//! ```

use core::fmt::Write as _;
use genco::fmt;

pub mod helpers;
mod items;
use items::ItemFormat;
mod options;
pub use items::*;
pub use options::*;

/// Short alias for the language configuration passed to Genco.
pub type Config = FormatOptions;

/// Genco token stream formatted as ActionScript 2.
pub type Tokens = genco::Tokens<As2>;

// Registration table (FLEX-264 S4): one macro entry per item type;
// each delegates to the type's ItemFormat::format_item.
macro_rules! lang_items {
    ($($name:ident),+ $(,)?) => {
        genco::impl_lang! {
            /// ActionScript 2 formatting specialization.
            pub As2 {
            type Config = FormatOptions;
            type Format = ();
            type Item = Any;

            fn write_quoted(out: &mut fmt::Formatter<'_>, input: &str) -> fmt::Result {
                for ch in input.chars() {
                    match ch {
                        '"' => out.write_str("\\\"")?,
                        '\\' => out.write_str("\\\\")?,
                        '\n' => out.write_str("\\n")?,
                        '\r' => out.write_str("\\r")?,
                        '\t' => out.write_str("\\t")?,
                        '\u{08}' => out.write_str("\\b")?,
                        '\u{0c}' => out.write_str("\\f")?,
                        c if c.is_control() => write!(out, "\\u{:04x}", u32::from(c))?,
                        '\u{2028}' => out.write_str("\\u2028")?,
                        '\u{2029}' => out.write_str("\\u2029")?,
                        c => out.write_char(c)?,
                    }
                }
                Ok(())
            }
            }
            $($name($name) {
                fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
                    self.format_item(out, config, format)
                }
            })+
        }
    };
}

lang_items!(
    Declaration,
    Expression,
    Statement,
    BinaryItem,
    ClassItem,
    InterfaceItem,
    IfItem,
    FunctionItem,
    SignatureItem,
    CallItem,
    BlockItem,
    ArrayItem,
    ReturnItem,
    GroupItem,
    PrefixItem,
    PostfixItem,
    NewItem,
    NewExpressionItem,
    MemberItem,
    IndexItem,
    ConditionalItem,
    ObjectItem,
    TypeOperatorItem,
    CommaItem,
    SequenceItem,
    ExpressionStatementItem,
    EmptyItem,
    StandaloneBlockItem,
    SuperCallItem,
    ThrowItem,
    WhileItem,
    ForItem,
    ForInItem,
    DoWhileItem,
    BreakItem,
    ContinueItem,
    LabeledItem,
    WithItem,
    TellTargetItem,
    IfFrameLoadedItem,
    BindingsItem,
    VariablesItem,
    VariableItem,
    CommentItem,
    IntrinsicClassItem,
    FunctionAssignmentItem,
    PrototypeMethodItem,
    PrototypeClassItem,
    IncludeItem,
    InitClipItem,
    StrictItem,
    AssignmentItem,
    DeleteItem,
    UndefinedItem,
    NullItem,
    SwitchItem,
    TryItem,
    ConditionalBlockItem,
);
