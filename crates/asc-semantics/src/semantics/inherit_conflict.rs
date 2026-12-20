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
use super::inherit_match::{
    collect_matches, open_entries, var_bind_attr_diags, var_stmt_attr_diags,
};
use super::inherit_provider::{AccessKind, OpenEntry, Provider, colon_qname};
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::typed::{ClassCatalog, ClassView, NamespaceView, NsKind};
use ash_asc_parser::NodeId;
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;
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
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "single inheritance-check pass mirroring FlowAnalyzer.evaluate; the var-then-func phases share the matched-namespace state"
    )]
    pub(crate) fn check_inherited_conflicts(&mut self, classes: Option<&dyn ClassCatalog>) -> bool {
        if self.class_vars.is_empty() {
            return false;
        }
        let records = self.class_vars.clone();
        // Nodes already carrying a collect-time duplicate-function
        // error (`checks.rs`/`flow_checks.rs`): the override pass
        // must not re-emit it.
        let dup_nodes: HashSet<(usize, NodeId)> = self.dup_func_nodes.clone();
        // Binding spans by node, to resolve suppressions (keyed by
        // node below) against span-addressed diagnostics at retain.
        let mut var_spans: HashMap<(usize, NodeId), Span> = HashMap::new();
        for rec in &records {
            for var in &rec.vars {
                var_spans.insert((rec.file, var.node), var.span);
            }
        }
        let mut provider = Provider {
            resolver: &*self,
            catalog: classes,
            views: HashMap::new(),
            walkers: HashMap::new(),
            aliases: HashMap::new(),
            ns_file: None,
        };
        let mut new_diags: Vec<Diagnostic> = Vec::new();
        let mut suppress_nodes: HashSet<(usize, NodeId)> = HashSet::new();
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
            // Last binding span per var statement (statement-level
            // attribute-error position, `FlowAnalyzer.java:3043`).
            let mut stmt_last: HashMap<NodeId, Span> = HashMap::new();
            for var in &rec.vars {
                stmt_last.insert(var.stmt, var.span);
            }
            let mut prev_stmt: Option<NodeId> = None;
            for var in &rec.vars {
                // Var attribute-shape errors for class vars
                // (`FlowAnalyzer.java:3036-3049`, `:3192-3203`): deferred
                // here so statement errors precede the binding's 1152
                // check in Java order. They are Flow errors (analyze2
                // error return blocks the later passes).
                if prev_stmt != Some(var.stmt) {
                    prev_stmt = Some(var.stmt);
                    let span = stmt_last.get(&var.stmt).copied().unwrap_or(var.span);
                    let ds = var_stmt_attr_diags(&var.attrs, span, &self.files[rec.file]);
                    if !ds.is_empty() {
                        flow_emitted = true;
                    }
                    new_diags.extend(ds);
                }
                let ds = var_bind_attr_diags(&var.attrs, var.span, &self.files[rec.file]);
                if !ds.is_empty() {
                    flow_emitted = true;
                }
                new_diags.extend(ds);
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
                    suppress_nodes.insert((rec.file, var.node));
                    conflicted.insert(var.index);
                    flow_emitted = true;
                    break;
                }
            }
            // Function/getter/setter definitions against inherited
            // traits (FlowAnalyzer FunctionDefinitionNode evaluation,
            // FlowAnalyzer.java:3742-3916): the full override matrix
            // (access/kind/final/duplicate/not-marked/not-found) plus
            // its analyze4 tails lives in inherit_override.rs.
            let path = self.files[rec.file].clone();
            Self::check_func_overrides(
                &mut provider,
                &chain,
                rec,
                &c_view,
                &path,
                &dup_nodes,
                &mut new_diags,
                &mut flow_emitted,
            );
        }
        let emitted = flow_emitted;
        drop(provider);
        if !suppress_nodes.is_empty() {
            // The inherited branch pre-empts the same-scope conflict
            // (`FlowAnalyzer.java:3433` before `:3446`): the slot stays
            // inherited, so a repeated definition conflicts inherited
            // again instead of with the first definition. Suppressions
            // are keyed by binding node; resolve their spans here to
            // match the span-addressed diagnostics being retained.
            let resolved: Vec<(usize, Span)> = suppress_nodes
                .iter()
                .filter_map(|key| var_spans.get(key).map(|span| (key.0, *span)))
                .collect();
            let files = self.files.clone();
            self.diagnostics.retain(|d| {
                d.code != AscCode::ConflictingNameInNamespace
                    || !files
                        .iter()
                        .position(|p| p == &d.path)
                        .is_some_and(|file| resolved.contains(&(file, d.span)))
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
