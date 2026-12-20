//! Semantics: static-call receiver chains (`helpers.Util.run(…)`).
//!
//! Split out of `collect_expr` so that file stays under the layout cap;
//! behavior is unchanged.

use super::assign_readonly::is_dynamic_type;
use super::core::{Receiver, Resolver, Use, UseKind};
use super::symbols::{BindingKind, ScopeId};
use crate::type_lattice::{is_any, short_name};
use crate::typed::ClassCatalog;
use ash_asc_parser::ast::Expr;

/// `true` only for a direct `super` receiver: its reference's
/// protected namespace is rewritten to the base class's
/// (`FlowAnalyzer.java:705-707,6451-6468`). Other receivers —
/// including member chains rooted at `super` — resolve protected
/// traits through their own declared static type.
pub(crate) fn base_receiver(receiver: &Receiver) -> bool {
    matches!(receiver, Receiver::Super { .. })
}

impl Resolver {
    /// Record a plain dotted-chain static-call receiver. Returns
    /// `false` when `base` is not such a chain (caller collects it
    /// plainly). The chain folds to one dotted [`UseKind::Load`] over
    /// the whole receiver: diagnosis runs the dotted scope rule
    /// (definition in scope via import/same-package/same-program —
    /// `helpers.Util.run()` with no import is undefined even when the
    /// sibling sits on the source path), and the dependency census
    /// edges the definition only when that same scope test passes
    /// (external receivers keep their edge when cataloged, as in
    /// generated styles bodies). The plain chain carries no
    /// sub-expressions to collect.
    pub(crate) fn note_static_call_receiver(
        &mut self,
        file: usize,
        scope: ScopeId,
        base: &Expr,
    ) -> bool {
        let Some(path) = self.qualified_chain(scope, base) else {
            return false;
        };
        self.uses.push(Use {
            path,
            span: base.span,
            scope,
            kind: UseKind::Load,
            receiver: None,
            node: Some(base.id),
            file,
        });
        true
    }

    /// Static type of a receiver value: `(type head, is_static)`
    /// where `is_static` marks a class reference (`Helper.sro`),
    /// so the final trait lookup reads the static trait list.
    /// `None` for dynamic or unknowable receivers (untyped,
    /// `Object`/`XML`-typed, broken imports, nested-closure
    /// `this` — the reference resolves those through the scope
    /// set, `ConstantEvaluator.java:1035-1060`).
    pub(crate) fn receiver_base_type(
        &self,
        receiver: &Receiver,
        use_: &Use,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<(String, bool)> {
        match receiver {
            Receiver::This { scope, class_name } => {
                if self.fn_depth(*scope) != 1 {
                    return None;
                }
                let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
                let info = self
                    .packages
                    .get(&pkg)
                    .and_then(|symbols| symbols.classes.get(class_name.as_str()))
                    .filter(|info| info.file == use_.file)?;
                if info.is_dynamic {
                    return None;
                }
                Some((class_name.as_str().to_string(), false))
            }
            // `new C()` and cast receivers: instance traits.
            Receiver::Class(qname) => Some((qname.dotted(), false)),
            Receiver::Cast(ty) => Some((ty.head_dotted(), false)),
            Receiver::StaticClass(qname) => Some((qname.dotted(), true)),
            Receiver::Super { scope, class_name } => {
                if self.fn_depth(*scope) != 1 {
                    return None;
                }
                let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
                let info = self
                    .packages
                    .get(&pkg)
                    .and_then(|symbols| symbols.classes.get(class_name.as_str()))
                    .filter(|info| info.file == use_.file)?;
                if info.is_dynamic {
                    return None;
                }
                let base = info.base.clone()?;
                let head = base.head();
                if base.is_any() || base.is_void() || is_dynamic_type(&head) {
                    None
                } else {
                    Some((head, false))
                }
            }
            Receiver::Local { scope, name } => {
                // Explicit-import class heads (`Helper.sro = …`):
                // `local_receiver_link` gates imports on a catalog
                // it does not receive here, so resolve the class
                // name directly — the trait lookup below stays
                // silent when no such class/trait is known.
                if let Some((_, BindingKind::Import { path, .. })) =
                    self.binding_scope_of(*scope, name.as_str())
                {
                    return Some((short_name(&path).to_string(), true));
                }
                // Declared type only — never the flow-narrowed type
                // (`static_type_of`): an untyped local is `*` to the
                // slot lookup even when its initializer's type is
                // inferable (reference-probed silent above).
                let (bscope, kind) = self.binding_scope_of(*scope, name.as_str())?;
                match kind {
                    BindingKind::Class | BindingKind::Interface => {
                        Some((name.as_str().to_string(), true))
                    }
                    // Playerglobal builtin class heads (`Number.MAX_VALUE`,
                    // `String.length`): the catalog is the only witness
                    // that the builtin name is a class at all.
                    BindingKind::Builtin => {
                        self.catalog_view(name.as_str(), *scope, classes?)?;
                        Some((name.as_str().to_string(), true))
                    }
                    BindingKind::Var | BindingKind::Const | BindingKind::Param => {
                        let ty = self.decl_types.get(&(bscope, *name))?;
                        let head = ty.head();
                        if ty.is_any() || ty.is_void() || is_dynamic_type(&head) {
                            None
                        } else {
                            Some((head, false))
                        }
                    }
                    _ => None,
                }
            }
            Receiver::Member { scope, base, name } => {
                let (ty, is_static) = self.receiver_base_type(base, use_, classes)?;
                if is_dynamic_type(&ty) {
                    return None;
                }
                let lookup = self.lookup_traits(
                    &ty,
                    name.as_str(),
                    is_static,
                    *scope,
                    use_.file,
                    classes,
                    base_receiver(base),
                );
                let value_type = lookup
                    .details
                    .iter()
                    .find_map(|d| d.value_type.clone().filter(|v| !v.is_empty()))?;
                let head = ash_asc_parser::ast::TypeRef::from_printed(
                    &value_type,
                    ash_asc_parser::lexer::Span::default(),
                )
                .head();
                if is_any(&head) || value_type == "void" || is_dynamic_type(&head) {
                    None
                } else {
                    Some((head, false))
                }
            }
        }
    }
}
