//! Scope namespace sets, dynamic receivers and the E4X filter loop.

use super::Result;
use super::frame::Frame;
use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, C_STATIC_PROTECTED_NS, Multiname};
use crate::op::{
    OP_CHECKFILTER, OP_COERCE_A, OP_CONSTRUCT, OP_DUP, OP_HASNEXT2, OP_IFFALSE, OP_IFTRUE, OP_KILL,
    OP_NEXTVALUE, OP_POP, OP_POPSCOPE, OP_PUSHBYTE, OP_PUSHSTRING, OP_PUSHWITH, OP_SETPROPERTY,
};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Scope namespace set for dynamic member access inside a class
    /// (ASC `used_namespaces`): builtin, the always-open public
    /// namespace, the current package pair, the class private/protected
    /// namespaces, then ancestors' static-protected namespaces
    /// (alphabetical, `Object` excluded). `None` outside a class.
    pub(super) fn e4x_scope_ns_set(&mut self) -> Option<u32> {
        self.e4x_scope_ns_set_inner(false)
    }

    pub(super) fn e4x_scope_ns_set_inner(&mut self, include_vec: bool) -> Option<u32> {
        let cur = self.cur_class.as_ref()?;
        let pkg_uri = cur.pkg_uri.clone();
        let short = cur.short.clone();
        let private_ns = cur.private_ns;
        let chain = cur.chain.clone();
        let builtin_uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
        let builtin = self.pool.namespace(C_NAMESPACE, builtin_uri);
        let mut set = vec![builtin];
        set.push(self.pool.package_ns(""));
        if include_vec {
            set.push(self.pool.package_ns("__AS3__.vec"));
        }
        if !pkg_uri.is_empty() {
            set.push(self.pool.package_ns(&pkg_uri));
        }
        let internal_name = self.pool.string(&pkg_uri);
        set.push(self.pool.namespace(C_PACKAGE_INTERNAL_NS, internal_name));
        // The scope set carries both private namespaces from the
        // reference `used_namespaces`: the file-internal one and the
        // class's own. They are distinct pool entries (both surface as
        // `(private, 0)` after the merge).
        let file_priv = self.file_private_ns();
        set.push(file_priv);
        set.push(private_ns);
        let prot = self.prot_ns_of(&pkg_uri, &short);
        set.push(prot);
        let mut uris: Vec<String> = Vec::new();
        let self_uri = if pkg_uri.is_empty() {
            short.clone()
        } else {
            format!("{pkg_uri}:{short}")
        };
        uris.push(self_uri);
        for ancestor in &chain {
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
        uris.sort();
        uris.dedup();
        for uri in uris {
            let s = self.pool.string(&uri);
            set.push(self.pool.namespace(C_STATIC_PROTECTED_NS, s));
        }
        Some(self.pool.ns_set(&set))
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

    /// Late-name (`MultinameL`) multiname over the scope set inside a
    /// class, else the public-only set (script level).
    pub(super) fn late_scope_mn(&mut self) -> u32 {
        if let Some(set) = self.e4x_scope_ns_set() {
            self.pool.multiname(Multiname::MultinameL { ns_set: set })
        } else {
            let pns = self.pool.public_ns();
            let set = self.pool.ns_set(&[pns]);
            self.pool.multiname(Multiname::MultinameL { ns_set: set })
        }
    }

    /// Whether a member access on `base` resolves dynamically (scope-set
    /// multiname) rather than to a declared trait: `XML`/`XMLList` and
    /// plain `Object` receivers always; `dynamic`-class receivers when
    /// the member is not declared on the class (same-file or other-unit
    /// chain).
    pub(super) fn receiver_is_dynamic(&self, fr: &Frame, base: &A::Expr, name: &str) -> bool {
        let ty = match &base.kind {
            A::ExprKind::Ident(id) => {
                fr.local_types
                    .get(id)
                    .cloned()
                    .or_else(|| match self.captured_var(id) {
                        Some((Some(t), _)) => Some(t),
                        _ => None,
                    })
            }
            A::ExprKind::Xml { .. } => {
                return true;
            }
            _ => return false,
        };
        let Some(ty) = ty else { return false };
        match ty.base.as_str() {
            "XML" | "XMLList" | "Object" => ty.args.is_empty(),
            _ => {
                let (pkg, short) = self.resolve_type_name(&ty.base.clone());
                let dotted = if pkg.is_empty() {
                    short.clone()
                } else {
                    format!("{pkg}.{short}")
                };
                let is_dynamic = self.dynamic_classes.contains(&dotted)
                    || self.ext_classes.dynamic.contains(&dotted)
                    || self.ext_classes.dynamic.contains(&short);
                is_dynamic
                    && !self.class_has_member(&dotted, name)
                    && !self.class_has_member(&short, name)
            }
        }
    }

    /// Whether a class declares `name`: same-file members first, then the
    /// driver-supplied other-unit table, walking printed bases through
    /// both indexes (cycle-guarded).
    pub(super) fn class_has_member(&self, dotted: &str, name: &str) -> bool {
        let mut cur = dotted.to_string();
        let mut seen = std::collections::HashSet::new();
        loop {
            if !seen.insert(cur.clone()) {
                return false;
            }
            if self
                .same_file_members
                .get(&cur)
                .is_some_and(|ms| ms.iter().any(|m| m.name == name))
            {
                return true;
            }
            if self
                .ext_classes
                .members
                .get(&cur)
                .is_some_and(|ms| ms.contains(name))
            {
                return true;
            }
            let next = if let Some(base) = self.same_file_bases.get(&cur) {
                base.clone()
            } else {
                self.ext_classes.bases.get(&cur).cloned().flatten()
            };
            match next {
                Some(base) => cur = base,
                None => return false,
            }
        }
    }

    /// Dynamic (scope-set) multiname for `base.name`, or `None` when the
    /// access resolves statically.
    pub(super) fn dynamic_prop_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> Option<u32> {
        if fr.filter_depth > 0 || self.receiver_is_dynamic(fr, base, name) {
            return self.scope_set_mn(name, false);
        }
        None
    }

    /// Builtin-namespace QName for known `Array`/`Vector` prototype
    /// methods called on an `Array`- or `Vector`-typed receiver (the
    /// reference resolves them in
    /// `http://adobe.com/AS3/2006/builtin`). Receiver types come from
    /// locals, captured vars, or own/inherited field declarations
    /// (bare or `this.`-qualified).
    pub(super) fn array_builtin_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> Option<u32> {
        const ARRAY_METHODS: [&str; 19] = [
            "concat",
            "hasOwnProperty",
            "indexOf",
            "isPrototypeOf",
            "join",
            "lastIndexOf",
            "pop",
            "propertyIsEnumerable",
            "push",
            "reverse",
            "shift",
            "slice",
            "sort",
            "sortOn",
            "splice",
            "toLocaleString",
            "toString",
            "unshift",
            "valueOf",
        ];
        if !ARRAY_METHODS.contains(&name) {
            return None;
        }
        let ty = match &base.kind {
            A::ExprKind::Ident(id) => {
                if let Some(t) = fr.local_types.get(id) {
                    t.clone()
                } else if let Some((Some(t), _)) = self.captured_var(id) {
                    t
                } else if fr.locals.contains_key(id) || fr.act_slot_map.contains_key(id) {
                    return None;
                } else {
                    self.member_type(id)?
                }
            }
            A::ExprKind::Member {
                base: inner,
                selector,
            } if matches!(inner.kind, A::ExprKind::This | A::ExprKind::Super) => {
                let A::SelectorKind::Name(field) = &selector.kind else {
                    return None;
                };
                self.member_type(field)?
            }
            _ => return None,
        };
        let is_array = ty.base == "Array" && ty.args.is_empty();
        let is_vector = ty.base == "Vector" || ty.base.ends_with(".Vector");
        if !is_array && !is_vector {
            return None;
        }
        let uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
        let ns = self.pool.namespace(C_NAMESPACE, uri);
        let n = self.pool.string(name);
        Some(self.pool.multiname(Multiname::QName { ns, name: n }))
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
