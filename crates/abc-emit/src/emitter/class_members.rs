//! Class member helpers: own/inherited resolution, member methods and explicit iinits.

use super::functions::qualify_debug;
use super::namespaces::qualify_pkg;
use super::{MemberDecl, Result, TRAIT_GETTER, TRAIT_METHOD, TRAIT_SETTER};
use abc_core::constant_pool::{
    C_EXPLICIT_NS, C_NAMESPACE, C_PACKAGE_INTERNAL_NS, C_PRIVATE_NS, C_PROTECTED_NS,
    C_STATIC_PROTECTED_NS, Multiname as Mn,
};
use asc_parser::ast as A;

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

    /// Whether a member's value type is declared `int` (typed increments
    /// use `increment_i`/`decrement_i` for these): a slot/const storage
    /// type, or a getter's return type — the `[Bindable]` var shape,
    /// where the name carries an accessor pair and no slot type.
    /// Compiled-library members fall back to the harvested chain type.
    pub(super) fn member_is_int(&self, name: &str, span: asc_parser::lexer::Span) -> bool {
        fn decl_is_int(m: &MemberDecl) -> bool {
            let ty = if m.kind == TRAIT_GETTER {
                m.ret.as_ref()
            } else if m.kind == TRAIT_METHOD || m.kind == TRAIT_SETTER {
                None
            } else {
                m.ty.as_ref()
            };
            ty.is_some_and(|t| t.base == "int" && t.args.is_empty() && !t.is_star())
        }
        if self
            .cur_members
            .iter()
            .any(|m| m.name == name && decl_is_int(m))
        {
            return true;
        }
        if self.own_member(name).is_some() {
            return false;
        }
        if let Some(cur) = self.cur_class.as_ref() {
            for dotted in cur.chain.iter().rev() {
                let Some(members) = self.same_file_members.get(dotted) else {
                    continue;
                };
                let mut found = false;
                for m in members.iter().filter(|m| m.name == name) {
                    if m.attrs.iter().any(|a| a == "private") {
                        continue;
                    }
                    found = true;
                    if decl_is_int(m) {
                        return true;
                    }
                }
                if found {
                    return false;
                }
            }
        }
        self.external_cur_member_type(name, span)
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
                    .multiname(abc_core::constant_pool::Multiname::QName { ns, name: n })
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
        use abc_core::constant_pool::Multiname as Mn;
        let qname = flex_ids::QName::parse_dotted(dotted);
        let (pkg, short) = (qname.package().as_str(), qname.local().as_str());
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

    /// Compiled-library member of the current class or one of its bases:
    /// defining dotted name, declared return/slot type and the namespace
    /// of the declaring trait. Nearest declaration wins. `None` when the
    /// driver attached no library member data.
    pub(super) fn external_member(&self, name: &str) -> Option<(String, String, String, u8)> {
        let src = self.chain_src?;
        let cur = self.cur_class.as_ref()?;
        let own = qualify_pkg(&cur.pkg_uri, &cur.short);
        for dotted in std::iter::once(&own).chain(cur.chain.iter().rev()) {
            if let Some((ret, uri, kind)) = src.library_member_info(dotted, name) {
                return Some((dotted.clone(), ret, uri, kind));
            }
        }
        None
    }

    /// QName of a compiled-library member from its harvested trait
    /// namespace, so an inherited protected member resolves to the
    /// declaring class's protected namespace (CodeGenerator's
    /// `node.ref.getImmutableNamespaces()`).
    pub(super) fn library_member_mn(&mut self, uri: &str, kind: u8, name: &str) -> u32 {
        let s = self.pool.string(uri);
        let ns = match kind {
            C_NAMESPACE => self.pool.namespace(C_NAMESPACE, s),
            C_PACKAGE_INTERNAL_NS => self.pool.namespace(C_PACKAGE_INTERNAL_NS, s),
            C_PROTECTED_NS => self.pool.namespace(C_PROTECTED_NS, s),
            C_STATIC_PROTECTED_NS => self.pool.namespace(C_STATIC_PROTECTED_NS, s),
            C_EXPLICIT_NS => self.pool.namespace(C_EXPLICIT_NS, s),
            C_PRIVATE_NS => self.pool.namespace(C_PRIVATE_NS, s),
            _ => self
                .pool
                .namespace(abc_core::constant_pool::C_PACKAGE_NS, s),
        };
        let n = self.pool.string(name);
        self.pool.multiname(Mn::QName { ns, name: n })
    }

    /// Store shape for a member inherited from a compiled-library base:
    /// the declaring class's namespace (`getImmutableNamespaces()`) and
    /// `initproperty` (`is_constinit` in CodeGenerator/SetExpression).
    pub(super) fn external_store_shape(&mut self, name: &str) -> Option<super::StoreShape> {
        let (_, _, uri, kind) = self.external_member(name)?;
        // `-strict=false`: no slot promotion for library-inherited
        // members either — the store resolves over the scope set.
        let mn = match self.nostrict_ident_mn(name) {
            Some(mn) => mn,
            None => self.library_member_mn(&uri, kind, name),
        };
        Some(super::StoreShape::ScopeInit(mn))
    }

    /// Declared type of a compiled-library member (instance or static)
    /// on `ty_base`, used to suppress a redundant boolean conversion in
    /// test position (`CodeGenerator.evaluate(CoerceNode)`).
    pub(super) fn library_member_type(
        &self,
        ty_base: &str,
        name: &str,
        span: asc_parser::lexer::Span,
    ) -> Option<A::TypeExpression> {
        let (pkg, short) = self.resolve_type_name(ty_base);
        let dotted = qualify_pkg(&pkg, &short);
        let (ret, _, _) = self.chain_src?.library_member_info(&dotted, name)?;
        Some(A::TypeExpression::simple(ret, span))
    }

    /// Call target for a bare `name(...)`: the multiname plus whether to
    /// use the `this`-call shape. Own instance methods (in instance
    /// context, directly in the method body) and inherited methods call
    /// via `this`; statics, globals and nested closures resolve via
    /// scope search. Inside a nested function the instance scope is no
    /// longer the enclosing scope, so the reference emits
    /// `findpropstrict` + `callproperty` instead of loading `this`
    /// (`CodeGenerator.java:534-544`, the `LoadThis` guard in
    /// `MemberExpression` evaluation). `None` for non-method globals.
    pub(super) fn bare_call_target(&mut self, name: &str) -> Option<(u32, bool)> {
        // `-strict=false`: no slot promotion, so even own/inherited
        // bare calls resolve over the scope set (the `this`-call
        // shape itself is unchanged).
        let nostrict = self.nostrict_ident_mn(name);
        if let Some(m) = self.own_member(name) {
            if !matches!(m.kind, TRAIT_METHOD | TRAIT_GETTER | TRAIT_SETTER) {
                let mn = nostrict.unwrap_or_else(|| self.own_mn(&m));
                return Some((mn, false));
            }
            let mn = nostrict.unwrap_or_else(|| self.own_mn(&m));
            return Some((mn, !self.cur_static && !m.is_static && self.fn_depth == 0));
        }
        if let Some((dotted, m)) = self.chain_member(name) {
            if !matches!(m.kind, TRAIT_METHOD | TRAIT_GETTER | TRAIT_SETTER) {
                let mn = nostrict.unwrap_or_else(|| self.inherited_mn(&dotted, &m));
                return Some((mn, false));
            }
            let mn = nostrict.unwrap_or_else(|| self.inherited_mn(&dotted, &m));
            return Some((mn, !self.cur_static && !m.is_static && self.fn_depth == 0));
        }
        None
    }

    /// Current debug region path (`Owner/outer/inner`): the non-empty
    /// region stack joined with `/`. Empty at the top level of a
    /// default-package script. A colon-qualified class segment
    /// (`pkg:Class`, the reference class debug name from
    /// `FlowAnalyzer`'s `debugName` over the package region) supersedes
    /// the bare package segment pushed before it, mirroring the
    /// reference stack where each push replaces the region wholesale.
    pub(super) fn region_path(&self) -> String {
        let mut out = String::new();
        for seg in self.regions.iter().filter(|s| !s.is_empty()) {
            if out.is_empty()
                || (seg.starts_with(out.as_str()) && seg[out.len()..].starts_with(':'))
            {
                out.clone_from(seg);
            } else {
                out.push('/');
                out.push_str(seg);
            }
        }
        out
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
