//! Semantics: class-view resolution and `InterfaceWalker` BFS for
//! the inherited-conflict check (`inherit_conflict.rs`).

use super::inherit_provider::{ClassVarRec, Provider, package_of, simple_of};
use super::util::qualify;
use crate::typed::ClassView;
use std::collections::{HashSet, VecDeque};

impl Provider<'_> {
    pub(crate) fn view(&mut self, request: &str, hint_package: &str) -> Option<ClassView> {
        let candidate = if request.contains('.') || request.contains(':') {
            request.replace(':', ".")
        } else if hint_package.is_empty() {
            request.to_string()
        } else {
            format!("{hint_package}.{request}")
        };
        if let Some(hit) = self.views.get(&candidate) {
            return hit.clone();
        }
        // A package-qualified request names exactly one definition:
        // a same-simple-name class in another package is not it.
        let explicit = request.contains('.') || request.contains(':');
        let found = self
            .resolve_local(&candidate, hint_package, explicit)
            .or_else(|| {
                let catalog = self.catalog?;
                catalog.class_view(&candidate).or_else(|| {
                    (!explicit)
                        .then(|| catalog.resolve_class(Some(hint_package), simple_of(&candidate)))
                        .flatten()
                })
            });
        if let Some(view) = &found {
            self.views
                .insert(view.qname.replace(':', "."), found.clone());
        }
        self.views.insert(candidate, found.clone());
        found
    }

    fn resolve_local(
        &self,
        candidate: &str,
        hint_package: &str,
        explicit: bool,
    ) -> Option<ClassView> {
        let simple = simple_of(candidate);
        // Best match wins, ranked (exact, class-before-interface,
        // fqname): `packages`/`classes` iteration is per-process
        // random, so a first-match return would pick among rival
        // matches nondeterministically.
        let mut best: Option<((bool, bool, String), ClassView)> = None;
        for symbols in self.resolver.packages.values() {
            for (infos, is_interface) in [
                (symbols.classes.values(), false),
                (symbols.interfaces.values(), true),
            ] {
                for info in infos {
                    let fq = info.fqname.replace(':', ".");
                    let exact = fq == candidate;
                    if !exact
                        && (explicit
                            || !(simple_of(&fq) == simple
                                && (package_of(&fq) == hint_package || candidate.contains('.'))))
                    {
                        continue;
                    }
                    let rank = (!exact, is_interface, fq.clone());
                    if best.as_ref().is_none_or(|(held, _)| held > &rank) {
                        best = Some((
                            rank,
                            ClassView {
                                qname: fq,
                                base: info
                                    .base
                                    .as_ref()
                                    .map(ash_asc_parser::ast::TypeRef::qualified),
                                interfaces: if is_interface {
                                    info.bases
                                        .iter()
                                        .map(ash_asc_parser::ast::TypeRef::qualified)
                                        .collect()
                                } else {
                                    info.interfaces
                                        .iter()
                                        .map(ash_asc_parser::ast::TypeRef::qualified)
                                        .collect()
                                },
                                members: info.sorted_member_names(),
                                member_details: info.member_details.clone(),
                                is_interface,
                                is_final: info.is_final,
                                is_dynamic: info.is_dynamic,
                                partial_traits: false,
                            },
                        ));
                    }
                }
            }
        }
        if let Some((_, view)) = best {
            return Some(view);
        }
        for rec in &self.resolver.class_vars {
            let dotted = qualify(Some(&rec.package), &rec.name);
            if dotted == candidate
                || (!explicit
                    && rec.name == simple
                    && (rec.package == hint_package || candidate.contains('.')))
            {
                return Some(Self::view_for_record(rec));
            }
        }
        None
    }

    pub(crate) fn view_for_record(rec: &ClassVarRec) -> ClassView {
        ClassView {
            qname: qualify(Some(&rec.package), &rec.name).replace(':', "."),
            base: rec.base.clone(),
            interfaces: rec.interfaces.clone(),
            members: rec
                .own_members
                .iter()
                .map(|(_, d)| d.name.clone())
                .collect(),
            member_details: rec.own_members.iter().map(|(_, d)| d.clone()).collect(),
            is_interface: false,
            is_final: rec.is_final,
            is_dynamic: false,
            partial_traits: false,
        }
    }

    pub(crate) fn by_qname(&mut self, dotted: &str) -> Option<ClassView> {
        let dotted = dotted.replace(':', ".");
        if let Some(hit) = self.views.get(&dotted) {
            return hit.clone();
        }
        let hint = package_of(&dotted);
        self.view(&dotted, &hint)
    }

    /// Superclass chain, nearest first (`base_objs` recursion,
    /// `ObjectValue.java:448-456`).
    pub(crate) fn ancestors(&mut self, view: &ClassView) -> Vec<ClassView> {
        let mut out = Vec::new();
        let mut seen: HashSet<String> = HashSet::from([view.qname.replace(':', ".")]);
        let mut next = view.base.clone();
        while let Some(request) = next.take() {
            let hint = package_of(&view.qname);
            let Some(parent) = self.view(&request, &hint) else {
                break;
            };
            let key = parent.qname.replace(':', ".");
            if !seen.insert(key) {
                break;
            }
            // A final base contributes no inherited slots: the
            // reference skips `inheritClassSlots` for final bases
            // (`FlowAnalyzer.java:4569-4583`) and reports
            // `Base class is final.` instead.
            if parent.is_final {
                break;
            }
            next.clone_from(&parent.base);
            out.push(parent);
        }
        out
    }

    /// `InterfaceWalker` breadth-first order (`InterfaceWalker.java:
    /// 53-115`): base class queued before interfaces at each type,
    /// interfaces returned in first-visit order, start excluded.
    pub(crate) fn walker_interfaces(&mut self, view: &ClassView) -> Vec<String> {
        let start = view.qname.replace(':', ".");
        if let Some(hit) = self.walkers.get(&start) {
            return hit.clone();
        }
        let mut queue: VecDeque<String> = VecDeque::from([start.clone()]);
        // Queue-once guard: `InterfaceWalker.processQueue`
        // (`InterfaceWalker.java:88-107`) queues bases/interfaces
        // without a visited check, but the reference never walks a
        // cyclic hierarchy (the circular-reference check aborts
        // first, `FlowAnalyzer.java:2860-2882`). This resolver runs
        // unconditionally, so guard here instead of looping forever
        // on `class A extends A` / interface cycles. First-visit
        // order (and thus the result) is unchanged for acyclic
        // hierarchies.
        let mut queued: HashSet<String> = HashSet::from([start.clone()]);
        let mut seen: HashSet<String> = HashSet::new();
        let mut out: Vec<String> = Vec::new();
        while let Some(qname) = queue.pop_front() {
            let Some(current) = self.by_qname(&qname) else {
                continue;
            };
            let hint = package_of(&current.qname);
            if !current.is_interface
                && let Some(base) = &current.base
                && let Some(base_view) = self.view(base, &hint)
            {
                let queued_name = base_view.qname.replace(':', ".");
                if queued.insert(queued_name.clone()) {
                    queue.push_back(queued_name);
                }
            }
            for iface in &current.interfaces {
                if let Some(iface_view) = self.view(iface, &hint) {
                    let queued_name = iface_view.qname.replace(':', ".");
                    if queued.insert(queued_name.clone()) {
                        queue.push_back(queued_name);
                    }
                }
            }
            let key = current.qname.replace(':', ".");
            if current.is_interface && key != start && seen.insert(key.clone()) {
                out.push(key);
            }
        }
        self.walkers.insert(start, out.clone());
        out
    }
}
