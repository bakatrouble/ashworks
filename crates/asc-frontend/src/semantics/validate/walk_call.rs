use crate::ast::{Expr, ExprKind, SelectorKind};
use crate::lexer::Span;

use super::tables::{ClassInfo, MethodSig, Tables, TopFunc, Vis, simple_name};
use super::walk::Walker;
use super::{CheckDiagnostic, DiagKind};

impl Walker<'_, '_> {
    /// Arity check for bare, static, `this`, and typed-local calls.
    pub(crate) fn check_call(&mut self, package: &str, callee: &Expr, args: &[Expr]) {
        let nargs = u32::try_from(args.len()).unwrap_or(u32::MAX);
        match &callee.kind {
            ExprKind::Ident(name) => {
                if let Some(sig) = self.top_func(package, name).map(|t| t.sig.clone()) {
                    self.check_arity(&sig, nargs, args, name, callee.span);
                    return;
                }
                if let Some(class) = self.enclosing()
                    && let Some(sig) = self.class_method(&class, name).cloned()
                {
                    self.check_arity(&sig, nargs, args, name, callee.span);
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

    pub(crate) fn class_method(&self, class: &str, method: &str) -> Option<&MethodSig> {
        let simple = simple_name(class);
        let info = self
            .checks
            .tables
            .classes
            .iter()
            .find(|c| c.name == simple)?;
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
                    return Some(name.clone());
                }
                None
            }
            ExprKind::This => self.enclosing(),
            _ => None,
        }
    }

    /// Literal-argument coercion errors on the arity-error path
    /// (`Context.coerce`, `Context.java:778,788`): the reference
    /// analysis emits the argument errors alongside the count
    /// error (`ConstantEvaluator.java:2182-2197`), but the Lint
    /// warnings (null/Boolean/negative-uint) never run on an
    /// errored unit, so only error-severity shapes fire here and
    /// only for literal arguments. Correct-count calls keep using
    /// the Resolver walk.
    fn check_literal_arg_coercions(&mut self, sig: &MethodSig, args: &[Expr]) {
        for (index, arg) in args.iter().enumerate() {
            let Some(expected) = sig.params.get(index).map(String::as_str) else {
                break;
            };
            // Boolean targets are the Lint BadBool warning family
            // (`LintEvaluator.java:902`), never an error here; Lint
            // does not run on an errored unit.
            if expected == "*"
                || expected == "void"
                || expected == "Object"
                || expected == "Boolean"
            {
                continue;
            }
            let Some(actual) = literal_arg_type(arg) else {
                continue;
            };
            if actual == expected || actual == "Null" {
                continue;
            }
            let printed = printed_expected(expected);
            if actual == "Object" {
                self.checks.push(
                    arg.span,
                    format!(
                        "Implicit coercion of a value with static type Object to a possibly unrelated type {printed}."
                    ),
                    self.out,
                );
                continue;
            }
            if !matches!(actual, "String" | "int" | "Number" | "Boolean") {
                continue;
            }
            if is_numeric_ty(expected) && is_numeric_ty(actual) {
                continue;
            }
            self.checks.push(
                arg.span,
                format!(
                    "Implicit coercion of a value of type {actual} to an unrelated type {printed}."
                ),
                self.out,
            );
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
    pub(crate) fn check_access(&mut self, base: &Expr, selector: &crate::ast::Selector) {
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

fn is_numeric_ty(ty: &str) -> bool {
    matches!(ty, "int" | "uint" | "Number" | "double" | "decimal")
}

/// Printed expected type for coercion messages (dotted package
/// forms print in colon form, mirroring the Resolver's
/// `printed_type`).
fn printed_expected(ty: &str) -> String {
    if ty.contains(':') || ty.contains(".<") {
        return ty.to_string();
    }
    match ty.rsplit_once('.') {
        Some((pkg, simple)) if !pkg.is_empty() => format!("{pkg}:{simple}"),
        _ => ty.to_string(),
    }
}

/// Static type of a literal argument (mirrors the Resolver's
/// `infer_type` literal shapes: string/number/boolean/null/object
/// literals, parenthesized forms, unary-minus numbers).
fn literal_arg_type(expr: &Expr) -> Option<&'static str> {
    match &expr.kind {
        ExprKind::Paren(items) if items.len() == 1 => literal_arg_type(&items[0]),
        ExprKind::Box(inner) | ExprKind::ToObject(inner) => literal_arg_type(inner),
        ExprKind::Str(_) => Some("String"),
        ExprKind::Bool(_) => Some("Boolean"),
        ExprKind::Null => Some("Null"),
        ExprKind::Object(_) => Some("Object"),
        ExprKind::Number(text) => Some(if text.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
            "Number"
        } else {
            "int"
        }),
        ExprKind::Unary { operand, .. } => match &operand.kind {
            ExprKind::Number(text) => {
                Some(if text.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
                    "Number"
                } else {
                    "int"
                })
            }
            _ => None,
        },
        _ => None,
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
    pub(crate) fn expr_callee(&mut self, package: &str, callee: &Expr) {
        match &callee.kind {
            ExprKind::Member { base, selector } => {
                self.expr(package, base);
                self.walk_selector(package, selector);
            }
            _ => self.expr(package, callee),
        }
    }

    /// Walk computed/qualified selector sub-expressions (filters are
    /// dynamically scoped, like `with` bodies, and stay unchecked).
    pub(crate) fn walk_selector(&mut self, package: &str, selector: &crate::ast::Selector) {
        match &selector.kind {
            SelectorKind::Computed(e) => self.expr(package, e),
            SelectorKind::Qualified(q) => {
                if let Some(computed) = &q.computed {
                    self.expr(package, computed);
                }
            }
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
    pub(crate) fn check_bare_function_stmt(&mut self, package: &str, e: &Expr) {
        let ExprKind::Ident(name) = &e.kind else {
            return;
        };
        let is_fn = self.top_func(package, name).is_some()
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
