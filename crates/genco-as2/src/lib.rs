//! Genco-based ActionScript 2 source construction.
//!
//! [`Tokens`] and the standard Genco quoting macros can express AS2 constructs
//! that do not yet have dedicated helpers. Names and raw token fragments are
//! caller-provided source, not validated or escaped identifiers. AS1 timeline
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
    InterfaceItem(InterfaceItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    IfItem(IfItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    FunctionItem(FunctionItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    SignatureItem(SignatureItem) {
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
    TellTargetItem(TellTargetItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    IfFrameLoadedItem(IfFrameLoadedItem) {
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
    IntrinsicClassItem(IntrinsicClassItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    FunctionAssignmentItem(FunctionAssignmentItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    PrototypeMethodItem(PrototypeMethodItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    PrototypeClassItem(PrototypeClassItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    IncludeItem(IncludeItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    InitClipItem(InitClipItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    StrictItem(StrictItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    AssignmentItem(AssignmentItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    DeleteItem(DeleteItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    UndefinedItem(UndefinedItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
    NullItem(NullItem) {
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
    ConditionalBlockItem(ConditionalBlockItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

}
