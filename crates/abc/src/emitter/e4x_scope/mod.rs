//! Scope namespace sets, dynamic receivers and the E4X filter loop.

use super::Result;
use super::frame::Frame;
use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, C_STATIC_PROTECTED_NS, Multiname};
use crate::op::{
    OP_CHECKFILTER, OP_COERCE_A, OP_CONSTRUCT, OP_DUP, OP_HASNEXT2, OP_IFFALSE, OP_IFTRUE, OP_KILL,
    OP_NEXTVALUE, OP_POP, OP_POPSCOPE, OP_PUSHBYTE, OP_PUSHSTRING, OP_PUSHWITH, OP_SETPROPERTY,
};
use asc_frontend::ast as A;

mod builtin;
mod dynamic;
mod nostrict;
mod returns;
mod super_mn;
mod types;
mod user_ns;

pub(super) use user_ns::collect_use_namespaces;

impl super::Emitter<'_> {
    /// Private-namespace QName for `OwnClass.member` accesses on the
    /// enclosing class itself (the reference resolves the member in
    /// the class's private namespace); `None` otherwise.
    pub(in crate::emitter) fn own_class_private_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> Option<u32> {
        let base = match &base.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => &items[0],
            _ => base,
        };
        let A::ExprKind::Ident(id) = &base.kind else {
            return None;
        };
        let cur = self.cur_class.as_ref()?;
        if cur.short != *id
            || fr.locals.contains_key(id)
            || fr.act_slot_map.contains_key(id)
            || self.captured_var(id).is_some()
        {
            return None;
        }
        let decl = self.own_member(name)?;
        if !decl.attrs.iter().any(|a| a == "private") {
            return None;
        }
        let n = self.pool.string(name);
        Some(self.pool.multiname(Multiname::QName {
            ns: cur.private_ns,
            name: n,
        }))
    }

    /// Install `body`'s `use namespace` names for scope-set
    /// construction; returns the previous value for restore.
    pub(super) fn enter_fn_user_ns(&mut self, body: &[A::Stmt]) -> Vec<String> {
        std::mem::replace(&mut self.cur_fn_user_ns, collect_use_namespaces(body))
    }

    /// Scope namespace set for dynamic member access inside a class
    /// (ASC `used_namespaces`): builtin, the always-open public
    /// namespace, the current package pair, the class private/protected
    /// namespaces, then ancestors' static-protected namespaces
    /// (alphabetical, `Object` excluded). `None` outside a class.
    pub(super) fn e4x_scope_ns_set(&mut self) -> Option<u32> {
        let ids = self.scope_ns_ids()?;
        Some(self.pool.ns_set(&ids))
    }

    /// `Vector` callee multiname: the scope set plus the `__AS3__.vec`
    /// package namespace (the reference puts `Vector` in a used-namespaces
    /// set carrying `__AS3__.vec` for `Vector.<T>` type references).
    pub(super) fn vector_callee_mn(&mut self) -> u32 {
        let mut ids = match self.scope_ns_ids() {
            Some(ids) => ids,
            None => vec![self.pool.public_ns()],
        };
        let vec_ns = self.pool.package_ns("__AS3__.vec");
        if !ids.contains(&vec_ns) {
            ids.push(vec_ns);
        }
        let set = self.pool.ns_set(&ids);
        let n = self.pool.string("Vector");
        self.pool.multiname(Multiname::Multiname {
            name: n,
            ns_set: set,
        })
    }

    pub(super) fn scope_ns_ids(&mut self) -> Option<Vec<u32>> {
        self.scope_ns_ids_inner(false)
    }

    /// Scope-set ids with the protected entry taken from the direct
    /// superclass (the `super` variant): for an `Object` direct
    /// superclass this is the `Protected("Object")` set the strict
    /// Object-super shape already uses; under `-strict=false` every
    /// named `super` access takes this set (probe-verified).
    pub(super) fn super_scope_ns_ids(&mut self) -> Option<Vec<u32>> {
        self.scope_ns_ids_inner(true)
    }

    /// Protected-namespace entry for a scope set: the enclosing
    /// class's own, or — `super_prot` — the direct superclass's
    /// (`chain` is most-ancestral first, direct base last; an
    /// `Object` direct base yields `Protected("Object")`).
    fn scope_prot_ns(
        &mut self,
        super_prot: bool,
        pkg_uri: &str,
        short: &str,
        chain: &[String],
    ) -> u32 {
        if !super_prot {
            return self.prot_ns_of(pkg_uri, short);
        }
        match chain.last() {
            Some(dotted) => {
                let (pkg, cls) = match dotted.rfind('.') {
                    Some(i) => (&dotted[..i], &dotted[i + 1..]),
                    None => ("", dotted.as_str()),
                };
                let pkg = pkg.to_string();
                let cls = cls.to_string();
                self.prot_ns_of(&pkg, &cls)
            }
            None => self.prot_ns_of("", "Object"),
        }
    }

    fn scope_ns_ids_inner(&mut self, super_prot: bool) -> Option<Vec<u32>> {
        let cur = self.cur_class.as_ref()?;
        let pkg_uri = cur.pkg_uri.clone();
        let short = cur.short.clone();
        let private_ns = cur.private_ns;
        let chain = cur.chain.clone();
        // Segmented order (probe-pinned): `Namespace`-kind entries
        // (builtin + user namespaces with URI values) sorted by URI,
        // then the public package pair, then `PackageInternal`
        // entries (package + user class-def namespaces) sorted by
        // URI, then privates/protected/static-protected below.
        let mut seg1_uris: Vec<String> = vec!["http://adobe.com/AS3/2006/builtin".to_string()];
        let mut seg3_uris: Vec<String> = vec![pkg_uri.clone()];
        let mut seen_names: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for name in cur.user_ns_names.iter().chain(self.cur_fn_user_ns.iter()) {
            if !seen_names.insert(name.as_str()) {
                continue;
            }
            if let Some((kind, uri)) = self.class_ns_def_value(&pkg_uri, &short, name) {
                if kind == C_NAMESPACE {
                    seg1_uris.push(uri);
                } else {
                    seg3_uris.push(uri);
                }
            } else if let Some(uri) = self.namespace_uri_value(name) {
                seg1_uris.push(uri);
            }
        }
        seg1_uris.sort();
        seg1_uris.dedup();
        seg3_uris.sort();
        seg3_uris.dedup();
        // Interning encounter order (probe-pinned against the
        // reference pool): file-private, then the public package
        // pair, then the PackageInternal segment, then the Namespace
        // segment — assembly order below stays segmented regardless.
        let file_priv = self.file_private_ns();
        let pkg_pair: Vec<u32> = {
            let mut v = vec![self.pool.package_ns("")];
            if !pkg_uri.is_empty() {
                v.push(self.pool.package_ns(&pkg_uri));
            }
            v
        };
        let seg3_ids: Vec<u32> = seg3_uris
            .iter()
            .map(|uri| {
                let s = self.pool.string(uri);
                self.pool.namespace(C_PACKAGE_INTERNAL_NS, s)
            })
            .collect();
        let seg1_ids: Vec<u32> = seg1_uris
            .iter()
            .map(|uri| {
                let s = self.pool.string(uri);
                self.pool.namespace(C_NAMESPACE, s)
            })
            .collect();
        let mut set: Vec<u32> = seg1_ids;
        set.extend(pkg_pair);
        self.push_wildcard_packages(&mut set);
        set.extend(seg3_ids);
        // The scope set carries both private namespaces from the
        // reference `used_namespaces`: the file-internal one and the
        // class's own. They are distinct pool entries (both surface as
        // `(private, 0)` after the merge).
        set.push(file_priv);
        set.push(private_ns);
        let prot = self.scope_prot_ns(super_prot, &pkg_uri, &short, &chain);
        set.push(prot);
        let mut uris: Vec<String> = Vec::new();
        let self_uri = if pkg_uri.is_empty() {
            short.clone()
        } else {
            format!("{pkg_uri}:{short}")
        };
        uris.push(self_uri);
        // `chain` is most-ancestral first; the reference interns the
        // segment self-first, then nearest ancestor outward.
        for ancestor in chain.iter().rev() {
            if ancestor == "Object" {
                continue;
            }
            // `flash.display.Sprite` -> `flash.display:Sprite` (only the
            // package/class separator dot becomes a colon).
            let uri = match ancestor.rsplit_once('.') {
                Some((pkg, short)) => format!("{pkg}:{short}"),
                None => ancestor.clone(),
            };
            uris.push(uri);
        }
        // No sort: the reference interns this segment in hierarchy
        // order ([self, superclass, …]) — probe-pinned on the
        // generated SystemManager unit, whose ref pool order is
        // mx.managers:SystemManager before the flash.display chain.
        uris.dedup();
        for uri in uris {
            let s = self.pool.string(&uri);
            set.push(self.pool.namespace(C_STATIC_PROTECTED_NS, s));
        }
        Some(set)
    }

    /// Wildcard-import packages join the scope set (reference
    /// `getScopeList` membership; explicit imports do not).
    fn push_wildcard_packages(&mut self, set: &mut Vec<u32>) {
        let wildcards = self.imports.wildcard_packages.clone();
        for wpkg in &wildcards {
            let id = self.pool.package_ns(wpkg);
            if !set.contains(&id) {
                set.push(id);
            }
        }
    }

    /// Scope-set multiname (`Multiname`, or `MultinameA` for attributes)
    /// for a dynamic property name, when inside a class.
    pub(super) fn scope_set_mn(&mut self, name: &str, is_attr: bool) -> Option<u32> {
        let set = self.e4x_scope_ns_set()?;
        let n = self.pool.string(name);
        Some(self.pool.multiname(if is_attr {
            Multiname::MultinameA {
                name: n,
                ns_set: set,
            }
        } else {
            Multiname::Multiname {
                name: n,
                ns_set: set,
            }
        }))
    }

    /// Any-name (`.*`) multiname over the scope set: name index 0 (the
    /// reference never interns the literal `"*"` for descendants).
    pub(super) fn any_name_scope_mn(&mut self) -> u32 {
        let set = self.e4x_scope_ns_set().unwrap_or_else(|| {
            let pns = self.pool.public_ns();
            self.pool.ns_set(&[pns])
        });
        self.pool.multiname(Multiname::Multiname {
            name: 0,
            ns_set: set,
        })
    }

    /// Late-name (`MultinameL`) multiname over the scope set inside a
    /// class, else the public-only set (script level).
    /// `base[i]` receivers: the reference resolves member calls on
    /// index results over the scope namespace set (the element type
    /// is not tracked), e.g. `watchers[0].updateParent(…)`.
    pub(super) fn receiver_is_index_access(base: &A::Expr) -> bool {
        matches!(
            &base.kind,
            A::ExprKind::Member { selector, .. }
                if matches!(selector.kind, A::SelectorKind::Computed(_))
        )
    }

    pub(super) fn late_scope_mn(&mut self) -> u32 {
        if let Some(set) = self.e4x_scope_ns_set() {
            self.pool.multiname(Multiname::MultinameL { ns_set: set })
        } else {
            let pns = self.pool.public_ns();
            let set = self.pool.ns_set(&[pns]);
            self.pool.multiname(Multiname::MultinameL { ns_set: set })
        }
    }

    /// E4X filter `base.(cond, …)`: the reference `[[CheckFilterOperand]]`
    /// loop — iterate the (checkfilter-wrapped) base list, evaluate the
    /// predicate(s) under `pushwith` per element (earlier conds are
    /// evaluated and discarded), and append matches to a fresh
    /// `XMLList` by late-name store. Temps allocate in reference order
    /// (result, index, source, element, element-scope); emission puts
    /// the index init first, then the source, then the result.
    /// `keep_result` is false in statement position (result killed).
    pub(super) fn gen_filter(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        conds: &[A::Expr],
        keep_result: bool,
    ) -> Result<()> {
        let result = fr.tmp();
        let idx = fr.tmp();
        let src = fr.tmp();
        let elem = fr.tmp();
        let elem_scope = fr.tmp();
        fr.dbg_before_op(OP_PUSHBYTE);
        fr.asm.u8(OP_PUSHBYTE);
        fr.asm.u8(0);
        fr.sd(1);
        fr.setlocal(idx);
        self.gen_value(fr, base)?;
        fr.op0(OP_CHECKFILTER, 0);
        fr.op0(OP_COERCE_A, 0);
        fr.setlocal(src);
        let list_qn = self.qname_public("XMLList");
        Self::emit_getlex(fr, list_qn);
        let empty = self.pool.string("");
        fr.op1(OP_PUSHSTRING, empty, 1);
        fr.op1(OP_CONSTRUCT, 1, -1);
        fr.setlocal(result);
        let l_body = fr.asm.label();
        let l_test = fr.asm.label();
        let l_skip = fr.asm.label();
        fr.jump(l_test);
        fr.asm.bind_emit(l_body);
        fr.getlocal(src);
        fr.getlocal(idx);
        fr.op0(OP_NEXTVALUE, -1);
        fr.setlocal(elem);
        fr.getlocal(elem);
        fr.op0(OP_DUP, 1);
        fr.setlocal(elem_scope);
        fr.op0(OP_PUSHWITH, -1);
        fr.push_scope_extra(1);
        fr.filter_depth += 1;
        let (early, last) = conds.split_at(conds.len().saturating_sub(1));
        for c in early {
            self.gen_value(fr, c)?;
            fr.op0(OP_POP, -1);
        }
        if let [c] = last {
            self.gen_value(fr, c)?;
            fr.filter_depth -= 1;
            fr.br(OP_IFFALSE, l_skip);
        } else {
            fr.filter_depth -= 1;
        }
        fr.getlocal(result);
        fr.getlocal(idx);
        fr.getlocal(elem);
        let mn = self.late_scope_mn();
        fr.op1(OP_SETPROPERTY, mn, -3);
        fr.asm.bind(l_skip);
        fr.op0(OP_POPSCOPE, 0);
        fr.pop_scope_extra(1);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(elem_scope);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(elem);
        fr.asm.bind(l_test);
        fr.op2(OP_HASNEXT2, src, idx, 1);
        fr.br(OP_IFTRUE, l_body);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(src);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(idx);
        if keep_result {
            // No trailing coerce: the reference filter temp is already
            // `XMLList`-typed, so any conversion comes from the consumer
            // (store/member-call), never from the filter expression.
            fr.getlocal(result);
            fr.asm.u8(OP_KILL);
            fr.asm.u30(result);
        } else {
            fr.asm.u8(OP_KILL);
            fr.asm.u30(result);
        }
        fr.free_tmp(elem_scope);
        fr.free_tmp(elem);
        fr.free_tmp(src);
        fr.free_tmp(idx);
        fr.free_tmp(result);
        Ok(())
    }
}
