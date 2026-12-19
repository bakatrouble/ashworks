//! Semantic-shape rules (FLEX-21 follow-up 5), each
//! decidable on the walker layers without a `Resolver`:
//! their Royale predicates are purely syntactic over node
//! shapes, ancestor chains, and token ranges.
//!
//! - `local-var-shadows-field`
//!   (`LocalVarShadowsFieldRule`): a local variable (any
//!   scope whose parent is not a type/package — our
//!   `Scope::Other`, including `for`-init vars and locals
//!   inside closures) whose name equals a direct field
//!   (any member variable, `const` included) of the
//!   lexically enclosing class. Superclass fields are not
//!   consulted, exactly as in Royale.
//! - `no-string-event` (`NoStringEventNameRule`): calls to
//!   `addEventListener` / `removeEventListener` /
//!   `hasEventListener` (bare or member-access callee, any
//!   receiver) whose first argument is directly a string
//!   literal. `dispatchEvent` is not in Royale's list.
//! - `no-constructor-dispatch`
//!   (`NoConstructorDispatchEventRule`): `dispatchEvent`
//!   calls whose nearest enclosing function is a
//!   constructor, as a bare identifier or `this.`/`super.`
//!   member call. No inheritance resolution is involved.
//! - `no-this-closure` (`NoThisInClosureRule`): every
//!   `this` token inside the body braces of a function
//!   that itself has an enclosing function — one finding
//!   per token, per enclosing-function level whose body
//!   range contains it (Royale scans token ranges, so a
//!   `this` two closures deep is reported twice).
//!
//! `local-var-param-name` lives in `lint_naming` with the
//! other naming-pattern rules. The per-binding variable
//! checks (`var_binding`) also live here: they moved out
//! of `lint_ast::var_def` for the line cap.

use crate::asformat::lint::{Diagnostic, LintOptions, RuleId};
use crate::asformat::lint_ast::{AstLinter, Ctx, Scope};
use crate::asformat::lint_checks::push_diag;
use crate::asformat::lint_naming;
use crate::asformat::lint_scope::{self, NsKind};
use crate::asformat::lint_suppress::Suppressions;
use asc_frontend::ast::{
    ClassDef, Expr, ExprKind, FunctionDef, SelectorKind, StmtKind, VarBinding, VarDef,
};
use asc_frontend::lexer::TokenKind;

/// Direct member variable names of `def` (every binding of
/// every member `var`/`const`, matching Royale's class-scope
/// `IVariableNode` children scan).
pub(crate) fn class_field_names(def: &ClassDef) -> Vec<String> {
    let mut names = Vec::new();
    for member in &def.members {
        if let StmtKind::Var(var_def) = &member.kind {
            names.extend(var_def.bindings.iter().map(|b| b.name.to_string()));
        }
    }
    names
}

/// `local-var-shadows-field`: one finding per local binding
/// whose name matches an enclosing-class field. Called
/// only for `Scope::Other` bindings; with no enclosing
/// class (or no fields) it never fires.
pub(crate) fn check_shadows_field(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    fields: &[String],
    class_name: Option<&str>,
    binding: &VarBinding,
) {
    let Some(class_name) = class_name else {
        return;
    };
    if fields.iter().any(|f| f == binding.name) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::LocalVarShadowsField,
            binding.span,
            binding.span.offset,
            format!(
                "Local variable '{}' has the same name as field in class '{class_name}'",
                binding.name
            ),
        );
    }
}

impl AstLinter<'_> {
    /// Per-binding variable checks (moved from
    /// `lint_ast::var_def` for the line cap).
    pub(crate) fn var_binding(&mut self, def: &VarDef, ctx: Ctx, binding: &VarBinding) {
        lint_scope::check_missing_type_var(self.opts, self.out, self.suppressions, binding);
        lint_scope::check_no_any_var(self.opts, self.out, self.suppressions, binding);
        if ctx.scope == Scope::Other {
            if !def.is_const {
                lint_naming::check_local_var_name(self.opts, self.out, self.suppressions, binding);
            }
            check_shadows_field(
                self.opts,
                self.out,
                self.suppressions,
                &self.class_fields,
                self.class_name.as_deref(),
                binding,
            );
        }
        if def.is_const {
            lint_naming::check_constant_name(self.opts, self.out, self.suppressions, binding);
            if ctx.scope == Scope::Class {
                lint_scope::check_static_constant(
                    self.opts,
                    self.out,
                    self.suppressions,
                    def,
                    binding,
                );
            }
        } else if ctx.scope == Scope::Class {
            lint_naming::check_field_name(self.opts, self.out, self.suppressions, binding);
        }
        let qualified = match ctx.scope {
            Scope::Package => match &self.package_name {
                Some(pkg) if !pkg.is_empty() => {
                    format!("{pkg}:{}", binding.name)
                }
                _ => binding.name.to_string(),
            },
            Scope::Class => binding.name.to_string(),
            Scope::Other => String::new(),
        };
        let kind = match ctx.scope {
            Scope::Package => Some(NsKind::PackageVariable),
            Scope::Class => Some(NsKind::Field),
            Scope::Other => None,
        };
        if let Some(kind) = kind {
            lint_scope::check_missing_namespace(
                self.opts,
                self.out,
                self.suppressions,
                kind,
                &def.attrs,
                &qualified,
                def.span,
            );
        }
        if ctx.scope != Scope::Other {
            self.check_asdoc(&def.attrs, def.span);
        }
        if let Some(init) = &binding.init {
            self.expr(init);
        }
    }

    /// `no-string-event`: listener-registration calls with
    /// a directly-string-literal first argument.
    pub(crate) fn check_string_event(&mut self, callee: &Expr, args: &[Expr]) {
        let name = match &callee.kind {
            ExprKind::Ident(name) => Some(name.as_str()),
            ExprKind::Member { selector, .. } => match &selector.kind {
                SelectorKind::Name(name) => Some(name.as_str()),
                _ => None,
            },
            _ => None,
        };
        let Some(name) = name else {
            return;
        };
        if !matches!(
            name,
            "addEventListener" | "removeEventListener" | "hasEventListener"
        ) {
            return;
        }
        let Some(first) = args.first() else {
            return;
        };
        if !matches!(first.kind, ExprKind::Str(_)) {
            return;
        }
        push_diag(
            self.opts,
            self.out,
            self.suppressions,
            RuleId::NoStringEvent,
            first.span,
            first.span.offset,
            format!(
                "Calls to '{name}' must use constant value instead of string literal for event name"
            ),
        );
    }

    /// `no-constructor-dispatch`: `dispatchEvent` from the
    /// nearest enclosing constructor (bare, `this.`, or
    /// `super.` callee only).
    pub(crate) fn check_constructor_dispatch(&mut self, callee: &Expr) {
        let Some(ctor) = self.ctor_name.clone() else {
            return;
        };
        let span = match &callee.kind {
            ExprKind::Ident(name) if name == "dispatchEvent" => callee.span,
            ExprKind::Member { base, selector }
                if matches!(base.kind, ExprKind::This | ExprKind::Super)
                    && matches!(&selector.kind, SelectorKind::Name(n) if n == "dispatchEvent") =>
            {
                // Royale reports at the identifier node; the
                // selector span starts at the dot, so take
                // the name token itself.
                self.toks
                    .iter()
                    .find(|tok| {
                        tok.span.offset >= selector.span.offset
                            && matches!(&tok.kind, TokenKind::Ident(n) if n == "dispatchEvent")
                    })
                    .map_or(selector.span, |tok| tok.span)
            }
            _ => return,
        };
        push_diag(
            self.opts,
            self.out,
            self.suppressions,
            RuleId::NoConstructorDispatch,
            span,
            span.offset,
            format!("Constructor '{ctor}' must not call 'dispatchEvent'"),
        );
    }

    /// `no-this-closure`: flag every `this` token strictly
    /// inside `def`'s body braces. Caller guarantees `def`
    /// has an enclosing function; nested closures' tokens
    /// fall inside this range too, mirroring Royale's
    /// per-function token scan (and its duplicate reports).
    pub(crate) fn scan_this_in_closure(&mut self, def: &FunctionDef) {
        let Some(close) = def.close_span else {
            return;
        };
        let Some(open) = self.brace_match.get(&close.offset).copied() else {
            return;
        };
        for tok in self.toks {
            if tok.span.offset > open.offset
                && tok.span.offset < close.offset
                && matches!(tok.kind, TokenKind::KwThis)
            {
                push_diag(
                    self.opts,
                    self.out,
                    self.suppressions,
                    RuleId::NoThisClosure,
                    tok.span,
                    tok.span.offset,
                    "Closure must not contain 'this' keyword".to_string(),
                );
            }
        }
    }
}
