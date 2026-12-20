//! Per-point ident walker state, class index and activation scan
//! (FLEX-341 S1; fact shape in `ident_uses`, statement/expression
//! walks in `ident_walk_stmt`/`ident_walk_expr`).

use asc_parser::ast as A;
use asc_parser::visit::Visit;
use std::collections::{HashMap, HashSet};

use crate::typed::ident_uses::{IdentSite, IdentUse};

pub(crate) struct BindingInfo {
    pub(crate) node: Option<A::NodeId>,
    pub(crate) declared: Option<A::TypeRef>,
    pub(crate) site: IdentSite,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameKind {
    Script,
    Function,
    Init,
}

pub(crate) struct Frame {
    pub(crate) map: HashMap<String, BindingInfo>,
    pub(crate) kind: FrameKind,
    pub(crate) activation: bool,
    /// Script-frame package uri (top-level class context).
    pub(crate) pkg: String,
}

#[derive(Clone)]
pub(crate) struct MemberInfo {
    pub(crate) node: Option<A::NodeId>,
    pub(crate) value_ty: Option<A::TypeRef>,
}

#[derive(Clone)]
pub(crate) struct ClassInfo {
    pub(crate) members: HashMap<String, MemberInfo>,
    pub(crate) bases: Vec<String>,
    pub(crate) pkg: String,
}

pub(crate) fn declared_ty(ty: Option<&A::TypeRef>) -> Option<A::TypeRef> {
    ty.cloned().filter(|t| !t.is_star())
}

pub(crate) fn class_info(c: &A::ClassDef, pkg: &str) -> ClassInfo {
    let mut members: HashMap<String, MemberInfo> = HashMap::new();
    for m in &c.members {
        match &m.kind {
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    members.insert(
                        b.name.to_string(),
                        MemberInfo {
                            node: Some(b.id),
                            value_ty: b.ty.clone(),
                        },
                    );
                }
            }
            A::StmtKind::Function(f) => {
                if let Some(name) = f.name
                    && !members.contains_key(name.as_str())
                {
                    members.insert(
                        name.to_string(),
                        MemberInfo {
                            node: Some(f.id),
                            value_ty: if f.is_getter {
                                f.sig.return_type.clone()
                            } else {
                                None
                            },
                        },
                    );
                }
            }
            A::StmtKind::Class(k) => {
                members.entry(k.name.to_string()).or_insert(MemberInfo {
                    node: Some(k.id),
                    value_ty: None,
                });
            }
            A::StmtKind::Interface(k) => {
                members.entry(k.name.to_string()).or_insert(MemberInfo {
                    node: Some(k.id),
                    value_ty: None,
                });
            }
            _ => {}
        }
    }
    ClassInfo {
        members,
        bases: c
            .base
            .as_ref()
            .map_or_else(Vec::new, |t| vec![normalize_head(&t.head())]),
        pkg: pkg.to_string(),
    }
}

pub(crate) fn normalize_head(head: &str) -> String {
    head.replace(':', ".")
}

/// Top-level class index over all programs (the emitter's
/// same-file index shape): dotted name → class info, first
/// definition wins. Nested classes join only as the walker's
/// current-class context, never as chain links.
pub(crate) fn top_level_index(programs: &[A::Program]) -> HashMap<String, ClassInfo> {
    let mut out: HashMap<String, ClassInfo> = HashMap::new();
    let add = |stmt: &A::Stmt, pkg: &str, out: &mut HashMap<String, ClassInfo>| {
        if let A::StmtKind::Class(c) = &stmt.kind {
            let dotted = if pkg.is_empty() {
                c.name.to_string()
            } else {
                format!("{pkg}.{}", c.name)
            };
            out.entry(dotted).or_insert_with(|| class_info(c, pkg));
        }
    };
    for prog in programs {
        for stmt in &prog.statements {
            add(stmt, "", &mut out);
        }
        for package in &prog.packages {
            let uri = package.name.unwrap_or_default();
            for item in &package.items {
                if let A::PackageItem::Stmt(stmt) = item {
                    add(stmt, &uri, &mut out);
                }
            }
        }
    }
    out
}

/// Activation/arguments scan mirroring the emitter's
/// `scan_body_flags` triggers that matter here: nested functions
/// and `with`/`try` force activation; a top-level `arguments`
/// use takes the pseudo-slot.
#[derive(Default)]
struct ActScan {
    nested: bool,
    with_try: bool,
    arguments: bool,
    depth: usize,
}

impl ActScan {
    fn scan_function(&mut self, f: &A::FunctionDef) {
        self.nested = true;
        for p in &f.sig.params {
            if let Some(d) = &p.default {
                self.visit_expr(d);
            }
        }
    }
}

impl<'ast> Visit<'ast> for ActScan {
    fn visit_stmt(&mut self, s: &'ast A::Stmt) {
        match &s.kind {
            A::StmtKind::Function(f) => self.scan_function(f),
            A::StmtKind::With { .. } | A::StmtKind::Try { .. } => {
                self.with_try = true;
                asc_parser::visit::walk_stmt(self, s);
            }
            A::StmtKind::Class(_) | A::StmtKind::Interface(_) => {}
            _ => asc_parser::visit::walk_stmt(self, s),
        }
    }

    fn visit_expr(&mut self, e: &'ast A::Expr) {
        match &e.kind {
            A::ExprKind::Function(f) => self.scan_function(f),
            A::ExprKind::Ident(name) => {
                if self.depth == 0 && name == "arguments" {
                    self.arguments = true;
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                if matches!(selector.kind, A::SelectorKind::Filter(_)) {
                    self.depth += 1;
                    asc_parser::visit::walk_expr(self, e);
                    self.depth -= 1;
                } else {
                    asc_parser::visit::walk_expr(self, e);
                }
            }
            _ => asc_parser::visit::walk_expr(self, e),
        }
    }
}

pub(crate) fn scan_activation(body: &[A::Stmt]) -> (bool, bool) {
    let mut scan = ActScan::default();
    for s in body {
        scan.visit_stmt(s);
    }
    (scan.nested || scan.with_try, scan.arguments)
}

pub(crate) struct Walker {
    pub(crate) file_label: String,
    pub(crate) index: HashMap<String, ClassInfo>,
    pub(crate) out: Vec<IdentUse>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) classes: Vec<ClassInfo>,
}

impl Walker {
    fn frame_mut(&mut self) -> &mut Frame {
        match self.frames.last_mut() {
            Some(frame) => frame,
            None => unreachable!("frame stack non-empty"),
        }
    }

    /// Remove and return the innermost frame's binding for `name`
    /// (catch-parameter save/restore around handler bodies).
    pub(crate) fn remove_binding(&mut self, name: &str) -> Option<BindingInfo> {
        self.frame_mut().map.remove(name)
    }

    pub(crate) fn var_site(&self) -> IdentSite {
        if self.frames.last().is_some_and(|f| f.activation) {
            IdentSite::Activation
        } else {
            IdentSite::Local
        }
    }

    pub(crate) fn insert(
        &mut self,
        name: &str,
        node: Option<A::NodeId>,
        declared: Option<A::TypeRef>,
        site: IdentSite,
    ) {
        self.frame_mut().map.insert(
            name.to_string(),
            BindingInfo {
                node,
                declared,
                site,
            },
        );
    }

    /// Whether the innermost frame is a script frame (script-level
    /// function/namespace names are not recorded; script `var`s are
    /// seeded into the script frame like any frame's vars, FLEX-343).
    pub(crate) fn in_script_frame(&self) -> bool {
        self.frames
            .last()
            .is_some_and(|f| f.kind == FrameKind::Script)
    }

    pub(crate) fn frame_contains(&self, name: &str) -> bool {
        self.frames.last().is_some_and(|f| f.map.contains_key(name))
    }

    /// Whether the innermost frame carries a typed entry for
    /// `name` (FLEX-344: untyped param entries still adopt seeds).
    pub(crate) fn frame_has_typed(&self, name: &str) -> bool {
        self.frames
            .last()
            .is_some_and(|f| f.map.get(name).is_some_and(|b| b.declared.is_some()))
    }

    /// Declaration-point insert mirroring `gen_var_decl`: only a
    /// non-`*` annotation overwrites the entry; untyped/`*`
    /// redeclarations never clear it. Script frames insert too
    /// (FLEX-343: `emit_script_var` seeds `$init` receivers).
    pub(crate) fn insert_var(&mut self, b: &A::VarBinding) {
        if let Some(ty) = declared_ty(b.ty.as_ref()) {
            let site = self.var_site();
            self.insert(b.name.as_str(), Some(b.id), Some(ty), site);
        }
    }

    /// Script-frame entry seeds (FLEX-343): first non-`*` typeref
    /// per name over direct `var` items, mirroring `emit_script`.
    /// Nested-function uses keep the member/none fallback.
    pub(crate) fn seed_script_vars(&mut self, stmts: &[&A::Stmt]) {
        for s in stmts {
            if let A::StmtKind::Var(v) = &s.kind {
                for b in &v.bindings {
                    if !self.frame_contains(b.name.as_str())
                        && let Some(ty) = declared_ty(b.ty.as_ref())
                    {
                        let site = self.var_site();
                        self.insert(b.name.as_str(), Some(b.id), Some(ty), site);
                    }
                }
            }
        }
    }

    fn resolve_head(&self, from_pkg: &str, head: &str) -> Option<ClassInfo> {
        let dotted = if head.contains('.') || from_pkg.is_empty() {
            head.to_string()
        } else {
            format!("{from_pkg}.{head}")
        };
        if let Some(info) = self.index.get(&dotted) {
            return Some(info.clone());
        }
        let mut keys: Vec<&String> = self
            .index
            .keys()
            .filter(|k| k.ends_with(&format!(".{head}")) || k.as_str() == head)
            .collect();
        keys.sort();
        keys.first().and_then(|k| self.index.get(*k)).cloned()
    }

    pub(crate) fn lookup_member(&self, name: &str) -> Option<MemberInfo> {
        fn search(
            walker: &Walker,
            current: &ClassInfo,
            name: &str,
            seen: &mut HashSet<String>,
            depth: usize,
        ) -> Option<MemberInfo> {
            if depth > 64 {
                return None;
            }
            if let Some(m) = current.members.get(name) {
                return Some(m.clone());
            }
            for head in &current.bases {
                if !seen.insert(head.clone()) {
                    continue;
                }
                if let Some(base) = walker.resolve_head(&current.pkg, head)
                    && let Some(m) = search(walker, &base, name, seen, depth + 1)
                {
                    return Some(m);
                }
            }
            None
        }
        let start = self.classes.last()?;
        search(self, start, name, &mut HashSet::new(), 0)
    }

    pub(crate) fn record(&mut self, e: &A::Expr, name: &str) {
        let (binding, declared, site) = self.resolve(name);
        self.out.push(IdentUse {
            file: self.file_label.clone(),
            id: e.id,
            name: name.to_string(),
            binding,
            declared,
            site,
            span: e.span,
        });
    }

    pub(crate) fn resolve(&self, name: &str) -> (Option<A::NodeId>, Option<A::TypeRef>, IdentSite) {
        if let Some(b) = self.frames.last().and_then(|f| f.map.get(name)) {
            return (b.node, b.declared.clone(), b.site);
        }
        let depth = self.frames.len();
        for frame in self.frames[..depth.saturating_sub(1)].iter().rev() {
            if frame.kind != FrameKind::Function {
                continue;
            }
            if let Some(b) = frame.map.get(name) {
                return (b.node, b.declared.clone(), IdentSite::Captured);
            }
        }
        if let Some(member) = self.lookup_member(name) {
            return (
                member.node,
                declared_ty(member.value_ty.as_ref()),
                IdentSite::Member,
            );
        }
        (None, None, IdentSite::None)
    }

    pub(crate) fn walk_var_def(&mut self, v: &A::VarDef) {
        for b in &v.bindings {
            self.insert_var(b);
            if let Some(init) = &b.init {
                self.walk_expr(init);
            }
        }
    }
}
