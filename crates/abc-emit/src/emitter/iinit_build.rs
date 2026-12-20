//! Implicit-iinit construction (split from `class_build`).

use ash_asc_parser::ast as A;

use super::Result;
use super::classes::ClassCtx;
use super::decls::ns_def_default;
use super::functions::qualify_debug;
use ash_abc_core::op::{OP_CONSTRUCTSUPER, OP_INITPROPERTY, OP_RETURNVOID};

impl super::Emitter<'_> {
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
}
