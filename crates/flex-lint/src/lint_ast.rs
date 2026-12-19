//! AST-shape rules (see `formatter-linter.md` §6): walker
//! state and definition-level hooks here; the `Visit`
//! dispatch in `lint_walk` (FLEX-306 port from the hand
//! recursion); checks in `lint_checks`, `lint_naming`,
//! `lint_scope`, `lint_bodies`, `lint_vars`, `lint_docs`.
//!
//! Each mirrors its Royale visitor incl. directness; no name
//! resolution anywhere. Closures are not `FunctionID` nodes, so function checks gate on definitions.
//!
//! Positions the AST cannot supply (object keys, keyword
//! tokens, braces, doc comments) come from tokens/trivia.

use crate::lint::{Diagnostic, LintOptions};
use crate::lint_bodies;
use crate::lint_naming;
use crate::lint_scope::{self, NsKind};
use crate::lint_suppress::Suppressions;
use crate::lint_vars;
use asc_parser::ast::{FunctionDef, Program, Stmt};
use asc_parser::lexer::{Span, Token, TokenKind};
use asc_parser::visit::Visit;
use std::collections::HashMap;

/// Declaration scope of a statement list (scope rules).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Directly in a package body (or script top level).
    Package,
    /// Directly in a class body.
    Class,
    /// Anywhere else (function/nested-block bodies, …).
    Other,
}

/// Walker context: `exempt` = parent is package/type/
/// function (`empty-nested-block` exemption); `scope` =
/// declaration scope for the scope rules.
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

/// Diagnostic + formatter semicolon-site output sinks for
/// one `lint_ast` walk (FU16 sinks are `None` on lint path).
pub(crate) struct LintSinks<'a> {
    pub out: &'a mut Vec<Diagnostic>,
    pub semi: Option<(&'a mut Vec<usize>, &'a mut Vec<usize>)>,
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
    sinks: LintSinks<'_>,
) {
    let LintSinks { out, semi } = sinks;
    // Package/import hooks run before the walker borrows `out`.
    lint_naming::check_package_head(program, toks, opts, out, suppressions);
    let (brace_match, empty_braces) = brace_pairs(toks);
    let (semi_missing, semi_explicit) = match semi {
        Some((missing, explicit)) => (Some(missing), Some(explicit)),
        None => (None, None),
    };
    let mut linter = AstLinter {
        toks,
        src,
        comments,
        opts,
        suppressions,
        out,
        in_class: false,
        class_name: None,
        class_fields: Vec::new(),
        ctor_name: None,
        function_depth: 0,
        package_name: None,
        brace_match,
        empty_braces,
        brace_cursor: 0,
        semi_missing,
        semi_explicit,
        ctx_stack: Vec::new(),
    };
    linter.visit_program(program);
}

/// Token brace matching: RBrace offset -> LBrace span, plus
/// token-adjacent empty pairs in source order (empty-body
/// cursor targets; comments are not tokens, so they pair).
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
    pub(crate) in_class: bool,               // directly inside a class body
    pub(crate) class_name: Option<String>,   // enclosing class (ctor detection)
    pub(crate) class_fields: Vec<String>,    // direct members (shadows-field)
    pub(crate) ctor_name: Option<String>,    // enclosing constructor, if any
    pub(crate) function_depth: usize,        // 0 = top/class level
    pub(crate) package_name: Option<String>, // `Some("")`/None at top level
    pub(crate) comments: Vec<crate::lint_comments::CommentInfo>, // asdoc attachment
    /// RBrace offset -> LBrace span.
    pub(crate) brace_match: HashMap<usize, Span>,
    /// Token-adjacent empty brace pairs in source order.
    pub(crate) empty_braces: Vec<(Span, usize)>,
    /// Cursor into `empty_braces` (source-order consumption).
    pub(crate) brace_cursor: usize,
    /// Formatter semicolon-site sinks (FU16); `None` on lint path.
    pub(crate) semi_missing: Option<&'a mut Vec<usize>>,
    pub(crate) semi_explicit: Option<&'a mut Vec<usize>>,
    /// Declaration-scope contexts for the statements currently
    /// being visited (innermost last); replaces the `Ctx`
    /// parameter the hand walker threaded.
    pub(crate) ctx_stack: Vec<Ctx>,
}

impl AstLinter<'_> {
    /// Innermost declaration-scope context (the hand walker
    /// threaded this as a parameter; `lint_ast` pushes the
    /// package root before descending).
    pub(crate) fn ctx(&self) -> Ctx {
        self.ctx_stack
            .last()
            .copied()
            .unwrap_or_else(|| Ctx::root(Scope::Package))
    }

    pub(crate) fn push_ctx(&mut self, ctx: Ctx) {
        self.ctx_stack.push(ctx);
    }

    pub(crate) fn pop_ctx(&mut self) {
        self.ctx_stack.pop();
    }

    /// Visit one statement under a fresh nested context.
    pub(crate) fn visit_nested_stmt(&mut self, stmt: &Stmt) {
        self.push_ctx(Ctx::nested());
        self.visit_stmt(stmt);
        self.pop_ctx();
    }

    /// `definition` is true for statement-level functions
    /// (Royale `FunctionID`), false for function-object
    /// expressions; `entry` is the context the function
    /// statement itself sits in.
    pub(crate) fn function_entry(&mut self, def: &FunctionDef, definition: bool, entry: Ctx) {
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
            self.definition_checks(def, entry, is_constructor);
        }
        if let Some(body) = &def.body
            && body.is_empty()
        {
            self.note_empty_function_body(def, definition && !is_constructor);
        }
        if definition && def.body.is_none() {
            self.check_sig_end(&def.sig, def.span.offset);
        }
        for param in &def.sig.params {
            lint_naming::check_param_name(self.opts, self.out, self.suppressions, param);
        }
        if self.function_depth > 0 {
            self.scan_this_in_closure(def);
        }
        let was_ctor_name = self.ctor_name.take();
        if is_constructor {
            self.ctor_name = def.name.map(|q| q.to_string());
        }
        self.function_depth += 1;
        let was_in_class = self.in_class;
        self.in_class = false;
        for param in &def.sig.params {
            self.visit_param(param);
        }
        if let Some(body) = &def.body {
            self.push_ctx(Ctx::root(Scope::Other));
            for stmt in body {
                self.visit_stmt(stmt);
            }
            self.pop_ctx();
        }
        self.function_depth -= 1;
        self.ctor_name = was_ctor_name;
        self.in_class = was_in_class;
    }

    /// Definition-gated function checks (params, ctor
    /// shape, namespaces, asdoc, vars, size limits).
    fn definition_checks(&mut self, def: &FunctionDef, entry: Ctx, is_constructor: bool) {
        let direct_member = entry.scope == Scope::Class;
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
            lint_vars::check_vars_on_top(self.opts, self.out, self.suppressions, body);
        }
        lint_bodies::check_max_params(self.opts, self.out, self.suppressions, self.toks, def);
        lint_bodies::check_max_block_depth(self.opts, self.out, self.suppressions, self.toks, def);
        if let Some(name) = &def.name {
            match entry.scope {
                Scope::Package => {
                    let qualified = match &self.package_name {
                        Some(pkg) if !pkg.is_empty() => format!("{pkg}:{name}"),
                        _ => name.to_string(),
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
}
