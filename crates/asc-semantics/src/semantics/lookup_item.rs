//! Semantics: package-table arms of `symbol_at` (module docs in
//! `lookup`). These resolve names through the per-package symbol
//! tables: cross-file classes/interfaces/namespaces, top-level
//! functions/variables, dotted names, and receiver member chains.

use super::core::{Receiver, Resolver, Use};
use super::lookup::SymbolHit;
use super::lookup_search::find_stmt;
use super::symbols::{BindingKind, ItemInfo, ScopeKind};
use super::util::accessor_name;
use ash_asc_parser::NodeId;
use ash_asc_parser::ast::{InterfaceMember, PackageItem, StmtKind, UNNUMBERED_NODE};
use ash_asc_parser::lexer::Span;
use ash_ids::QName;
use std::collections::HashSet;

impl Resolver {
    /// Look `name` up in one package table: class/interface/
    /// namespace items first, then top-level functions/variables
    /// (keyed by declaring node, attributed and refined by
    /// [`Self::top_level_hit`]).
    pub(super) fn package_named_hit(&self, package: &str, name: &str) -> Option<SymbolHit> {
        let symbols = self.packages.get(package)?;
        if let Some(info) = symbols.classes.get(name) {
            return self.item_hit(info, BindingKind::Class);
        }
        if let Some(info) = symbols.interfaces.get(name) {
            return self.item_hit(info, BindingKind::Interface);
        }
        if let Some(info) = symbols.namespaces.get(name) {
            return self.item_hit(info, BindingKind::Namespace);
        }
        if let Some(&node) = symbols.functions.get(name) {
            return self.top_level_hit(node, name);
        }
        if let Some(&node) = symbols.variables.get(name) {
            return self.top_level_hit(node, name);
        }
        None
    }

    /// Resolve a dotted name (`a.b.C`, `a.b:C`, or a dotted chain
    /// ending in one member segment) against the package tables.
    pub(super) fn dotted_use_hit(&self, use_: &Use) -> Option<SymbolHit> {
        let normalized = use_.path.replace(':', ".");
        if let Some(hit) = self.qname_hit(&normalized) {
            return Some(hit);
        }
        let segments: Vec<&str> = normalized.split('.').collect();
        for split in (1..segments.len()).rev() {
            let Some((info, kind)) = self.item_at(&segments[..split].join("."), segments[split])
            else {
                continue;
            };
            if split + 1 == segments.len() {
                let span = self.refine_item_span(info, &kind);
                return Some(SymbolHit {
                    name: segments[split].to_string(),
                    kind,
                    span,
                    file: self.files.get(info.file)?.clone(),
                    declared_type: None,
                });
            }
            if split + 2 == segments.len() {
                return self.member_hit(info, segments[split + 1], use_);
            }
        }
        None
    }

    /// Package-table entry for a dotted `package.Name` pair.
    pub(super) fn item_at(&self, package: &str, name: &str) -> Option<(&ItemInfo, BindingKind)> {
        let symbols = self.packages.get(package)?;
        if let Some(info) = symbols.classes.get(name) {
            return Some((info, BindingKind::Class));
        }
        if let Some(info) = symbols.interfaces.get(name) {
            return Some((info, BindingKind::Interface));
        }
        symbols
            .namespaces
            .get(name)
            .map(|info| (info, BindingKind::Namespace))
    }

    /// Resolve a fully-qualified `package.Name` (import target or
    /// dotted use) to its declaration hit.
    pub(super) fn qname_hit(&self, qname: &str) -> Option<SymbolHit> {
        let qname = QName::try_parse_dotted(qname)?;
        if let Some((info, kind)) = self.item_at(qname.package().as_str(), qname.local().as_str()) {
            return self.item_hit(info, kind);
        }
        let symbols = self.packages.get(qname.package().as_str())?;
        let node = symbols
            .functions
            .get(qname.local().as_str())
            .or_else(|| symbols.variables.get(qname.local().as_str()))?;
        self.top_level_hit(*node, qname.local().as_str())
    }

    /// Declaration hit for a package-table class/interface/
    /// namespace entry, refining the stored whole-declaration span
    /// to the name token via the retained programs.
    pub(super) fn item_hit(&self, info: &ItemInfo, kind: BindingKind) -> Option<SymbolHit> {
        let span = self.refine_item_span(info, &kind);
        Some(SymbolHit {
            name: info
                .fqname
                .rsplit(['.', ':'])
                .next()
                .unwrap_or(&info.fqname)
                .to_string(),
            kind,
            span,
            file: self.files.get(info.file)?.clone(),
            declared_type: None,
        })
    }

    /// Name-token span for a package item, or its stored span when
    /// the retained program has no matching declaration. Matching
    /// is by declaring node id; the stored span only serves
    /// synthetic items recorded without one.
    pub(super) fn refine_item_span(&self, info: &ItemInfo, kind: &BindingKind) -> Span {
        let program = self.programs.get(info.file);
        match (program, kind) {
            (Some(program), BindingKind::Class) => find_stmt(program, |s| match &s.kind {
                StmtKind::Class(c) if item_matches(info, c.id, c.span) => {
                    Some(c.name_span.unwrap_or(c.span))
                }
                _ => None,
            })
            .unwrap_or(info.span),
            (Some(program), BindingKind::Interface) => find_stmt(program, |s| match &s.kind {
                StmtKind::Interface(i) if item_matches(info, i.id, i.span) => {
                    Some(i.name_span.unwrap_or(i.span))
                }
                _ => None,
            })
            .unwrap_or(info.span),
            (Some(program), BindingKind::Namespace) => find_stmt(program, |s| match &s.kind {
                StmtKind::NamespaceDef {
                    span, name_span, ..
                } if item_matches(info, s.id, *span) => Some(name_span.unwrap_or(*span)),
                _ => None,
            })
            .unwrap_or(info.span),
            _ => info.span,
        }
    }

    /// Attribute a top-level function/variable declaring node to
    /// its file and refine it to the binding's name token.
    pub(super) fn top_level_hit(&self, node: NodeId, name: &str) -> Option<SymbolHit> {
        // Id 0 is the synthetic sentinel shared per file; a stored
        // unnumbered node identifies nothing.
        if node == UNNUMBERED_NODE {
            return None;
        }
        for (index, program) in self.programs.iter().enumerate() {
            let file = self.files.get(index)?;
            for package in &program.packages {
                for item in &package.items {
                    let PackageItem::Stmt(stmt) = item else {
                        continue;
                    };
                    let hit = match &stmt.kind {
                        StmtKind::Function(f)
                            if f.id == node && f.name.as_deref() == Some(name) =>
                        {
                            Some(SymbolHit {
                                name: name.to_string(),
                                kind: BindingKind::Function,
                                span: f.name_span.unwrap_or(f.span),
                                file: file.clone(),
                                declared_type: None,
                            })
                        }
                        StmtKind::Var(v) if v.id == node => v
                            .bindings
                            .iter()
                            .find(|b| b.name == name)
                            .map(|b| SymbolHit {
                                name: name.to_string(),
                                kind: if v.is_const {
                                    BindingKind::Const
                                } else {
                                    BindingKind::Var
                                },
                                span: b.span,
                                file: file.clone(),
                                declared_type: b
                                    .ty
                                    .as_ref()
                                    .map(ash_asc_parser::ast::TypeRef::qualified),
                            }),
                        _ => None,
                    };
                    if hit.is_some() {
                        return hit;
                    }
                }
            }
        }
        None
    }

    /// Member-access/call use (`this.x`, `w.run()`, `C.run()`):
    /// own class-scope binding for `this.`, else a package-table
    /// member search over the receiver type's chain.
    pub(super) fn member_use_hit(&self, use_: &Use) -> Option<SymbolHit> {
        if let Some(Receiver::This { scope, .. }) = &use_.receiver {
            let mut current = Some(*scope);
            while let Some(id) = current {
                let scope_ref = &self.scopes[id.0];
                if scope_ref.kind == ScopeKind::Class && scope_ref.names.contains_key(&use_.path) {
                    return Some(self.binding_hit(&use_.path, id, use_.file));
                }
                current = scope_ref.parent;
            }
        }
        let class_name = self.static_receiver_name(use_)?;
        let (info, _) = self.item_for_type(&class_name, use_)?;
        self.member_hit(info, &use_.path, use_)
    }

    /// Package item for a receiver type name as printed by
    /// `static_receiver_name` (dotted or simple). Simple names
    /// prefer a same-file item, then the use's package, then
    /// alphabetical order (package iteration order is not
    /// deterministic).
    pub(super) fn item_for_type<'a>(
        &'a self,
        class_name: &str,
        use_: &Use,
    ) -> Option<(&'a ItemInfo, BindingKind)> {
        if class_name.contains('.') || class_name.contains(':') {
            let qname = QName::try_parse_dotted(class_name)?;
            return self.item_at(qname.package().as_str(), qname.local().as_str());
        }
        let own_package = self.scopes[use_.scope.0]
            .package
            .clone()
            .unwrap_or_default();
        let mut candidates: Vec<(String, &ItemInfo, BindingKind)> = Vec::new();
        for (package, symbols) in &self.packages {
            if let Some(info) = symbols.classes.get(class_name) {
                candidates.push((package.clone(), info, BindingKind::Class));
            }
            if let Some(info) = symbols.interfaces.get(class_name) {
                candidates.push((package.clone(), info, BindingKind::Interface));
            }
        }
        candidates.sort_by(|a, b| {
            (b.1.file == use_.file)
                .cmp(&(a.1.file == use_.file))
                .then_with(|| (b.0 == own_package).cmp(&(a.0 == own_package)))
                .then_with(|| a.1.fqname.cmp(&b.1.fqname))
        });
        candidates
            .into_iter()
            .next()
            .map(|(_, info, kind)| (info, kind))
    }

    /// Walk `start`'s base/interface chain for `member`, returning
    /// the refined declaration hit. `None` when the whole known
    /// chain lacks the member (unknown ancestors are not invented).
    pub(super) fn member_hit(
        &self,
        start: &ItemInfo,
        member: &str,
        use_: &Use,
    ) -> Option<SymbolHit> {
        let mut stack: Vec<&ItemInfo> = vec![start];
        let mut seen: HashSet<&str> = HashSet::new();
        let mut steps = 0usize;
        while let Some(info) = stack.pop() {
            steps += 1;
            if steps > 256 || !seen.insert(info.fqname.as_str()) {
                continue;
            }
            if info.members.contains_key(member) {
                let (span, kind) = self.refine_member_span(info, member)?;
                return Some(SymbolHit {
                    name: member.to_string(),
                    kind,
                    span,
                    file: self.files.get(info.file)?.clone(),
                    declared_type: None,
                });
            }
            let parents: Vec<ash_asc_parser::ast::TypeRef> = info
                .base
                .iter()
                .chain(info.bases.iter())
                .chain(info.interfaces.iter())
                .cloned()
                .collect();
            for parent in parents {
                // Historical printed key into the string-keyed lookup.
                if let Some((parent_info, _)) = self.item_for_type(&parent.qualified(), use_) {
                    stack.push(parent_info);
                }
            }
        }
        None
    }

    /// Name-token span and kind for one package-table member,
    /// refined through the retained program that declared it.
    pub(super) fn refine_member_span(
        &self,
        info: &ItemInfo,
        member: &str,
    ) -> Option<(Span, BindingKind)> {
        let program = self.programs.get(info.file)?;
        let class = find_stmt(program, |s| match &s.kind {
            StmtKind::Class(c) if item_matches(info, c.id, c.span) => Some(c),
            _ => None,
        });
        if let Some(c) = class {
            for m in &c.members {
                match &m.kind {
                    StmtKind::Var(v) => {
                        if let Some(b) = v.bindings.iter().find(|b| b.name == member) {
                            let kind = if v.is_const {
                                BindingKind::Const
                            } else {
                                BindingKind::Var
                            };
                            return Some((b.span, kind));
                        }
                    }
                    StmtKind::Function(f) if accessor_name(f).as_deref() == Some(member) => {
                        return Some((f.name_span.unwrap_or(f.span), BindingKind::Function));
                    }
                    _ => {}
                }
            }
            return None;
        }
        let iface = find_stmt(program, |s| match &s.kind {
            StmtKind::Interface(i) if item_matches(info, i.id, i.span) => Some(i),
            _ => None,
        })?;
        for m in &iface.members {
            if let InterfaceMember::Method {
                name: Some(n),
                name_span,
                ..
            } = m
                && n == member
            {
                let stored = info.members.get(member).copied().unwrap_or(iface.span);
                return Some((name_span.unwrap_or(stored), BindingKind::Function));
            }
        }
        None
    }
}

/// Whether a retained declaration is the one `info` was recorded
/// from: by node id, with the stored span only for synthetic items
/// recorded without one (never by matching the shared id 0).
fn item_matches(info: &ItemInfo, node: NodeId, span: Span) -> bool {
    if info.node == UNNUMBERED_NODE {
        span == info.span
    } else {
        node == info.node
    }
}
