use ash_asc_parser::ast::{Expr, ExprKind, SelectorKind};
use ash_asc_parser::lexer::Span;
use ash_asc_parser::visit::Visit;

use super::builtin_call::{imported_package, imports_name};
use super::tables::{ClassInfo, MethodSig, Tables, TopFunc, Vis, simple_name};
use super::walk::Walker;
use super::{CheckDiagnostic, DiagKind};
use crate::typed::builtin_calls::builtin_call;

impl Walker<'_, '_> {
    /// Arity check for bare, static, `this`, and typed-local calls.
    pub(crate) fn check_call(&mut self, callee: &Expr, args: &[Expr]) {
        let nargs = u32::try_from(args.len()).unwrap_or(u32::MAX);
        match &callee.kind {
            ExprKind::Ident(name) => {
                if let Some(sig) = self.top_func(&self.package, name).map(|t| t.sig.clone()) {
                    self.check_arity(&sig, nargs, args, name, callee.span);
                    return;
                }
                if let Some(class) = self.enclosing()
                    && let Some(sig) = self.class_method(&class, name).cloned()
                {
                    self.check_arity(&sig, nargs, args, name, callee.span);
                    return;
                }
                // Table-driven builtin arity: no user
                // signature and no local binding — a name imported
                // into this file also shadows the global builtin
                // (text scan: the walker tables carry no import list).
                if self.lookup(name).is_none()
                    && !imports_name(self.checks.text, name)
                    && let Some(row) = builtin_call(name.as_str())
                {
                    self.check_builtin_arity(row, callee.span, args);
                }
            }
            ExprKind::Member { base, selector } => {
                let SelectorKind::Name(method) = &selector.kind else {
                    return;
                };
                let receiver = self.receiver_type(base);
                let Some(recv) = receiver else {
                    return;
                };
                if let Some(sig) = self.class_method(&recv, method).cloned() {
                    self.check_access_method(&recv, method, selector.span);
                    self.check_arity(&sig, nargs, args, method, callee.span);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn top_func(&self, package: &str, name: &str) -> Option<TopFunc> {
        self.checks
            .tables
            .top_funcs
            .iter()
            .find(|(n, t)| {
                n == name
                    && t.file == self.checks.file
                    && (t.package == package || package.is_empty())
            })
            .map(|(_, t)| t.clone())
            .or_else(|| {
                self.checks
                    .tables
                    .top_funcs
                    .iter()
                    .find(|(n, t)| n == name && t.package == package)
                    .map(|(_, t)| t.clone())
            })
    }

    /// Table entry for a written class name. One definition of that
    /// simple name is taken as is; with several, the file's explicit
    /// `import` wins, then the enclosing package, and an unresolvable
    /// tie yields `None` (no signature is better than the wrong one).
    pub(crate) fn class_info(&self, class: &str) -> Option<&ClassInfo> {
        let simple = simple_name(class);
        let candidates: Vec<&ClassInfo> = self
            .checks
            .tables
            .classes
            .iter()
            .filter(|c| c.name == simple)
            .collect();
        let pick = |package: &str| candidates.iter().find(|c| c.package == package).copied();
        if let Some(package) = imported_package(self.checks.text, simple) {
            // The import names the definition: another class of the
            // same simple name is not it (an imported interface or
            // SWC class has no table entry here).
            return pick(package);
        }
        match candidates.as_slice() {
            [only] => Some(only),
            _ => pick(&self.package),
        }
    }

    pub(crate) fn class_method(&self, class: &str, method: &str) -> Option<&MethodSig> {
        let info = self.class_info(class)?;
        info.methods.iter().find_map(|m| {
            if m.name == *method && !m.sig.is_getter && !m.sig.is_setter {
                Some(&m.sig)
            } else {
                None
            }
        })
    }

    /// Static type of a call receiver: class names stay, locals/params use
    /// declared (or `new`-inferred) types, `this` uses the enclosing class.
    pub(crate) fn receiver_type(&self, base: &Expr) -> Option<String> {
        match &base.kind {
            ExprKind::Ident(name) => {
                if let Some(ty) = self.lookup(name) {
                    if ty == "*" || ty == "void" {
                        return None;
                    }
                    return Some(ty);
                }
                if self
                    .checks
                    .tables
                    .classes
                    .iter()
                    .any(|c| c.name == simple_name(name))
                {
                    return Some(name.to_string());
                }
                None
            }
            ExprKind::This => self.enclosing(),
            _ => None,
        }
    }

    pub(crate) fn check_arity(
        &mut self,
        sig: &MethodSig,
        nargs: u32,
        args: &[Expr],
        _name: &str,
        call_span: Span,
    ) {
        if !self.checks.strict {
            return;
        }
        let arity_error = nargs < sig.required || (!sig.has_rest && nargs > sig.total);
        if arity_error {
            self.check_literal_arg_coercions(sig, args);
        }
        if nargs < sig.required {
            // ArgumentListNode position: first argument, or the
            // callee when the list is empty
            // (`ConstantEvaluator.java:2196`).
            let span = args.first().map_or(call_span, |a| a.span);
            self.checks.push(
                span,
                format!("Incorrect number of arguments.  Expected {}.", sig.required),
                self.out,
            );
        } else if !sig.has_rest && nargs > sig.total {
            let span = args
                .get(usize::try_from(sig.total).unwrap_or(usize::MAX))
                .map_or(sig.span, |a| a.span);
            self.checks.push(
                span,
                format!(
                    "Incorrect number of arguments.  Expected no more than {}.",
                    sig.total
                ),
                self.out,
            );
        }
    }

    /// Property access against a statically-known receiver type.
    pub(crate) fn check_access(&mut self, base: &Expr, selector: &ash_asc_parser::ast::Selector) {
        if self.with_depth > 0 {
            return;
        }
        let SelectorKind::Name(prop) = &selector.kind else {
            return;
        };
        let Some(recv) = self.receiver_type(base) else {
            return;
        };
        self.check_member_visible(&recv, prop, selector.span);
    }

    pub(crate) fn check_access_method(&mut self, recv: &str, method: &str, span: Span) {
        self.check_member_visible(recv, method, span);
    }

    pub(crate) fn check_member_visible(&mut self, recv: &str, prop: &str, span: Span) {
        let simple = simple_name(recv).to_string();
        let tables = self.checks.tables;
        let defining = tables
            .classes
            .iter()
            .find(|c| c.name == simple)
            .and_then(|info| {
                if find_member(info, prop).is_some() {
                    return Some(info.name.clone());
                }
                tables
                    .ancestors(info)
                    .into_iter()
                    .find(|a| find_member(a, prop).is_some())
                    .map(|a| a.name.clone())
            });
        let Some(defining) = defining else {
            return;
        };
        let vis = member_vis(tables, &defining, prop);
        let restricted = match vis {
            Vis::Private => Some(false),
            Vis::Protected => Some(true),
            Vis::Other => None,
        };
        let Some(allow_sub) = restricted else {
            return;
        };
        let enclosing = self.enclosing();
        let ok = match enclosing {
            Some(cur) => {
                if cur == defining {
                    true
                } else {
                    allow_sub && tables.is_subclass(&cur, &defining)
                }
            }
            None => false,
        };
        if !ok {
            // The selector span starts at the `.`; the reference points at
            // the property name.
            let at = Span {
                offset: span.offset + 1,
                len: span.len.saturating_sub(1),
                line: span.line,
                column: span.column + 1,
            };
            let excerpt = self
                .checks
                .text
                .lines()
                .nth(at.line.saturating_sub(1) as usize)
                .unwrap_or("")
                .to_string();
            self.out.push(CheckDiagnostic {
                path: self.checks.path.to_string(),
                line: at.line,
                col: at.column,
                body: format!(
                    "Attempted access of inaccessible property {prop} through a reference with static type {}.",
                    simple_name(recv)
                ),
                excerpt,
                kind: DiagKind::Error,
            });
        }
    }
}

fn find_member<'x>(info: &'x ClassInfo, prop: &'x str) -> Option<&'x str> {
    if info.fields.iter().any(|f| f.name == prop) {
        return Some(prop);
    }
    if info.methods.iter().any(|m| m.name == prop) {
        return Some(prop);
    }
    None
}

fn member_vis(tables: &Tables, defining: &str, prop: &str) -> Vis {
    let Some(info) = tables.classes.iter().find(|c| c.name == defining) else {
        return Vis::Other;
    };
    if let Some(f) = info.fields.iter().find(|f| f.name == prop) {
        return f.info.vis;
    }
    if let Some(m) = info.methods.iter().find(|m| m.name == prop) {
        return m.sig.vis;
    }
    Vis::Other
}

impl Walker<'_, '_> {
    pub(crate) fn expr_callee(&mut self, callee: &Expr) {
        match &callee.kind {
            ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                self.walk_selector(selector);
            }
            _ => self.visit_expr(callee),
        }
    }

    /// Walk computed/qualified selector sub-expressions (filters are
    /// dynamically scoped, like `with` bodies, and stay unchecked).
    pub(crate) fn walk_selector(&mut self, selector: &ash_asc_parser::ast::Selector) {
        self.walk_selector_kind(&selector.kind);
    }

    fn walk_selector_kind(&mut self, kind: &SelectorKind) {
        match kind {
            SelectorKind::Computed(e) => self.visit_expr(e),
            SelectorKind::Qualified(q) => {
                if let Some(computed) = &q.computed {
                    self.visit_expr(computed);
                }
            }
            SelectorKind::NullCond(inner) => self.walk_selector_kind(inner),
            SelectorKind::Name(_)
            | SelectorKind::Descendants(_)
            | SelectorKind::Filter(_)
            | SelectorKind::ApplyType(_) => {}
        }
    }

    /// `break`/`continue` must target an enclosing loop (`break` also a
    /// `switch`); a label must name an enclosing labelled statement.
    /// Reference text: `Target of break statement was not found.` /
    /// `Target of continue statement was not found.` at the keyword end.
    /// `LintEvaluator` unlikely-function-value (statement position):
    /// a bare reference to a known function where `void` was expected
    /// (`go;`), not a call.
    pub(crate) fn check_bare_function_stmt(&mut self, e: &Expr) {
        let ExprKind::Ident(name) = &e.kind else {
            return;
        };
        let is_fn = self.top_func(&self.package, name).is_some()
            || self
                .enclosing()
                .is_some_and(|c| self.class_method(&c, name).is_some());
        if is_fn {
            self.checks.push_kind(
                e.span,
                "Function value used where type void was expected.  Possibly the parentheses () are missing after this function reference.".to_string(),
                DiagKind::LintWarning,
                self.warns,
            );
        }
    }

    pub(crate) fn check_jump(&mut self, label: Option<&str>, span: Span, is_break: bool) {
        let ok = match label {
            Some(name) => self.labels.iter().any(|l| l == name),
            None if is_break => self.loop_depth > 0 || self.switch_depth > 0,
            None => self.loop_depth > 0,
        };
        if ok {
            return;
        }
        let body = if is_break {
            "Target of break statement was not found."
        } else {
            "Target of continue statement was not found."
        };
        self.checks.push(span, body.to_string(), self.out);
    }

    pub(crate) fn declare(&mut self, name: &str, ty: String) {
        if let Some(top) = self.locals_stack.last_mut() {
            top.insert(name.to_string(), ty);
        }
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<String> {
        for scope in self.locals_stack.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return Some(ty.clone());
            }
        }
        None
    }

    pub(crate) fn enclosing(&self) -> Option<String> {
        self.class_stack.last().cloned()
    }
}
