//! Function-receiver resolution for `apply`/`call` and bare `Vector`
//! lookup multinames over the scope namespace set.

use super::frame::Frame;
use super::namespaces::qualify_pkg;
use super::{MemberDecl, TRAIT_GETTER, TRAIT_METHOD};
use abc_core::constant_pool::{C_NAMESPACE, Multiname};
use asc_parser::ast as A;

/// Which receiver lookup produced a [`RecvLookup`] (test-only
/// dual-run trace, FLEX-341 S1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecvKind {
    /// `receiver_declared_type` result (normalized qualified print;
    /// `None` = unknown or `*`).
    Declared,
    /// `receiver_is_function` result (`is_function` field).
    IsFunction,
    /// `branch_type_name` ident arm result (head print in
    /// `declared`; `None` = unknown).
    Branch,
}

/// One traced receiver lookup on an `Ident` expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecvLookup {
    pub node: A::NodeId,
    pub name: String,
    pub kind: RecvKind,
    pub declared: Option<String>,
    pub is_function: bool,
}

impl super::Emitter<'_> {
    /// Record one receiver lookup when the trace is on (test-only
    /// dual-run infrastructure; behavior-neutral when off).
    pub(super) fn trace_recv(&self, rec: RecvLookup) {
        if self.trace_lookups.get() {
            self.lookup_log.borrow_mut().push(rec);
        }
    }

    /// Enable or disable the receiver-lookup trace (see
    /// [`Emitter::take_lookup_log`]).
    pub fn set_trace_lookups(&mut self, on: bool) {
        self.trace_lookups.set(on);
    }

    /// Drain the receiver-lookup trace recorded so far.
    pub fn take_lookup_log(&mut self) -> Vec<RecvLookup> {
        std::mem::take(&mut *self.lookup_log.borrow_mut())
    }
}

impl super::Emitter<'_> {
    /// Scope-set multiname for a bare `Vector` lookup: the scope set
    /// with `Package("__AS3__.vec")` appended last (the reference's
    /// `Vector` value lookup order, verified against `-optimize=false`
    /// dumps; the merge optimizer canonicalizes sets afterwards).
    pub(super) fn vector_scope_mn(&mut self) -> Option<u32> {
        let mut ids = self.scope_ns_ids()?;
        let vec_ns = self.pool.package_ns("__AS3__.vec");
        if !ids.contains(&vec_ns) {
            ids.push(vec_ns);
        }
        let set = self.pool.ns_set(&ids);
        let n = self.pool.string("Vector");
        Some(self.pool.multiname(Multiname::Multiname {
            name: n,
            ns_set: set,
        }))
    }

    /// Builtin-namespace QName (`apply`/`call` on Function values).
    pub(super) fn builtin_qname(&mut self, name: &str) -> u32 {
        let n = self.pool.string(name);
        let uri = self.pool.string("http://adobe.com/AS3/2006/builtin");
        let ns = self.pool.namespace(C_NAMESPACE, uri);
        self.pool.multiname(Multiname::QName { ns, name: n })
    }

    /// Whether `base` has static type `Function` for `apply`/`call`
    /// resolution: a Function-typed local, a method reached via
    /// `this`/`super`/implicit-this or via a class name (static
    /// method), a Function-typed own field, a function literal, or a
    /// `Function` coercion.
    pub(super) fn receiver_is_function(&self, fr: &Frame, base: &A::Expr) -> bool {
        fn member_is_fn(m: &MemberDecl) -> bool {
            m.kind == TRAIT_METHOD
                || m.kind == TRAIT_GETTER
                || m.ty.as_ref().is_some_and(|t| t.is_name("Function"))
        }
        let result = match &base.kind {
            A::ExprKind::Function(_) => true,
            A::ExprKind::Coerce { target, .. } => target.is_name("Function"),
            A::ExprKind::Ident(id) => {
                if fr
                    .local_types
                    .get(id)
                    .is_some_and(|t| t.is_name("Function"))
                {
                    true
                } else if fr.locals.contains_key(id) || fr.act_slot_map.contains_key(id) {
                    false
                } else {
                    match self
                        .own_member(id)
                        .or_else(|| self.chain_member(id).map(|(_, m)| m))
                    {
                        Some(m) => member_is_fn(&m),
                        None => false,
                    }
                }
            }
            A::ExprKind::Member {
                base: inner,
                selector,
            } => {
                let A::SelectorKind::Name(name) = &selector.kind else {
                    return false;
                };
                match &inner.kind {
                    A::ExprKind::Super => true,
                    A::ExprKind::This => match self
                        .own_member(name)
                        .or_else(|| self.chain_member(name).map(|(_, m)| m))
                    {
                        Some(m) => member_is_fn(&m),
                        None => false,
                    },
                    A::ExprKind::Ident(id) => {
                        !fr.locals.contains_key(id)
                            && !fr.act_slot_map.contains_key(id)
                            && self.own_member(id).is_none()
                            && !self.resolve_type_name(id).0.is_empty()
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        if let A::ExprKind::Ident(id) = &base.kind {
            self.trace_recv(RecvLookup {
                node: base.id,
                name: id.as_str().to_string(),
                kind: RecvKind::IsFunction,
                declared: None,
                is_function: result,
            });
        }
        result
    }
}

impl super::Emitter<'_> {
    /// Declared type of an identifier receiver (register local,
    /// activation slot, or captured variable), if known.
    pub(in crate::emitter) fn receiver_declared_type(
        &self,
        fr: &Frame,
        base: &A::Expr,
    ) -> Option<A::TypeRef> {
        let A::ExprKind::Ident(id) = &base.kind else {
            return None;
        };
        let result = fr
            .local_types
            .get(id)
            .cloned()
            .or_else(|| {
                fr.act_slot_list
                    .iter()
                    .find(|s| &s.name == id)
                    .and_then(|s| s.ty.clone())
            })
            .or_else(|| match self.captured_var(id) {
                Some((Some(t), _)) => Some(t),
                _ => None,
            })
            // Bare class member (implicit `this`): its declared value
            // type drives receiver resolution (`_v.push(…)` on a
            // `Vector.<Array>` field, `_m.moduleFactory` on an
            // interface-typed field, `styleManager.initProtoChainRoots()`
            // on an inherited getter).
            .or_else(|| self.member_value_type(id, base.span));
        self.trace_recv(RecvLookup {
            node: base.id,
            name: id.as_str().to_string(),
            kind: RecvKind::Declared,
            declared: result
                .as_ref()
                .filter(|t| !t.is_star())
                .map(A::TypeRef::qualified),
            is_function: false,
        });
        result
    }

    /// Receiver type of a static call `Class.method(…)`: the class name
    /// itself when it names a known type and no local/slot/member type was
    /// recorded for it. The reference resolves such calls through the
    /// declared return of the static method (e.g.
    /// `ResourceManager.getInstance():IResourceManager`, framework
    /// `ResourceManager.as:96`), so the receiver type must be seeded here.
    pub(in crate::emitter) fn static_call_receiver_type(
        &self,
        fr: &Frame,
        base: &A::Expr,
    ) -> Option<A::TypeRef> {
        self.expr_static_type(fr, base)
            .or_else(|| match &base.kind {
                A::ExprKind::Ident(n) if self.is_known_type_name(n) => {
                    Some(A::TypeRef::simple(*n, base.span))
                }
                _ => None,
            })
    }

    /// Declared value type of a bare/`this.` member: a slot/const keeps
    /// its storage type, a getter its return type; methods carry no
    /// value type. Same-file declarations resolve through the member
    /// index; other members walk the current class's base chain
    /// (nearest first, own dotted first) through the harvested
    /// library member returns — the inherited-getter shape the
    /// same-file index cannot see (`spark.components.Application`'s
    /// `styleManager`, whose declared return drives the
    /// interface-namespace operand of calls on it).
    pub(in crate::emitter) fn member_value_type(
        &self,
        name: &str,
        span: asc_parser::lexer::Span,
    ) -> Option<A::TypeRef> {
        if let Some(m) = self.own_member(name) {
            return Self::member_decl_value_type(&m);
        }
        if let Some((_, m)) = self.chain_member(name) {
            return Self::member_decl_value_type(&m);
        }
        self.external_cur_member_type(name, span)
    }

    /// Value type of one same-file member declaration: getter return,
    /// else slot/const storage type; methods/setters have none.
    fn member_decl_value_type(m: &MemberDecl) -> Option<A::TypeRef> {
        if m.kind == TRAIT_GETTER {
            m.ret.clone()
        } else if m.kind == TRAIT_METHOD {
            None
        } else {
            m.ty.clone()
        }
    }

    /// Declared return of `name` harvested for the current class's own
    /// dotted name or any base in its chain (nearest first), as a type
    /// expression. `None` outside a class or when no library row
    /// declares the member.
    pub(in crate::emitter) fn external_cur_member_type(
        &self,
        name: &str,
        span: asc_parser::lexer::Span,
    ) -> Option<A::TypeRef> {
        let src = self.chain_src?;
        let cur = self.cur_class.as_ref()?;
        let own = qualify_pkg(&cur.pkg_uri, &cur.short);
        if let Some(ret) = src.library_member_return(&own, name) {
            return Some(A::TypeRef::simple(ret, span));
        }
        for dotted in cur.chain.iter().rev() {
            if let Some(ret) = src.library_member_return(dotted, name) {
                return Some(A::TypeRef::simple(ret, span));
            }
        }
        None
    }

    /// Whether `name` resolves to a known type (same-file class or
    /// interface, cross-unit census row, or library type candidate):
    /// the conversion-call `Type(expr)` shape.
    pub(in crate::emitter) fn is_known_type_name(&self, name: &str) -> bool {
        let (pkg, short) = self.resolve_type_name(name);
        let cand = qualify_pkg(&pkg, &short);
        self.same_file.contains_key(&short)
            || self.ext_classes.members.contains_key(&cand)
            || self.ext_classes.bases.contains_key(&cand)
            || self.ext_classes.interfaces.contains(&cand)
            || self
                .chain_src
                .is_some_and(|s| s.library_type_candidates(&short).iter().any(|c| c == &cand))
    }
}
