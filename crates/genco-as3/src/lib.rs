//! Genco-based ActionScript 3 source construction.
//!
//! [`Tokens`] and the standard Genco quoting macros can express AS3 constructs
//! beyond the dedicated item helpers in `items`/`helpers`. Names and raw token
//! fragments are caller-provided source, not validated or escaped identifiers.
//!
//! ```
//! use genco_as3::{ClassItem, FunctionItem, PackageItem, helpers};
//! use genco::quote;
//!
//! let body = helpers::ReturnItem::tokens(Some(&quote!(42)));
//! let method = FunctionItem::tokens("public", "answer", &[], Some("int"), &body);
//! let class = ClassItem::tokens("public", "Example", None, &[], &method);
//! let source = PackageItem::tokens("demo", &[], &class).to_file_string()?;
//! assert!(source.contains("return 42;"));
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

/// Genco token stream formatted as ActionScript 3.
pub type Tokens = genco::Tokens<As3>;

// Registration table (FLEX-264 S4): one macro entry per item type;
// each delegates to the type's ItemFormat::format_item.
macro_rules! lang_items {
    ($($name:ident),+ $(,)?) => {
        genco::impl_lang! {
            /// ActionScript 3 formatting specialization.
            pub As3 {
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
    Import,
    Declaration,
    Expression,
    Statement,
    BinaryItem,
    ClassItem,
    IfItem,
    IfStatementItem,
    FunctionItem,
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
    MemberSelectorItem,
    IndexItem,
    ConditionalItem,
    ObjectItem,
    VectorItem,
    DescendantsItem,
    FilterItem,
    QualifiedItem,
    AttributeItem,
    ComputedAttributeItem,
    XmlTextItem,
    TypeOperatorItem,
    CommaItem,
    RegexItem,
    QualifiedIndexItem,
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
    DefaultXmlNamespaceItem,
    InterfaceItem,
    SignatureItem,
    MetadataItem,
    NamespaceItem,
    UseNamespaceItem,
    IncludeItem,
    ImportDirectiveItem,
    UsePragmaItem,
    BindingsItem,
    VariablesItem,
    PackageItem,
    VariableItem,
    CommentItem,
    ApplyTypeItem,
    XmlItem,
    ConditionalBlockItem,
    SwitchItem,
    TryItem,
);
