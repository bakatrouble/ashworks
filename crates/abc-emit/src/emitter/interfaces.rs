//! Interface emission: bodiless declarations, native iinits and interface records.

use super::decls::method_trait_flags;
use super::functions::{nested_key, qualify_debug};
use super::namespaces::qual_colon;
use super::{
    BodyRec, CLASS_INTERFACE, CLASS_SEALED, ClassRec, NS_KIND_NAMESPACE, Result, TRAIT_GETTER,
    TRAIT_METHOD, TRAIT_SETTER, TraitRec,
};
use ash_abc_core::op::OP_RETURNVOID;
use ash_asc_parser::ast as A;

/// Collected interface member: attrs, name, signature, get/set flags,
/// metadata, name span.
type MemberParts = (
    A::Attrs,
    Option<String>,
    A::FunctionSig,
    bool,
    bool,
    Vec<A::MetaData>,
    Option<ash_asc_parser::lexer::Span>,
);

/// Built interface member: attrs, name, method index, trait kind,
/// metadata, name span.
type BuiltMember = (
    A::Attrs,
    String,
    u32,
    u8,
    Vec<A::MetaData>,
    Option<ash_asc_parser::lexer::Span>,
);

impl super::Emitter<'_> {
    /// Emit an interface: `cinit` (single `returnvoid`, no prologue),
    /// member declarations, native `iinit`, then the class record
    /// (member-ns, itraits, names, super quirk). Returns
    /// `(class_idx, script_name_mn)`.
    ///
    /// Reference quirks mirrored here: member traits live in a plain
    /// `Namespace(iface)` (kind `0x08`); `super` is `0` when the interface
    /// declares no bases; the script trait takes slot `0`.
    pub(super) fn emit_interface(
        &mut self,
        iface: &A::InterfaceDef,
        pkg_uri: &str,
    ) -> Result<(u32, u32)> {
        // Region segment is the interface's debug name (`{pkg}:{Iface}`),
        // like the class region (see `classes.rs`).
        let dotted = qual_colon(pkg_uri, &iface.name);
        self.regions.push(dotted.clone());

        // cinit: a bare `returnvoid` (no prologue, empty frame).
        let cinit = self.reserve_method();
        {
            let mut fr = self.new_frame(0, true);
            fr.op0(OP_RETURNVOID, 0);
            let code = fr.asm.finish()?;
            self.store_method_record(
                cinit,
                BodyRec {
                    method_idx: cinit,
                    code,
                    exceptions: Vec::new(),
                    max_stack: fr.max_depth,
                    num_locals: fr.next_local,
                    init_scope: 3 + iface.bases.len() as u32,
                    max_scope: 3 + iface.bases.len() as u32,
                    traits: Vec::new(),
                },
            );
        }
        self.record_method(cinit, Some(""), None, &[], 0, false);

        // Members (declarations only) in source order.
        let members = Self::collect_interface_members(iface);
        let built = self.build_interface_members(iface, pkg_uri, &members, &dotted);
        // Native iinit after the members (bodiless, flags clear like the
        // member declarations).
        let iinit = self.reserve_method();
        {
            let region = self.region_path();
            let dbg = qualify_debug(&region, None, &iface.name, false, false);
            self.record_method(iinit, Some(&dbg), None, &[], 0, false);
        }

        self.regions.pop();

        // Class record: bases, member namespace, itraits, names. Interface
        // `super` is always 0 (even with bases; the bases list carries
        // the inheritance).
        let pns = self.pool.package_ns(pkg_uri);
        let mut bases = Vec::new();
        if !iface.bases.is_empty() {
            for b in &iface.bases {
                bases.push(self.interface_mn(b, pkg_uri));
            }
        }
        let member_ns = {
            // The member namespace URI names the interface itself:
            // `<Iface>` in the default package, `<pkg>:<Iface>`
            // otherwise (matching receiver-side resolution).
            let uri = if pkg_uri.is_empty() {
                iface.name.to_string()
            } else {
                format!("{pkg_uri}:{}", iface.name)
            };
            let s = self.pool.string(&uri);
            self.pool.namespace(NS_KIND_NAMESPACE, s)
        };
        let mut itraits: Vec<TraitRec> = Vec::new();
        for (attrs, fname, mi, kind, metas, name_span) in &built {
            let nm = self.pool.qname(member_ns, fname);
            let metadata =
                self.member_metadata(metas, super::metadata::span_offset(name_span.as_ref()));
            itraits.push(TraitRec {
                name_idx: nm,
                kind: *kind,
                method_flags: method_trait_flags(attrs),
                data1: 0,
                data2: *mi,
                vindex: 0,
                vkind: 0,
                metadata,
            });
        }
        let name_idx = self.pool.qname(pns, &iface.name);
        let super_idx = 0;
        let script_mn = self.pool.qname(pns, &iface.name);

        let class_idx = self.classes.len() as u32;
        self.classes.push(ClassRec {
            name_idx,
            super_idx,
            // Interfaces are sealed, never protected (reference quirk).
            flags: CLASS_INTERFACE | CLASS_SEALED,
            protected_ns: 0,
            interfaces: bases,
            iinit,
            itraits,
            cinit,
            ctraits: Vec::new(),
        });
        Ok((class_idx, script_mn))
    }

    /// Collect interface member declarations in source order (`Init`
    /// blocks are accepted but dropped: they never run).
    fn collect_interface_members(iface: &A::InterfaceDef) -> Vec<MemberParts> {
        let mut members = Vec::new();
        for m in &iface.members {
            match m {
                A::InterfaceMember::Method {
                    attrs,
                    metadata,
                    name,
                    name_span,
                    sig,
                    is_getter,
                    is_setter,
                    ..
                } => {
                    let is_get = *is_getter;
                    let is_set = *is_setter;
                    members.push((
                        attrs.clone(),
                        name.map(|n| n.to_string()),
                        sig.as_ref().clone(),
                        is_get,
                        is_set,
                        metadata.clone(),
                        *name_span,
                    ));
                }
                // Never emitted (parity with the sample expectation that
                // interface `Init` blocks must not run): accept, drop.
                A::InterfaceMember::Init(_) => {}
            }
        }
        members
    }

    /// Build bodiless member declarations in source order (the reference
    /// leaves their flags clear, unlike `native` class members).
    fn build_interface_members(
        &mut self,
        _iface: &A::InterfaceDef,
        _pkg_uri: &str,
        members: &[MemberParts],
        iface_ns: &str,
    ) -> Vec<BuiltMember> {
        // Interface members record under the interface's own namespace
        // (`{pkg}:{Iface}`): `{region}/{pkg}:{Iface}:{member}`.
        let mut built = Vec::new();
        for (attrs, name, sig, is_get, is_set, metas, name_span) in members {
            let mi = self.reserve_method();
            let fname = name.clone().unwrap_or_default();
            let region = self.region_path();
            let dbg = qualify_debug(
                &region,
                self.debug_ns_prefix(attrs, Some(iface_ns)).as_deref(),
                &fname,
                *is_get,
                *is_set,
            );
            let has_params = !sig.params.is_empty();
            // Declaration only: no body is built, and (unlike `native`
            // class members) the reference leaves the flags clear — the
            // methods are simply bodiless.
            self.record_method(
                mi,
                Some(&dbg),
                sig.return_type.as_ref(),
                &sig.params,
                0,
                has_params,
            );
            let kind = if *is_get {
                TRAIT_GETTER
            } else if *is_set {
                TRAIT_SETTER
            } else {
                TRAIT_METHOD
            };
            built.push((attrs.clone(), fname, mi, kind, metas.clone(), *name_span));
        }
        built
    }

    /// Pre-build directly-nested functions of `stmts`: they reserve (and
    /// fully build) before the enclosing method, so their indices precede
    /// it and their pool entries precede its record. Returns the pending
    /// table for the enclosing frame's codegen to reuse.
    pub(super) fn prebuild_nested(
        &mut self,
        stmts: &[A::Stmt],
        scope: u32,
    ) -> Result<Vec<(Option<String>, u32, bool)>> {
        let nested = super::nested::collect_nested_tagged(stmts);
        let mut pending = Vec::with_capacity(nested.len());
        self.fn_depth += 1;
        for (n, is_expr, extra, catch_params) in &nested {
            let region = self.region_path();
            let key = nested_key(&region, n);
            // Named function expressions capture an extra scope for the
            // name-binding object (pushwith) at creation time; functions
            // defined inside `with`/`catch` bodies capture one scope per
            // enclosing handler (the reference scope chain carries the
            // with/catch scopes at the definition site).
            let named_extra = u32::from(*is_expr && n.name.is_some());
            let fn_scope = scope + extra + named_extra;
            // Enclosing catch parameters join the capture stack below
            // the nested function's own declared layer, so
            // receiver resolution inside the closure sees the typed
            // catch binding in the derivation path as well.
            self.cap_scopes.push(
                catch_params
                    .iter()
                    .map(|(name, ty)| (*name, ty.clone(), false))
                    .collect(),
            );
            let mi = self.emit_function(n, key.as_deref(), fn_scope, *is_expr)?;
            self.cap_scopes.pop();
            pending.push((key, mi, false));
        }
        self.fn_depth -= 1;
        Ok(pending)
    }

    /// Pre-build an iinit's nested functions in emission order: field
    /// initializers first (the reference evaluates instance initializers
    /// inside ctor generation before the ctor body,
    /// `CodeGenerator.java:3922-3940`), then the ctor body. Anonymous
    /// closures share the `None` pending key, so the pending table must
    /// follow codegen encounter order or a body closure's method is
    /// bound to a field initializer's `newfunction` (and vice versa).
    /// Field initializers evaluate before the ctor's `this` scope is
    /// pushed (`CodeGenerator.java:3733-3736`: "Must run property
    /// initializers before this, or activation scope is pushed"), so
    /// their nested closures sit one scope shallower than body ones —
    /// but only the activation scope is excluded: when the ctor needs
    /// no activation there is nothing to exclude and field-init
    /// closures capture the full ctor scope depth (probe-verified
    /// against `-optimize=false` reference output).
    pub(super) fn prebuild_iinit_nested(
        &mut self,
        inst_vars: &[(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)],
        inst_nss: &[(A::Attrs, String, Option<A::Expr>)],
        body: &[A::Stmt],
        scope: u32,
        needs_act: bool,
    ) -> Result<Vec<(Option<String>, u32, bool)>> {
        let init_stmts: Vec<A::Stmt> = inst_vars
            .iter()
            .filter_map(|(_, _, b, _)| match &b.init {
                Some(e) if !Self::is_const_literal(e) => {
                    Some(A::Stmt::new(A::StmtKind::Expr(e.clone())))
                }
                _ => None,
            })
            .chain(
                inst_nss
                    .iter()
                    .filter_map(|(_, _, v)| v.clone().map(|e| A::Stmt::new(A::StmtKind::Expr(e)))),
            )
            .collect();
        let field_scope = scope.saturating_sub(u32::from(needs_act));
        let mut pending = self.prebuild_nested(&init_stmts, field_scope)?;
        pending.extend(self.prebuild_nested(body, scope)?);
        Ok(pending)
    }

    /// Pre-build a cinit's nested functions in emission order: the
    /// cinit statements first, then static field initializers.
    pub(super) fn prebuild_cinit_nested(
        &mut self,
        stmts: &[A::Stmt],
        static_vars: &[(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)],
        static_nss: &[(A::Attrs, String, Option<A::Expr>)],
        scope: u32,
    ) -> Result<Vec<(Option<String>, u32, bool)>> {
        let mut pending = self.prebuild_nested(stmts, scope)?;
        let init_stmts: Vec<A::Stmt> = static_vars
            .iter()
            .filter_map(|(_, _, b, _)| b.init.clone().map(|e| A::Stmt::new(A::StmtKind::Expr(e))))
            .chain(
                static_nss
                    .iter()
                    .filter_map(|(_, _, v)| v.clone().map(|e| A::Stmt::new(A::StmtKind::Expr(e)))),
            )
            .collect();
        pending.extend(self.prebuild_nested(&init_stmts, scope)?);
        Ok(pending)
    }
}
