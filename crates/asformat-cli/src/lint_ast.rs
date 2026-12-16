//! AST-shape rules (see `formatter-linter.md` §6 for the
//! full table): declaration hooks live here; `stmt`/`expr`
//! dispatch in `lint_walk`; checks in `lint_checks`,
//! `lint_naming`, `lint_scope`, `lint_bodies`, `lint_vars`,
//! `lint_docs` (missing-asdoc). The `stmt`/`expr` dispatch
//! itself lives in `lint_walk` (second impl block).
//!
//! Each mirrors its Royale visitor incl. directness
//! (parenthesized operands stay `Paren` nodes in both); no
//! name resolution anywhere. Closures are not `FunctionID`
//! nodes in Royale, so function-scoped checks gate on
//! statement-level definitions (`definition` parameter).
//!
//! Positions the AST cannot supply (object keys, keyword
//! tokens, braces, doc comments) are recovered from the
//! token stream / trivia gaps — see the modules. Walker
//! context: block exemption + declaration scope (`Ctx`),
//! enclosing class/package names, source, brace cursor.

use crate::lint::{Diagnostic, LintOptions};
use crate::lint_bodies;
use crate::lint_naming;
use crate::lint_scope::{self, NsKind};
use crate::lint_suppress::Suppressions;
use asc_frontend::ast::{
    ClassDef, FunctionDef, InterfaceDef, InterfaceMember, Param, Program, Stmt, VarDef,
};
use asc_frontend::lexer::{Span, Token, TokenKind};
use std::collections::HashMap;

/// Declaration scope of a statement list for the scope
/// rules.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Directly in a package body (or script top level).
    Package,
    /// Directly in a class body.
    Class,
    /// Anywhere else (function/nested-block bodies, …).
    Other,
}

/// Per-statement-list walker context: `exempt` marks lists
/// whose parent node is a package, type, or function (the
/// `empty-nested-block` exemption); `scope` is the
/// declaration scope for `missing-namespace` & friends.
#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub(crate) exempt: bool,
    pub(crate) scope: Scope,
}

impl Ctx {
    pub(crate) fn root(scope: Scope) -> Self {
        Self {
            exempt: true,
            scope,
        }
    }

    pub(crate) fn nested() -> Self {
        Self {
            exempt: false,
            scope: Scope::Other,
        }
    }
}

/// Walk a parsed program, appending findings from the enabled
/// AST-shape rules.
pub(crate) fn lint_ast(
    program: &Program,
    toks: &[Token],
    src: &str,
    comments: Vec<crate::lint_comments::CommentInfo>,
    opts: &LintOptions,
    suppressions: &Suppressions,
    out: &mut Vec<Diagnostic>,
) {
    // Package/import hooks run before the walker borrows `out`.
    lint_naming::check_package_head(program, toks, opts, out, suppressions);
    let (brace_match, empty_braces) = brace_pairs(toks);
    let mut linter = AstLinter {
        toks,
        src,
        comments,
        opts,
        suppressions,
        out,
        in_class: false,
        class_name: None,
        package_name: None,
        brace_match,
        empty_braces,
        brace_cursor: 0,
    };
    for package in &program.packages {
        linter.package_name.clone_from(&package.name);
        if let Some(open) = linter.first_open_brace_from(package.span.offset) {
            linter.consume_pair(open);
        }
        let ctx = Ctx::root(Scope::Package);
        for item in &package.items {
            if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                linter.stmt(stmt, ctx);
            }
        }
    }
    linter.package_name = None;
    let ctx = Ctx::root(Scope::Package);
    for stmt in &program.statements {
        linter.stmt(stmt, ctx);
    }
}

/// Token brace matching: right-brace offset -> left-brace
/// span, plus the token-adjacent empty pairs `(open span,
/// close offset)` in source order (the cursor targets for
/// `empty-function-body` / `empty-nested-block` positions;
/// comments are not tokens, so comment-only bodies pair up).
fn brace_pairs(toks: &[Token]) -> (HashMap<usize, Span>, Vec<(Span, usize)>) {
    let mut matching: HashMap<usize, Span> = HashMap::new();
    let mut stack: Vec<Span> = Vec::new();
    let mut empty: Vec<(Span, usize)> = Vec::new();
    for pair in toks.windows(2) {
        if matches!(pair[0].kind, TokenKind::LBrace) && matches!(pair[1].kind, TokenKind::RBrace) {
            empty.push((pair[0].span, pair[1].span.offset));
        }
    }
    for tok in toks {
        match tok.kind {
            TokenKind::LBrace => stack.push(tok.span),
            TokenKind::RBrace => {
                if let Some(open) = stack.pop() {
                    matching.insert(tok.span.offset, open);
                }
            }
            _ => {}
        }
    }
    (matching, empty)
}

pub(crate) struct AstLinter<'a> {
    pub(crate) toks: &'a [Token],
    pub(crate) src: &'a str,
    pub(crate) opts: &'a LintOptions,
    pub(crate) suppressions: &'a Suppressions,
    pub(crate) out: &'a mut Vec<Diagnostic>,
    /// Directly inside a class body (field-name scope test).
    pub(crate) in_class: bool,
    /// Lexically enclosing class name (constructor detection).
    pub(crate) class_name: Option<String>,
    /// Current package name (`Some("")`/None at top level).
    pub(crate) package_name: Option<String>,
    /// Extracted comments (missing-asdoc attachment tests).
    pub(crate) comments: Vec<crate::lint_comments::CommentInfo>,
    /// RBrace offset -> LBrace span.
    pub(crate) brace_match: HashMap<usize, Span>,
    /// Token-adjacent empty brace pairs in source order.
    pub(crate) empty_braces: Vec<(Span, usize)>,
    /// Consumption cursor into `empty_braces` (walker order
    /// is source order; every empty pair is consumed once by
    /// the body that owns it — see `lint_walk`).
    pub(crate) brace_cursor: usize,
}

impl AstLinter<'_> {
    pub(crate) fn many(&mut self, stmts: &[Stmt], ctx: Ctx) {
        for stmt in stmts {
            self.stmt(stmt, ctx);
        }
    }

    pub(crate) fn param(&mut self, param: &Param) {
        if let Some(default) = &param.default {
            self.expr(default);
        }
    }

    pub(crate) fn var_def(&mut self, def: &VarDef, ctx: Ctx) {
        for binding in &def.bindings {
            lint_scope::check_missing_type_var(self.opts, self.out, self.suppressions, binding);
            lint_scope::check_no_any_var(self.opts, self.out, self.suppressions, binding);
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
                    _ => binding.name.clone(),
                },
                Scope::Class => binding.name.clone(),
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
    }

    /// `definition` is true for statement-level functions
    /// (Royale `FunctionID`), false for function-object
    /// expressions; `entry` is the context the function
    /// statement itself sits in.
    pub(crate) fn function(&mut self, def: &FunctionDef, definition: bool, entry: Ctx) {
        lint_naming::check_function_name(
            self.opts,
            self.out,
            self.suppressions,
            def,
            self.class_name.as_deref(),
        );
        let direct_member = entry.scope == Scope::Class;
        let is_constructor = definition
            && direct_member
            && def.name.is_some()
            && def.name.as_deref() == self.class_name.as_deref();
        if definition {
            for param in &def.sig.params {
                lint_scope::check_missing_type_param(self.opts, self.out, self.suppressions, param);
                lint_scope::check_no_any_param(self.opts, self.out, self.suppressions, param);
            }
            lint_scope::check_missing_type_return(
                self.opts,
                self.out,
                self.suppressions,
                def,
                is_constructor,
            );
            lint_scope::check_no_any_return(
                self.opts,
                self.out,
                self.suppressions,
                def,
                is_constructor,
            );
            if is_constructor {
                lint_bodies::check_no_constructor_return_type(
                    self.opts,
                    self.out,
                    self.suppressions,
                    def,
                );
                lint_bodies::check_missing_constructor_super(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    def,
                );
            }
            if direct_member {
                lint_bodies::check_override_super(self.opts, self.out, self.suppressions, def);
            }
            if entry.scope != Scope::Other {
                self.check_asdoc(&def.attrs, def.span);
            }
            if let Some(body) = &def.body {
                crate::lint_vars::check_vars_on_top(self.opts, self.out, self.suppressions, body);
            }
            if let Some(name) = &def.name {
                match entry.scope {
                    Scope::Package => {
                        let qualified = match &self.package_name {
                            Some(pkg) if !pkg.is_empty() => format!("{pkg}:{name}"),
                            _ => name.clone(),
                        };
                        lint_scope::check_missing_namespace(
                            self.opts,
                            self.out,
                            self.suppressions,
                            NsKind::PackageFunction,
                            &def.attrs,
                            &qualified,
                            def.span,
                        );
                    }
                    Scope::Class => lint_scope::check_missing_namespace(
                        self.opts,
                        self.out,
                        self.suppressions,
                        NsKind::Method,
                        &def.attrs,
                        name,
                        def.span,
                    ),
                    Scope::Other => {}
                }
            }
        }
        if let Some(body) = &def.body
            && body.is_empty()
        {
            self.note_empty_function_body(def, definition && !is_constructor);
        }
        let was_in_class = self.in_class;
        self.in_class = false;
        for param in &def.sig.params {
            self.param(param);
        }
        if let Some(body) = &def.body {
            self.many(body, Ctx::root(Scope::Other));
        }
        self.in_class = was_in_class;
    }

    pub(crate) fn class(&mut self, def: &ClassDef, entry: Ctx) {
        lint_naming::check_class_name(self.opts, self.out, self.suppressions, def);
        lint_scope::check_dynamic_class(self.opts, self.out, self.suppressions, def);
        if entry.scope == Scope::Package {
            lint_scope::check_missing_namespace(
                self.opts,
                self.out,
                self.suppressions,
                NsKind::Class,
                &def.attrs,
                &def.name,
                def.span,
            );
        }
        if entry.scope == Scope::Package {
            self.check_asdoc(&def.attrs, def.span);
        }
        if let Some(open) = self.first_open_brace_from(def.span.offset) {
            self.consume_pair(open);
        }
        let was_in_class = self.in_class;
        let was_class_name = self.class_name.take();
        self.in_class = true;
        self.class_name = Some(def.name.clone());
        self.many(&def.members, Ctx::root(Scope::Class));
        self.in_class = was_in_class;
        self.class_name = was_class_name;
    }

    pub(crate) fn interface(&mut self, def: &InterfaceDef, entry: Ctx) {
        lint_naming::check_interface_name(self.opts, self.out, self.suppressions, def);
        if entry.scope == Scope::Package {
            lint_scope::check_missing_namespace(
                self.opts,
                self.out,
                self.suppressions,
                NsKind::Interface,
                &def.attrs,
                &def.name,
                def.span,
            );
        }
        if entry.scope == Scope::Package {
            self.check_asdoc(&def.attrs, def.span);
        }
        if let Some(open) = self.first_open_brace_from(def.span.offset) {
            self.consume_pair(open);
        }
        for member in &def.members {
            match member {
                InterfaceMember::Method { sig, .. } => {
                    for param in &sig.params {
                        self.param(param);
                    }
                }
                InterfaceMember::Init(stmts) => self.many(stmts, Ctx::root(Scope::Other)),
            }
        }
    }
}
