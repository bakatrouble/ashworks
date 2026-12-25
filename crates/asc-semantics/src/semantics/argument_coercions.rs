//! Semantics: argument coercions (`ConstantEvaluator`
//! `ArgumentListNode` evaluation: each argument coerces to its
//! declared parameter type via `Context.coerce`,
//! `Context.java:765-789`) and the comparison-with-null checks
//! (`ConstantEvaluator.java:1608-1645` error plus the Lint
//! `BadNullComparision`/`BadUndefinedComparision` warnings,
//! `LintEvaluator.java:1128-1165`). Method signatures come from the
//! same-class walk tables, package-level functions, and class
//! views (source + catalog, `MemberDetail.param_types`); callees
//! whose signatures are unknowable (closure values, dynamic
//! receivers) stay silent.

use super::coerce_walk::WalkState;
use super::core::Resolver;
use super::inherit_provider::Provider;
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::typed::builtin_calls::ArityViolation;
use crate::typed::builtin_calls::builtin_call;
use ash_asc_parser::ast::{Expr, ExprKind, SelectorKind};
use ash_asc_parser::diag::AscCode;

pub(crate) fn is_numeric(ty: &str) -> bool {
    matches!(ty, "int" | "uint" | "Number" | "double" | "decimal")
}

pub(crate) fn is_value_type(ty: &str) -> bool {
    matches!(
        ty,
        "int" | "uint" | "Number" | "double" | "decimal" | "String" | "Boolean" | "Object"
    )
}

/// Colon-QName printing for class types (`flash.display:DisplayObject`),
/// mirroring `TypeValue.getName` in the Java diagnostic texts.
pub(crate) fn printed_type(ty: &str) -> String {
    let parsed =
        ash_asc_parser::ast::TypeRef::from_printed(ty, ash_asc_parser::lexer::Span::default());
    if parsed.is_apply() || ty.contains(':') {
        return ty.to_string();
    }
    match ty.rsplit_once('.') {
        Some((pkg, simple)) if !pkg.is_empty() => format!("{pkg}:{simple}"),
        _ => ty.to_string(),
    }
}

impl Resolver {
    /// A written simple type name qualified through the file's
    /// explicit `import a.b.Name;` (the import shadows same-package
    /// and same-simple-name definitions elsewhere); other spellings
    /// pass through unchanged.
    fn import_qualified(&self, file: usize, name: &str) -> String {
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        {
            return name.to_string();
        }
        self.imports
            .iter()
            .find_map(|imp| match imp.path {
                ash_asc_parser::ast::ImportPath::Named(qname)
                    if imp.file == file && qname.name.as_str() == name && !imp.path.is_bare() =>
                {
                    Some(imp.path.to_string())
                }
                _ => None,
            })
            .unwrap_or_else(|| name.to_string())
    }

    /// Method parameter types for `receiver.method` over the class
    /// chain (own view first, then ancestors), or `None` when the
    /// receiver or method is unknowable.
    fn lookup_params(
        &mut self,
        state: &mut WalkState<'_>,
        receiver: &str,
        method: &str,
        own_only: bool,
        allow_static: bool,
    ) -> Option<Vec<String>> {
        let classes = state.classes;
        let hint = state.current_package.clone();
        let mut provider = Provider {
            resolver: &*self,
            catalog: classes,
            views: std::mem::take(&mut state.view_cache),
            walkers: std::mem::take(&mut state.walker_cache),
            aliases: std::mem::take(&mut state.alias_cache),
            ns_file: None,
        };
        let result = provider.view(receiver, &hint).and_then(|view| {
            let mut chain = vec![view.clone()];
            if !own_only {
                chain.extend(provider.ancestors(&view));
            }
            chain.iter().find_map(|candidate| {
                candidate
                    .member_details
                    .iter()
                    .find(|d| d.name == method && d.has_method && (allow_static || !d.is_static))
                    .map(|d| d.param_types.clone())
            })
        });
        state.view_cache = provider.views;
        state.walker_cache = provider.walkers;
        state.alias_cache = provider.aliases;
        result
    }

    /// `super.method` parameters: the chain starting at the direct
    /// superclass of the enclosing class.
    fn lookup_super_params(
        &mut self,
        state: &mut WalkState<'_>,
        method: &str,
    ) -> Option<Vec<String>> {
        let current = state.class_stack.last()?.clone();
        let classes = state.classes;
        let hint = state.current_package.clone();
        let mut provider = Provider {
            resolver: &*self,
            catalog: classes,
            views: std::mem::take(&mut state.view_cache),
            walkers: std::mem::take(&mut state.walker_cache),
            aliases: std::mem::take(&mut state.alias_cache),
            ns_file: None,
        };
        let result = provider.view(&current, &hint).and_then(|view| {
            provider.ancestors(&view).iter().find_map(|candidate| {
                candidate
                    .member_details
                    .iter()
                    .find(|d| d.name == method && d.has_method && !d.is_static)
                    .map(|d| d.param_types.clone())
            })
        });
        state.view_cache = provider.views;
        state.walker_cache = provider.walkers;
        state.alias_cache = provider.aliases;
        result
    }

    /// Signature for a bare or `this.` callee: the enclosing
    /// class's own methods first, then the inherited chain, then
    /// package-level functions. A local binding shadows the name
    /// (a function value whose signature is unknowable here).
    fn bare_callee_params(&mut self, state: &mut WalkState<'_>, name: &str) -> Option<Vec<String>> {
        if state.locals.iter().any(|locals| locals.contains_key(name)) {
            return None;
        }
        if let Some(params) = state
            .class_params
            .last()
            .and_then(|methods| methods.get(name))
        {
            return Some(params.clone());
        }
        if let Some(class) = state.class_stack.last().cloned()
            && let Some(params) = self.lookup_params(state, &class, name, false, false)
        {
            return Some(params);
        }
        state.top_funcs.get(name).cloned()
    }

    /// Argument-list coercion pass for one call/new expression.
    pub(crate) fn coerce_call_arguments(
        &mut self,
        file: usize,
        state: &mut WalkState<'_>,
        callee: &Expr,
        args: &[Expr],
        is_new: bool,
    ) {
        if state.with_depth > 0 {
            return;
        }
        let params: Option<Vec<String>> = if is_new {
            match &callee.kind {
                ExprKind::Ident(name) => {
                    let simple = name.rsplit('.').next().unwrap_or(name);
                    let receiver = self.import_qualified(file, name);
                    self.lookup_params(state, &receiver, simple, true, false)
                }
                _ => None,
            }
        } else {
            match &callee.kind {
                ExprKind::Ident(name) => self.bare_callee_params(state, name),
                ExprKind::Member { base, selector } => {
                    let SelectorKind::Name(method) = &selector.kind else {
                        return;
                    };
                    match &base.kind {
                        ExprKind::This => self.bare_callee_params(state, method),
                        ExprKind::Super => self.lookup_super_params(state, method),
                        _ => match self.infer_type(base, state) {
                            Some(ty) => {
                                let receiver = self.import_qualified(file, &ty);
                                self.lookup_params(state, &receiver, method, false, false)
                            }
                            None => match &base.kind {
                                // `ClassName.method(…)` static shape.
                                ExprKind::Ident(recv) => {
                                    let receiver = self.import_qualified(file, recv);
                                    self.lookup_params(state, &receiver, method, false, true)
                                }
                                _ => None,
                            },
                        },
                    }
                }
                _ => None,
            }
        };
        // `Vector.<T>.sort` arity (`ConstantEvaluator.java:2175-2197`).
        if !is_new
            && let ExprKind::Member { base, selector } = &callee.kind
            && let SelectorKind::Name(method) = &selector.kind
            && method == "sort"
            && let Some(receiver_ty) = self.infer_type(base, state)
        {
            // Templatized: exact-one rule. Bare `Vector`/`*`/`Object`:
            // dynamic slot, silent — never the catalog-arity path.
            if super::vector_coerce::is_vector_type(&receiver_ty)
                && ash_asc_parser::ast::TypeRef::from_printed(
                    &receiver_ty,
                    ash_asc_parser::lexer::Span::default(),
                )
                .is_apply()
            {
                self.check_vector_sort_arity(file, callee, args);
                return;
            }
            if receiver_ty == "Vector" || receiver_ty == "*" || receiver_ty == "Object" {
                return;
            }
        }
        // Table-driven builtin arity: a bare call with no
        // user signature — locals shadow, class/top-level signatures
        // win via `params` above, named imports shadow the global —
        // checks against `BUILTIN_CALLS` when it names an intrinsic.
        if !is_new
            && params.is_none()
            && let ExprKind::Ident(name) = &callee.kind
            && !state
                .locals
                .iter()
                .any(|locals| locals.contains_key(name.as_str()))
            && !self.imports.iter().any(|imp| {
                imp.file == file && imp.path.name().is_some_and(|n| n.as_str() == name.as_str())
            })
            && let Some(row) = builtin_call(name.as_str())
        {
            self.check_builtin_arity(file, callee, args, row);
            return;
        }
        let Some(params) = params else { return };
        for (index, arg) in args.iter().enumerate() {
            let Some(raw) = params.get(index) else {
                break;
            };
            if raw == "..." {
                // Rest arguments coerce to no-type in the reference
                // (`ConstantEvaluator.java:2168-2172`): silent.
                continue;
            }
            let expected = raw.strip_prefix('?').unwrap_or(raw);
            if expected == "*" {
                continue;
            }
            let Some(actual) = self.infer_type(arg, state) else {
                continue;
            };
            self.arg_coerce_diag(file, expected, &actual, arg);
        }
        self.check_arg_count(file, callee, args, &params);
    }

    /// Argument-count errors (`ConstantEvaluator.java:2182-2197`):
    /// too many (no rest) reports the declared total; too few
    /// reports through the last required parameter when the next
    /// unconsumed style is required. Spans follow the
    /// ArgumentListNode position (first excess argument; first
    /// argument, or the callee when the list is empty).
    /// `-strict=false` suppresses both (`useStaticSemantics()`).
    fn check_arg_count(&mut self, file: usize, callee: &Expr, args: &[Expr], params: &[String]) {
        let has_rest = params.last().is_some_and(|p| p == "...");
        let total = params.len() - usize::from(has_rest);
        // Arity errors are static-semantics checks too
        // (`ConstantEvaluator.java:2182-2197` under
        // `useStaticSemantics()`): `-strict=false` suppresses them.
        if !self.strict {
            return;
        }
        if !has_rest && args.len() > total {
            let span = args[total].span;
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!(
                    "Incorrect number of arguments.  Expected no more than {}.{}",
                    total,
                    position_trailer(&span)
                ),
                span,
                severity: Severity::Error,
                code: AscCode::TooManyArguments,
            });
        } else if args.len() < total && !params[args.len()].starts_with('?') {
            let expected = params[..total]
                .iter()
                .rposition(|p| !p.starts_with('?'))
                .map_or(0, |at| at + 1);
            let span = args.first().map_or(callee.span, |arg| arg.span);
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!(
                    "Incorrect number of arguments.  Expected {}.{}",
                    expected,
                    position_trailer(&span)
                ),
                span,
                severity: Severity::Error,
                code: AscCode::WrongNumberOfArguments,
            });
        }
    }

    /// Table-driven builtin arity (`BUILTIN_CALLS`): same
    /// texts, spans, and codes as [`Self::check_arg_count`]
    /// (`ConstantEvaluator.java:2182-2197`), strict-gated the same way.
    fn check_builtin_arity(
        &mut self,
        file: usize,
        callee: &Expr,
        args: &[Expr],
        row: &crate::typed::BuiltinCall,
    ) {
        if !self.strict {
            return;
        }
        let nargs = u32::try_from(args.len()).unwrap_or(u32::MAX);
        let (span, expected, code) = match row.violation(nargs) {
            Some(ArityViolation::TooMany) => (
                args[row.excess_index()].span,
                format!("no more than {}", row.max_args.unwrap_or(0)),
                AscCode::TooManyArguments,
            ),
            Some(ArityViolation::TooFew) => (
                args.first().map_or(callee.span, |arg| arg.span),
                format!("{}", row.min_args),
                AscCode::WrongNumberOfArguments,
            ),
            None => return,
        };
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!(
                "Incorrect number of arguments.  Expected {}.{}",
                expected,
                position_trailer(&span)
            ),
            span,
            severity: Severity::Error,
            code,
        });
    }

    /// `Vector.<T>.sort` arity delegates to `vector_coerce`
    /// (suppressed with the other arity errors off-strict).
    fn check_vector_sort_arity(&mut self, file: usize, callee: &Expr, args: &[Expr]) {
        if !self.strict {
            return;
        }
        super::vector_coerce::check_vector_sort_arity(
            &mut self.diagnostics,
            self.files[file].clone(),
            callee,
            args,
        );
    }
}
