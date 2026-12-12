//! Activation objects: slot allocation for frames that need activation
//! (nested functions, `with`, `try`), entry defaults, parameter copies,
//! body traits and captured-variable resolution for nested closures.
//! Mirrors ASC `ActivationBuilder` slots plus `CodeGenerator`'s
//! `StoreDefaultValue` / argument-copy passes: params and vars become
//! activation slots (`getscopeobject <act_depth>; getslot/setslot id`),
//! never registers.

use super::frame::{ActSlot, Frame};
use super::scan::HoistedVar;
use super::{TRAIT_SLOT, TraitRec};
use crate::constant_pool::C_PACKAGE_INTERNAL_NS;
use crate::op::{OP_FINDPROPSTRICT, OP_GETPROPERTY, OP_GETSCOPEOBJECT, OP_GETSLOT, OP_SETSLOT};
use asc_frontend::ast as A;
use std::collections::HashSet;

impl super::Emitter<'_> {
    /// Pre-assign activation slots (params first, then declarations in
    /// source order) and record declared types for store conversions.
    pub(super) fn setup_act_slots(fr: &mut Frame, params: &[A::Param], body: &[A::Stmt]) {
        let slots = super::act_slots::collect_act_slots(params, body);
        for (i, s) in slots.iter().enumerate() {
            fr.act_slot_map.insert(s.name.clone(), i as u32 + 1);
            if !s.is_fn
                && let Some(ty) = &s.ty
                && !ty.is_star()
            {
                fr.local_types.insert(s.name.clone(), ty.clone());
            }
        }
        fr.act_slots = slots.len() as u32 + 1;
        fr.act_slot_list = slots;
    }

    /// Declared names (with types and fn-decl flags) of a function, for
    /// the capture stack.
    pub(super) fn declared_names(
        params: &[A::Param],
        body: &[A::Stmt],
    ) -> Vec<(String, Option<A::TypeExpression>, bool)> {
        super::act_slots::collect_act_slots(params, body)
            .into_iter()
            .map(|s| (s.name, if s.is_fn { None } else { s.ty }, s.is_fn))
            .collect()
    }

    /// Entry defaults for activation slots needing init (bare, in-flow,
    /// captured by a nested function, or touched by an E4X filter), in
    /// slot order, before `constructsuper` and the parameter copy.
    pub(super) fn emit_act_defaults(
        &mut self,
        fr: &mut Frame,
        hoisted: &[HoistedVar],
        captured: &HashSet<String>,
    ) {
        for h in hoisted {
            let needs = !h.has_init || h.force_default || captured.contains(&h.name);
            if !needs {
                continue;
            }
            if let Some(&slot) = fr.act_slot_map.get(&h.name) {
                fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
                self.push_default_value(fr, h.ty.as_ref());
                fr.op1(OP_SETSLOT, slot, -2);
            }
        }
    }

    /// Copy parameter registers into their activation slots at entry.
    pub(super) fn emit_act_param_copy(fr: &mut Frame, nparams: u32) {
        for i in 0..nparams {
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.getlocal(i + 1);
            fr.op1(OP_SETSLOT, i + 1, -2);
        }
    }

    /// Load an activation slot (`getscopeobject act; getslot id`).
    pub(super) fn act_load(fr: &mut Frame, slot: u32) {
        fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
        fr.op1(OP_GETSLOT, slot, 0);
    }

    /// Body traits for every activation slot (slot order), mirroring
    /// ASC `FinishTraits` at `FinishMethod` time: internal-package
    /// names, declared types (`0` for untyped).
    pub(super) fn act_traits_for(&mut self, slots: &[ActSlot]) -> Vec<TraitRec> {
        let pkg = self
            .cur_class
            .as_ref()
            .map_or_else(String::new, |c| c.pkg_uri.clone());
        let pkg_s = self.pool.string(&pkg);
        let internal = self.pool.namespace(C_PACKAGE_INTERNAL_NS, pkg_s);
        let mut out = Vec::with_capacity(slots.len());
        for (i, s) in slots.iter().enumerate() {
            let name = self.pool.qname(internal, &s.name);
            let ty = if s.is_fn {
                self.qname_public("Function")
            } else {
                match &s.ty {
                    Some(t) => self.type_to_mn(t),
                    None => 0,
                }
            };
            out.push(TraitRec {
                name_idx: name,
                kind: TRAIT_SLOT,
                method_flags: 0,
                data1: i as u32 + 1,
                data2: ty,
                vindex: 0,
                vkind: 0,
                metadata: None,
            });
        }
        out
    }

    /// Captured variable from an enclosing frame: `(declared type,
    /// is_fn_decl)`, or `None` when the name is not captured. The
    /// innermost frame is the current one and is skipped.
    pub(super) fn captured_var(&self, name: &str) -> Option<(Option<A::TypeExpression>, bool)> {
        let frames = self.cap_scopes.len();
        for scope in self.cap_scopes[..frames.saturating_sub(1)].iter().rev() {
            if let Some((_, ty, is_fn)) = scope.iter().find(|(n, _, _)| n == name) {
                return Some((ty.clone(), *is_fn));
            }
        }
        None
    }

    /// Package-internal QName for a captured/bare name in this package.
    pub(super) fn internal_qname(&mut self, name: &str) -> u32 {
        let pkg = self
            .cur_class
            .as_ref()
            .map_or_else(String::new, |c| c.pkg_uri.clone());
        let pkg_s = self.pool.string(&pkg);
        let internal = self.pool.namespace(C_PACKAGE_INTERNAL_NS, pkg_s);
        self.pool.qname(internal, name)
    }

    /// Load a captured variable: `findpropstrict` + `getproperty` over
    /// the internal name (the reference unoptimized shape; the peephole
    /// optimizer fuses the pair to a single `getlex`).
    pub(super) fn gen_captured_load(&mut self, fr: &mut Frame, name: &str) {
        let mn = self.internal_qname(name);
        fr.op1(OP_FINDPROPSTRICT, mn, 1);
        fr.op1(OP_GETPROPERTY, mn, 0);
    }

    /// Whether `name` is an `int` activation slot of this frame.
    pub(super) fn act_slot_is_int(fr: &Frame, name: &str) -> bool {
        fr.act_slot_list
            .iter()
            .find(|s| s.name == name)
            .and_then(|s| s.ty.as_ref())
            .is_some_and(|t| t.base == "int" && t.args.is_empty() && !t.is_star())
    }
}

/// All entry-default names for one activation frame: captured by a
/// nested function, touched by an E4X filter, or referenced inside a
/// `try` (exception flow can bypass the initializer assignment).
pub(super) fn act_defaults_needed(body: &[A::Stmt], declared: &HashSet<String>) -> HashSet<String> {
    let mut out = super::capture::captured_var_names(body, declared);
    out.extend(super::act_defaults_scan::filter_default_names(
        body, declared,
    ));
    out.extend(super::act_defaults_scan::try_default_names(body, declared));
    out
}
