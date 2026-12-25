//! Semantics: function/getter/setter definitions against inherited
//! traits — the `FlowAnalyzer.evaluate(FunctionDefinitionNode)`
//! override matrix (`FlowAnalyzer.java:3742-3916`) plus the
//! analyze4-shaped signature/pairing checks it feeds
//! (`ConstantEvaluator.java:2716`, `:2789`).
//!
//! Search kind is SET for setters, GET otherwise (`:3742`); a GET
//! search finds data slots, methods, and getters, a SET search data
//! slots and setters (`Builder.java:319-320,392`, `Names.java:395-408`).
//! Checks in Java order: accessibility (`:3780`), kind (`:3787`,
//! overridden kind = search kind for a data slot, EMPTY for a method
//! trait, GET/SET for accessors), final (`:3795-3801`), own-slot
//! duplicate (`:3803-3807`), not-marked (`:3814`), and — when no name
//! matches at all — marked-override-not-found (`:3879-3891`).
//! Signature matching and accessor-pair type agreement are
//! ConstantEvaluator (analyze4) checks: they run only when the unit's
//! Flow pass is clean, mirrored here by the per-record pending gate.

use super::core::Resolver;
use super::inherit_match::{
    DefKind, def_kind_of, find_found_trait, known_type, open_entries, signature_mismatch,
    trait_hit, types_equal,
};
use super::inherit_provider::{
    AccessKind, ClassFuncBinding, ClassVarRec, OpenEntry, Provider, colon_qname,
};
use super::member_details::member_namespace_view;
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::typed::{ClassView, NamespaceView, NsKind};
use ash_asc_parser::NodeId;
use ash_asc_parser::diag::AscCode;
use std::collections::HashSet;

impl Resolver {
    /// Function/accessor override checks for one class record
    /// (see module docs). `dup_nodes` carries the nodes that already
    /// carry a collect-time `Duplicate function definition.`
    #[expect(
        clippy::too_many_arguments,
        reason = "single inheritance pass mirroring FlowAnalyzer.evaluate; bundling would obscure the Java phase order"
    )]
    pub(crate) fn check_func_overrides(
        provider: &mut Provider<'_>,
        chain: &[ClassView],
        rec: &ClassVarRec,
        c_view: &ClassView,
        path: &str,
        dup_nodes: &HashSet<(usize, NodeId)>,
        diags: &mut Vec<Diagnostic>,
        flow_emitted: &mut bool,
    ) {
        if c_view.is_interface {
            return;
        }
        let mut pending: Vec<Diagnostic> = Vec::new();
        let mut record_flow = false;
        for func in &rec.funcs {
            if func.is_static || func.is_ctor {
                continue;
            }
            let def_kind = if func.is_setter {
                DefKind::Set
            } else if func.is_getter {
                DefKind::Get
            } else {
                DefKind::Method
            };
            let search = if func.is_setter {
                AccessKind::Set
            } else {
                AccessKind::Get
            };
            let marked = func
                .attrs
                .has_modifier(ash_asc_parser::ast::Modifiers::OVERRIDE);
            let def_ns = provider.normalize_user_ns(&member_namespace_view(
                &func.attrs,
                &rec.package,
                &colon_qname(&c_view.qname),
                provider.file_imports(rec.file),
            ));
            let func_flow = Self::check_one_func(
                provider,
                chain,
                rec,
                c_view,
                path,
                dup_nodes,
                func,
                def_kind,
                search,
                marked,
                &def_ns,
                diags,
                &mut pending,
            );
            if func_flow {
                record_flow = true;
                *flow_emitted = true;
            }
        }
        if !record_flow {
            diags.extend(pending);
        }
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "one FunctionDefinitionNode evaluation mirroring FlowAnalyzer.java:3742-3916 plus its analyze4 tails"
    )]
    fn check_one_func(
        provider: &mut Provider<'_>,
        chain: &[ClassView],
        rec: &ClassVarRec,
        c_view: &ClassView,
        path: &str,
        dup_nodes: &HashSet<(usize, NodeId)>,
        func: &ClassFuncBinding,
        def_kind: DefKind,
        search: AccessKind,
        marked: bool,
        def_ns: &NamespaceView,
        diags: &mut Vec<Diagnostic>,
        pending: &mut Vec<Diagnostic>,
    ) -> bool {
        let open = open_entries(provider, c_view, rec, &func.attrs);
        // `hasNames` matches in Java order (own object, then bases;
        // open-list order per object). Interface entries are skipped:
        // an interface alias names the same public slot the fixed
        // public entry already matches (data-check precedent).
        let mut matches: Vec<NamespaceView> = Vec::new();
        for (idx, obj) in chain.iter().enumerate() {
            for entry in &open {
                if matches!(entry, OpenEntry::Interface(_)) {
                    continue;
                }
                let mapped = entry.mapped_for(obj);
                let hit = if idx == 0 {
                    rec.own_members.iter().any(|(i, d)| {
                        *i < func.index
                            && !d.is_data
                            && d.name == func.name
                            && !d.is_static
                            && trait_hit(provider, d, &mapped, search, &obj.qname)
                    })
                } else {
                    obj.member_details.iter().any(|d| {
                        d.name == func.name
                            && !d.is_static
                            && trait_hit(provider, d, &mapped, search, &obj.qname)
                    })
                };
                if hit {
                    matches.push(mapped);
                }
            }
        }
        let mut flow = false;
        let mut push_flow = |diags: &mut Vec<Diagnostic>, message: String, code: AscCode| {
            diags.push(Diagnostic {
                path: path.to_string(),
                message: format!("{message}{}", position_trailer(&func.span)),
                span: func.span,
                severity: Severity::Error,
                code,
            });
            flow = true;
        };
        if matches.is_empty() {
            // `kError_OverrideNotFound` (`FlowAnalyzer.java:3891`) fires
            // only on a provably complete chain: the walk reached a
            // root class (`base` none). A truncated chain (an ancestor
            // view the catalog could not resolve) stays silent, like
            // the other absence-based checks.
            let complete = chain.last().is_some_and(|last| last.base.is_none());
            if marked && complete {
                push_flow(
                    diags,
                    "Method marked override must override another method.".to_string(),
                    AscCode::OverrideNotFound,
                );
            } else if def_kind != DefKind::Method
                && let Some(diag) = pairing_diag(provider, chain, func, def_kind, def_ns, path)
            {
                pending.push(diag);
            }
            return flow;
        }
        // Found slot: own object first, then bases, under the last
        // matched namespace (`getSlotIndex(..., hasNamespaces.back())`,
        // `FlowAnalyzer.java:3761`).
        let back = matches.last().cloned().unwrap_or_else(|| def_ns.clone());
        let found = find_found_trait(provider, chain, rec, func, search, &back);
        let (is_own, found_detail, found_partial) = match &found {
            Some(f) => (f.0, Some(f.1.clone()), f.2),
            None => (false, None, false),
        };
        let mut matched_ns: Vec<NamespaceView> = Vec::new();
        for mapped in &matches {
            let mapped = provider.normalize_user_ns(mapped);
            if !matched_ns.contains(&mapped) {
                matched_ns.push(mapped);
            }
        }
        // Accessibility (`:3776-3782`): the definition namespaces must
        // contain every matched namespace (protected/protected exempt).
        // `hasNames` replaces the protected search qualifier per base
        // level and stops at the first protected match
        // (`ObjectValue.java:437-465`), so a multi-level protected
        // chain matches the single protected slot once; the port's
        // per-level matches all carry protected namespaces (one URI
        // per declaring class), so the exemption is kind-based.
        let protected_exempt = def_ns.kind == NsKind::Protected
            && !matched_ns.is_empty()
            && matched_ns.iter().all(|ns| ns.kind == NsKind::Protected);
        if !protected_exempt && matched_ns.iter().any(|ns| ns != def_ns) {
            push_flow(
                diags,
                "Incompatible override.".to_string(),
                AscCode::IncompatibleOverride,
            );
        }
        // Kind (`:3784-3788`).
        if let Some(d) = &found_detail {
            let overridden_kind = if d.is_data {
                def_kind_of(search)
            } else if d.has_method {
                DefKind::Method
            } else if search == AccessKind::Set {
                DefKind::Set
            } else {
                DefKind::Get
            };
            if overridden_kind != def_kind {
                push_flow(
                    diags,
                    "Incompatible override.".to_string(),
                    AscCode::IncompatibleOverride,
                );
            }
        }
        // Final (`:3795-3801`): message shape follows the definition kind.
        if found_detail.as_ref().is_some_and(|d| d.is_final) {
            if def_kind == DefKind::Method {
                push_flow(
                    diags,
                    "Cannot redefine a final method.".to_string(),
                    AscCode::FinalMethodRedefinition,
                );
            } else {
                push_flow(
                    diags,
                    "Cannot override a final accessor.".to_string(),
                    AscCode::OverrideFinalAccessor,
                );
            }
        }
        // Own-slot duplicate / not-marked (`:3803-3815`).
        if is_own {
            if dup_nodes.contains(&(rec.file, func.node)) {
                flow = true;
            } else {
                push_flow(
                    diags,
                    "Duplicate function definition.".to_string(),
                    AscCode::DuplicateFunctionDefinition,
                );
            }
        } else if !marked {
            push_flow(
                diags,
                "Overriding a function that is not marked for override.".to_string(),
                AscCode::OverrideNotMarked,
            );
        }
        if flow {
            return flow;
        }
        // Analyze4 tails (pending; the record gate drops them when
        // any Flow error fired in this class).
        if let Some(d) = &found_detail
            && signature_mismatch(func, d, def_kind, found_partial)
        {
            pending.push(Diagnostic {
                path: path.to_string(),
                message: format!("Incompatible override.{}", position_trailer(&func.span)),
                span: func.span,
                severity: Severity::Error,
                code: AscCode::IncompatibleOverride,
            });
        }
        if def_kind != DefKind::Method
            && let Some(diag) = pairing_diag(provider, chain, func, def_kind, def_ns, path)
        {
            pending.push(diag);
        }
        flow
    }
}

/// Accessor-pair type agreement against the inherited opposite
/// slot (`ConstantEvaluator.java:2696-2717`): a setter def pairs
/// with the inherited GET slot, a getter def with the SET slot.
/// Method GET slots carry the function type, so they mismatch any
/// setter parameter except `Function` itself.
fn pairing_diag(
    provider: &Provider<'_>,
    chain: &[ClassView],
    func: &ClassFuncBinding,
    def_kind: DefKind,
    def_ns: &NamespaceView,
    path: &str,
) -> Option<Diagnostic> {
    let (other_kind, def_type) = match def_kind {
        DefKind::Set => (
            AccessKind::Get,
            func.param_types
                .first()
                .and_then(|p| known_type(Some(p.trim_start_matches('?')))),
        ),
        DefKind::Get => (AccessKind::Set, known_type(func.value_type.as_deref())),
        DefKind::Method => return None,
    };
    let def_type = def_type?;
    let other = chain.iter().skip(1).find_map(|obj| {
        let mapped = OpenEntry::Fixed(def_ns.clone()).mapped_for(obj);
        obj.member_details.iter().find(|d| {
            d.name == func.name
                && !d.is_static
                && trait_hit(provider, d, &mapped, other_kind, &obj.qname)
        })
    })?;
    let mismatch = if other.has_method && !other.is_data {
        !(def_kind == DefKind::Set && types_equal(&def_type, "Function"))
    } else {
        let other_type = if def_kind == DefKind::Set {
            known_type(other.value_type.as_deref())
        } else {
            other
                .param_types
                .first()
                .and_then(|p| known_type(Some(p.trim_start_matches('?'))))
                .or_else(|| known_type(other.value_type.as_deref()))
        };
        other_type.is_some_and(|t| !types_equal(&t, &def_type))
    };
    if !mismatch {
        return None;
    }
    Some(Diagnostic {
        path: path.to_string(),
        message: format!(
            "Accessor types must match.{}",
            position_trailer(&func.pair_span)
        ),
        span: func.pair_span,
        severity: Severity::Error,
        code: AscCode::AccessorTypesMustMatch,
    })
}
