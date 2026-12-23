//! Function and method bodies: nesting pre-builds, prologues, epilogues and frame finish.

use super::frame::Frame;
use super::scan::scan_body_flags;
use super::{
    BodyRec, ExcRec, METHOD_NATIVE, METHOD_NEED_ACTIVATION, METHOD_NEED_ARGUMENTS,
    METHOD_NEED_REST, METHOD_SET_DXNS, Result,
};
use ash_abc_core::op::{
    OP_DUP, OP_NEWACTIVATION, OP_PUSHSCOPE, OP_PUSHUNDEFINED, OP_RETURNVALUE, OP_RETURNVOID,
};
use ash_asc_parser::{Symbol, ast as A};

impl super::Emitter<'_> {
    /// Emit a function/method: build nested functions first (their indices
    /// precede the enclosing method), reserve the slot, codegen the body,
    /// then record the signature. Mirrors the `StartMethod` … body …
    /// `FinishMethod` order (pool: body multinames precede
    /// signature/debug strings).
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "single-pass body emission mirroring the reference StartMethod/FinishMethod order"
    )]
    pub(super) fn emit_function(
        &mut self,
        f: &A::FunctionDef,
        debug: Option<&str>,
        init_scope: u32,
        is_expr: bool,
    ) -> Result<u32> {
        let native = f.attrs.has_modifier(A::Modifiers::NATIVE) || f.body.is_none();
        let body = f.body.clone().unwrap_or_default();
        // Activation: nested functions, `with`, or `try` only
        // (`...rest`/`arguments` alone set NEED_REST/NEED_ARGUMENTS).
        let has_rest = f.sig.params.iter().any(|p| p.rest);
        let (_has_nested, scan_arguments, needs_activation, has_dxns) = scan_body_flags(&body);
        let uses_arguments = scan_arguments || self.sticky_flag(f);
        let mut flags = 0u8;
        if has_rest {
            flags |= METHOD_NEED_REST;
        }
        if uses_arguments {
            flags |= METHOD_NEED_ARGUMENTS;
        }
        if needs_activation {
            flags |= METHOD_NEED_ACTIVATION;
        }
        if has_dxns {
            flags |= METHOD_SET_DXNS;
        }
        if native {
            let mi = self.reserve_method();
            self.record_method(
                mi,
                debug,
                f.sig.return_type.as_ref(),
                &f.sig.params,
                METHOD_NATIVE,
                false,
            );
            return Ok(mi);
        }
        let saved_fn_user_ns = self.enter_fn_user_ns(&body);
        // Anonymous ordinal for the activation `anonymous$<n>` debug slot
        // (assigned in encounter order, before nested pre-builds).
        let anon_id = if f.name.is_none() {
            self.anon_counter += 1;
            Some(self.anon_counter)
        } else {
            None
        };
        // The region stack gains this function's name before anything nested
        // is built, so nested debugs nest (`Owner/outer/inner`).
        self.regions.push(f.name.map_or_default(|n| n.to_string()));
        // Capture stack: this frame's declared names are visible to
        // nested closures built below (and to the body itself).
        let declared = Self::declared_names(&f.sig.params, &body);
        self.cap_scopes.push(declared.clone());
        // Nested first: their indices and pool entries precede this method's.
        let nested_scope = init_scope + u32::from(needs_activation);
        let pending = self.prebuild_nested(&body, nested_scope)?;
        let mi = self.reserve_method();
        // Fall-off-end returns `returnvoid` for void, `*`, and untyped
        // returns alike (reference shape); typed returns must return
        // a value on every path (the checker errors otherwise).
        let is_void = f
            .sig
            .return_type
            .as_ref()
            .is_none_or(|t| t.is_void() || t.is_star());
        // Param registers include `...rest` (it takes a `MethodInfo` slot).
        let mut fr = {
            let nparams = f.sig.params.len() as u32;
            self.new_frame(nparams, is_void)
        };
        fr.needs_activation = needs_activation;
        fr.return_ty.clone_from(&f.sig.return_type);
        // Activation adds a scope to the entry depth (the reference counts
        // it in `init_scope`, not just `max_scope`).
        fr.init_scope = nested_scope;
        fr.pending = pending;
        for (i, p) in f.sig.params.iter().enumerate() {
            fr.bind_param(i as u32, &p.name);
            if let Some(ty) = &p.ty
                && !ty.is_star()
            {
                fr.local_types.insert(p.name, ty.clone());
            }
        }
        // Hoisted `var` slots take registers before any temp (register
        // mode) or activation slots (activation mode), and their bare
        // defaults emit at method entry (before the body statements),
        // mirroring the reference `StoreDefaultValue` pass.
        let hoisted = super::scan::collect_hoisted_vars(&body);
        let slot_mode = needs_activation;
        // A direct `arguments` use (without `...rest`, where the rest
        // register already is the arguments array) reserves the
        // register after the params — and, in activation mode, the
        // pseudo-param slot after the param slots.
        let has_arguments = uses_arguments && !has_rest;
        if has_arguments {
            fr.next_local += 1;
            if !slot_mode {
                fr.locals
                    .insert(Symbol::intern("arguments"), f.sig.params.len() as u32 + 1);
            }
        }
        if slot_mode {
            Self::setup_act_slots(&mut fr, &f.sig.params, &body, has_arguments);
        } else {
            Self::declare_hoisted(&mut fr, &hoisted);
        }
        let nested_fn = self.fn_depth > 0;
        // Nested closures run on the captured scope chain: no `this`
        // push. Named function *expressions* are the exception: their
        // name scope keeps the `this` push (verified in the reference).
        let push_this = !nested_fn || (is_expr && f.name.is_some());
        if !push_this {
            fr.has_prologue = false;
        }
        self.fn_debug_entry(&mut fr, f, push_this, needs_activation);
        Self::prologue(&mut fr, push_this);
        self.fn_entry_defaults(
            &mut fr,
            f,
            &body,
            &hoisted,
            &declared,
            anon_id,
            has_arguments,
        );
        self.dbg_list_slots(&mut fr, &body);
        self.gen_hoisted_fn_decls(&mut fr, &body)?;
        for s in &body {
            if is_named_fn_stmt(s) {
                continue;
            }
            self.gen_stmt(&mut fr, s)?;
        }
        self.regions.pop();
        self.cap_scopes.pop();
        // No dead epilogue after a terminal `return`/`throw` (the reference
        // never emits one).
        if !body.last().is_some_and(super::flow::terminates) {
            // The closing-brace line flushes before the synthetic return.
            if let Some(close) = &f.close_span {
                self.dbg_set_line(&mut fr, close.line);
            }
            self.dbg_flush(&mut fr);
            Self::epilogue(&mut fr);
        }
        // Real -optimize=false output carries param names (the reference
        // flags them `HAS_PARAM_NAMES`); only empty param lists omit them.
        let has_params = !f.sig.params.is_empty();
        self.record_method(
            mi,
            debug,
            f.sig.return_type.as_ref(),
            &f.sig.params,
            flags,
            has_params,
        );
        let scope = fr.init_scope;
        self.finish_frame(mi, fr, scope)?;
        self.cur_fn_user_ns = saved_fn_user_ns;
        Ok(mi)
    }

    /// Standard prologue: `getlocal0; pushscope` (+ activation when
    /// needed). The activation object is dup'd into a temp register
    /// (never killed: it lives for the whole method), mirroring the
    /// reference `NewActivation` + `StoreRegister` sequence. The pushed
    /// scopes count toward `max_scope` (the reference counts them: every
    /// body with a prologue has `max_scope ≥ init_scope + 1`).
    pub(super) fn prologue(fr: &mut Frame, push_this: bool) {
        if push_this {
            fr.getlocal(0);
            fr.op0(OP_PUSHSCOPE, -1);
            fr.push_scope_extra(1);
        }
        if fr.needs_activation {
            fr.op0(OP_NEWACTIVATION, 1);
            fr.op0(OP_DUP, 1);
            let act = fr.tmp();
            fr.setlocal(act);
            fr.activation = Some(act);
            fr.op0(OP_PUSHSCOPE, -1);
            fr.push_scope_extra(1);
            // `getscopeobject` operand: activation sits one scope above
            // the `this` scope in methods, at the top in nested closures.
            fr.act_depth = u32::from(push_this);
        }
    }

    pub(super) fn epilogue(fr: &mut Frame) {
        // No balancing pops: the tracker depth at a body end can carry
        // reference-accounting phantoms (e.g. one per `finally`), but
        // the semantic stack is empty and the reference emits none.
        if fr.is_void {
            fr.op0(OP_RETURNVOID, 0);
        } else {
            fr.op0(OP_PUSHUNDEFINED, 1);
            fr.op0(OP_RETURNVALUE, -1);
        }
    }

    pub(super) fn finish_frame(
        &mut self,
        method_idx: u32,
        mut fr: Frame,
        init_scope: u32,
    ) -> Result<()> {
        // `debug_linenum` persists across bodies (`StartMethod`
        // resets only the dirty flag): hand the carried line back.
        self.dbg_carried_line = fr.dbg.carried;
        // Resolve exception ranges against final label positions first
        // (patching branch offsets never moves code afterwards).
        let mut exceptions = Vec::with_capacity(fr.exceptions.len());
        for p in &fr.exceptions {
            exceptions.push(ExcRec {
                from: fr.asm.position(p.from)? as u32,
                to: fr.asm.position(p.to)? as u32,
                target: fr.asm.position(p.target)? as u32,
                type_idx: p.type_idx,
                var_idx: p.var_idx,
            });
        }
        let code = fr.asm.finish()?;
        // `max_scope` counts every pushed scope, including the prologue's
        // (`push_scope_extra` calls) and minus `popscope`s; activation adds
        // its scope to `init_scope` up front instead.
        // No `max_stack` floor: the reference records the true peak
        // (`stack=1` bodies are common; interface `cinit` has `stack=0`).
        let max_scope = init_scope + fr.max_scope_extra;
        let max_stack = fr.max_depth;
        // Activation bodies carry one slot trait per slot, generated at
        // finish (the reference `FinishTraits` order); legacy named-
        // function traits remain for frames without a slot table.
        let traits = if fr.act_slot_list.is_empty() {
            std::mem::take(&mut fr.act_traits)
        } else {
            self.act_traits_for(&fr.act_slot_list)
        };
        self.store_method_record(
            method_idx,
            BodyRec {
                method_idx,
                code,
                exceptions,
                max_stack,
                num_locals: fr.next_local,
                init_scope,
                max_scope,
                traits,
            },
        );
        Ok(())
    }
}

/// Whether `s` is a named nested-function declaration statement.
pub(super) fn is_named_fn_stmt(s: &A::Stmt) -> bool {
    matches!(&s.kind, A::StmtKind::Function(f) if f.name.is_some())
}

impl super::Emitter<'_> {
    /// Debug entry state: the first prologue op flushes
    /// `DebugFile`/`DebugLine` for the definition line; without a
    /// prologue the flush waits for the first default/body op (slots
    /// may precede it).
    pub(super) fn fn_debug_entry(
        &mut self,
        fr: &mut Frame,
        f: &A::FunctionDef,
        push_this: bool,
        needs_activation: bool,
    ) {
        self.dbg_begin(fr, f.span.line, false);
        if push_this || needs_activation {
            self.dbg_flush(fr);
        }
    }

    /// Entry defaults + parameter `DebugLocal`s, after the prologue:
    /// activation mode emits bare defaults and the param copy first
    /// (the `this` slot precedes both); register mode emits hoisted
    /// defaults (flushing first only when they actually emit ops).
    #[expect(
        clippy::too_many_arguments,
        reason = "entry sequence threads frame, signature, body, hoisted/declared tables and the anonymous ordinal"
    )]
    pub(super) fn fn_entry_defaults(
        &mut self,
        fr: &mut Frame,
        f: &A::FunctionDef,
        body: &[A::Stmt],
        hoisted: &[super::scan::HoistedVar],
        declared: &[(Symbol, Option<A::TypeRef>, bool)],
        anon_id: Option<u32>,
        has_arguments: bool,
    ) {
        if fr.needs_activation {
            if self.debug {
                let this_name = match (&f.name, anon_id) {
                    (Some(n), _) => format!("{n}$0"),
                    (None, Some(id)) => format!("anonymous${id}"),
                    (None, None) => String::from("$0"),
                };
                self.dbg_this_slot(fr, &this_name);
            }
            let declared_set: std::collections::HashSet<Symbol> =
                declared.iter().map(|(n, _, _)| *n).collect();
            let defaults_needed =
                super::activation::act_defaults_needed(body, &declared_set, &f.sig.params);
            self.emit_act_defaults(fr, hoisted, &defaults_needed);
            let ncopy = f.sig.params.len() as u32 + u32::from(has_arguments);
            Self::emit_act_param_copy(fr, ncopy);
            self.dbg_param_slots(fr, &f.sig.params);
        } else {
            if hoisted.iter().any(|h| !h.has_init || h.force_default) {
                self.dbg_flush(fr);
            }
            self.emit_hoisted_defaults(fr, hoisted);
            self.dbg_param_slots(fr, &f.sig.params);
        }
    }

    /// Emit top-level named function declarations first: the reference
    /// hoists their init assignments to the top of the body (before
    /// ordinary statements), whatever their source position.
    pub(super) fn gen_hoisted_fn_decls(&mut self, fr: &mut Frame, body: &[A::Stmt]) -> Result<()> {
        for s in body {
            if is_named_fn_stmt(s) {
                self.gen_stmt(fr, s)?;
            }
        }
        Ok(())
    }
}

/// Pending-nested key: the exact debug passed to [`Emitter::emit_function`]
/// for a nested function (`None` for anonymous ones). Body codegen recomputes
/// the same key to reuse the pre-built method.
pub(super) fn nested_key(region: &str, f: &A::FunctionDef) -> Option<String> {
    f.name
        .as_ref()
        .map(|name| qualify_debug(region, None, name, f.is_getter, f.is_setter))
}

/// Debug leftover for a method record: `{region}[/{ns}:]{name}[/get|/set]`
/// (`FinishMethod` interns it even though the name index is stripped).
/// `ns_part`: `Some("private")` for private members, `Some(uri)` for
/// interface members, `None` for public/static shapes.
pub(super) fn qualify_debug(
    region: &str,
    ns_part: Option<&str>,
    name: &str,
    is_get: bool,
    is_set: bool,
) -> String {
    let mut out = String::new();
    out.push_str(region);
    if !region.is_empty() {
        out.push('/');
    }
    if let Some(ns) = ns_part
        && !ns.is_empty()
    {
        out.push_str(ns);
        out.push(':');
    }
    out.push_str(name);
    if is_get {
        out.push_str("/get");
    } else if is_set {
        out.push_str("/set");
    }
    out
}
