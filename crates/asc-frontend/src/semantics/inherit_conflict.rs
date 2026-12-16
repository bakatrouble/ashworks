//! Semantics: inherited-definition conflict for `var`/`const`
//! definitions (`kError_ConflictingInheritedNameInNamespace`, 1152).
//!
//! Java: `FlowAnalyzer.evaluate(VariableBindingNode)` computes
//! `matchingNamespaces = obj.hasNames(GET_TOKEN, name,
//! open_definition_namespaces)` (then `SET_TOKEN`) at
//! `FlowAnalyzer.java:3324-3330`; when the slot it finds was declared
//! by another object (`orig.declaredBy != obj`, `:3433-3436`) it errors
//! with `getFullNameForInheritedSlot` (`:6390-6429`: declaring type
//! name + `.` + member name) and the matched-namespace list rendered
//! at `:3366-3394`. `hasNames` (`ObjectValue.java:381-470`) walks the
//! prototype (own names, including the interface-alias names added by
//! `processInterfacePublicMethods`, `FlowAnalyzer.java:6251-6319`)
//! then each base object in order, collecting every open-definition
//! namespace (class private/public/default/protected/static-protected
//! plus each walked interface, `:4478-4482` + `:6337-6339`) under
//! which the name exists. Static definitions resolve against the
//! class object, whose base list stays empty (only the instance
//! prototype gains the superclass at `FlowAnalyzer.java:5145`), so
//! they never conflict — verified against the reference.

use super::core::Resolver;
use super::inherit_match::{collect_matches, data_trait, data_trait_matches, open_entries};
use super::inherit_provider::{
    AccessKind, OpenEntry, Provider, colon_qname, member_namespace_view,
};
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::diag::AscCode;
use crate::lexer::Span;
use crate::typed::{ClassCatalog, ClassView, NamespaceView, NsKind};
use std::collections::{HashMap, HashSet};

impl Provider<'_> {
    /// Interface-alias slot for `name` on `chain[idx]`
    /// (`processInterfacePublicMethods`, `FlowAnalyzer.java:6251-6319`):
    /// the interface declares the name, a public slot exists at or
    /// above `chain[idx]`, and no strict ancestor already aliased it.
    /// Returns the declaring class of the aliased public slot.
    pub(crate) fn alias_target(
        &mut self,
        chain: &[ClassView],
        idx: usize,
        name: &str,
        iface: &str,
        kind: AccessKind,
    ) -> Option<String> {
        let key = (
            chain[idx].qname.replace(':', "."),
            iface.to_string(),
            name.to_string(),
            kind,
        );
        if let Some(hit) = self.aliases.get(&key) {
            return hit.clone();
        }
        let result = self.alias_target_uncached(chain, idx, name, iface, kind);
        self.aliases.insert(key, result.clone());
        result
    }

    fn alias_target_uncached(
        &mut self,
        chain: &[ClassView],
        idx: usize,
        name: &str,
        iface: &str,
        kind: AccessKind,
    ) -> Option<String> {
        let basic = |provider: &mut Self, at: usize| -> Option<String> {
            let obj = chain[at].clone();
            if !provider.walker_interfaces(&obj).iter().any(|i| i == iface) {
                return None;
            }
            let declares = provider.by_qname(iface).is_some_and(|iview| {
                iview.member_details.iter().any(|d| {
                    d.name == name
                        && d.namespaces.contains(&NamespaceView {
                            kind: NsKind::Custom,
                            uri: colon_qname(iface),
                        })
                        && match kind {
                            AccessKind::Get => d.has_get || d.has_method,
                            AccessKind::Set => d.has_set,
                        }
                })
            });
            if !declares {
                return None;
            }
            chain[at..].iter().find_map(|candidate| {
                candidate
                    .member_details
                    .iter()
                    .any(|d| {
                        d.name == name
                            && !d.is_static
                            && provider.trait_matches(
                                d,
                                &NamespaceView::public(),
                                kind,
                                &candidate.qname,
                            )
                    })
                    .then(|| candidate.qname.replace(':', "."))
            })
        };
        let target = basic(self, idx)?;
        // An ancestor alias shadows this one (`hasName` at
        // `FlowAnalyzer.java:6292` searches the base objects).
        for at in idx + 1..chain.len() {
            if basic(self, at).is_some() {
                return None;
            }
        }
        Some(target)
    }
}

impl Resolver {
    /// Emit `kError_ConflictingInheritedNameInNamespace` (1152) for
    /// class `var`/`const` definitions matching an inherited slot.
    /// Returns whether any FlowAnalyzer-phase error fired (1152 /
    /// override family): the reference driver then skips the
    /// ConstantEvaluator pass entirely (`As3Compiler.java:598-606`
    /// analyze2 error return; `CompilerAPI` workflow gating), which
    /// `finish_with_catalog` mirrors.
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "single inheritance-check pass mirroring FlowAnalyzer.evaluate; the var-then-func phases share the matched-namespace state"
    )]
    pub(crate) fn check_inherited_conflicts(&mut self, classes: Option<&dyn ClassCatalog>) -> bool {
        if self.class_vars.is_empty() {
            return false;
        }
        let records = self.class_vars.clone();
        let mut provider = Provider {
            resolver: &*self,
            catalog: classes,
            views: HashMap::new(),
            walkers: HashMap::new(),
            aliases: HashMap::new(),
            ns_file: None,
        };
        let mut new_diags: Vec<Diagnostic> = Vec::new();
        let mut suppress_spans: Vec<Span> = Vec::new();
        let mut flow_emitted = false;
        for rec in &records {
            provider.ns_file = Some(rec.file);
            let c_view = Provider::view_for_record(rec);
            provider
                .views
                .insert(c_view.qname.clone(), Some(c_view.clone()));
            // `Base class is final.` at the base name
            // (`FlowAnalyzer.java:4571`): emitted here so external
            // (ABC) final bases diagnose on the driver path too; the
            // CLI stage probe covers sibling-source bases earlier.
            if let (Some(base_req), Some(base_span)) = (&rec.base, rec.base_span)
                && let Some(base_view) = provider.view(base_req, &rec.package)
                && base_view.is_final
            {
                flow_emitted = true;
                new_diags.push(Diagnostic {
                    path: self.files[rec.file].clone(),
                    message: format!("Base class is final.{}", position_trailer(&base_span)),
                    span: base_span,
                    severity: Severity::Error,
                    code: AscCode::Uncoded,
                });
            }
            let mut chain = vec![c_view.clone()];
            chain.extend(provider.ancestors(&c_view));
            // Indexes of bindings that already conflicted inherited:
            // the reference allocates no own slot for them
            // (`FlowAnalyzer.java:3433-3436` error branch), so a repeat
            // conflicts inherited again rather than with the first.
            let mut conflicted: HashSet<u32> = HashSet::new();
            for var in &rec.vars {
                // Statics resolve against the class object, which has
                // no base objects (`FlowAnalyzer.java:5145`): never a
                // conflict (reference-verified).
                if var.is_static {
                    continue;
                }
                let open = open_entries(&mut provider, &c_view, rec, &var.attrs);
                for kind in [AccessKind::Get, AccessKind::Set] {
                    let Some((matches, declared_by)) =
                        collect_matches(&mut provider, &chain, rec, var, &open, kind, &conflicted)
                    else {
                        continue;
                    };
                    if declared_by == c_view.qname {
                        break;
                    }
                    let nsstr = matches
                        .iter()
                        .map(OpenEntry::render)
                        .collect::<Vec<_>>()
                        .join(" ");
                    new_diags.push(Diagnostic {
                        path: self.files[rec.file].clone(),
                        message: format!(
                            "A conflict exists with inherited definition {}.{} in namespace {}.{}",
                            colon_qname(&declared_by),
                            var.name,
                            nsstr,
                            position_trailer(&var.span),
                        ),
                        span: var.span,
                        severity: Severity::Error,
                        code: AscCode::ConflictingInheritedName,
                    });
                    suppress_spans.push(var.span);
                    conflicted.insert(var.index);
                    flow_emitted = true;
                    break;
                }
            }
            // Function/getter/setter definitions against inherited
            // var slots (`FlowAnalyzer.evaluate(FunctionDefinitionNode)`,
            // `FlowAnalyzer.java:3745-3895`): `hasNames` finds the
            // inherited data slot; an accessibility mismatch and the
            // method-vs-data kind mismatch are `IncompatibleOverride`
            // (1023, `:3780` / `:3787`), an unmarked override is 1024
            // (`:3814`), and a marked accessor against a data slot
            // fails signature matching in the ConstantEvaluator pass
            // (`ConstantEvaluator.java:2789`, analyze4-shaped: it does
            // not suppress the rest of analyze4).
            for func in &rec.funcs {
                if func.is_static || func.is_ctor {
                    continue;
                }
                let kind = if func.is_setter {
                    AccessKind::Set
                } else {
                    AccessKind::Get
                };
                let open = open_entries(&mut provider, &c_view, rec, &func.attrs);
                let mut matched: Vec<NamespaceView> = Vec::new();
                for obj in chain.iter().skip(1) {
                    for entry in &open {
                        if matches!(entry, OpenEntry::Interface(_)) {
                            continue;
                        }
                        let mapped = entry.mapped_for(obj);
                        let hit = obj.member_details.iter().any(|d| {
                            d.name == func.name
                                && !d.is_static
                                && data_trait(d)
                                && data_trait_matches(&provider, d, &mapped, kind)
                        });
                        let mapped = provider.normalize_user_ns(&mapped);
                        if hit && !matched.contains(&mapped) {
                            matched.push(mapped);
                        }
                    }
                }
                if matched.is_empty() {
                    continue;
                }
                let marked = func.attrs.iter().any(|a| a == "override");
                let def_ns = provider.normalize_user_ns(&member_namespace_view(
                    &func.attrs,
                    &rec.package,
                    &colon_qname(&c_view.qname),
                ));
                let protected_exempt = def_ns.kind == NsKind::Protected
                    && matched.len() == 1
                    && matched[0].kind == NsKind::Protected;
                let mut push_incompatible = |flow: bool| {
                    new_diags.push(Diagnostic {
                        path: self.files[rec.file].clone(),
                        message: format!("Incompatible override.{}", position_trailer(&func.span)),
                        span: func.span,
                        severity: Severity::Error,
                        code: AscCode::IncompatibleOverride,
                    });
                    if flow {
                        flow_emitted = true;
                    }
                };
                if !protected_exempt && matched.iter().any(|ns| ns != &def_ns) {
                    push_incompatible(true);
                }
                if !func.is_getter && !func.is_setter {
                    push_incompatible(true);
                } else if marked {
                    // Signature-mismatch override errors are
                    // analyze4-shaped: they do not suppress the
                    // ConstantEvaluator pass.
                    push_incompatible(false);
                }
                if !marked {
                    new_diags.push(Diagnostic {
                        path: self.files[rec.file].clone(),
                        message: format!(
                            "Overriding a function that is not marked for override.{}",
                            position_trailer(&func.span)
                        ),
                        span: func.span,
                        severity: Severity::Error,
                        code: AscCode::OverrideNotMarked,
                    });
                    flow_emitted = true;
                }
            }
        }
        let emitted = flow_emitted;
        drop(provider);
        if !suppress_spans.is_empty() {
            // The inherited branch pre-empts the same-scope conflict
            // (`FlowAnalyzer.java:3433` before `:3446`): the slot stays
            // inherited, so a repeated definition conflicts inherited
            // again instead of with the first definition.
            self.diagnostics.retain(|d| {
                d.code != AscCode::ConflictingNameInNamespace || !suppress_spans.contains(&d.span)
            });
        }
        if !new_diags.is_empty() {
            // FlowAnalyzer pass order precedes ConstantEvaluator
            // diagnostics in the reference (`As3Compiler.java:598`
            // analyze2 before `:789` analyze4).
            let tail = std::mem::take(&mut self.diagnostics);
            self.diagnostics = new_diags;
            self.diagnostics.extend(tail);
        }
        emitted
    }
}
