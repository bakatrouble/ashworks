//! Programmatic-generation `arguments` stickiness (MXML document
//! units only).
//!
//! The reference MXML generator builds function nodes
//! programmatically on one shared `NodeFactory`
//! (`ImplementationGenerator.java` `generateClassDefinition` order;
//! support bodies via `ValueInitializer.java:1099-1103`), whose
//! `has_arguments` flag is set by any `arguments` identifier
//! (`NodeFactory.java:900-903,915-918,1816-1819`) and read by every
//! later `functionCommon` capture (`NodeFactory.java:823`) without
//! ever being reset (`As3Compiler.cleanNodeFactory` does not clear
//! it, `As3Compiler.java:979-987`). Functions constructed after the
//! first `arguments` identifier anywhere thus carry
//! `METHOD_Arguments` — and the explicit `arguments` slot
//! (`FlowAnalyzer.java:2375-2383`, `CodeGenerator.java:3747-3751`) —
//! even when their own bodies never mention it. Pure-AS3 text compiles
//! take the `Parser.parseFunctionCommon` path instead (saves/restores
//! per function), so the driver gates this on AST-built document units.
//!
//! Construction order here is the unit's source order: class
//! members in declaration order (constructor, accessors, scripts,
//! supporting definitions, styles init), then rewrite-appended
//! generated members at the end of each class — the same relative
//! order as the reference generator plus its second-pass evaluators
//! (`BindableSecondPassEvaluator`, `SkinPartEvaluator`). A nested
//! function's body does not leak into its enclosing function
//! (the parser save/restore above, applied to fragment-parsed
//! nested functions); identifiers in the enclosing body before the
//! nested function do count for it.
//!
//! Formerly the hand `walk_stmt`/`walk_expr`/`walk_function`
//! recursion threading the sticky flag as return values; now a
//! `Visit` (FLEX-291 S1) with the flag as a field — nested-function
//! visits save/restore it (result dropped), top-level function
//! visits let it propagate, exactly as the hand walk decided.

use std::collections::HashMap;

use asc_parser::ast as A;
use asc_parser::visit::Visit;

/// Clone-stable identity for one function definition: emission
/// clones `FunctionDef`s (class-member split, body clones for
/// nested pre-builds), but clones preserve the parse span, and
/// distinct definitions in one parse carry distinct spans.
type StickyKey = (usize, u32, u32, String, bool, bool);

type StickyMap = HashMap<StickyKey, bool>;

fn sticky_key(f: &A::FunctionDef) -> StickyKey {
    (
        f.span.offset,
        f.span.line,
        f.span.column,
        f.name.map_or_default(|n| n.to_string()),
        f.is_getter,
        f.is_setter,
    )
}

impl super::Emitter<'_> {
    /// AST-built MXML document generation: apply the shared
    /// `NodeFactory.has_arguments` stickiness described at module
    /// level. Off for text-compiled units (per-function flags).
    pub fn set_programmatic_generation(&mut self, on: bool) {
        self.programmatic_generation = on;
    }

    /// Precomputed `NEED_ARGUMENTS` verdict for `f` under
    /// programmatic generation (`false` for unmapped functions).
    pub(super) fn sticky_flag(&self, f: &A::FunctionDef) -> bool {
        self.sticky_arguments
            .get(&sticky_key(f))
            .copied()
            .unwrap_or(false)
    }

    pub(super) fn compute_sticky_arguments(&mut self, prog: &A::Program) {
        if !self.programmatic_generation {
            return;
        }
        let mut scan = StickyScan {
            map: HashMap::new(),
            acc: false,
        };
        for pkg in &prog.packages {
            for item in &pkg.items {
                if let A::PackageItem::Stmt(s) = item {
                    scan.walk_top_stmt(s);
                }
            }
        }
        for s in &prog.statements {
            scan.walk_top_stmt(s);
        }
        self.sticky_arguments = scan.map;
    }
}

struct StickyScan {
    map: StickyMap,
    acc: bool,
}

impl StickyScan {
    fn walk_top_stmt(&mut self, s: &A::Stmt) {
        match &s.kind {
            A::StmtKind::Class(c) => {
                for m in &c.members {
                    self.walk_top_stmt(m);
                }
            }
            A::StmtKind::Function(f) => self.visit_function_def(f),
            A::StmtKind::Interface(_) => {}
            _ => self.visit_stmt(s),
        }
    }

    fn walk_bindings(&mut self, bindings: &[A::VarBinding]) {
        for b in bindings {
            if let Some(e) = &b.init {
                self.visit_expr(e);
            }
        }
    }

    fn walk_selector(&mut self, sel: &A::SelectorKind) {
        match sel {
            A::SelectorKind::Name(name) => {
                if name == "arguments" {
                    self.acc = true;
                }
            }
            A::SelectorKind::Computed(e) => self.visit_expr(e),
            A::SelectorKind::Qualified(q) => {
                if q.name.as_deref() == Some("arguments") {
                    self.acc = true;
                }
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(k) = &q.computed {
                    self.visit_expr(k);
                }
            }
            A::SelectorKind::Descendants(inner) => self.walk_selector(inner),
            A::SelectorKind::Filter(es) => {
                // Predicates run as their own frame in the reference
                // (the `[[CheckFilterOperand]]` closure): register any
                // nested functions with the entry accumulation, but do
                // not let predicate identifiers flag the enclosing body
                // (mirrors the depth rule in `scan_body_flags`).
                let saved = self.acc;
                for e in es {
                    self.visit_expr(e);
                    self.acc = saved;
                }
            }
            A::SelectorKind::ApplyType(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for StickyScan {
    fn visit_function_def(&mut self, f: &'ast A::FunctionDef) {
        for p in &f.sig.params {
            if let Some(d) = &p.default {
                self.visit_expr(d);
            }
        }
        if let Some(body) = &f.body {
            for s in body {
                self.visit_stmt(s);
            }
        }
        self.map.insert(sticky_key(f), self.acc);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "statement walker mirrors the AST container shapes in source order"
    )]
    fn visit_stmt(&mut self, s: &'ast A::Stmt) {
        match &s.kind {
            A::StmtKind::Function(f) => {
                let saved = self.acc;
                self.visit_function_def(f);
                self.acc = saved;
            }
            A::StmtKind::Class(c) => {
                for m in &c.members {
                    self.walk_top_stmt(m);
                }
            }
            A::StmtKind::Block(ss) => {
                for x in ss {
                    self.visit_stmt(x);
                }
            }
            A::StmtKind::Var(v) => self.walk_bindings(&v.bindings),
            A::StmtKind::Expr(e)
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e)
            | A::StmtKind::Return { expr: Some(e), .. } => {
                self.visit_expr(e);
            }
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_stmt(then_branch);
                if let Some(e) = else_branch {
                    self.visit_stmt(e);
                }
            }
            A::StmtKind::While { cond, body } => {
                self.visit_expr(cond);
                self.visit_stmt(body);
            }
            A::StmtKind::DoWhile { body, cond } => {
                self.visit_stmt(body);
                self.visit_expr(cond);
            }
            A::StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                match init {
                    Some(A::ForInit::Var(v)) => self.walk_bindings(&v.bindings),
                    Some(A::ForInit::Expr(e)) => self.visit_expr(e),
                    None => {}
                }
                if let Some(c) = cond {
                    self.visit_expr(c);
                }
                if let Some(st) = step {
                    self.visit_expr(st);
                }
                self.visit_stmt(body);
            }
            A::StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    A::ForInBinding::Var(v) => self.walk_bindings(&v.bindings),
                    A::ForInBinding::Expr(e) => self.visit_expr(e),
                }
                self.visit_expr(target);
                self.visit_stmt(body);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                self.visit_expr(scrutinee);
                for c in cases {
                    if let Some(v) = &c.value {
                        self.visit_expr(v);
                    }
                    for x in &c.body {
                        self.visit_stmt(x);
                    }
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.visit_stmt(body);
                for c in catches {
                    self.visit_stmt(&c.body);
                }
                if let Some(f) = finally {
                    self.visit_stmt(f);
                }
            }
            A::StmtKind::Labeled { body, .. } => {
                self.visit_stmt(body);
            }
            A::StmtKind::With { target, body } => {
                self.visit_expr(target);
                self.visit_stmt(body);
            }
            A::StmtKind::SuperCall { args, .. } => {
                for a in args {
                    self.visit_expr(a);
                }
            }
            A::StmtKind::Empty
            | A::StmtKind::Interface(_)
            | A::StmtKind::Import(_)
            | A::StmtKind::Include(_)
            | A::StmtKind::UseNamespace { .. }
            | A::StmtKind::Break { .. }
            | A::StmtKind::Continue { .. }
            | A::StmtKind::NamespaceDef { .. }
            | A::StmtKind::UsePragma(_)
            | A::StmtKind::BinaryDef(_)
            | A::StmtKind::Return { expr: None, .. }
            | A::StmtKind::Error(_) => {}
        }
    }

    fn visit_expr(&mut self, e: &'ast A::Expr) {
        match &e.kind {
            A::ExprKind::Ident(name) => {
                if name == "arguments" {
                    self.acc = true;
                }
            }
            A::ExprKind::Function(f) => {
                let saved = self.acc;
                self.visit_function_def(f);
                self.acc = saved;
            }
            A::ExprKind::Array(items)
            | A::ExprKind::Paren(items)
            | A::ExprKind::Vector { items, .. } => {
                for x in items {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.visit_expr(v);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                self.walk_selector(&selector.kind);
            }
            A::ExprKind::Qualified(q) => {
                if q.name.as_deref() == Some("arguments") {
                    self.acc = true;
                }
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(k) = &q.computed {
                    self.visit_expr(k);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.visit_expr(callee);
                for a in args {
                    self.visit_expr(a);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                self.visit_expr(target);
                self.visit_expr(value);
            }
            A::ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => self.visit_expr(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.visit_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => {
                self.visit_expr(x);
            }
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        self.visit_expr(x);
                    }
                }
            }
            A::ExprKind::Null
            | A::ExprKind::Bool(_)
            | A::ExprKind::Number(_)
            | A::ExprKind::Str(_)
            | A::ExprKind::Regex { .. }
            | A::ExprKind::Error(_)
            | A::ExprKind::This
            | A::ExprKind::Super
            | A::ExprKind::Iterator(_) => {}
        }
    }
}
