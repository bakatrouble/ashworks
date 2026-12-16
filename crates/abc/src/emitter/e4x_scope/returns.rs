//! Method-call return-type resolution: builtin prototype tables,
//! same-file declared returns, and harvested library-interface returns.

use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// Declared return type of a same-file method/getter on `ty_base`
    /// (walking same-file bases); slot/const members keep their slot
    /// type. Mirrors [`Self::known_member_type`] for call results.
    pub(super) fn known_method_return(
        &self,
        ty_base: &str,
        name: &str,
    ) -> Option<A::TypeExpression> {
        use super::super::{TRAIT_GETTER, TRAIT_METHOD};
        let (pkg, short) = self.resolve_type_name(ty_base);
        let mut cur = if pkg.is_empty() {
            short.clone()
        } else {
            format!("{pkg}.{short}")
        };
        let mut seen = std::collections::HashSet::new();
        loop {
            if !seen.insert(cur.clone()) {
                return None;
            }
            if let Some(members) = self.same_file_members.get(&cur)
                && let Some(m) = members.iter().find(|m| m.name == name)
            {
                return if matches!(m.kind, TRAIT_METHOD | TRAIT_GETTER) {
                    m.ret.clone()
                } else {
                    m.ty.clone()
                };
            }
            match self.same_file_bases.get(&cur) {
                Some(Some(base)) => cur = base.clone(),
                _ => return None,
            }
        }
    }

    /// Declared return type of a compiled-library interface method
    /// (harvested member returns, walking base interfaces).
    pub(super) fn library_method_return(
        &self,
        ty_base: &str,
        name: &str,
        span: asc_frontend::lexer::Span,
    ) -> Option<A::TypeExpression> {
        let (pkg, short) = self.resolve_type_name(ty_base);
        let dotted = if pkg.is_empty() {
            short
        } else {
            format!("{pkg}.{short}")
        };
        let ret = self.chain_src?.library_member_return(&dotted, name)?;
        Some(A::TypeExpression::simple(ret, span))
    }

    /// Return-type base name for a builtin-class prototype method call
    /// (`String.split` → `Array`, `Array.join` → `String`, …); `None`
    /// when the method is not a known builtin prototype method.
    #[allow(
        clippy::match_same_arms,
        reason = "arms mirror the reference type-name tables per shape"
    )]
    pub(super) fn builtin_method_return(
        ty: &A::TypeExpression,
        method: &str,
    ) -> Option<&'static str> {
        let result = match (ty.base.as_str(), method) {
            ("String", "split" | "match") => "Array",
            (
                "String",
                "charAt" | "concat" | "replace" | "slice" | "substr" | "substring"
                | "toLocaleLowerCase" | "toLocaleUpperCase" | "toLowerCase" | "toString"
                | "toUpperCase" | "valueOf",
            ) => "String",
            ("String", "indexOf" | "lastIndexOf" | "charCodeAt" | "localeCompare" | "search") => {
                "int"
            }
            ("Array", "concat" | "slice" | "splice" | "sort" | "sortOn" | "reverse") => "Array",
            ("Array", "join" | "toString" | "toLocaleString") => "String",
            ("Array", "indexOf" | "lastIndexOf") => "int",
            ("Array", "push" | "unshift") => "uint",
            ("Array", "pop" | "shift") => "*",
            ("Vector", "concat" | "slice" | "splice" | "sort" | "sortOn" | "reverse") => "Vector",
            ("Vector", "join" | "toString" | "toLocaleString") => "String",
            ("Vector", "indexOf" | "lastIndexOf") => "int",
            ("Vector", "push" | "unshift") => "uint",
            ("Vector", "pop" | "shift" | "removeAt") => "*",
            ("Date", "getTime" | "valueOf") => "Number",
            (
                "Date",
                "getDate" | "getDay" | "getFullYear" | "getHours" | "getMilliseconds"
                | "getMinutes" | "getMonth" | "getSeconds" | "getTimezoneOffset" | "getUTCFullYear"
                | "getUTCHours" | "getUTCMilliseconds" | "getUTCSeconds",
            ) => "int",
            (
                "Date",
                "toDateString" | "toLocaleDateString" | "toLocaleString" | "toLocaleTimeString"
                | "toString" | "toTimeString" | "toUTCString",
            ) => "String",
            ("RegExp", "exec") => "Array",
            ("RegExp", "test") => "Boolean",
            (
                "Number",
                "toExponential" | "toFixed" | "toLocaleString" | "toPrecision" | "toString",
            ) => "String",
            ("Number", "valueOf") => "Number",
            ("Boolean", "toString") => "String",
            ("Boolean", "valueOf") => "Boolean",
            ("int", "toString" | "toLocaleString") => "String",
            ("int", "valueOf") => "int",
            ("uint", "toString" | "toLocaleString") => "String",
            ("uint", "valueOf") => "uint",
            _ => return None,
        };
        Some(result)
    }
}
