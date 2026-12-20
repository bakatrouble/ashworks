//! Dynamic-receiver classification for member accesses: whether
//! `base.name` resolves over the scope namespace set instead of a
//! declared trait.

use super::super::frame::Frame;
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Whether a member access on `base` resolves dynamically (scope-set
    /// multiname) rather than to a declared trait: `XML`/`XMLList` and
    /// plain `Object` receivers always; `*` (untyped) receivers always;
    /// `dynamic`-class receivers when the member is not declared on
    /// the class (same-file, other-unit, or compiled-library chain —
    /// an unbound dotref emits `SetProperty` over the used namespace
    /// set, `CodeGenerator.java:1276-1311`).
    pub(in crate::emitter) fn receiver_is_dynamic(
        &self,
        fr: &Frame,
        base: &A::Expr,
        name: &str,
    ) -> bool {
        let Some(ty) = self.expr_static_type(fr, base) else {
            return false;
        };
        if ty.is_star() {
            return true;
        }
        match ty.head().as_str() {
            "XML" | "XMLList" | "XMLName" | "Object" => ty.args().is_empty(),
            _ => {
                let (pkg, short) = self.resolve_type_name(&ty.head());
                let dotted = if pkg.is_empty() {
                    short.clone()
                } else {
                    format!("{pkg}.{short}")
                };
                let is_dynamic = self.dynamic_classes.contains(&dotted)
                    || self.ext_classes.dynamic.contains(&dotted)
                    || self.ext_classes.dynamic.contains(&short)
                    || self
                        .chain_src
                        .is_some_and(|src| src.is_library_dynamic(&dotted));
                is_dynamic
                    && !self.class_has_member(&dotted, name)
                    && !self.class_has_member(&short, name)
                    && self
                        .chain_src
                        .is_none_or(|src| src.library_member_info(&dotted, name).is_none())
            }
        }
    }

    /// A qualified member load whose namespace is not brought into scope
    /// (`mx_internal::_bindings`, without `use namespace mx_internal`) has
    /// no static type here; the reference resolves calls on it over the
    /// class scope set (probed: `concat` becomes a Multiname over the
    /// binding scope set, not a public QName).
    pub(in crate::emitter) fn unscoped_qualified_receiver(
        &self,
        fr: &Frame,
        base: &A::Expr,
    ) -> bool {
        let qualified = matches!(&base.kind, A::ExprKind::Qualified(_))
            || matches!(
                &base.kind,
                A::ExprKind::Member { selector, .. }
                    if matches!(selector.kind, A::SelectorKind::Qualified(_))
            );
        qualified && self.expr_static_type(fr, base).is_none()
    }
}
