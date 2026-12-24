//! Class emission: member splitting, cinit/iinit builds and the class-record phase.

use super::decls::class_member_decls;
use super::namespaces::qual_colon;
use super::{
    CLASS_FINAL, CLASS_PROTECTED, CLASS_SEALED, ClassRec, CurClass, ImportScope, MemberDecl, Result,
};
use ash_abc_core::constant_pool::C_PRIVATE_NS;
use ash_asc_parser::ast as A;

/// A class body split by role: constructor, static/instance vars and
/// namespaces, cinit statements, and ordered member declarations.
pub(super) struct SplitMembers {
    pub(super) ctor: Option<A::FunctionDef>,
    pub(super) static_vars: Vec<(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)>,
    pub(super) inst_vars: Vec<(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)>,
    pub(super) static_nss: Vec<(A::Attrs, String, Option<A::Expr>)>,
    pub(super) inst_nss: Vec<(A::Attrs, String, Option<A::Expr>)>,
    pub(super) cinit_stmts: Vec<A::Stmt>,
    pub(super) members: Vec<ClassMember>,
    /// Trait-bearing declarations in source order (indices into the
    /// role vectors above): the reference emits class traits in
    /// declaration order, interleaving slots and methods.
    pub(super) order: Vec<OrderedTrait>,
    /// Number of `members` entries declared before the constructor:
    /// the reference builds the iinit body at the ctor's declaration
    /// position, after those members but before the ones after it.
    pub(super) ctor_after: usize,
}

/// One trait-bearing declaration in source order.
#[derive(Clone, Copy)]
pub(super) enum OrderedTrait {
    StaticVar(usize),
    StaticNs(usize),
    InstVar(usize),
    InstNs(usize),
    Member(usize),
}

/// One member declaration in source order.
pub(super) enum ClassMember {
    Method(A::FunctionDef, bool),
    Class(A::ClassDef, bool),
    Interface(A::InterfaceDef, bool),
}

/// A built member with its method/class table index, in table order.
pub(super) enum BuiltMember {
    Method(A::FunctionDef, bool, u32, usize),
    Class(A::ClassDef, bool, u32, usize),
    Interface(A::InterfaceDef, bool, u32, usize),
}

/// Open class-emission context: pool namespace, scope depth, and the saved
/// enclosing member context for nested classes.
pub(super) struct ClassCtx {
    pub(super) private_ns: u32,
    pub(super) chain_len: u32,
    pub(super) saved_members: Vec<MemberDecl>,
    pub(super) saved_class: Option<CurClass>,
    pub(super) saved_static: bool,
    pub(super) saved_imports: ImportScope,
}

impl super::Emitter<'_> {
    /// Emit a class: reserve/ build `cinit`, static members, `iinit`
    /// (explicit: here; implicit: last), instance members — then the
    /// class-record phase (protected ns, traits, names, super). Returns
    /// `(class_idx, script_name_mn)`; the script-trait multiname is created
    /// in class-record position so the caller can reuse it.
    ///
    /// Pool order mirrors the reference backend: the private-namespace URI
    /// string comes first, then static var names, then first-use entries
    /// from each body/record in table order, then class-record leftovers
    /// (itrait types, ctraits, itrait names/defaults, names, super).
    pub(super) fn emit_class(&mut self, c: &A::ClassDef, pkg_uri: &str) -> Result<(u32, u32)> {
        // Method table order: cinit, statics, explicit-ctor iinit, instance
        // members, implicit iinit last. Each body is built and recorded in
        // turn (pool: body multinames precede the record's strings).
        let mut split = Self::split_class_members(c);
        // Constant-initializer class references drop out of `$cinit`:
        // a bare class-body statement naming a class (`CrossDomainRSLItem;`
        // in the reference loader template, PreLink.java:1946-1947) is a
        // constant initializer whose value the script trait provides —
        // the reference backend removes it
        // (`CodeGenerator.removeConstantInitializers`,
        // `CodeGenerator.java:5080-5105`) and emits no code. Member
        // accesses (`Bar.counter;`) and bare static-var references are
        // not class slots and stay.
        let class_refs = self.class_ref_names(c);
        split.cinit_stmts.retain(|stmt| {
            !matches!(&stmt.kind, A::StmtKind::Expr(expr)
                if matches!(&expr.kind, A::ExprKind::Ident(name) if class_refs.contains(name.as_str())))
        });
        let ctx = self.open_class(pkg_uri, c, &split);
        let cinit = self.build_cinit(pkg_uri, &c.name, &ctx, &split)?;
        self.record_method(cinit, Some(""), None, &[], 0, false);
        // Accumulated `default xml namespace` state at the ctor
        // definition (members before it in source order).
        let dxns_seq = super::scan::last_dxns_before_ctor(&c.members, &c.name);
        let (built, iinit) =
            self.build_members(pkg_uri, &c.name, &ctx, &split, dxns_seq.as_ref())?;
        let iinit = self.ensure_implicit_iinit(
            &ctx,
            pkg_uri,
            &c.name,
            &split.inst_vars,
            &split.inst_nss,
            iinit,
        )?;
        let rec = self.assemble_class(pkg_uri, c, &ctx, &split, &built, cinit, iinit);
        self.close_class(ctx);
        Ok(rec)
    }

    /// Split a class body by role (constructor, statics, instance state,
    /// cinit statements, ordered member declarations).
    fn split_class_members(c: &A::ClassDef) -> SplitMembers {
        // Split members: the constructor feeds iinit; statics feed cinit.
        let mut ctor: Option<A::FunctionDef> = None;
        let mut ctor_after = 0usize;
        let mut order: Vec<OrderedTrait> = Vec::new();
        let mut static_vars: Vec<(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)> = Vec::new();
        let mut inst_vars: Vec<(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)> = Vec::new(); // (attrs, is_const, binding, metadata)
        let mut static_nss: Vec<(A::Attrs, String, Option<A::Expr>)> = Vec::new();
        let mut inst_nss: Vec<(A::Attrs, String, Option<A::Expr>)> = Vec::new();
        let mut cinit_stmts: Vec<A::Stmt> = Vec::new();
        let mut members: Vec<ClassMember> = Vec::new();
        for m in &c.members {
            match &m.kind {
                A::StmtKind::Var(v) => {
                    let is_static = v.attrs.has_modifier(A::Modifiers::STATIC);
                    for b in &v.bindings {
                        if is_static {
                            order.push(OrderedTrait::StaticVar(static_vars.len()));
                            static_vars.push((
                                v.attrs.clone(),
                                v.is_const,
                                b.clone(),
                                v.metadata.clone(),
                            ));
                        } else {
                            order.push(OrderedTrait::InstVar(inst_vars.len()));
                            inst_vars.push((
                                v.attrs.clone(),
                                v.is_const,
                                b.clone(),
                                v.metadata.clone(),
                            ));
                        }
                    }
                }
                A::StmtKind::Function(f) => {
                    let is_static = f.attrs.has_modifier(A::Modifiers::STATIC);
                    if !is_static
                        && !f.is_getter
                        && !f.is_setter
                        && f.name.as_deref() == Some(c.name.as_str())
                    {
                        ctor = Some(f.clone());
                        ctor_after = members.len();
                    } else {
                        order.push(OrderedTrait::Member(members.len()));
                        members.push(ClassMember::Method(f.clone(), is_static));
                    }
                }
                A::StmtKind::Class(k) => {
                    order.push(OrderedTrait::Member(members.len()));
                    members.push(ClassMember::Class(
                        k.clone(),
                        k.attrs.has_modifier(A::Modifiers::STATIC),
                    ));
                }
                A::StmtKind::Interface(k) => {
                    order.push(OrderedTrait::Member(members.len()));
                    members.push(ClassMember::Interface(
                        k.clone(),
                        k.attrs.has_modifier(A::Modifiers::STATIC),
                    ));
                }
                A::StmtKind::NamespaceDef {
                    attrs: nd_attrs,
                    name: nd_name,
                    value: nd_value,
                    ..
                } => {
                    if nd_attrs.has_modifier(A::Modifiers::STATIC) {
                        order.push(OrderedTrait::StaticNs(static_nss.len()));
                        static_nss.push((nd_attrs.clone(), nd_name.to_string(), nd_value.clone()));
                    } else {
                        order.push(OrderedTrait::InstNs(inst_nss.len()));
                        inst_nss.push((nd_attrs.clone(), nd_name.to_string(), nd_value.clone()));
                    }
                }
                _other => cinit_stmts.push(m.clone()),
            }
        }
        SplitMembers {
            ctor,
            static_vars,
            inst_vars,
            static_nss,
            inst_nss,
            cinit_stmts,
            members,
            order,
            ctor_after,
        }
    }

    /// Open class context: private namespace, static-name pre-interning,
    /// scope depth, debug region and member context.
    fn open_class(&mut self, pkg_uri: &str, c: &A::ClassDef, split: &SplitMembers) -> ClassCtx {
        // Setup: the private namespace (always present in the reference,
        // named after the colon-qualified class, sharing the protected
        // namespace's string) comes first in the pool.
        let private_ns = {
            let s = self.pool.string(&qual_colon(pkg_uri, &c.name));
            self.pool.namespace(C_PRIVATE_NS, s)
        };
        // Static var/const names are interned before any body runs (the
        // reference pools them ahead of the package URI).
        for (_, _, b, _) in &split.static_vars {
            self.pool.string(&b.name);
        }
        for (_, n, _) in &split.static_nss {
            self.pool.string(n);
        }
        // Scope depth: entry scopes for cinit bodies and member methods
        // grow with the base chain (direct base included, self excluded).
        let full_chain = self.class_chain(pkg_uri, &c.name);
        let chain_len = full_chain.len().saturating_sub(1) as u32;
        let base_chain: Vec<String> = if full_chain.is_empty() {
            Vec::new()
        } else {
            full_chain[..full_chain.len() - 1].to_vec()
        };
        // Debug region for member methods: the class's own debug name
        // (`{pkg}:{Class}`, `Context.debugName` with the package as the
        // namespace part), so members record as `{pkg}:{Class}/{member}`.
        self.regions.push(qual_colon(pkg_uri, &c.name));
        // Member context for this/bare resolution (save/restore for nested
        // classes).
        let saved_members = std::mem::take(&mut self.cur_members);
        let saved_class = self.cur_class.clone();
        let saved_static = self.cur_static;
        // In-class `import` statements (the generated MXML script block
        // lands inside the class body, `ClassDef.vm` script section)
        // join the class scope innermost-first, like the reference
        // import frame (`FlowAnalyzer.processImports`,
        // `FlowAnalyzer.java:2547-2582`).
        let saved_imports = self.imports.clone();
        self.merge_class_member_imports(c);
        self.cur_members = class_member_decls(&c.members);
        self.cur_class = Some(CurClass {
            short: c.name.to_string(),
            pkg_uri: pkg_uri.to_string(),
            private_ns,
            chain: base_chain,
            user_ns_names: super::e4x_scope::collect_use_namespaces(&split.cinit_stmts),
            is_mixin: c.metadata.iter().any(|m| m.id == "Mixin"),
        });
        ClassCtx {
            private_ns,
            chain_len,
            saved_members,
            saved_class,
            saved_static,
            saved_imports,
        }
    }

    /// Close class context: pop the debug region and restore the enclosing
    /// member context before the class-record phase.
    fn close_class(&mut self, ctx: ClassCtx) {
        self.regions.pop();
        // Bodies are done: restore the enclosing member context before the
        // class-record phase (records intern, never resolve names).
        self.cur_members = ctx.saved_members;
        self.cur_class = ctx.saved_class;
        self.cur_static = ctx.saved_static;
        self.imports = ctx.saved_imports;
    }

    /// Assemble the class record: protected ns, itrait types, ctraits,
    /// itraits, names and super (reference pool order).
    #[expect(
        clippy::too_many_arguments,
        reason = "class-record phase threads the open context, split tables and built methods in reference pool order"
    )]
    pub(super) fn assemble_class(
        &mut self,
        pkg_uri: &str,
        c: &A::ClassDef,
        ctx: &ClassCtx,
        split: &SplitMembers,
        built: &[BuiltMember],
        cinit: u32,
        iinit: u32,
    ) -> (u32, u32) {
        // Class-record phase: itrait types, ctraits, itraits, class-name
        // mn, super mn, protected ns (reference `FinishClass` pool order:
        // `FinishTraits`, then `addClassName(name)`, `addClassName(base)`,
        // then the protected namespace). Instance slot ids are 0 (the VM
        // assigns real slots at link time); static ids are a 1-based
        // sequence.
        let class_ns = self.class_ns_of(&c.attrs, pkg_uri, &c.name, ctx.private_ns);
        // itrait types first.
        for (_, _, b, _) in &split.inst_vars {
            if let Some(ty) = &b.ty
                && !ty.is_star()
            {
                self.type_to_mn(ty);
            }
        }
        if split.inst_nss.iter().any(|(attrs, n, v)| {
            super::decls::ns_def_default(attrs, pkg_uri, &c.name, n, v.as_ref()).is_none()
        }) {
            self.qname_public("Namespace");
        }
        // Implemented/extended interfaces (reference pools them as runtime
        // `Multiname`s over the package set, resolving an already-qualified
        // base as written instead of re-prefixing the current package).
        // No set is created when there are no interfaces (the reference
        // leaves the nsset pool empty).
        let mut interfaces = Vec::new();
        if !c.interfaces.is_empty() {
            for it in &c.interfaces {
                interfaces.push(self.interface_mn(it, pkg_uri));
            }
        }
        let ctraits = self.build_ctraits(pkg_uri, c, ctx.private_ns, split, built);
        let itraits = self.build_itraits(pkg_uri, c, ctx.private_ns, split, built);
        // Implemented/extended interfaces (reference pools them as runtime
        // `Multiname`s over the package set, resolving an already-qualified
        // base as written instead of re-prefixing the current package).
        // No set is created when there are no interfaces (the reference
        // leaves the nsset pool empty).
        let mut interfaces = Vec::new();
        if !c.interfaces.is_empty() {
            for it in &c.interfaces {
                interfaces.push(self.interface_mn(it, pkg_uri));
            }
        }
        let name_idx = self.pool.qname(class_ns, &c.name);
        let super_idx = match &c.base {
            Some(t) => self.super_to_mn(t, pkg_uri),
            None => self.qname_public("Object"),
        };
        // Protected namespace last (reference `addNamespace` runs after
        // the class/super `addClassName` calls).
        let prot_ns = self.prot_ns_of(pkg_uri, &c.name);
        // Script-trait multiname in class-record position (dedups with the
        // class-name mn for public classes).
        let script_mn = {
            let pns = self.pool.package_ns(pkg_uri);
            self.pool.qname(pns, &c.name)
        };

        // Flags. CLASS_PROTECTED + the per-class protected namespace are
        // always present.
        let sealed = !c.attrs.has_modifier(A::Modifiers::DYNAMIC);
        let mut flags = CLASS_PROTECTED;
        if sealed {
            flags |= CLASS_SEALED;
        }
        if c.attrs.has_modifier(A::Modifiers::FINAL) {
            flags |= CLASS_FINAL;
        }
        let class_idx = self.classes.len() as u32;
        self.classes.push(ClassRec {
            name_idx,
            super_idx,
            flags,
            protected_ns: prot_ns,
            interfaces,
            iinit,
            itraits,
            cinit,
            ctraits,
        });

        (class_idx, script_mn)
    }
}
