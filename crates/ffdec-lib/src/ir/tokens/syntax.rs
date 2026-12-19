// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dialect abstraction over the genco item crates.
//!
//! `genco-as3` and `genco-as2` expose the same item constructors
//! over different `Tokens<Lang>` types. [`Syntax`] names those
//! constructors once, so the IR printers are written once and run
//! on either dialect; dialect-only constructs go through
//! [`Syntax::extension_expr`] / [`Syntax::extension_stmt`].

use genco::lang::Lang;

use super::super::{ExprRef, Stmt};
use super::printer::Printer;

/// Tokens of the language `S`.
pub type Toks<S> = genco::Tokens<S>;

/// One `catch` clause for [`Syntax::try_`].
pub struct CatchClause<'a, S: Syntax> {
    /// Variable name.
    pub name: &'a str,
    /// Type (`None` when the dialect/clause has no type).
    pub ty: Option<&'a str>,
    /// Handler body.
    pub body: &'a Toks<S>,
}

/// genco item constructors shared by the AS2 and AS3 crates.
pub trait Syntax: Lang<Config: Default, Item: Clone> + Sized {
    fn array(items: &[Toks<Self>]) -> Toks<Self>;
    fn call(callee: &Toks<Self>, args: &[Toks<Self>]) -> Toks<Self>;
    fn comma(items: &[Toks<Self>]) -> Toks<Self>;
    fn conditional(cond: &Toks<Self>, then_: &Toks<Self>, else_: &Toks<Self>) -> Toks<Self>;
    fn group(inner: &Toks<Self>) -> Toks<Self>;
    fn index(base: &Toks<Self>, index: &Toks<Self>) -> Toks<Self>;
    fn member(base: &Toks<Self>, name: &str) -> Toks<Self>;
    fn new_expr(callee: &Toks<Self>, args: &[Toks<Self>]) -> Toks<Self>;
    fn object(fields: &[(Toks<Self>, Toks<Self>)]) -> Toks<Self>;
    fn postfix(operand: &Toks<Self>, op: &str) -> Toks<Self>;
    fn prefix(op: &str, operand: &Toks<Self>) -> Toks<Self>;

    fn break_(label: Option<&str>) -> Toks<Self>;
    fn comment(text: &str) -> Toks<Self>;
    fn continue_(label: Option<&str>) -> Toks<Self>;
    fn do_while(body: &Toks<Self>, cond: &Toks<Self>) -> Toks<Self>;
    fn expr_stmt(expr: &Toks<Self>) -> Toks<Self>;
    fn for_in(
        binding: &Toks<Self>,
        collection: &Toks<Self>,
        each: bool,
        body: &Toks<Self>,
    ) -> Toks<Self>;
    fn for_(
        init: &Toks<Self>,
        cond: &Toks<Self>,
        step: &Toks<Self>,
        body: &Toks<Self>,
    ) -> Toks<Self>;
    fn if_(cond: &Toks<Self>, then_: &Toks<Self>, else_: Option<&Toks<Self>>) -> Toks<Self>;
    fn labeled(label: &str, item: &Toks<Self>) -> Toks<Self>;
    fn return_(value: Option<&Toks<Self>>) -> Toks<Self>;
    fn sequence(items: &[Toks<Self>]) -> Toks<Self>;
    fn block(body: &Toks<Self>) -> Toks<Self>;
    fn switch(value: Toks<Self>, cases: Vec<(Option<Toks<Self>>, Toks<Self>)>) -> Toks<Self>;
    fn throw(value: &Toks<Self>) -> Toks<Self>;
    fn try_(
        body: &Toks<Self>,
        catches: &[CatchClause<'_, Self>],
        finally: Option<&Toks<Self>>,
    ) -> Toks<Self>;
    fn while_(cond: &Toks<Self>, body: &Toks<Self>) -> Toks<Self>;
    fn with(target: &Toks<Self>, body: &Toks<Self>) -> Toks<Self>;

    /// A pre-built script-level declaration (`Stmt::Decl`, AS3 only).
    fn decl(printer: &Printer<'_, Self>, tokens: &genco_as3::Tokens) -> Toks<Self>;
    /// Dialect-only expression kinds (AS2 store/var/class/...).
    fn extension_expr(printer: &Printer<'_, Self>, expr: &ExprRef) -> Toks<Self>;
    /// Dialect-only statement kinds (AS2 for-in/tellTarget/...).
    fn extension_stmt(printer: &Printer<'_, Self>, stmt: &Stmt) -> Toks<Self>;
}

/// Implements [`Syntax`] for one dialect. Both dialects use this
/// exact shape: the genco item constructors of `$krate`, the
/// `try` clause mapping `$catch_ty`, and the three dialect hooks
/// (`dialect_expr`, `dialect_stmt`, `dialect_decl`) defined by the
/// dialect's own module (`as3.rs` / `as2.rs`).
macro_rules! impl_syntax {
    ($lang:ty, $krate:ident, $catch_ty:path) => {
        impl Syntax for $lang {
            fn array(items: &[Toks<Self>]) -> Toks<Self> {
                $krate::ArrayItem::tokens(items)
            }
            fn call(callee: &Toks<Self>, args: &[Toks<Self>]) -> Toks<Self> {
                $krate::CallItem::tokens(callee, args)
            }
            fn comma(items: &[Toks<Self>]) -> Toks<Self> {
                $krate::CommaItem::tokens(items)
            }
            fn conditional(c: &Toks<Self>, t: &Toks<Self>, e: &Toks<Self>) -> Toks<Self> {
                $krate::ConditionalItem::tokens(c, t, e)
            }
            fn group(inner: &Toks<Self>) -> Toks<Self> {
                $krate::GroupItem::tokens(inner)
            }
            fn index(base: &Toks<Self>, index: &Toks<Self>) -> Toks<Self> {
                $krate::IndexItem::tokens(base, index)
            }
            fn member(base: &Toks<Self>, name: &str) -> Toks<Self> {
                $krate::MemberItem::tokens(base, name)
            }
            fn new_expr(callee: &Toks<Self>, args: &[Toks<Self>]) -> Toks<Self> {
                $krate::NewExpressionItem::tokens(callee, args)
            }
            fn object(fields: &[(Toks<Self>, Toks<Self>)]) -> Toks<Self> {
                $krate::ObjectItem::tokens(fields)
            }
            fn postfix(operand: &Toks<Self>, op: &str) -> Toks<Self> {
                $krate::PostfixItem::tokens(operand, op)
            }
            fn prefix(op: &str, operand: &Toks<Self>) -> Toks<Self> {
                $krate::PrefixItem::tokens(op, operand)
            }
            fn break_(label: Option<&str>) -> Toks<Self> {
                $krate::BreakItem::tokens(label)
            }
            fn comment(text: &str) -> Toks<Self> {
                $krate::CommentItem::tokens(text)
            }
            fn continue_(label: Option<&str>) -> Toks<Self> {
                $krate::ContinueItem::tokens(label)
            }
            fn do_while(body: &Toks<Self>, cond: &Toks<Self>) -> Toks<Self> {
                $krate::DoWhileItem::tokens(body, cond)
            }
            fn expr_stmt(expr: &Toks<Self>) -> Toks<Self> {
                $krate::ExpressionStatementItem::tokens(expr)
            }
            fn for_in(b: &Toks<Self>, c: &Toks<Self>, each: bool, body: &Toks<Self>) -> Toks<Self> {
                $krate::ForInItem::tokens(b, c, each, body)
            }
            fn for_(i: &Toks<Self>, c: &Toks<Self>, s: &Toks<Self>, b: &Toks<Self>) -> Toks<Self> {
                $krate::ForItem::tokens(i, c, s, b)
            }
            fn if_(
                cond: &Toks<Self>,
                then_: &Toks<Self>,
                else_: Option<&Toks<Self>>,
            ) -> Toks<Self> {
                $krate::IfItem::tokens(cond, then_, else_)
            }
            fn labeled(label: &str, item: &Toks<Self>) -> Toks<Self> {
                $krate::LabeledItem::tokens(label, item)
            }
            fn return_(value: Option<&Toks<Self>>) -> Toks<Self> {
                $krate::ReturnItem::tokens(value)
            }
            fn sequence(items: &[Toks<Self>]) -> Toks<Self> {
                $krate::SequenceItem::tokens(items)
            }
            fn block(body: &Toks<Self>) -> Toks<Self> {
                $krate::StandaloneBlockItem::tokens(body)
            }
            fn throw(value: &Toks<Self>) -> Toks<Self> {
                $krate::ThrowItem::tokens(value)
            }
            fn while_(cond: &Toks<Self>, body: &Toks<Self>) -> Toks<Self> {
                $krate::WhileItem::tokens(cond, body)
            }
            fn with(target: &Toks<Self>, body: &Toks<Self>) -> Toks<Self> {
                $krate::WithItem::tokens(target, body)
            }
            fn switch(
                value: Toks<Self>,
                cases: Vec<(Option<Toks<Self>>, Toks<Self>)>,
            ) -> Toks<Self> {
                let cases = cases
                    .into_iter()
                    .map(|(value, body)| $krate::OwnedCase { value, body })
                    .collect();
                let mut tokens = Toks::new();
                tokens.append($krate::SwitchItem { value, cases });
                tokens
            }

            fn try_(
                body: &Toks<Self>,
                catches: &[CatchClause<'_, Self>],
                finally: Option<&Toks<Self>>,
            ) -> Toks<Self> {
                let catches: Vec<$krate::Catch<'_>> = catches
                    .iter()
                    .map(|c| $krate::Catch {
                        name: c.name,
                        ty: $catch_ty(c.ty),
                        body: c.body,
                    })
                    .collect();
                $krate::TryItem::tokens(body, &catches, finally)
            }

            fn decl(printer: &Printer<'_, Self>, tokens: &genco_as3::Tokens) -> Toks<Self> {
                printer.dialect_decl(tokens)
            }

            fn extension_expr(printer: &Printer<'_, Self>, expr: &ExprRef) -> Toks<Self> {
                printer.dialect_expr(expr)
            }

            fn extension_stmt(printer: &Printer<'_, Self>, stmt: &Stmt) -> Toks<Self> {
                printer.dialect_stmt(stmt)
            }
        }
    };
}

/// AS3 `catch (e:Type)`: the type is always printed.
fn as3_catch_ty(ty: Option<&str>) -> &str {
    ty.unwrap_or_default()
}

/// AS2 `catch (e)`: the type is optional.
fn as2_catch_ty(ty: Option<&str>) -> Option<&str> {
    ty
}

impl_syntax!(genco_as3::As3, genco_as3, as3_catch_ty);
impl_syntax!(genco_as2::As2, genco_as2, as2_catch_ty);
