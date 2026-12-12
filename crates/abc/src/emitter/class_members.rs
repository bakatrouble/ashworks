//! Class member helpers: own/inherited resolution, member methods and explicit iinits.

use super::functions::qualify_debug;
use super::{MemberDecl, Result, TRAIT_GETTER, TRAIT_METHOD, TRAIT_SETTER, split_dotted};
use crate::constant_pool::C_PACKAGE_INTERNAL_NS;
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Own member declaration by name (cloned; callers intern after).
    pub(super) fn own_member(&self, name: &str) -> Option<MemberDecl> {
        self.cur_members.iter().find(|m| m.name == name).cloned()
    }

    /// Declared type of a slot/const member (own or inherited), if known.
    /// Methods and classes carry no storage type (`None`).
    pub(super) fn member_type(&self, name: &str) -> Option<A::TypeExpression> {
        if let Some(m) = self.own_member(name) {
            return m.ty.clone();
        }
        self.chain_member(name).and_then(|(_, m)| m.ty.clone())
    }

    /// Whether a slot/const member is declared `int` (typed increments
    /// use `increment_i`/`decrement_i` for these).
    pub(super) fn member_is_int(&self, name: &str) -> bool {
        self.member_type(name)
            .is_some_and(|t| t.base == "int" && t.args.is_empty() && !t.is_star())
    }

    /// Multiname for an own member (namespace from its own attrs). Falls
    /// back to the public namespace outside a class. Property-lookup
    /// order (name first, like `FindProperty`); trait records keep the
    /// namespace-first shape via `class_ns_of` + `pool.qname` directly.
    pub(super) fn own_mn(&mut self, m: &MemberDecl) -> u32 {
        match self.cur_class.clone() {
            Some(cur) => {
                let n = self.pool.string(&m.name);
                let ns = self.member_ns_of(&m.attrs, &cur.pkg_uri, &cur.short, cur.private_ns);
                self.pool
                    .multiname(crate::constant_pool::Multiname::QName { ns, name: n })
            }
            None => self.prop_mn(&m.name, false),
        }
    }

    /// Inherited member: walk the base chain (nearest base first) through
    /// the same-file member index. Returns the defining dotted name and
    /// decl. Private members never inherit.
    pub(super) fn chain_member(&self, name: &str) -> Option<(String, MemberDecl)> {
        let cur = self.cur_class.as_ref()?;
        for dotted in cur.chain.iter().rev() {
            if let Some(members) = self.same_file_members.get(dotted)
                && let Some(m) = members
                    .iter()
                    .find(|m| m.name == name && !m.attrs.iter().any(|a| a == "private"))
            {
                return Some((dotted.clone(), m.clone()));
            }
        }
        None
    }

    /// Multiname for an inherited member (defining class's namespace).
    /// Property-lookup order (name first, like `FindProperty`).
    pub(super) fn inherited_mn(&mut self, dotted: &str, m: &MemberDecl) -> u32 {
        use crate::constant_pool::Multiname as Mn;
        let (pkg, short) = split_dotted(dotted);
        let has = |n: &str| m.attrs.iter().any(|a| a == n);
        let n = self.pool.string(&m.name);
        let ns = if has("private") {
            // Unreachable (privates don't inherit); safe fallback.
            self.pool.package_ns(pkg)
        } else if has("protected") || has("static_protected") {
            self.prot_ns_of(pkg, short)
        } else if has("internal") {
            let s = self.pool.string(pkg);
            self.pool.namespace(C_PACKAGE_INTERNAL_NS, s)
        } else if has("public") {
            self.pool.public_ns()
        } else {
            // Unannotated member: default internal visibility.
            let s = self.pool.string(pkg);
            self.pool.namespace(C_PACKAGE_INTERNAL_NS, s)
        };
        self.pool.multiname(Mn::QName { ns, name: n })
    }

    /// Call target for a bare `name(...)`: the multiname plus whether to
    /// use the `this`-call shape. Own instance methods (in instance
    /// context) and inherited methods call via `this`; statics and
    /// globals resolve via scope search. `None` for non-method globals.
    pub(super) fn bare_call_target(&mut self, name: &str) -> Option<(u32, bool)> {
        if let Some(m) = self.own_member(name) {
            if !matches!(m.kind, TRAIT_METHOD | TRAIT_GETTER | TRAIT_SETTER) {
                let mn = self.own_mn(&m);
                return Some((mn, false));
            }
            let mn = self.own_mn(&m);
            return Some((mn, !self.cur_static && !m.is_static));
        }
        if let Some((dotted, m)) = self.chain_member(name) {
            if !matches!(m.kind, TRAIT_METHOD | TRAIT_GETTER | TRAIT_SETTER) {
                let mn = self.inherited_mn(&dotted, &m);
                return Some((mn, false));
            }
            let mn = self.inherited_mn(&dotted, &m);
            return Some((mn, !self.cur_static && !m.is_static));
        }
        None
    }

    /// Current debug region path (`Owner/outer/inner`): the non-empty
    /// region stack joined with `/`. Empty at the top level of a
    /// default-package script.
    pub(super) fn region_path(&self) -> String {
        self.regions
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("/")
    }

    /// Reserve, build and record one class member method; returns the method
    /// index. Debug name is `{region}/{ns:}{name}[/get|/set]`. Static
    /// members enter with `cinit` scope, instance members with method scope.
    pub(super) fn build_member_method(
        &mut self,
        f: &A::FunctionDef,
        chain_len: u32,
    ) -> Result<u32> {
        let fname = f.name.clone().unwrap_or_default();
        let region = self.region_path();
        let dbg = qualify_debug(
            &region,
            self.member_ns_part(&f.attrs, None).as_deref(),
            &fname,
            f.is_getter,
            f.is_setter,
        );
        let is_static = f.attrs.iter().any(|a| a == "static");
        let scope = if is_static {
            2 + chain_len
        } else {
            3 + chain_len
        };
        self.emit_function(f, Some(&dbg), scope, false)
    }
}
