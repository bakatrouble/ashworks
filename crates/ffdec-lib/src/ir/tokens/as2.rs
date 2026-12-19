// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2-only IR nodes, printed with the genco-as2 items.

use genco::quote;
use genco_as2::{
    As2, ClassItem, FunctionItem, IfFrameLoadedItem, InterfaceItem, Parameter, StrictItem,
    TellTargetItem, Tokens, VariableItem,
};

use super::super::shape::{self, Prec};
use super::super::{As2ClassMember, As2ClassMemberKind, ExprKind, ExprRef, Stmt};
use super::printer::Printer;
use super::syntax::Syntax;

impl Printer<'_, As2> {
    /// AS2 has no pre-built declaration tokens.
    #[expect(clippy::unused_self, reason = "dialect hook shared with as3.rs")]
    pub(super) fn dialect_decl(&self, _tokens: &genco_as3::Tokens) -> Tokens {
        Tokens::new()
    }

    /// Source text of an expression, for the item constructors that
    /// take trusted source fragments (class/interface names).
    fn expr_text(&self, expr: &ExprRef) -> String {
        self.expr(expr).to_string().unwrap_or_default()
    }

    pub(super) fn dialect_expr(&self, expr: &ExprRef) -> Tokens {
        match &expr.kind {
            ExprKind::As2Store {
                name,
                define,
                temporary,
                hide_value,
                value,
                compound,
                compound_value,
            } => self.store(
                name,
                *define,
                *temporary,
                *hide_value,
                value.as_ref(),
                compound.as_deref(),
                compound_value.as_ref(),
            ),
            ExprKind::As2VarDecl { name, value } => {
                let name_t = self.expr(name);
                if let Some(value) = value {
                    quote!(var $name_t = $(self.expr(value)))
                } else {
                    quote!(var $name_t)
                }
            }
            ExprKind::As2Function { .. } => self.function(expr, ""),
            ExprKind::As2Class {
                name,
                extends,
                implements,
                members,
                uninitialized,
            } => self.class(name, extends.as_ref(), implements, members, uninitialized),
            ExprKind::As2Interface { name, supers } => self.interface(name, supers),
            ExprKind::As2StrictMode { mode: 1 } => StrictItem::tokens(),
            ExprKind::As2StrictMode { mode } => {
                Self::pseudo_call("§§strict", &[quote!($(mode.to_string()))])
            }
            _ => Tokens::new(),
        }
    }

    /// `class Name extends Base implements A, B { members }`.
    fn class(
        &self,
        name: &ExprRef,
        extends: Option<&ExprRef>,
        implements: &[ExprRef],
        members: &[As2ClassMember],
        uninitialized: &[std::rc::Rc<str>],
    ) -> Tokens {
        let mut lines: Vec<Tokens> = Vec::new();
        for member in members {
            let modifiers = if member.static_ { "static" } else { "" };
            lines.push(match &member.kind {
                As2ClassMemberKind::Function(f) => self.function(f, modifiers),
                As2ClassMemberKind::Var(name) => VariableItem::tokens(modifiers, name, None, None),
            });
        }
        for name in uninitialized {
            lines.push(VariableItem::tokens("", name, None, None));
        }
        let extends = extends.map(|e| self.expr_text(e));
        let implements: Vec<String> = implements.iter().map(|i| self.expr_text(i)).collect();
        let implements: Vec<&str> = implements.iter().map(String::as_str).collect();
        ClassItem::tokens(
            "",
            &self.expr_text(name),
            extends.as_deref(),
            &implements,
            &As2::sequence(&lines),
        )
    }

    /// `interface Name extends A, B { }`.
    fn interface(&self, name: &ExprRef, supers: &[ExprRef]) -> Tokens {
        let supers: Vec<String> = supers.iter().map(|s| self.expr_text(s)).collect();
        let supers: Vec<&str> = supers.iter().map(String::as_str).collect();
        InterfaceItem::tokens("", &self.expr_text(name), &supers, &Tokens::new())
    }

    #[expect(clippy::too_many_arguments, reason = "mirrors the As2Store IR fields")]
    fn store(
        &self,
        name: &str,
        define: bool,
        temporary: bool,
        hide_value: bool,
        value: Option<&ExprRef>,
        compound: Option<&str>,
        compound_value: Option<&ExprRef>,
    ) -> Tokens {
        if temporary {
            return value.map_or_else(Tokens::new, |v| self.expr(v));
        }
        let target: Tokens = if define {
            quote!(var $name)
        } else {
            quote!($name)
        };
        match (compound, value) {
            (Some(op), _) => {
                let child = compound_value.map_or_else(Tokens::new, |v| self.expr(v));
                quote!($target $op= $child)
            }
            (None, Some(value)) if !hide_value => quote!($target = $(self.expr(value))),
            (None, _) => target,
        }
    }

    /// An `As2Function` expression as a genco-as2 function item.
    fn function(&self, expr: &ExprRef, modifiers: &str) -> Tokens {
        let ExprKind::As2Function {
            name,
            getter,
            setter,
            params,
            body,
        } = &expr.kind
        else {
            return self.expr(expr);
        };
        let params: Vec<Parameter<'_>> = params
            .iter()
            .map(|name| Parameter {
                name,
                ty: None,
                default: None,
            })
            .collect();
        let mut item = FunctionItem::new(
            modifiers,
            name.as_deref().unwrap_or(""),
            &params,
            None,
            &self.commands(body),
        );
        if *getter {
            item = item.with_getter();
        }
        if *setter {
            item = item.with_setter();
        }
        quote!($item)
    }

    pub(super) fn dialect_stmt(&self, stmt: &Stmt) -> Tokens {
        match stmt {
            Stmt::As2ForIn {
                define,
                variable,
                obj,
                body,
                label,
            } => {
                let variable_t = variable.as_ref().map_or_else(Tokens::new, |v| self.expr(v));
                let binding: Tokens = if *define {
                    quote!(var $variable_t)
                } else {
                    variable_t
                };
                let collection =
                    Self::group_if(shape::precedence(obj) > Prec::Primary, self.expr(obj));
                Self::labeled(
                    *label,
                    As2::for_in(&binding, &collection, false, &self.commands(body)),
                )
            }
            Stmt::As2IfFrameLoaded { frame, body, .. } => {
                IfFrameLoadedItem::tokens(&self.try_expr(frame, "", false), &self.commands(body))
            }
            Stmt::As2TellTarget { target, body } => {
                TellTargetItem::tokens(&self.try_expr(target, "", false), &self.commands(body))
            }
            _ => Tokens::new(),
        }
    }
}
