//! Semantics: Call checking, receiver links, and lowering.

use super::core::{ChainLink, Receiver, ReceiverLink, Resolver, Use, UseKind};
use super::deps::DefinitionCatalog;
use super::symbols::{BindingKind, ItemInfo, ScopeId};
use ash_asc_parser::ast::{QNameRef, TypeRef};

use crate::type_lattice::short_name;
use crate::typed::builtin_calls::builtin_kind;
use crate::typed::{CallKind, CallSite, ClassCatalog, Lowering, VarType};
use std::collections::HashSet;

impl Resolver {
    /// Classify a bare-name receiver at check time, when every binding
    /// exists (forward references included).
    pub(crate) fn local_receiver_link(&self, scope: ScopeId, name: &str) -> Option<ReceiverLink> {
        let (_, kind) = self.binding_scope_of(scope, name)?;
        match kind {
            BindingKind::Class | BindingKind::Interface => Some(ReceiverLink::Class(
                QNameRef::single(ash_ids::Symbol::intern(name)),
            )),
            BindingKind::Import { path, .. } => {
                if self.import_ok(ash_asc_parser::ast::ImportPath::parse(&path), None) {
                    // The imported name itself is the class under test
                    // (`Utils.check()` checks the `Utils` class members).
                    // A broken import contributes nothing: dynamic.
                    Some(ReceiverLink::Class(QNameRef::single(
                        ash_ids::Symbol::intern(short_name(&path)),
                    )))
                } else {
                    Some(ReceiverLink::Dynamic)
                }
            }
            BindingKind::Var | BindingKind::Const | BindingKind::Param => {
                let ty = self.static_type_of(scope, ash_ids::Symbol::intern(name));
                if ty.is_any() || ty.is_void() {
                    Some(ReceiverLink::Dynamic)
                } else {
                    Some(ReceiverLink::Type(ty))
                }
            }
            BindingKind::Function | BindingKind::Namespace | BindingKind::Builtin => {
                Some(ReceiverLink::Dynamic)
            }
        }
    }

    /// One chain step: member names plus parent links (a class's `extends`
    /// base, an interface's `extends` list).
    pub(crate) fn link_of_item(info: &ItemInfo) -> ChainLink {
        ChainLink {
            members: info
                .sorted_member_names()
                .into_iter()
                .map(|n| ash_ids::Symbol::intern(&n))
                .collect(),
            parents: info
                .base
                .clone()
                .map_or_default(|b| vec![b])
                .into_iter()
                .chain(info.bases.iter().cloned())
                .collect(),
        }
    }

    /// Same-file chain link for `short` (class or interface), if defined in
    /// the use's own file (same-name entries across files can overwrite
    /// each other, so only the use's file is trustworthy).
    pub(crate) fn local_link(&self, short: &str, scope: ScopeId, file: usize) -> Option<ChainLink> {
        self.find_class_in_file(short, scope, file)
            .map(Self::link_of_item)
    }

    /// Cross-unit chain link for `short` (dotted or simple) via the shared
    /// tables: lexical resolution first (imports, scope package,
    /// wildcards — see `catalog_view`), then any package.
    pub(crate) fn shared_link(
        &self,
        short: &str,
        scope: ScopeId,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<ChainLink> {
        let classes = classes?;
        let view = self.catalog_view(short, scope, classes)?;
        Some(ChainLink {
            members: view
                .members
                .into_iter()
                .map(|n| ash_ids::Symbol::intern(&n))
                .collect(),
            parents: view
                .base
                .map_or_default(|b| vec![b])
                .into_iter()
                .chain(view.interfaces)
                .map(|b| TypeRef::from_printed(&b, ash_asc_parser::lexer::Span::default()))
                .collect(),
        })
    }

    /// Statically-known receiver type name for one call use, if the
    /// reference would consider it statically typed: `this` (the enclosing
    /// class), class bindings and explicit imports (the class name), and
    /// `var`/`param`/`const` bindings with a declared or flow-narrowed type
    /// (the type's short name). Dynamic receivers (`*`, untyped, function
    /// values, broken imports, `with`/filter bodies) yield `None` — the
    /// lowering must emit the dynamic call shape there.
    pub(crate) fn static_receiver_name(&self, use_: &Use) -> Option<String> {
        match &use_.receiver {
            None
            | Some(
                Receiver::Member { .. }
                | Receiver::Cast(_)
                | Receiver::StaticClass(_)
                | Receiver::Super { .. },
            ) => None,
            Some(Receiver::This { class_name, .. }) => Some(class_name.as_str().to_string()),
            Some(Receiver::Class(name)) => Some(name.dotted()),
            Some(Receiver::Local { scope, name }) => {
                match self.local_receiver_link(*scope, name.as_str()) {
                    Some(ReceiverLink::Class(qname)) => Some(qname.dotted()),
                    Some(ReceiverLink::Type(ty)) => {
                        if ty.is_any() || ty.is_void() {
                            None
                        } else {
                            ty.last_segment().map(|s| s.as_str().to_string())
                        }
                    }
                    _ => None,
                }
            }
        }
    }

    /// Structured receiver type for [`crate::typed::CallSite::receiver_ty`]:
    /// the written receiver type behind [`Self::static_receiver_name`]
    /// (full dotted/applied form where the string view keeps only the
    /// short name).
    pub(crate) fn static_receiver_ty(&self, use_: &Use) -> Option<TypeRef> {
        match &use_.receiver {
            None
            | Some(
                Receiver::Member { .. }
                | Receiver::Cast(_)
                | Receiver::StaticClass(_)
                | Receiver::Super { .. },
            ) => None,
            Some(Receiver::This { class_name, .. }) => {
                Some(TypeRef::named(QNameRef::single(*class_name), use_.span))
            }
            Some(Receiver::Class(name)) => Some(TypeRef::named(name.clone(), use_.span)),
            Some(Receiver::Local { scope, name }) => {
                match self.local_receiver_link(*scope, name.as_str()) {
                    Some(ReceiverLink::Class(qname)) => Some(TypeRef::named(qname, use_.span)),
                    Some(ReceiverLink::Type(ty)) => {
                        if ty.is_any() || ty.is_void() {
                            None
                        } else {
                            Some(ty)
                        }
                    }
                    _ => None,
                }
            }
        }
    }

    /// Typed facts for the `flex-as3` lowering (see [`crate::typed`]): every
    /// call site with its statically-known receiver type and resolved QName,
    /// plus every variable/parameter binding with its declared and
    /// flow-narrowed types. Takes the same cross-unit tables as
    /// [`Resolver::finish_with_catalog`] so staged siblings resolve.
    #[must_use]
    pub fn lowering(
        &self,
        catalog: Option<&dyn DefinitionCatalog>,
        _classes: Option<&dyn ClassCatalog>,
    ) -> Lowering {
        let mut order: Vec<usize> = (0..self.uses.len()).collect();
        order.sort_by_key(|&i| {
            let u = &self.uses[i];
            (u.file, u.span.line, u.span.column)
        });
        let mut calls = Vec::with_capacity(self.uses.len());
        for i in order {
            let use_ = &self.uses[i];
            let kind = match use_.kind {
                UseKind::BareCall => CallKind::Bare,
                UseKind::NewCall => CallKind::New,
                UseKind::MethodCall => CallKind::Method,
                _ => continue,
            };
            let receiver_static = if kind == CallKind::Method {
                self.static_receiver_name(use_)
            } else {
                None
            };
            let receiver_ty = if kind == CallKind::Method {
                self.static_receiver_ty(use_)
            } else {
                None
            };
            let resolved_qname = match kind {
                CallKind::Bare | CallKind::New => {
                    self.resolve_bare(&use_.path, use_.scope, catalog)
                }
                CallKind::Method => None,
            };
            let resolved = resolved_qname.as_deref().map(ash_ids::QName::parse_any);
            // a bare call whose innermost binding is the
            // global builtin binding publishes its intrinsic kind;
            // shadowed (local/member/top-level) callees stay `None`.
            let builtin = if kind == CallKind::Bare
                && matches!(
                    self.binding_scope_of(use_.scope, &use_.path),
                    Some((_, BindingKind::Builtin))
                ) {
                builtin_kind(&use_.path)
            } else {
                None
            };
            calls.push(CallSite {
                file: self.files[use_.file].clone(),
                name: use_.path.clone(),
                span: use_.span,
                kind,
                receiver_ty,
                receiver_static,
                resolved,
                resolved_qname,
                builtin,
            });
        }
        let mut vars = Vec::with_capacity(self.var_order.len());
        for (file, scope, name) in &self.var_order {
            let declared_ty = self
                .decl_types
                .get(&(*scope, *name))
                .cloned()
                .unwrap_or_else(|| TypeRef::any(ash_asc_parser::lexer::Span::default()));
            let flow_ty = self
                .flow_types
                .get(&(*scope, *name))
                .cloned()
                .unwrap_or_else(|| declared_ty.clone());
            vars.push(VarType {
                file: self.files[*file].clone(),
                name: name.to_string(),
                declared: declared_ty.head(),
                flow: flow_ty.head(),
                declared_ty,
                flow_ty,
            });
        }
        Lowering {
            calls,
            vars,
            imports: self.import_facts(),
            classes: self.class_facts(),
            namespaces: self.namespace_facts(),
            referenced: self.referenced_names(),
            ident_uses: self.ident_uses(),
        }
    }

    /// Bare `x` / `f(…)` in a class: resolve through the enclosing instance
    /// chain and succeed only when the member is actually found. Unlike
    /// `this.` receivers (silent on unknown links), bare names stay
    /// strict: an unresolvable bare load is `kError_UndefinedProperty`,
    /// an unresolvable bare call `kError_Strict_PlainUndefinedMethod`.
    /// Player members (`message` on an `Error` subclass, `dispatchEvent`
    /// on an `EventDispatcher` subclass) are found through the SWC member
    /// tables, so valid code stays silent while genuinely unknown names
    /// still error — even when the base itself lives off-path.
    pub(crate) fn bare_member_found(
        &self,
        use_: &Use,
        class_name: &str,
        classes: Option<&dyn ClassCatalog>,
    ) -> bool {
        self.bare_named_member_found(&use_.path, use_.scope, use_.file, class_name, classes)
    }

    /// [`Self::bare_member_found`] against the use's enclosing class
    /// (bare loads/calls inside a class body).
    pub(crate) fn enclosing_bare_member_found(
        &self,
        use_: &Use,
        classes: Option<&dyn ClassCatalog>,
    ) -> bool {
        self.enclosing_class(use_.scope)
            .is_some_and(|class| self.bare_member_found(use_, &class, classes))
    }

    /// Dotted-load variant: the head segment names an enclosing-class
    /// member (`transform.alpha` over an inherited `transform`), so
    /// the chain is a member-access chain on that member's value,
    /// not a package path — the dotted-package resolution in
    /// `check_use` must not pre-empt the instance-chain lookup.
    pub(crate) fn enclosing_bare_dotted_head_found(
        &self,
        use_: &Use,
        classes: Option<&dyn ClassCatalog>,
    ) -> bool {
        matches!(use_.kind, UseKind::Load | UseKind::CallBase)
            && self.enclosing_class(use_.scope).is_some_and(|class| {
                use_.path.split('.').next().is_some_and(|head| {
                    self.bare_named_member_found(head, use_.scope, use_.file, &class, classes)
                })
            })
    }

    /// [`Self::bare_member_found`] for an explicit member `name` (the
    /// head segment of a dotted load chain, whose remaining segments
    /// are member accesses on the head's value).
    pub(crate) fn bare_named_member_found(
        &self,
        name: &str,
        scope: ScopeId,
        file: usize,
        class_name: &str,
        classes: Option<&dyn ClassCatalog>,
    ) -> bool {
        let mut stack = match self
            .local_link(class_name, scope, file)
            .or_else(|| self.shared_link(class_name, scope, classes))
        {
            Some(first) => vec![first],
            None => return false,
        };
        let mut seen: HashSet<String> = HashSet::new();
        let mut steps = 0;
        while let Some(link) = stack.pop() {
            steps += 1;
            if steps > 256 {
                return false;
            }
            if link.members.iter().any(|m| m.as_str() == name) {
                return true;
            }
            for parent in link.parents {
                let head = parent.head();
                if !seen.insert(head.clone()) {
                    continue;
                }
                let short = parent
                    .last_segment()
                    .map_or_else(|| head.clone(), |s| s.as_str().to_string());
                match self
                    .local_link(&short, scope, file)
                    .or_else(|| self.shared_link(&head, scope, classes))
                {
                    Some(next) => stack.push(next),
                    // Unknown ancestor without a table proving the member:
                    // strict (the reference errors here too once its own
                    // player tables are consulted).
                    None => return false,
                }
            }
        }
        false
    }

    /// Display static-type name for the `through a reference` error: the
    /// simple class name. Bare-name receivers report their resolved static
    /// type (the declared/flow class, or the class binding); dynamic ones
    /// never reach this path (they resolve silently), so `Object` is only
    /// the unknown-receiver fallback.
    pub(crate) fn receiver_type_name(&self, use_: &Use) -> String {
        match &use_.receiver {
            Some(Receiver::This { class_name, .. }) => class_name.as_str().to_string(),
            Some(Receiver::Cast(ty)) => ty
                .last_segment()
                .map_or_else(|| "Object".to_string(), |s| s.as_str().to_string()),
            Some(Receiver::StaticClass(qname)) => qname
                .last()
                .map_or_else(|| "Object".to_string(), |s| s.as_str().to_string()),
            Some(Receiver::Class(name)) => name.dotted(),
            Some(Receiver::Local { scope, name }) => {
                match self.local_receiver_link(*scope, name.as_str()) {
                    Some(ReceiverLink::Class(qname)) => qname.dotted(),
                    Some(ReceiverLink::Type(ty)) => ty
                        .last_segment()
                        .map_or_else(|| "Object".to_string(), |s| s.as_str().to_string()),
                    _ => "Object".to_string(),
                }
            }
            Some(Receiver::Member { .. } | Receiver::Super { .. }) | None => "Object".to_string(),
        }
    }
}
