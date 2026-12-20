//! Dotted class-name resolution: flatten an identifier-rooted member
//! chain (`a.b.C`) to its dotted name when it resolves as a class
//! reference (`new pkg.Class(…)`, `pkg.Type(…)` conversion calls).

use super::frame::Frame;
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::op::{OP_FINDPROPSTRICT, OP_GETPROPERTY};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Flatten a member chain rooted at an identifier (`a.b.C`) to its
    /// dotted name when it resolves as a class reference: an explicit
    /// import value, a same-file class, or (root not a local/member) a
    /// multi-segment name ending in an uppercase segment. Strong
    /// evidence folds even over a bound root (see `dotted_ok`).
    pub(super) fn dotted_class_name(
        &self,
        fr: &super::frame::Frame,
        expr: &A::Expr,
    ) -> Option<String> {
        let mut segments = Vec::new();
        let mut cur = expr;
        loop {
            match &cur.kind {
                A::ExprKind::Member { base, selector } => {
                    let A::SelectorKind::Name(seg) = &selector.kind else {
                        return None;
                    };
                    segments.push(seg.to_string());
                    cur = base;
                }
                A::ExprKind::Ident(root) => {
                    segments.push(root.to_string());
                    break;
                }
                _ => return None,
            }
        }
        segments.reverse();
        let root_bound =
            fr.locals.contains_key(segments[0].as_str()) || self.own_member(&segments[0]).is_some();
        self.dotted_ok(&segments, root_bound)
    }

    /// Dotted class name for a member-call callee (`base.last(…)` pieces
    /// given separately, as `gen_member_call` receives them): same
    /// resolution as [`Self::dotted_class_name`] over the full chain.
    pub(super) fn dotted_member_class_name(
        &self,
        fr: &super::frame::Frame,
        base: &A::Expr,
        last: &str,
    ) -> Option<String> {
        let mut segments = Vec::new();
        let mut cur = base;
        loop {
            match &cur.kind {
                A::ExprKind::Member { base, selector } => {
                    let A::SelectorKind::Name(seg) = &selector.kind else {
                        return None;
                    };
                    segments.push(seg.to_string());
                    cur = base;
                }
                A::ExprKind::Ident(root) => {
                    segments.push(root.to_string());
                    break;
                }
                _ => return None,
            }
        }
        segments.reverse();
        segments.push(last.to_string());
        let root_bound =
            fr.locals.contains_key(segments[0].as_str()) || self.own_member(&segments[0]).is_some();
        self.dotted_ok(&segments, root_bound)
    }

    /// Load a dotted base (`pkg.Class`) of an apply-type expression
    /// (`pkg.Class.<T>` in value, call or `new` position): the
    /// reference emits `findpropstrict` on the qualified name, then
    /// `getproperty` on the singleton-namespace multiname, before the
    /// type arguments (`CodeGenerator.java:512-518` emits the find for
    /// a global apply-type member, `:1619-1621` the get;
    /// `SelectorNode.java:56` leaves the apply-type selector
    /// unqualified, so the get stays a multiname while the find, whose
    /// reference is qualified, folds to a `QName` —
    /// `ActionBlockEmitter.java:3141-3150,3734-3743`). The differing
    /// operands keep the pair unfolded (no `getlex` fusion).
    /// Returns `false` when `base` is not a dotted class reference.
    pub(super) fn gen_dotted_apply_type_base(&mut self, fr: &mut Frame, base: &A::Expr) -> bool {
        let Some(dotted) = self.dotted_class_name(fr, base) else {
            return false;
        };
        let (ns_uri, short) = self.resolve_type_name(&dotted);
        let find_mn = if ns_uri.is_empty() {
            self.qname_public(&short)
        } else {
            self.pool.qname_package(&ns_uri, &short)
        };
        fr.op1(OP_FINDPROPSTRICT, find_mn, 1);
        let name = self.pool.string(&short);
        let pns = self.pool.package_ns(&ns_uri);
        let set = self.pool.ns_set(&[pns]);
        let get_mn = self
            .pool
            .multiname(Multiname::Multiname { name, ns_set: set });
        fr.op1(OP_GETPROPERTY, get_mn, 0);
        true
    }

    /// Whether joined `segments` resolve as a dotted class name: an
    /// explicit import of the full dotted name, a same-file class in the
    /// dotted package, a wildcard import of the dotted package (the
    /// definition is the full chain — `helpers.Util` under
    /// `import helpers.*;`), or a >=3-segment chain ending in an
    /// uppercase segment (the `flash.events.IEventDispatcher` shape).
    ///
    /// Strong evidence (the first three arms: a known package binding
    /// for the full chain) folds even when the root name binds as a
    /// local/member — Java folds compound names at parse time from
    /// the seeded `compound_names` set (`NodeFactory.java:1328-1384`),
    /// so `new spark.layouts.VerticalLayout()` inside a class with a
    /// `spark` member is a qualified class reference, never a member
    /// chain on that member. The weak >=3-uppercase shape alone does
    /// not fold over a bound root (a genuine member chain).
    fn dotted_ok(&self, segments: &[String], root_bound: bool) -> Option<String> {
        let dotted = segments.join(".");
        if self.imports.explicit.values().any(|v| v == &dotted) {
            return Some(dotted);
        }
        let (pkg, short) = dotted.rsplit_once('.')?;
        if self
            .same_file
            .get(short)
            .is_some_and(|uris| uris.iter().any(|u| u.as_str() == pkg))
        {
            return Some(dotted);
        }
        let last_upper = segments
            .last()
            .and_then(|s| s.chars().next())
            .is_some_and(|c| c.is_ascii_uppercase());
        if last_upper && self.imports.wildcard_packages.iter().any(|w| w == pkg) {
            return Some(dotted);
        }
        if root_bound {
            return None;
        }
        if segments.len() >= 3 && last_upper {
            return Some(dotted);
        }
        None
    }
}
