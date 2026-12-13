//! Builtin-class member multinames and class-member lookup.

use super::super::frame::Frame;
use super::super::namespaces::{dotted_qname, pick_dotted, qualify_pkg};
use crate::constant_pool::{C_NAMESPACE, Multiname};
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// Whether a class declares `name`: same-file members first, then the
    /// driver-supplied other-unit table, walking printed bases through
    /// both indexes (cycle-guarded).
    pub(in crate::emitter) fn class_has_member(&self, dotted: &str, name: &str) -> bool {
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

    /// Builtin-namespace QName for a known prototype *method* of a
    /// builtin-class receiver (`String`, `Array`, `Vector`, `Date`,
    /// `RegExp`, `Number`, `Boolean`, `int`/`uint`): the reference
    /// resolves those members in
    /// `http://adobe.com/AS3/2006/builtin`, while data properties
    /// (`length`, `lastIndex`, …) stay on the public QName. Applies to
    /// loads and calls alike (verified against `-optimize=false`
    /// probes: `s.split` loads and `d.getTime()` calls).
    #[allow(
        clippy::too_many_lines,
        clippy::match_same_arms,
        reason = "per-builtin member tables mirroring the reference resolution sets"
    )]
    pub(in crate::emitter) fn builtin_method_mn(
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
        const VECTOR_METHODS: [&str; 21] = [
            "concat",
            "hasOwnProperty",
            "indexOf",
            "insertAt",
            "isPrototypeOf",
            "join",
            "lastIndexOf",
            "pop",
            "propertyIsEnumerable",
            "push",
            "removeAt",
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
        const STRING_METHODS: [&str; 19] = [
            "charAt",
            "charCodeAt",
            "concat",
            "indexOf",
            "lastIndexOf",
            "localeCompare",
            "match",
            "replace",
            "search",
            "slice",
            "split",
            "substr",
            "substring",
            "toLocaleLowerCase",
            "toLocaleUpperCase",
            "toLowerCase",
            "toString",
            "toUpperCase",
            "valueOf",
        ];
        const DATE_METHODS: [&str; 41] = [
            "getDate",
            "getDay",
            "getFullYear",
            "getHours",
            "getMilliseconds",
            "getMinutes",
            "getMonth",
            "getSeconds",
            "getTime",
            "getTimezoneOffset",
            "getUTCDate",
            "getUTCDay",
            "getUTCFullYear",
            "getUTCHours",
            "getUTCMilliseconds",
            "getUTCMinutes",
            "getUTCMonth",
            "getUTCSeconds",
            "setDate",
            "setFullYear",
            "setHours",
            "setMilliseconds",
            "setMinutes",
            "setMonth",
            "setSeconds",
            "setTime",
            "setUTCDate",
            "setUTCFullYear",
            "setUTCHours",
            "setUTCMilliseconds",
            "setUTCMinutes",
            "setUTCMonth",
            "setUTCSeconds",
            "toDateString",
            "toLocaleDateString",
            "toLocaleString",
            "toLocaleTimeString",
            "toString",
            "toTimeString",
            "toUTCString",
            "valueOf",
        ];
        const REGEXP_METHODS: [&str; 2] = ["exec", "test"];
        const NUMBER_METHODS: [&str; 6] = [
            "toExponential",
            "toFixed",
            "toLocaleString",
            "toPrecision",
            "toString",
            "valueOf",
        ];
        const BOOLEAN_METHODS: [&str; 2] = ["toString", "valueOf"];
        const INT_METHODS: [&str; 3] = ["toLocaleString", "toString", "valueOf"];
        // Static members on the builtin classes themselves
        // (`String.fromCharCode(…)`): the receiver is the class value.
        if let A::ExprKind::Ident(cid) = &base.kind
            && !fr.locals.contains_key(cid)
            && !fr.act_slot_map.contains_key(cid)
            && !fr.local_types.contains_key(cid)
        {
            let statics: &[&str] = match cid.as_str() {
                "String" => &["fromCharCode"],
                "Array" => &["isArray"],
                "Date" => &["parse", "UTC"],
                _ => &[],
            };
            if statics.contains(&name) {
                let uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
                let ns = self.pool.namespace(C_NAMESPACE, uri);
                let n = self.pool.string(name);
                return Some(self.pool.multiname(Multiname::QName { ns, name: n }));
            }
        }
        let ty = self.expr_static_type(fr, base)?;
        let methods: &[&str] = match ty.base.as_str() {
            "Array" if ty.args.is_empty() => &ARRAY_METHODS,
            "Vector" => &VECTOR_METHODS,
            "String" if ty.args.is_empty() => &STRING_METHODS,
            "Date" if ty.args.is_empty() => &DATE_METHODS,
            "RegExp" if ty.args.is_empty() => &REGEXP_METHODS,
            "Number" if ty.args.is_empty() => &NUMBER_METHODS,
            "Boolean" if ty.args.is_empty() => &BOOLEAN_METHODS,
            "int" | "uint" if ty.args.is_empty() => &INT_METHODS,
            _ => return None,
        };
        if !methods.contains(&name) {
            return None;
        }
        let uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
        let ns = self.pool.namespace(C_NAMESPACE, uri);
        let n = self.pool.string(name);
        Some(self.pool.multiname(Multiname::QName { ns, name: n }))
    }

    /// Interface-namespace QName for a member access on an
    /// interface-typed receiver (`x.setName(…)` / `x.name` load and
    /// store on `x:IFoo`): the reference resolves the member in the
    /// namespace of the interface that *declares* it
    /// (`Namespace("<pkg>:<Iface>")`, or `Namespace("<Iface>")` in the
    /// default package), walking base interfaces for inherited
    /// members. `None` when the receiver type is not a known
    /// interface or the interface hierarchy does not declare the
    /// member (the caller keeps the builtin/dynamic/public shape).
    pub(in crate::emitter) fn interface_member_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> Option<u32> {
        let ty = self.expr_static_type(fr, base)?;
        if ty.base.is_empty() || !ty.args.is_empty() {
            return None;
        }
        let dotted = self.receiver_interface_dotted(&ty.base)?;
        let declaring = self.declaring_interface(&dotted, name)?;
        let (pkg, short) = match declaring.rfind('.') {
            Some(i) => (&declaring[..i], &declaring[i + 1..]),
            None => ("", declaring.as_str()),
        };
        let uri = if pkg.is_empty() {
            short.to_string()
        } else {
            format!("{pkg}:{short}")
        };
        let uri = self.pool.string(&uri);
        let ns = self.pool.namespace(C_NAMESPACE, uri);
        let n = self.pool.string(name);
        Some(self.pool.multiname(Multiname::QName { ns, name: n }))
    }

    /// Member multiname for a store/delete/increment target:
    /// interface-namespace QName, else dynamic scope-set, else the
    /// public QName.
    pub(in crate::emitter) fn member_prop_mn(
        &mut self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> u32 {
        // Own-class receiver (`Main.x` / `(Main).x` inside `Main`): a
        // private member resolves in the class's private namespace.
        if let Some(mn) = self.own_class_private_mn(fr, base, name) {
            return mn;
        }
        self.interface_member_mn(fr, base, name)
            .or_else(|| self.dynamic_prop_mn(fr, base, name))
            .unwrap_or_else(|| self.prop_mn(name, false))
    }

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

    /// Dotted name of the receiver's declared type when it names a
    /// known interface (same-file, same-compilation, or compiled
    /// library), else `None`.
    fn receiver_interface_dotted(&self, ty_base: &str) -> Option<String> {
        let (pkg, short) = self.resolve_type_name(ty_base);
        let cand = qualify_pkg(&pkg, &short);
        if self.is_known_interface(&cand) {
            return Some(cand);
        }
        self.iface_by_short(&short, &self.imports.package)
    }

    fn is_known_interface(&self, dotted: &str) -> bool {
        self.same_file_interfaces.contains(dotted)
            || self.ext_classes.interfaces.contains(dotted)
            || self
                .chain_src
                .is_some_and(|src| src.is_library_interface(dotted))
    }

    /// Known interface by short name: package `prefer_pkg` wins, else
    /// the unique same-compilation/library candidate.
    fn iface_by_short(&self, short: &str, prefer_pkg: &str) -> Option<String> {
        let mut cands: Vec<String> = self
            .ext_classes
            .interfaces
            .iter()
            .filter(|d| d.rsplit('.').next() == Some(short))
            .cloned()
            .collect();
        if let Some(src) = self.chain_src {
            cands.extend(src.library_interface_candidates(short));
        }
        cands.sort();
        cands.dedup();
        pick_dotted(cands, prefer_pkg, short)
    }

    /// The interface in `start`'s hierarchy that declares `name`
    /// (own declarations first, then base interfaces in declaration
    /// order), when any.
    fn declaring_interface(&self, start: &str, name: &str) -> Option<String> {
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![start.to_string()];
        while let Some(node) = stack.pop() {
            if !seen.insert(node.clone()) {
                continue;
            }
            if self.iface_declares(&node, name) {
                return Some(node);
            }
            for b in self.iface_bases_of(&node).into_iter().rev() {
                stack.push(b);
            }
        }
        None
    }

    fn iface_declares(&self, dotted: &str, name: &str) -> bool {
        self.same_file_members
            .get(dotted)
            .is_some_and(|ms| ms.iter().any(|m| m.name == name))
            || self
                .ext_classes
                .members
                .get(dotted)
                .is_some_and(|ms| ms.contains(name))
            || self
                .chain_src
                .is_some_and(|src| src.library_interface_declares(dotted, name))
    }

    /// Direct base interfaces of `dotted`, resolved to dotted names.
    fn iface_bases_of(&self, dotted: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(raws) = self.same_file_iface_bases.get(dotted) {
            out.extend(raws.iter().map(|r| self.resolve_iface_base(r, dotted)));
        }
        if let Some(raws) = self.ext_classes.iface_bases.get(dotted) {
            out.extend(raws.iter().map(|r| self.resolve_iface_base(r, dotted)));
        }
        if let Some(src) = self.chain_src {
            out.extend(src.library_interface_bases(dotted));
        }
        out
    }

    /// Resolve one printed interface base to dotted form: dotted text
    /// passes through (`:` → `.`), a bare name qualifies against the
    /// same-file index in the declaring interface's package, else the
    /// unique known interface of that short name.
    fn resolve_iface_base(&self, raw: &str, node: &str) -> String {
        let head = raw.split_once(".<").map_or(raw, |(h, _)| h);
        if head.contains(['.', ':']) {
            return head.replace(':', ".");
        }
        let node_pkg = node.rsplit_once('.').map_or("", |(p, _)| p);
        let resolved = dotted_qname(head, node_pkg, &self.same_file);
        if self.is_known_interface(&resolved) {
            return resolved;
        }
        self.iface_by_short(head, node_pkg).unwrap_or(resolved)
    }
}
