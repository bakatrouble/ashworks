//! Declaration statements: `var` (with hoisted defaults), nested
//! functions/classes/interfaces and namespace definitions.

use super::super::frame::Frame;
use super::super::functions::nested_key;
use super::super::scan::HoistedVar;
use super::super::{Result, TRAIT_SLOT, TraitRec, err};
use crate::constant_pool::C_PACKAGE_INTERNAL_NS;
use crate::op::{
    OP_COERCE, OP_COERCE_A, OP_COERCE_S, OP_CONVERT_U, OP_GETSCOPEOBJECT, OP_NEWCLASS,
    OP_NEWFUNCTION, OP_POP, OP_PUSHBYTE, OP_PUSHFALSE, OP_PUSHNAN, OP_PUSHNULL, OP_PUSHUNDEFINED,
    OP_SETSLOT,
};
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// Declaration statements: `var`, nested functions/classes/interfaces
    /// and namespace definitions.
    pub(super) fn gen_decl_stmt(&mut self, fr: &mut Frame, stmt: &A::Stmt) -> Result<()> {
        match stmt {
            A::Stmt::Var(v) => self.gen_var_decl(fr, v),
            A::Stmt::Function(f) => self.gen_function_decl(fr, f),
            A::Stmt::Class(c) => self.gen_class_decl(fr, c),
            A::Stmt::Interface(i) => self.gen_interface_decl(fr, i),
            A::Stmt::NamespaceDef {
                name: nd_name,
                value: nd_value,
                ..
            } => self.gen_namespace_decl(fr, nd_name, nd_value.as_ref()),
            _ => Err(err("not a declaration statement")),
        }
    }

    /// `var` declaration: one register per binding with lazy type conversion.
    /// Bare bindings hoisted to the method top already carry the
    /// reference default (`pushbyte 0`, `pushnan`, …), so a no-init
    /// binding whose register pre-exists emits nothing here.
    fn gen_var_decl(&mut self, fr: &mut Frame, v: &A::VarDef) -> Result<()> {
        for b in &v.bindings {
            let existed = fr.locals.contains_key(&b.name);
            let r = fr.declare(&b.name);
            // Remember the declared type for store conversions (no
            // pool interning here; `convert_to_type` interns lazily
            // at the use site in first-use order).
            if let Some(ty) = &b.ty
                && !ty.is_star()
            {
                fr.local_types.insert(b.name.clone(), ty.clone());
            }
            if let Some(e) = &b.init {
                self.gen_value(fr, e)?;
                if let Some(ty) = &b.ty {
                    self.convert_to_type(fr, ty);
                } else {
                    // Untyped (`*`) initializers coerce to Any.
                    fr.op0(OP_COERCE_A, 0);
                }
                fr.setlocal(r);
            } else {
                if existed {
                    continue;
                }
                self.emit_default_to(fr, r, b.ty.as_ref());
            }
        }
        Ok(())
    }

    /// Default for a bare `var` slot (no initializer) into register `r`,
    /// mirroring `CodeGenerator.StoreDefaultValue`: `int` → `pushbyte 0`,
    /// `uint` → `pushbyte 0` + `convert_u`, `Boolean` → `pushfalse`,
    /// `Number` → `pushnan`, `String` → `pushnull` + `coerce_s`, `void` →
    /// `pushundefined`, `*` → `pushundefined` + `coerce_a`, anything else
    /// nullable → `pushnull` + `coerce <mn>`.
    fn emit_default_to(&mut self, fr: &mut Frame, r: u32, ty: Option<&A::TypeExpression>) {
        let Some(t) = ty else {
            fr.op0(OP_PUSHUNDEFINED, 1);
            fr.op0(OP_COERCE_A, 0);
            fr.setlocal(r);
            return;
        };
        if t.is_star() {
            fr.op0(OP_PUSHUNDEFINED, 1);
            fr.op0(OP_COERCE_A, 0);
            fr.setlocal(r);
            return;
        }
        match t.base.as_str() {
            "int" => {
                fr.asm.u8(OP_PUSHBYTE);
                fr.asm.u8(0);
                fr.sd(1);
                fr.setlocal(r);
            }
            "uint" => {
                fr.asm.u8(OP_PUSHBYTE);
                fr.asm.u8(0);
                fr.sd(1);
                fr.op0(OP_CONVERT_U, 0);
                fr.setlocal(r);
            }
            "Boolean" => {
                fr.op0(OP_PUSHFALSE, 1);
                fr.setlocal(r);
            }
            "Number" | "double" => {
                fr.op0(OP_PUSHNAN, 1);
                fr.setlocal(r);
            }
            "String" => {
                fr.op0(OP_PUSHNULL, 1);
                fr.op0(OP_COERCE_S, 0);
                fr.setlocal(r);
            }
            "void" => {
                fr.op0(OP_PUSHUNDEFINED, 1);
                fr.setlocal(r);
            }
            _ => {
                fr.op0(OP_PUSHNULL, 1);
                let mn = self.type_to_mn(t);
                if mn != 0 {
                    fr.op1(OP_COERCE, mn, 0);
                }
                fr.setlocal(r);
            }
        }
    }

    /// Reference method-entry defaults for every hoisted bare binding,
    /// in slot order (before `constructsuper` and the body statements).
    pub(in crate::emitter) fn emit_hoisted_defaults(
        &mut self,
        fr: &mut Frame,
        hoisted: &[HoistedVar],
    ) {
        for h in hoisted {
            // `for`-initializer bindings always default at entry (their
            // initializer re-runs as an assignment at loop entry);
            // statement bindings only when they lack an initializer.
            if h.has_init && !h.force_default {
                continue;
            }
            if let Some(&r) = fr.locals.get(&h.name) {
                self.emit_default_to(fr, r, h.ty.as_ref());
            }
        }
    }

    /// Pre-assign registers for every hoisted `var` slot in source order
    /// (first declaration wins), so later temps (`for-in` index/object)
    /// land after all locals like the reference slots do.
    pub(in crate::emitter) fn declare_hoisted(fr: &mut Frame, hoisted: &[HoistedVar]) {
        for h in hoisted {
            if fr.locals.contains_key(&h.name) {
                continue;
            }
            fr.declare(&h.name);
            if let Some(ty) = &h.ty
                && !ty.is_star()
            {
                fr.local_types.insert(h.name.clone(), ty.clone());
            }
        }
    }

    /// Nested function declaration: reuse the pre-built method or build inline.
    fn gen_function_decl(&mut self, fr: &mut Frame, f: &A::FunctionDef) -> Result<()> {
        let scope = fr.init_scope;
        let region = self.region_path();
        let key = nested_key(&region, f);
        // Reuse the pre-built nested method when the pre-pass saw
        // this declaration (reference order); otherwise build inline.
        let mi = match fr.take_pending(key.as_ref()) {
            Some(mi) => mi,
            None => self.emit_function(f, key.as_deref(), scope)?,
        };
        let fname = f.name.clone().unwrap_or_default();
        if fname.is_empty() {
            fr.op1(OP_NEWFUNCTION, mi, 1);
            fr.op0(OP_POP, -1);
        } else if fr.needs_activation {
            // A named nested function under an activation lives in an
            // activation slot: `getscopeobject act; newfunction; coerce
            // Function; setslot id`. The activation is local scope 1
            // (`this` is local scope 0). The trait name is package-internal
            // to the enclosing package.
            let id = fr.act_slots;
            fr.act_slots += 1;
            let ty = self.qname_public("Function");
            let pkg = self
                .cur_class
                .as_ref()
                .map_or_else(String::new, |c| c.pkg_uri.clone());
            let pkg_s = self.pool.string(&pkg);
            let internal = self.pool.namespace(C_PACKAGE_INTERNAL_NS, pkg_s);
            let name = self.pool.qname(internal, &fname);
            fr.act_traits.push(TraitRec {
                name_idx: name,
                kind: TRAIT_SLOT,
                method_flags: 0,
                data1: id,
                data2: ty,
                vindex: 0,
                vkind: 0,
                // Activation traits carry no metadata in the
                // reference (nested-function annotations never reach
                // the metadata table).
                metadata: None,
            });
            fr.op1(OP_GETSCOPEOBJECT, 1, 1);
            fr.op1(OP_NEWFUNCTION, mi, 1);
            fr.op1(OP_COERCE, ty, 0);
            fr.op1(OP_SETSLOT, id, -2);
        } else {
            let r = fr.declare(&fname);
            fr.op1(OP_NEWFUNCTION, mi, 1);
            fr.setlocal(r);
        }
        Ok(())
    }

    /// Nested class declaration (public namespace for nested names).
    fn gen_class_decl(&mut self, fr: &mut Frame, c: &A::ClassDef) -> Result<()> {
        // Nested classes use the public namespace (see module docs).
        let (ci, _) = self.emit_class(c, "")?;
        let base = c.base.as_ref().map(|t| self.type_to_mn(t));
        let base = match base {
            Some(mn) => mn,
            None => self.qname_public("Object"),
        };
        self.gen_multiname_value(fr, base)?;
        for it in &c.interfaces {
            let mn = self.type_to_mn(it);
            self.gen_multiname_value(fr, mn)?;
        }
        let n = c.interfaces.len() as u32;
        fr.op1(OP_NEWCLASS, ci, -(n as i32));
        if c.name.is_empty() {
            fr.op0(OP_POP, -1);
        } else {
            let r = fr.declare(&c.name);
            fr.setlocal(r);
        }
        Ok(())
    }

    /// Nested interface declaration.
    fn gen_interface_decl(&mut self, fr: &mut Frame, i: &A::InterfaceDef) -> Result<()> {
        let (ci, _) = self.emit_interface(i, "")?;
        let obj = self.qname_public("Object");
        self.gen_multiname_value(fr, obj)?;
        fr.op1(OP_NEWCLASS, ci, 0);
        let r = fr.declare(&i.name);
        fr.setlocal(r);
        Ok(())
    }

    /// Namespace definition: declare the register and build the value.
    fn gen_namespace_decl(
        &mut self,
        fr: &mut Frame,
        name: &str,
        value: Option<&A::Expr>,
    ) -> Result<()> {
        let r = fr.declare(name);
        self.gen_namespace_value(fr, value)?;
        fr.setlocal(r);
        Ok(())
    }
}
