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

use super::coerce_infer::unwrapped;
use super::coerce_walk::WalkState;
use super::core::Resolver;
use super::inherit_provider::Provider;
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::ast::{Expr, ExprKind, SelectorKind};
use crate::diag::AscCode;
use crate::type_lattice::is_any;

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
    if ty.contains(".<") || ty.contains(':') {
        return ty.to_string();
    }
    match ty.rsplit_once('.') {
        Some((pkg, simple)) if !pkg.is_empty() => format!("{pkg}:{simple}"),
        _ => ty.to_string(),
    }
}

impl Resolver {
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
    pub(crate) fn check_call_args(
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
                    self.lookup_params(state, name, simple, true, false)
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
                            Some(ty) => self.lookup_params(state, &ty, method, false, false),
                            None => match &base.kind {
                                // `ClassName.method(…)` static shape.
                                ExprKind::Ident(recv) => {
                                    self.lookup_params(state, recv, method, false, true)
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
            if super::vector_coerce::is_vector_type(&receiver_ty) && receiver_ty.contains(".<") {
                self.check_vector_sort_arity(file, callee, args);
                return;
            }
            if receiver_ty == "Vector" || receiver_ty == "*" || receiver_ty == "Object" {
                return;
            }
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
        // Argument-count errors (`ConstantEvaluator.java:2182-2197`):
        // too many (no rest) reports the declared total; too few
        // reports through the last required parameter when the next
        // unconsumed style is required. Spans follow the
        // ArgumentListNode position (first excess argument; first
        // argument, or the callee when the list is empty).
        let has_rest = params.last().is_some_and(|p| p == "...");
        let total = params.len() - usize::from(has_rest);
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

    /// `Vector.<T>.sort` arity delegates to `vector_coerce`.
    fn check_vector_sort_arity(&mut self, file: usize, callee: &Expr, args: &[Expr]) {
        super::vector_coerce::check_vector_sort_arity(
            &mut self.diagnostics,
            self.files[file].clone(),
            callee,
            args,
        );
    }

    /// Null/Boolean Lint prefix (`LintEvaluator.java:1310-1325`).
    fn arg_null_bool_diag(
        &mut self,
        path: &str,
        expected: &str,
        actual: &str,
        arg: &Expr,
        span: crate::lexer::Span,
    ) -> bool {
        if actual == "Null" {
            if matches!(unwrapped(arg).kind, ExprKind::Null)
                && (is_numeric(expected) || expected == "Boolean")
            {
                self.diagnostics.push(Diagnostic {
                    path: path.to_string(),
                    message: format!("null used where a {expected} value was expected."),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadNullAssignment,
                });
            }
            return true;
        }
        if expected == "Boolean" {
            if actual != "Object" && (is_value_type(actual) || actual == "void") {
                self.diagnostics.push(Diagnostic {
                    path: path.to_string(),
                    message: format!(
                        "{actual} used where a Boolean value was expected.  The expression will be type coerced to Boolean."
                    ),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadBoolAssignment,
                });
            }
            return true;
        }
        false
    }

    /// One argument against its declared parameter type
    /// (`Context.coerce` for value types; the Lint warnings live
    /// in `arg_null_bool_diag`).
    fn arg_coerce_diag(&mut self, file: usize, expected: &str, actual: &str, arg: &Expr) {
        if is_any(expected) || is_any(actual) || expected == actual {
            return;
        }
        let path = self.files[file].clone();
        let span = arg.span;
        if self.arg_null_bool_diag(&path, expected, actual, arg, span) {
            return;
        }
        if expected == "Object" {
            return;
        }
        if expected == "uint" && super::coerce_walk::is_negative_number_literal(arg) {
            self.diagnostics.push(Diagnostic {
                path,
                message: "Negative value used where a uint (non-negative) value is expected."
                    .to_string(),
                span,
                severity: Severity::Warning,
                code: AscCode::NegativeUintLiteral,
            });
            return;
        }
        if actual == "Object" && !super::vector_coerce::is_vector_type(expected) {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Implicit coercion of a value with static type Object to a possibly unrelated type {}.{}",
                    printed_type(expected),
                    position_trailer(&span),
                ),
                span,
                severity: Severity::Error,
                code: AscCode::ImplicitCoercionToSubtype,
            });
            return;
        }
        // Vector-family pairings at argument sites (fresh-`new`
        // widening still applies, `Context.java:770`).
        if let Some((body, subtype)) = super::vector_coerce::vector_target_diag(expected, actual)
            && !(matches!(unwrapped(arg).kind, ExprKind::New { .. })
                && super::vector_coerce::vector_widening(expected, actual))
        {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!("{body}.{}", position_trailer(&span)),
                span,
                severity: Severity::Error,
                code: if subtype {
                    AscCode::ImplicitCoercionToSubtype
                } else {
                    AscCode::ImplicitCoercion
                },
            });
            return;
        }
        // Unrelated-type error (`Context.java:788`): value-typed
        // actuals only (XML→String transparent, `:779-782`).
        let value_actual = is_value_type(actual) && actual != "Object" || actual == "void";
        if !value_actual {
            return;
        }
        if expected == "String" && (actual == "XML" || actual == "XMLList") {
            return;
        }
        if is_numeric(expected) && is_numeric(actual) {
            return;
        }
        self.diagnostics.push(Diagnostic {
            path,
            message: format!(
                "Implicit coercion of a value of type {} to an unrelated type {}.{}",
                printed_type(actual),
                printed_type(expected),
                position_trailer(&span),
            ),
            span,
            severity: Severity::Error,
            code: AscCode::ImplicitCoercion,
        });
    }
}
