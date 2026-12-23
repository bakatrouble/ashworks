//! Statement/function/class walks for the per-point ident walker
//! (state in `ident_walk`).

use ash_asc_parser::ast as A;
use std::collections::HashMap;

use crate::typed::ident_walk_seed::{collect_act_slot_tys, collect_first_var_tys};

use crate::typed::ident_uses::IdentSite;
use crate::typed::ident_walk::{
    ClassInfo, Frame, FrameKind, MemberInfo, Walker, class_info, declared_ty, normalize_head,
    scan_activation,
};

impl Walker {
    pub(crate) fn walk_function(&mut self, f: &A::FunctionDef, named_expr: bool) {
        let body = f.body.clone().unwrap_or_default();
        let (activation, uses_arguments) = scan_activation(&body);
        let has_rest = f.sig.params.iter().any(|p| p.rest);
        self.frames.push(Frame {
            map: HashMap::new(),
            kind: FrameKind::Function,
            activation,
            pkg: String::new(),
        });
        // Parameter seeds (overwrite order in both modes; the
        // activation slot pass below then overwrites with
        // first-declared slot types, mirroring the emitter's
        // param loop followed by `setup_act_slots`).
        for p in &f.sig.params {
            self.insert(
                p.name.as_str(),
                Some(p.id),
                declared_ty(p.ty.as_ref()),
                IdentSite::Param,
            );
        }
        if named_expr
            && let Some(name) = f.name
            && !self.frame_contains(name.as_str())
        {
            self.insert(name.as_str(), Some(f.id), None, IdentSite::Local);
        }
        if activation && uses_arguments && !has_rest {
            let span = f.sig.params.first().map_or(f.span, |p| p.span);
            self.insert(
                "arguments",
                None,
                Some(A::TypeRef::simple("Array", span)),
                IdentSite::Activation,
            );
        }
        // Frame-entry var seeds: first-declared typed bindings are
        // visible from entry (hoisted register mode / activation
        // slots), exactly like the emitter's seeding passes.
        if activation {
            for (name, node, ty, is_param) in collect_act_slot_tys(&f.sig.params, &body) {
                if let Some(ty) = declared_ty(ty.as_ref()) {
                    let site = if is_param {
                        IdentSite::Param
                    } else {
                        IdentSite::Activation
                    };
                    self.insert(&name, Some(node), Some(ty), site);
                }
            }
        } else {
            for (name, node, ty, _) in collect_first_var_tys(&body) {
                // First typed seed wins; an untyped entry (e.g. an
                // untyped parameter) still adopts it.
                if !self.frame_has_typed(&name)
                    && let Some(ty) = declared_ty(ty.as_ref())
                {
                    self.insert(&name, Some(node), Some(ty), IdentSite::Local);
                }
            }
        }
        for p in &f.sig.params {
            if let Some(default) = &p.default {
                self.walk_expr(default);
            }
        }
        for stmt in &body {
            self.walk_stmt(stmt);
        }
        self.frames.pop();
    }

    pub(crate) fn walk_class(&mut self, c: &A::ClassDef, pkg: &str) {
        self.classes.push(class_info(c, pkg));
        for m in &c.members {
            match &m.kind {
                A::StmtKind::Function(f) => self.walk_function(f, false),
                A::StmtKind::Class(inner) => self.walk_class(inner, ""),
                A::StmtKind::Interface(i) => self.walk_interface(i),
                _ => {
                    self.frames.push(Frame {
                        map: HashMap::new(),
                        kind: FrameKind::Init,
                        activation: false,
                        pkg: String::new(),
                    });
                    self.walk_stmt(m);
                    self.frames.pop();
                }
            }
        }
        self.classes.pop();
    }

    pub(crate) fn walk_interface(&mut self, i: &A::InterfaceDef) {
        let mut members: HashMap<String, MemberInfo> = HashMap::new();
        for m in &i.members {
            if let A::InterfaceMember::Method { name, .. } = m
                && let Some(name) = name
            {
                members.insert(
                    name.to_string(),
                    MemberInfo {
                        node: None,
                        value_ty: None,
                    },
                );
            }
        }
        self.classes.push(ClassInfo {
            members,
            bases: i.bases.iter().map(|t| normalize_head(&t.head())).collect(),
            pkg: String::new(),
        });
        self.frames.push(Frame {
            map: HashMap::new(),
            kind: FrameKind::Init,
            activation: false,
            pkg: String::new(),
        });
        for m in &i.members {
            if let A::InterfaceMember::Method { sig, .. } = m {
                for p in &sig.params {
                    if let Some(d) = &p.default {
                        self.walk_expr(d);
                    }
                }
            }
            if let A::InterfaceMember::Init(stmts) = m {
                for s in stmts {
                    self.walk_stmt(s);
                }
            }
        }
        self.frames.pop();
        self.classes.pop();
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "one match arm per statement shape mirroring the source-order traversal"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "exhaustive single-function walk keeps declaration order obvious"
    )]
    pub(crate) fn walk_stmt(&mut self, s: &A::Stmt) {
        match &s.kind {
            A::StmtKind::Block(ss) => {
                for x in ss {
                    self.walk_stmt(x);
                }
            }
            A::StmtKind::Empty
            | A::StmtKind::Include(_)
            | A::StmtKind::Import(_)
            | A::StmtKind::UsePragma(_)
            | A::StmtKind::BinaryDef(_)
            | A::StmtKind::UseNamespace { .. }
            | A::StmtKind::Break { .. }
            | A::StmtKind::Continue { .. }
            | A::StmtKind::RawText(_)
            | A::StmtKind::Placeholder(_)
            | A::StmtKind::Comment(_)
            | A::StmtKind::Error(_) => {}
            A::StmtKind::Expr(e) | A::StmtKind::Throw(e) | A::StmtKind::DefaultXmlNamespace(e) => {
                self.walk_expr(e);
            }
            A::StmtKind::Return { expr, .. } => {
                if let Some(e) = expr {
                    self.walk_expr(e);
                }
            }
            A::StmtKind::Var(v) => self.walk_var_def(v),
            A::StmtKind::Function(f) => {
                if let Some(name) = f.name
                    && !self.in_script_frame()
                {
                    let site = self.var_site();
                    self.insert(name.as_str(), Some(f.id), None, site);
                }
                self.walk_function(f, false);
            }
            A::StmtKind::Class(c) => {
                // Top-level classes take the script frame's package;
                // nested classes emit under the empty package.
                let pkg = if self.classes.is_empty() {
                    self.frames
                        .last()
                        .map_or_else(String::new, |f| f.pkg.clone())
                } else {
                    String::new()
                };
                self.walk_class(c, &pkg);
            }
            A::StmtKind::Interface(i) => self.walk_interface(i),
            A::StmtKind::NamespaceDef { name, value, .. } => {
                if let Some(e) = value {
                    self.walk_expr(e);
                }
                if !self.in_script_frame() {
                    let site = self.var_site();
                    self.insert(name.as_str(), Some(s.id), None, site);
                }
            }
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(cond);
                self.walk_stmt(then_branch);
                if let Some(e) = else_branch {
                    self.walk_stmt(e);
                }
            }
            A::StmtKind::While { cond, body } => {
                self.walk_expr(cond);
                self.walk_stmt(body);
            }
            A::StmtKind::DoWhile { body, cond } => {
                self.walk_stmt(body);
                self.walk_expr(cond);
            }
            A::StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                match init {
                    Some(A::ForInit::Var(v)) => self.walk_var_def(v),
                    Some(A::ForInit::Expr(e)) => self.walk_expr(e),
                    None => {}
                }
                if let Some(c) = cond {
                    self.walk_expr(c);
                }
                if let Some(st) = step {
                    self.walk_expr(st);
                }
                self.walk_stmt(body);
            }
            A::StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    A::ForInBinding::Var(v) => self.walk_var_def(v),
                    A::ForInBinding::Expr(e) => self.walk_expr(e),
                }
                self.walk_expr(target);
                self.walk_stmt(body);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                self.walk_expr(scrutinee);
                for case in cases {
                    if let Some(v) = &case.value {
                        self.walk_expr(v);
                    }
                    for x in &case.body {
                        self.walk_stmt(x);
                    }
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.walk_stmt(body);
                for catch in catches {
                    // Catch parameters are seeded like parameters
                    // (`CatchClauseNode` ->
                    // `ParameterNode` typeref in the reference): the
                    // handler body resolves the parameter at the
                    // Catch site, shadowing any same-name binding,
                    // which is restored after the handler.
                    let param = &catch.param;
                    let saved = self.remove_binding(param.name.as_str());
                    self.insert(
                        param.name.as_str(),
                        Some(param.id),
                        declared_ty(param.ty.as_ref()),
                        IdentSite::Catch,
                    );
                    self.walk_stmt(&catch.body);
                    self.remove_binding(param.name.as_str());
                    if let Some(prev) = saved {
                        self.insert(param.name.as_str(), prev.node, prev.declared, prev.site);
                    }
                }
                if let Some(f) = finally {
                    self.walk_stmt(f);
                }
            }
            A::StmtKind::SuperCall { args, .. } => {
                for a in args {
                    self.walk_expr(a);
                }
            }
            A::StmtKind::With { target, body } => {
                self.walk_expr(target);
                self.walk_stmt(body);
            }
            A::StmtKind::Labeled { body, .. } => self.walk_stmt(body),
        }
    }
}
