//! Function and method bodies: nesting pre-builds, prologues, epilogues and frame finish.

use super::frame::Frame;
use super::scan::scan_body_flags;
use super::{
    BodyRec, ExcRec, Result, METHOD_NATIVE, METHOD_NEED_ACTIVATION, METHOD_NEED_ARGUMENTS,
    METHOD_NEED_REST,
};
use crate::op::{
    OP_DUP, OP_NEWACTIVATION, OP_POP, OP_PUSHSCOPE, OP_PUSHUNDEFINED, OP_RETURNVALUE, OP_RETURNVOID,
};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Emit a function/method: build nested functions first (their indices
    /// precede the enclosing method), reserve the slot, codegen the body,
    /// then record the signature. Mirrors the `StartMethod` … body …
    /// `FinishMethod` order (pool: body multinames precede
    /// signature/debug strings).
    pub(super) fn emit_function(
        &mut self,
        f: &A::FunctionDef,
        debug: Option<&str>,
        init_scope: u32,
    ) -> Result<u32> {
        let native = f.attrs.iter().any(|a| a == "native") || f.body.is_none();
        let body = f.body.clone().unwrap_or_default();
        // Activation: nested functions, `with`, or `try` only
        // (`...rest`/`arguments` alone set NEED_REST/NEED_ARGUMENTS).
        let has_rest = f.sig.params.iter().any(|p| p.rest);
        let (_has_nested, uses_arguments, needs_activation) = scan_body_flags(&body);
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
        // The region stack gains this function's name before anything nested
        // is built, so nested debugs nest (`Owner/outer/inner`).
        self.regions.push(f.name.clone().unwrap_or_default());
        // Nested first: their indices and pool entries precede this method's.
        let nested_scope = init_scope + u32::from(needs_activation);
        let pending = self.prebuild_nested(&body, nested_scope)?;
        let mi = self.reserve_method();
        let is_void = f.sig.return_type.as_ref().is_some_and(|t| t.base == "void");
        // Param registers include `...rest` (it takes a `MethodInfo` slot).
        let mut fr = {
            let nparams = f.sig.params.len() as u32;
            Frame::new(nparams, is_void)
        };
        fr.needs_activation = needs_activation;
        // Activation adds a scope to the entry depth (the reference counts
        // it in `init_scope`, not just `max_scope`).
        fr.init_scope = nested_scope;
        fr.pending = pending;
        for (i, p) in f.sig.params.iter().enumerate() {
            fr.bind_param(i as u32, &p.name);
            if let Some(ty) = &p.ty {
                if !ty.is_star() {
                    fr.local_types.insert(p.name.clone(), ty.clone());
                }
            }
        }
        // Hoisted `var` slots take registers before any temp, and their
        // bare defaults emit at method entry (before the body statements),
        // mirroring the reference `StoreDefaultValue` pass.
        let hoisted = super::scan::collect_hoisted_vars(&body);
        Self::declare_hoisted(&mut fr, &hoisted);
        let nested_fn = self.fn_depth > 0;
        if nested_fn && !needs_activation {
            fr.has_prologue = false;
        } else {
            Self::prologue(&mut fr);
        }
        self.emit_hoisted_defaults(&mut fr, &hoisted);
        for s in &body {
            self.gen_stmt(&mut fr, s)?;
        }
        self.regions.pop();
        // No dead epilogue after a terminal `return`/`throw` (the reference
        // never emits one).
        if !matches!(body.last(), Some(A::Stmt::Return(_) | A::Stmt::Throw(_))) {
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
        Ok(mi)
    }

    /// Standard prologue: `getlocal0; pushscope` (+ activation when
    /// needed). The activation object is dup'd into a temp register
    /// (never killed: it lives for the whole method), mirroring the
    /// reference `NewActivation` + `StoreRegister` sequence. The pushed
    /// scopes count toward `max_scope` (the reference counts them: every
    /// body with a prologue has `max_scope ≥ init_scope + 1`).
    pub(super) fn prologue(fr: &mut Frame) {
        fr.getlocal(0);
        fr.op0(OP_PUSHSCOPE, -1);
        fr.push_scope_extra(1);
        if fr.needs_activation {
            fr.op0(OP_NEWACTIVATION, 1);
            fr.op0(OP_DUP, 1);
            let act = fr.tmp();
            fr.setlocal(act);
            fr.activation = Some(act);
            fr.op0(OP_PUSHSCOPE, -1);
            fr.push_scope_extra(1);
        }
    }

    pub(super) fn epilogue(fr: &mut Frame) {
        while fr.cur_depth > 0 {
            fr.op0(OP_POP, -1);
        }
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
        fr: Frame,
        init_scope: u32,
    ) -> Result<()> {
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
        self.set_body(
            method_idx,
            BodyRec {
                method_idx,
                code,
                exceptions,
                max_stack,
                num_locals: fr.next_local,
                init_scope,
                max_scope,
                traits: fr.act_traits,
            },
        );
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
    if let Some(ns) = ns_part {
        if !ns.is_empty() {
            out.push_str(ns);
            out.push(':');
        }
    }
    out.push_str(name);
    if is_get {
        out.push_str("/get");
    } else if is_set {
        out.push_str("/set");
    }
    out
}
