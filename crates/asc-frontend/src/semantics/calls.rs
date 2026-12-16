//! Semantics: Call checking, receiver links, and lowering.

use super::core::{ChainLink, Receiver, ReceiverLink, Resolver, Use, UseKind, type_head};
use super::deps::DefinitionCatalog;
use super::symbols::{BindingKind, ItemInfo, ScopeId};

use crate::type_lattice::{is_any, short_name};
use crate::typed::{CallKind, CallSite, ClassCatalog, Lowering, VarType};
use std::collections::HashSet;

impl Resolver {
    /// Member resolution for [`UseKind::MethodCall`] and
    /// [`UseKind::MemberAccess`]: true when the access is safe (receiver
    /// type unknown, an ancestor may provide the member, or the member
    /// is defined). False only when the receiver's static type is
    /// known, the whole base chain is known (same-file tables plus the
    /// shared cross-unit tables), and the member is absent everywhere —
    /// the exact `kError_Strict_UndefinedMethod` /
    /// undefined-property condition. An unknown link anywhere in the
    /// chain stays silent (conservative: playerglobal bases and off-path
    /// types live outside this resolver). `this` receivers inside
    /// nested closures also stay silent: the reference resolves those
    /// through the scope set, not the static type.
    pub(crate) fn method_resolves(&self, use_: &Use, classes: Option<&dyn ClassCatalog>) -> bool {
        let Some(receiver) = &use_.receiver else {
            return true;
        };
        match receiver {
            Receiver::This { scope, class_name } => {
                if self.fn_depth(*scope) != 1 {
                    // Nested closure (or script level): `this` resolves
                    // through the scope set in the reference — silent.
                    return true;
                }
                let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
                let Some(info) = self
                    .packages
                    .get(&pkg)
                    .and_then(|symbols| symbols.classes.get(class_name))
                    .filter(|info| info.file == use_.file)
                else {
                    // Overwritten by another file's same-name class or
                    // otherwise unknown: silent.
                    return true;
                };
                if info.is_dynamic {
                    // `dynamic public class …`: the reference accepts
                    // any member name silently.
                    return true;
                }
                self.chain_has_or_unknown(
                    &use_.path,
                    Some(Self::link_of_item(info)),
                    *scope,
                    use_.file,
                    classes,
                )
            }
            Receiver::Class(name) => {
                let link = self
                    .local_link(name, use_.scope, use_.file)
                    .or_else(|| self.shared_link(name, use_.scope, classes));
                self.chain_has_or_unknown(&use_.path, link, use_.scope, use_.file, classes)
            }
            Receiver::Local { scope, name } => {
                let Some(link) = self.local_receiver_link(*scope, name) else {
                    // Dynamic value, function value, or unbound name: silent.
                    return true;
                };
                match link {
                    // A class/interface binding behaves like `Class(name)`.
                    ReceiverLink::Class(name) => {
                        let link = self
                            .local_link(&name, use_.scope, use_.file)
                            .or_else(|| self.shared_link(&name, use_.scope, classes));
                        self.chain_has_or_unknown(&use_.path, link, use_.scope, use_.file, classes)
                    }
                    // A `var`/`param`/`const` with a class type: check the
                    // type's chain. Builtins with runtime members (`String`,
                    // `Array`, …) have no member table here, so their link
                    // is `None` and the chain walk stays silent — never a
                    // false error.
                    ReceiverLink::Type(ty) => {
                        // `Object`-typed receivers are dynamic for
                        // method calls (the reference accepts unknown
                        // members, `push`, `toString`, … silently);
                        // only known-class chains can strict-error.
                        if type_head(&ty) == "Object" {
                            return true;
                        }
                        let link = self
                            .local_link(&ty, use_.scope, use_.file)
                            .or_else(|| self.shared_link(&ty, use_.scope, classes));
                        self.chain_has_or_unknown(&use_.path, link, use_.scope, use_.file, classes)
                    }
                    ReceiverLink::Dynamic => true,
                }
            }
            // Assignment-target chains only (see `Receiver::Member`):
            // call checks never construct them, and stay silent here.
            Receiver::Member { .. } => true,
        }
    }

    /// Classify a bare-name receiver at check time, when every binding
    /// exists (forward references included).
    pub(crate) fn local_receiver_link(&self, scope: ScopeId, name: &str) -> Option<ReceiverLink> {
        let (_, kind) = self.binding_scope_of(scope, name)?;
        match kind {
            BindingKind::Class | BindingKind::Interface => {
                Some(ReceiverLink::Class(name.to_string()))
            }
            BindingKind::Import { path, .. } => {
                if self.import_ok(&path, path.ends_with(".*"), None) {
                    // The imported name itself is the class under test
                    // (`Utils.check()` checks the `Utils` class members).
                    // A broken import contributes nothing: dynamic.
                    Some(ReceiverLink::Class(short_name(&path).to_string()))
                } else {
                    Some(ReceiverLink::Dynamic)
                }
            }
            BindingKind::Var | BindingKind::Const | BindingKind::Param => {
                let ty = self.static_type_of(scope, name);
                if is_any(&ty) || ty == "void" {
                    Some(ReceiverLink::Dynamic)
                } else {
                    Some(ReceiverLink::Type(type_head(&ty).to_string()))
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
            members: info.members.keys().cloned().collect(),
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
    /// tables: the scope package first, then any package.
    pub(crate) fn shared_link(
        &self,
        short: &str,
        scope: ScopeId,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<ChainLink> {
        let classes = classes?;
        let (hint, simple) = match short.rfind(['.', ':']) {
            Some(i) => (
                Some(short[..i].trim_end_matches(['.', ':']).to_string()),
                short_name(short).to_string(),
            ),
            None => (self.scopes[scope.0].package.clone(), short.to_string()),
        };
        let view = classes.resolve_class(hint.as_deref(), &simple)?;
        Some(ChainLink {
            members: view.members,
            parents: view
                .base
                .map_or_default(|b| vec![b])
                .into_iter()
                .chain(view.interfaces)
                .collect(),
        })
    }

    /// Walk the base chain for `method`: true when found, or when any link
    /// is unknown (conservative silence). False only when the whole chain
    /// is known and lacks the method. `link == None` means the receiver
    /// type itself is unknown → true.
    pub(crate) fn chain_has_or_unknown(
        &self,
        method: &str,
        link: Option<ChainLink>,
        scope: ScopeId,
        file: usize,
        classes: Option<&dyn ClassCatalog>,
    ) -> bool {
        let Some(first) = link else {
            return true;
        };
        let mut stack = vec![first];
        let mut seen: HashSet<String> = HashSet::new();
        let mut steps = 0;
        while let Some(link) = stack.pop() {
            steps += 1;
            if steps > 256 {
                return true;
            }
            if link.members.iter().any(|m| m == method) {
                return true;
            }
            for parent in link.parents {
                let head = type_head(&parent).to_string();
                if !seen.insert(head.clone()) {
                    continue;
                }
                let short = short_name(&head).to_string();
                match self
                    .local_link(&short, scope, file)
                    .or_else(|| self.shared_link(&head, scope, classes))
                {
                    Some(next) => stack.push(next),
                    // Unknown ancestor (playerglobal base, off-path type):
                    // the method may live there — silent.
                    None => return true,
                }
            }
        }
        false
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
            None | Some(Receiver::Member { .. }) => None,
            Some(Receiver::This { class_name, .. }) => Some(class_name.clone()),
            Some(Receiver::Class(name)) => Some(name.clone()),
            Some(Receiver::Local { scope, name }) => match self.local_receiver_link(*scope, name) {
                Some(ReceiverLink::Class(name)) => Some(name),
                Some(ReceiverLink::Type(ty)) => {
                    if is_any(&ty) || ty == "void" {
                        None
                    } else {
                        Some(short_name(type_head(&ty)).to_string())
                    }
                }
                _ => None,
            },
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
            let resolved_qname = match kind {
                CallKind::Bare | CallKind::New => {
                    self.resolve_bare(&use_.path, use_.scope, catalog)
                }
                CallKind::Method => None,
            };
            calls.push(CallSite {
                file: self.files[use_.file].clone(),
                name: use_.path.clone(),
                span: use_.span,
                kind,
                receiver_static,
                resolved_qname,
            });
        }
        let mut vars = Vec::with_capacity(self.var_order.len());
        for (file, scope, name) in &self.var_order {
            let declared = self
                .decl_types
                .get(&(*scope, name.clone()))
                .cloned()
                .unwrap_or_else(|| "*".to_string());
            let flow = self
                .flow_types
                .get(&(*scope, name.clone()))
                .cloned()
                .unwrap_or_else(|| declared.clone());
            vars.push(VarType {
                file: self.files[*file].clone(),
                name: name.clone(),
                declared,
                flow,
            });
        }
        Lowering { calls, vars }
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
        let mut stack = match self
            .local_link(class_name, use_.scope, use_.file)
            .or_else(|| self.shared_link(class_name, use_.scope, classes))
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
            if link.members.iter().any(|m| m == &use_.path) {
                return true;
            }
            for parent in link.parents {
                let head = type_head(&parent).to_string();
                if !seen.insert(head.clone()) {
                    continue;
                }
                let short = short_name(&head).to_string();
                match self
                    .local_link(&short, use_.scope, use_.file)
                    .or_else(|| self.shared_link(&head, use_.scope, classes))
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
            Some(Receiver::This { class_name, .. }) => class_name.clone(),
            Some(Receiver::Class(name)) => name.clone(),
            Some(Receiver::Local { scope, name }) => match self.local_receiver_link(*scope, name) {
                Some(ReceiverLink::Class(name)) => name,
                Some(ReceiverLink::Type(ty)) => short_name(type_head(&ty)).to_string(),
                _ => "Object".to_string(),
            },
            Some(Receiver::Member { .. }) | None => "Object".to_string(),
        }
    }
}
