//! AST-shape rules: `no-duplicate-keys`, `no-if-boolean`,
//! `unsafe-negation`, `valid-typeof`, and (FLEX-21 follow-up)
//! `no-trace`, `no-void-operator`, `no-wildcard-import`,
//! `no-boolean-equality`, `strict-equality`,
//! `switch-default`, plus the naming-pattern rules in
//! `lint_naming` (hooked from the walker below).
//!
//! Each mirrors the corresponding Royale node visitor
//! (`NoDuplicateObjectKeysRule`, `NoIfBooleanLiteralRule`,
//! `UnsafeNegationRule`, `ValidTypeofRule`), including its
//! directness: a parenthesized operand is a distinct node in
//! Royale's AST and remains a `Paren` node here, so e.g.
//! `if ((true))` and `(typeof x) == "int"` are not flagged —
//! exactly as in Royale. No rule here needs name resolution:
//! every test is on node kinds and literal payloads.
//!
//! The one position the AST cannot supply is an object-literal
//! key (`ObjectKey` has no span in `asc-frontend`), recovered
//! from the token stream by `lint_tokens::object_key_span` with
//! the object literal's span as fallback.

use crate::lint::{Diagnostic, LintOptions};
use crate::lint_naming;
use crate::lint_suppress::Suppressions;
use asc_frontend::ast::{
    ClassDef, FunctionDef, InterfaceDef, InterfaceMember, Param, Program, Stmt, VarDef,
};
use asc_frontend::lexer::Token;

/// Walk a parsed program, appending findings from the enabled
/// AST-shape rules.
pub(crate) fn lint_ast(
    program: &Program,
    toks: &[Token],
    opts: &LintOptions,
    suppressions: &Suppressions,
    out: &mut Vec<Diagnostic>,
) {
    // Package/import hooks run before the walker borrows `out`.
    lint_naming::check_package_head(program, toks, opts, out, suppressions);
    let mut linter = AstLinter {
        toks,
        opts,
        suppressions,
        out,
        in_class: false,
        class_name: None,
    };
    for package in &program.packages {
        for item in &package.items {
            if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                linter.stmt(stmt);
            }
        }
    }
    for stmt in &program.statements {
        linter.stmt(stmt);
    }
}

pub(crate) struct AstLinter<'a> {
    pub(crate) toks: &'a [Token],
    pub(crate) opts: &'a LintOptions,
    pub(crate) suppressions: &'a Suppressions,
    pub(crate) out: &'a mut Vec<Diagnostic>,
    /// Directly inside a class body (field-name scope test).
    in_class: bool,
    /// Lexically enclosing class name (constructor detection
    /// for function-name).
    class_name: Option<String>,
}

impl AstLinter<'_> {
    pub(crate) fn many(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.stmt(stmt);
        }
    }

    pub(crate) fn param(&mut self, param: &Param) {
        if let Some(default) = &param.default {
            self.expr(default);
        }
    }

    pub(crate) fn var_def(&mut self, def: &VarDef) {
        for binding in &def.bindings {
            if def.is_const {
                lint_naming::check_constant_name(self.opts, self.out, self.suppressions, binding);
            } else if self.in_class {
                lint_naming::check_field_name(self.opts, self.out, self.suppressions, binding);
            }
            if let Some(init) = &binding.init {
                self.expr(init);
            }
        }
    }

    pub(crate) fn function(&mut self, def: &FunctionDef) {
        lint_naming::check_function_name(
            self.opts,
            self.out,
            self.suppressions,
            def,
            self.class_name.as_deref(),
        );
        let was_in_class = self.in_class;
        self.in_class = false;
        for param in &def.sig.params {
            self.param(param);
        }
        if let Some(body) = &def.body {
            self.many(body);
        }
        self.in_class = was_in_class;
    }

    pub(crate) fn class(&mut self, def: &ClassDef) {
        lint_naming::check_class_name(self.opts, self.out, self.suppressions, def);
        let was_in_class = self.in_class;
        let was_class_name = self.class_name.take();
        self.in_class = true;
        self.class_name = Some(def.name.clone());
        self.many(&def.members);
        self.in_class = was_in_class;
        self.class_name = was_class_name;
    }

    pub(crate) fn interface(&mut self, def: &InterfaceDef) {
        lint_naming::check_interface_name(self.opts, self.out, self.suppressions, def);
        for member in &def.members {
            match member {
                InterfaceMember::Method { sig, .. } => {
                    for param in &sig.params {
                        self.param(param);
                    }
                }
                InterfaceMember::Init(stmts) => self.many(stmts),
            }
        }
    }
}
