//! Genco-based ActionScript 3 source construction.
//!
//! [`Tokens`] and the standard Genco quoting macros can express AS3 constructs
//! that do not yet have dedicated helpers. Names and raw token fragments are
//! caller-provided source, not validated or escaped identifiers.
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

    Import(Import) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    Declaration(Declaration) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    Expression(Expression) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    Statement(Statement) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    BinaryItem(BinaryItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ClassItem(ClassItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    IfItem(IfItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    IfStatementItem(IfStatementItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    FunctionItem(FunctionItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    CallItem(CallItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    BlockItem(BlockItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ArrayItem(ArrayItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ReturnItem(ReturnItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    GroupItem(GroupItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    PrefixItem(PrefixItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    PostfixItem(PostfixItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    NewItem(NewItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    NewExpressionItem(NewExpressionItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    MemberItem(MemberItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    MemberSelectorItem(MemberSelectorItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    IndexItem(IndexItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ConditionalItem(ConditionalItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ObjectItem(ObjectItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    VectorItem(VectorItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    DescendantsItem(DescendantsItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    FilterItem(FilterItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    QualifiedItem(QualifiedItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    AttributeItem(AttributeItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ComputedAttributeItem(ComputedAttributeItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    XmlTextItem(XmlTextItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    TypeOperatorItem(TypeOperatorItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    CommaItem(CommaItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    RegexItem(RegexItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    QualifiedIndexItem(QualifiedIndexItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    SequenceItem(SequenceItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ExpressionStatementItem(ExpressionStatementItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    EmptyItem(EmptyItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    StandaloneBlockItem(StandaloneBlockItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    SuperCallItem(SuperCallItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ThrowItem(ThrowItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    WhileItem(WhileItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ForItem(ForItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ForInItem(ForInItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    DoWhileItem(DoWhileItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    BreakItem(BreakItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ContinueItem(ContinueItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    LabeledItem(LabeledItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    WithItem(WithItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    DefaultXmlNamespaceItem(DefaultXmlNamespaceItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    InterfaceItem(InterfaceItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    SignatureItem(SignatureItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    MetadataItem(MetadataItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    NamespaceItem(NamespaceItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    UseNamespaceItem(UseNamespaceItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    IncludeItem(IncludeItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ImportDirectiveItem(ImportDirectiveItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    UsePragmaItem(UsePragmaItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    BindingsItem(BindingsItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    VariablesItem(VariablesItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    PackageItem(PackageItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    VariableItem(VariableItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    CommentItem(CommentItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ApplyTypeItem(ApplyTypeItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    XmlItem(XmlItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ConditionalBlockItem(ConditionalBlockItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    SwitchItem(SwitchItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    TryItem(TryItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
}
