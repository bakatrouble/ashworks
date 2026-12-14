//! Class body builds: `cinit`, member methods, explicit and implicit `iinit`.

use super::classes::{BuiltMember, ClassCtx, ClassMember, SplitMembers};
use super::decls::ns_def_default;
use super::functions::qualify_debug;
use super::scan::scan_body_flags;
use super::{
    METHOD_NEED_ACTIVATION, METHOD_NEED_ARGUMENTS, METHOD_NEED_REST, METHOD_SET_DXNS, Result,
};
use crate::op::{
    OP_CONSTRUCTSUPER, OP_FINDPROPERTY, OP_INITPROPERTY, OP_RETURNVOID, OP_SETPROPERTY,
};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Build the class `cinit`: nested first, then static inits/statements.
    pub(super) fn build_cinit(
        &mut self,
        pkg_uri: &str,
        class: &str,
        ctx: &ClassCtx,
        split: &SplitMembers,
    ) -> Result<u32> {
        let cinit = self.reserve_method();
        let saved_fn_user_ns = self.enter_fn_user_ns(&split.cinit_stmts);
        // Debug region for nested functions (`{Class}/$cinit/...`).
        self.regions.push(String::from("$cinit"));
        {
            let mut fr = self.new_frame(0, true);
            fr.init_scope = 2 + ctx.chain_len;
            // Static context: bare names resolve via scope search.
            self.cur_static = true;
            // Nested first (indices precede the cinit's own).
            fr.pending = self.prebuild_cinit_nested(
                &split.cinit_stmts,
                &split.static_vars,
                &split.static_nss,
                fr.init_scope,
            )?;
            let hoisted = super::scan::collect_hoisted_vars(&split.cinit_stmts);
            Self::declare_hoisted(&mut fr, &hoisted);
            // `$cinit` suppresses file/line ops; entry line is the
            // ctor's carried line for synthetic slots (see debug_info).
            self.dbg_begin(
                &mut fr,
                split.ctor.as_ref().map_or(0, |f| f.span.line),
                true,
            );
            Self::prologue(&mut fr, true);
            self.emit_hoisted_defaults(&mut fr, &hoisted);
            self.dbg_list_slots(&mut fr, &split.cinit_stmts);
            for s in &split.cinit_stmts {
                self.gen_stmt(&mut fr, s)?;
            }
            for (dbg_static_slot, (attrs, is_const, b, _)) in split.static_vars.iter().enumerate() {
                self.dbg_set_line(&mut fr, b.span.line);
                self.dbg_slot(&mut fr, &b.name, dbg_static_slot as u32, b.span.line);
                if let Some(e) = &b.init {
                    // Const slots `initproperty`, vars `setproperty` (reference `cinit`).
                    let mns = self.member_ns_of(attrs, pkg_uri, class, ctx.private_ns);
                    let nm = self.pool.qname(mns, &b.name);
                    fr.op1(OP_FINDPROPERTY, nm, 1);
                    self.gen_value(&mut fr, e)?;
                    let op = if *is_const {
                        OP_INITPROPERTY
                    } else {
                        OP_SETPROPERTY
                    };
                    fr.op1(op, nm, -2);
                }
            }
            for (attrs, n, v) in &split.static_nss {
                // Const-shaped defs carry namespace as trait default; emit non-literals only.
                if ns_def_default(attrs, pkg_uri, class, n, v.as_ref()).is_none() {
                    let mns = self.member_ns_of(attrs, pkg_uri, class, ctx.private_ns);
                    let nm = self.pool.qname(mns, n);
                    fr.op1(OP_FINDPROPERTY, nm, 1);
                    self.gen_namespace_value(&mut fr, v.as_ref())?;
                    fr.op1(OP_SETPROPERTY, nm, -2);
                }
            }
            fr.op0(OP_RETURNVOID, 0);
            self.finish_frame(cinit, fr, 2 + ctx.chain_len)?;
        }
        self.regions.pop();
        self.cur_fn_user_ns = saved_fn_user_ns;
        Ok(cinit)
    }

    /// Build members; return built table + explicit iinit index (`u32::MAX` if none).
    pub(super) fn build_members(
        &mut self,
        pkg_uri: &str,
        class: &str,
        ctx: &ClassCtx,
        split: &SplitMembers,
        dxns_seq: Option<&(A::Expr, A::FunctionDef)>,
    ) -> Result<(Vec<BuiltMember>, u32)> {
        let mut built: Vec<BuiltMember> = Vec::new();
        // Iinit builds/reserves at ctor declaration position; feeds `ClassRec.iinit`.
        let mut iinit = u32::MAX;
        let mut iinit_built = false;
        for pass in 0..2 {
            // Pass 0: static context; pass 1: instance context.
            self.cur_static = pass == 0;
            for (member_idx, m) in split.members.iter().enumerate() {
                let is_static = matches!(
                    m,
                    ClassMember::Method(_, true)
                        | ClassMember::Class(_, true)
                        | ClassMember::Interface(_, true)
                );
                if is_static != (pass == 0) {
                    continue;
                }
                if pass == 1
                    && !iinit_built
                    && member_idx == split.ctor_after
                    && let Some(f) = &split.ctor
                {
                    self.cur_static = false;
                    iinit = self.build_iinit(
                        pkg_uri,
                        class,
                        f,
                        ctx.private_ns,
                        ctx.chain_len,
                        &split.inst_vars,
                        &split.inst_nss,
                        dxns_seq,
                    )?;
                    iinit_built = true;
                    self.cur_static = false;
                }
                match m {
                    ClassMember::Method(f, _) => {
                        let mi = self.build_member_method(f, ctx.chain_len)?;
                        built.push(BuiltMember::Method(f.clone(), is_static, mi, member_idx));
                    }
                    ClassMember::Class(k, _) => {
                        let (ci, _) = self.emit_class(k, pkg_uri)?;
                        built.push(BuiltMember::Class(k.clone(), is_static, ci, member_idx));
                    }
                    ClassMember::Interface(k, _) => {
                        let (ci, _) = self.emit_interface(k, pkg_uri)?;
                        built.push(BuiltMember::Interface(k.clone(), is_static, ci, member_idx));
                    }
                }
            }
            if pass == 1
                && !iinit_built
                && let Some(f) = &split.ctor
            {
                self.cur_static = false;
                iinit = self.build_iinit(
                    pkg_uri,
                    class,
                    f,
                    ctx.private_ns,
                    ctx.chain_len,
                    &split.inst_vars,
                    &split.inst_nss,
                    dxns_seq,
                )?;
                iinit_built = true;
            }
        }
        Ok((built, iinit))
    }

    /// Implicit iinit (no ctor): after members; field inits before super (`doCtorSetup`).
    pub(super) fn ensure_implicit_iinit(
        &mut self,
        ctx: &ClassCtx,
        pkg_uri: &str,
        class: &str,
        inst_vars: &[(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)],
        inst_nss: &[(A::Attrs, String, Option<A::Expr>)],
        iinit: u32,
    ) -> Result<u32> {
        if iinit == u32::MAX {
            let mi = self.reserve_method();
            {
                let mut fr = self.new_frame(0, true);
                fr.init_scope = 3 + ctx.chain_len;
                // Synthetic ctor sits at EOF line: one flush before `returnvoid`.
                self.dbg_begin(&mut fr, 0, false);
                Self::prologue(&mut fr, true);
                for (attrs, _, b, _) in inst_vars {
                    let field_init = match &b.init {
                        Some(e) if !Self::is_const_literal(e) => Some(e.clone()),
                        _ => None,
                    };
                    if let Some(e) = field_init {
                        self.dbg_set_line(&mut fr, b.span.line);
                        self.dbg_flush(&mut fr);
                        let mns = self.member_ns_of(attrs, pkg_uri, class, ctx.private_ns);
                        let nm = self.pool.qname(mns, &b.name);
                        fr.getlocal(0);
                        self.gen_value(&mut fr, &e)?;
                        fr.op1(OP_INITPROPERTY, nm, -2);
                    }
                }
                for (attrs, n, v) in inst_nss {
                    if ns_def_default(attrs, pkg_uri, class, n, v.as_ref()).is_none() {
                        let mns = self.member_ns_of(attrs, pkg_uri, class, ctx.private_ns);
                        let nm = self.pool.qname(mns, n);
                        fr.getlocal(0);
                        self.gen_namespace_value(&mut fr, v.as_ref())?;
                        fr.op1(OP_INITPROPERTY, nm, -2);
                    }
                }
                fr.getlocal(0);
                fr.op1(OP_CONSTRUCTSUPER, 0, -1);
                if let Some(eof) = self.source_eof_line {
                    self.dbg_set_line(&mut fr, eof);
                }
                self.dbg_flush(&mut fr);
                fr.op0(OP_RETURNVOID, 0);
                self.finish_frame(mi, fr, 3 + ctx.chain_len)?;
            }
            let region = self.region_path();
            let dbg = qualify_debug(&region, None, class, false, false);
            self.record_method(mi, Some(&dbg), None, &[], 0, false);
            return Ok(mi);
        }
        Ok(iinit)
    }

    /// Explicit iinit: non-constant field inits, implicit super, ctor body; constants in defaults.
    #[allow(clippy::too_many_arguments, reason = "iinit build context threading")]
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "mirrors doCtorSetup order"
    )]
    pub(super) fn build_iinit(
        &mut self,
        pkg_uri: &str,
        class: &str,
        f: &A::FunctionDef,
        private_ns: u32,
        chain_len: u32,
        inst_vars: &[(A::Attrs, bool, A::VarBinding, Vec<A::MetaData>)],
        inst_nss: &[(A::Attrs, String, Option<A::Expr>)],
        dxns_seq: Option<&(A::Expr, A::FunctionDef)>,
    ) -> Result<u32> {
        let body = f.body.clone().unwrap_or_default();
        let saved_fn_user_ns = self.enter_fn_user_ns(&body);
        let has_rest = f.sig.params.iter().any(|p| p.rest);
        let (_has_nested, uses_arguments, needs_act, own_dxns) = scan_body_flags(&body);
        // Accumulated dxns state propagates unless the ctor sets its own.
        let dxns_seq = if own_dxns { None } else { dxns_seq };
        let mut flags = 0u8;
        if has_rest {
            flags |= METHOD_NEED_REST;
        }
        if uses_arguments {
            flags |= METHOD_NEED_ARGUMENTS;
        }
        if needs_act {
            flags |= METHOD_NEED_ACTIVATION;
        }
        if own_dxns || dxns_seq.is_some() {
            flags |= METHOD_SET_DXNS;
        }
        let scope = 3 + chain_len + u32::from(needs_act);
        // Debug region for nested functions (`{Class}/$construct/...`).
        self.regions.push(String::from("$construct"));
        let declared = Self::declared_names(&f.sig.params, &body);
        self.cap_scopes.push(declared.clone());
        let pending = self.prebuild_iinit_nested(inst_vars, inst_nss, &body, scope)?;
        let mi = self.reserve_method();
        {
            let mut fr = self.new_frame(f.sig.params.len() as u32, true);
            fr.needs_activation = needs_act;
            fr.kind = super::frame::FrameKind::Ctor;
            fr.init_scope = scope;
            fr.pending = pending;
            for (i, p) in f.sig.params.iter().enumerate() {
                fr.bind_param(i as u32, &p.name);
                if let Some(ty) = &p.ty
                    && !ty.is_star()
                {
                    fr.local_types.insert(p.name.clone(), ty.clone());
                }
            }
            let hoisted = super::scan::collect_hoisted_vars(&body);
            let has_arguments = uses_arguments && !has_rest;
            if has_arguments {
                fr.next_local += 1;
                if !needs_act {
                    fr.locals
                        .insert("arguments".to_string(), f.sig.params.len() as u32 + 1);
                }
            }
            if needs_act {
                Self::setup_act_slots(&mut fr, &f.sig.params, &body, has_arguments);
            } else {
                Self::declare_hoisted(&mut fr, &hoisted);
            }
            self.dbg_begin(&mut fr, f.span.line, false);
            self.dbg_flush(&mut fr);
            Self::prologue(&mut fr, true);
            if needs_act {
                if self.debug
                    && let Some(name) = &f.name
                {
                    let this_name = format!("{name}$0");
                    self.dbg_this_slot(&mut fr, &this_name);
                }
                let declared_set: std::collections::HashSet<String> =
                    declared.iter().map(|(n, _, _)| n.clone()).collect();
                let defaults_needed =
                    super::activation::act_defaults_needed(&body, &declared_set, &f.sig.params);
                self.emit_act_defaults(&mut fr, &hoisted, &defaults_needed);
                let ncopy = f.sig.params.len() as u32 + u32::from(has_arguments);
                Self::emit_act_param_copy(&mut fr, ncopy);
                self.dbg_param_slots(&mut fr, &f.sig.params);
            } else {
                self.emit_hoisted_defaults(&mut fr, &hoisted);
                self.dbg_param_slots(&mut fr, &f.sig.params);
            }
            let has_explicit_super = body.iter().any(|s| matches!(s, A::Stmt::SuperCall { .. }));
            for (attrs, _, b, _) in inst_vars {
                // Constant inits live in trait defaults; const test must not intern.
                let init = match &b.init {
                    Some(e) if !Self::is_const_literal(e) => Some(e.clone()),
                    _ => None,
                };
                if let Some(e) = init {
                    self.dbg_set_line(&mut fr, b.span.line);
                    self.dbg_flush(&mut fr);
                    let mns = self.member_ns_of(attrs, pkg_uri, class, private_ns);
                    let nm = self.pool.qname(mns, &b.name);
                    fr.getlocal(0);
                    self.gen_value(&mut fr, &e)?;
                    fr.op1(OP_INITPROPERTY, nm, -2);
                }
            }
            for (attrs, n, v) in inst_nss {
                if ns_def_default(attrs, pkg_uri, class, n, v.as_ref()).is_none() {
                    let mns = self.member_ns_of(attrs, pkg_uri, class, private_ns);
                    let nm = self.pool.qname(mns, n);
                    fr.getlocal(0);
                    self.gen_namespace_value(&mut fr, v.as_ref())?;
                    fr.op1(OP_INITPROPERTY, nm, -2);
                }
            }
            // Field inits precede implicit super (`doCtorSetup`); explicit `super()` stays.
            if !has_explicit_super {
                // `doCtorSetup` re-sets the ctor line for the implicit super call.
                self.dbg_clear(&mut fr);
                self.dbg_set_line(&mut fr, f.span.line);
                self.dbg_flush(&mut fr);
                fr.getlocal(0);
                fr.op1(OP_CONSTRUCTSUPER, 0, -1);
                // Accumulated dxns state lands after the implicit super.
                if let Some((e, origin)) = dxns_seq {
                    self.gen_dxns_seq(&mut fr, e, origin)?;
                }
            }
            self.dbg_list_slots(&mut fr, &body);
            self.gen_hoisted_fn_decls(&mut fr, &body)?;
            let mut dxns_emitted = !has_explicit_super;
            for s in &body {
                if super::functions::is_named_fn_stmt(s) {
                    continue;
                }
                // With explicit `super()`, dxns lands just before it.
                if !dxns_emitted
                    && matches!(s, A::Stmt::SuperCall { .. })
                    && let Some((e, origin)) = dxns_seq
                {
                    self.gen_dxns_seq(&mut fr, e, origin)?;
                    dxns_emitted = true;
                }
                self.gen_stmt(&mut fr, s)?;
            }
            if let Some(close) = &f.close_span {
                self.dbg_set_line(&mut fr, close.line);
            }
            self.dbg_flush(&mut fr);
            fr.op0(OP_RETURNVOID, 0);
            self.finish_frame(mi, fr, scope)?;
        }
        self.regions.pop();
        self.cap_scopes.pop();
        let region = self.region_path();
        let dbg = qualify_debug(&region, None, class, false, false);
        let has_params = !f.sig.params.is_empty();
        self.record_method(
            mi,
            Some(&dbg),
            f.sig.return_type.as_ref(),
            &f.sig.params,
            flags,
            has_params,
        );
        self.cur_fn_user_ns = saved_fn_user_ns;
        Ok(mi)
    }
}
