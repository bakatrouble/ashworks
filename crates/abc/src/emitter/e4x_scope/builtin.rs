//! Builtin-class member multinames and class-member lookup.

use super::super::frame::Frame;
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
}
