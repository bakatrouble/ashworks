//! Declaration statements: `var` (with hoisted defaults), nested
//! functions/classes/interfaces and namespace definitions.

use super::super::frame::{ActSlot, Frame};
use super::super::functions::nested_key;
use super::super::scan::HoistedVar;
use super::super::{EmitError, Result};
use ash_abc_core::op::{
    OP_COERCE, OP_COERCE_A, OP_COERCE_S, OP_CONVERT_U, OP_GETSCOPEOBJECT, OP_NEWCLASS,
    OP_NEWFUNCTION, OP_POP, OP_PUSHBYTE, OP_PUSHFALSE, OP_PUSHNAN, OP_PUSHNULL, OP_PUSHUNDEFINED,
    OP_SETSLOT,
};
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Declaration statements: `var`, nested functions/classes/interfaces
    /// and namespace definitions.
    pub(super) fn gen_decl_stmt(&mut self, fr: &mut Frame, stmt: &A::Stmt) -> Result<()> {
        match &stmt.kind {
            A::StmtKind::Var(v) => self.gen_var_decl(fr, v),
            A::StmtKind::Function(f) => self.gen_function_decl(fr, f),
            A::StmtKind::Class(c) => self.gen_class_decl(fr, c),
            A::StmtKind::Interface(i) => self.gen_interface_decl(fr, i),
            A::StmtKind::NamespaceDef {
                name: nd_name,
                value: nd_value,
                ..
            } => self.gen_namespace_decl(fr, nd_name, nd_value.as_ref()),
            _ => Err(EmitError::NotDeclarationStatement),
        }
    }

    /// `var` declaration: one register per binding with lazy type conversion.
    /// Bare bindings hoisted to the method top already carry the
    /// reference default (`pushbyte 0`, `pushnan`, …), so a no-init
    /// binding whose register pre-exists emits nothing here.
    fn gen_var_decl(&mut self, fr: &mut Frame, v: &A::VarDef) -> Result<()> {
        for b in &v.bindings {
            // Activation slots: object-first store (`getscopeobject` under
            // the value), never a register.
            if let Some(&slot) = fr.act_slot_map.get(&b.name) {
                if let Some(ty) = &b.ty
                    && !ty.is_star()
                {
                    fr.local_types.insert(b.name, ty.clone());
                }
                if let Some(e) = &b.init {
                    fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
                    let expected = b.ty.clone().unwrap_or_else(|| Self::star_ty(e));
                    self.gen_value_expected(fr, e, Some(expected))?;
                    if let Some(ty) = &b.ty {
                        self.convert_to_type(fr, ty);
                    } else {
                        fr.op0(OP_COERCE_A, 0);
                    }
                    fr.op1(OP_SETSLOT, slot, -2);
                }
                // Bare bindings already defaulted at entry (hoisted pass).
                continue;
            }
            let existed = fr.locals.contains_key(&b.name);
            let r = fr.declare(&b.name);
            // Remember the declared type for store conversions (no
            // pool interning here; `convert_to_type` interns lazily
            // at the use site in first-use order).
            if let Some(ty) = &b.ty
                && !ty.is_star()
            {
                fr.local_types.insert(b.name, ty.clone());
            }
            if let Some(e) = &b.init {
                let expected = b.ty.clone().unwrap_or_else(|| Self::star_ty(e));
                self.gen_value_expected(fr, e, Some(expected))?;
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
    fn emit_default_to(&mut self, fr: &mut Frame, r: u32, ty: Option<&A::TypeRef>) {
        self.push_default_value(fr, ty);
        fr.setlocal(r);
    }

    /// Push the reference default value for a typed slot (no store):
    /// `int` → `pushbyte 0`, `uint` → `pushbyte 0` + `convert_u`,
    /// `Boolean` → `pushfalse`, `Number` → `pushnan`, `String` →
    /// `pushnull` + `coerce_s`, `void` → `pushundefined`, `*` →
    /// `pushundefined` + `coerce_a`, anything else nullable →
    /// `pushnull` + `coerce <mn>`.
    pub(in crate::emitter) fn push_default_value(
        &mut self,
        fr: &mut Frame,
        ty: Option<&A::TypeRef>,
    ) {
        let Some(t) = ty else {
            fr.op0(OP_PUSHUNDEFINED, 1);
            fr.op0(OP_COERCE_A, 0);
            return;
        };
        if t.is_star() {
            fr.op0(OP_PUSHUNDEFINED, 1);
            fr.op0(OP_COERCE_A, 0);
            return;
        }
        match t.head().as_str() {
            "int" => {
                fr.dbg_before_op(OP_PUSHBYTE);
                fr.asm.u8(OP_PUSHBYTE);
                fr.asm.u8(0);
                fr.sd(1);
            }
            "uint" => {
                fr.dbg_before_op(OP_PUSHBYTE);
                fr.asm.u8(OP_PUSHBYTE);
                fr.asm.u8(0);
                fr.sd(1);
                fr.op0(OP_CONVERT_U, 0);
            }
            "Boolean" => {
                fr.op0(OP_PUSHFALSE, 1);
            }
            "Number" | "double" => {
                fr.op0(OP_PUSHNAN, 1);
            }
            "String" => {
                fr.op0(OP_PUSHNULL, 1);
                fr.op0(OP_COERCE_S, 0);
            }
            "void" => {
                fr.op0(OP_PUSHUNDEFINED, 1);
            }
            _ => {
                fr.op0(OP_PUSHNULL, 1);
                let mn = self.type_to_mn(t);
                if mn != 0 {
                    fr.op1(OP_COERCE, mn, 0);
                }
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
                // Already bound (parameter): the register exists, but
                // an untyped parameter slot still adopts the first
                // typed redeclaration's typeref (slot-global
                // final typeref), so seed it when the parameter pass
                // left no type behind.
                if !fr.local_types.contains_key(&h.name)
                    && let Some(ty) = &h.ty
                    && !ty.is_star()
                {
                    fr.local_types.insert(h.name, ty.clone());
                }
                continue;
            }
            fr.declare(&h.name);
            if let Some(ty) = &h.ty
                && !ty.is_star()
            {
                fr.local_types.insert(h.name, ty.clone());
            }
        }
    }

    /// Nested function declaration: reuse the pre-built method or build inline.
    fn gen_function_decl(&mut self, fr: &mut Frame, f: &A::FunctionDef) -> Result<()> {
        // Definition-site depth (see `gen_function_value`): enclosing
        // `with`/`catch` bodies add one captured scope each.
        let scope = fr.init_scope + fr.with_depth + fr.catch_depth;
        let region = self.region_path();
        let key = nested_key(&region, f);
        // Reuse the pre-built nested method when the pre-pass saw
        // this declaration (reference order); otherwise build inline.
        let mi = if let Some(mi) = fr.take_pending(key.as_ref()) {
            mi
        } else {
            // Lazy build inside a body: the declaration is nested
            // by definition (no `this` prologue), exactly as the
            // prebuild path runs nested emits under `fn_depth`.
            self.fn_depth += 1;
            let r = self.emit_function(f, key.as_deref(), scope, false);
            self.fn_depth -= 1;
            r?
        };
        let fname = f.name.unwrap_or_default();
        if fname.is_empty() {
            fr.op1(OP_NEWFUNCTION, mi, 1);
            // Evaluating the nested function re-dirties the debug file
            // (the reference resets its origin after nested evaluation).
            fr.dbg.file_dirty = true;
            fr.op0(OP_POP, -1);
        } else if fr.needs_activation {
            // A named nested function under an activation lives in an
            // activation slot: `getscopeobject act; newfunction; coerce
            // Function; setslot id`. Slot ids are pre-assigned in
            // declaration order (unmapped names take the next counter
            // slot); body traits are generated at frame finish.
            let id = if let Some(&id) = fr.act_slot_map.get(&fname) {
                id
            } else {
                let id = fr.act_slots;
                fr.act_slots += 1;
                fr.act_slot_map.insert(fname, id);
                fr.act_slot_list.push(ActSlot {
                    name: fname,
                    ty: None,
                    is_fn: true,
                    is_rest: false,
                });
                id
            };
            let ty = self.qname_public("Function");
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.op1(OP_NEWFUNCTION, mi, 1);
            // Evaluating the nested function re-dirties the debug file
            // (the reference resets its origin after nested evaluation).
            fr.dbg.file_dirty = true;
            fr.op1(OP_COERCE, ty, 0);
            fr.op1(OP_SETSLOT, id, -2);
        } else {
            let r = fr.declare(&fname);
            fr.op1(OP_NEWFUNCTION, mi, 1);
            // Evaluating the nested function re-dirties the debug file
            // (the reference resets its origin after nested evaluation).
            fr.dbg.file_dirty = true;
            fr.setlocal(r);
        }
        Ok(())
    }

    /// Nested class declaration (public namespace for nested names).
    fn gen_class_decl(&mut self, fr: &mut Frame, c: &A::ClassDef) -> Result<()> {
        // Nested classes use the public namespace (see module docs).
        let (ci, _) = self.emit_class(c, "")?;
        let base = c.base.as_ref().map(|t| self.super_to_mn(t, ""));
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
