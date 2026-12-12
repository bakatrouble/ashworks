//! Dotted class-name resolution: flatten an identifier-rooted member
//! chain (`a.b.C`) to its dotted name when it resolves as a class
//! reference (`new pkg.Class(…)`, `pkg.Type(…)` conversion calls).

use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Flatten a member chain rooted at an identifier (`a.b.C`) to its
    /// dotted name when it resolves as a class reference: an explicit
    /// import value, a same-file class, or (root not a local/member) a
    /// multi-segment name ending in an uppercase segment.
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
                    segments.push(seg.clone());
                    cur = base;
                }
                A::ExprKind::Ident(root) => {
                    segments.push(root.clone());
                    break;
                }
                _ => return None,
            }
        }
        segments.reverse();
        let root = &segments[0];
        if fr.locals.contains_key(root) || self.own_member(root).is_some() {
            return None;
        }
        self.dotted_ok(&segments)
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
                    segments.push(seg.clone());
                    cur = base;
                }
                A::ExprKind::Ident(root) => {
                    segments.push(root.clone());
                    break;
                }
                _ => return None,
            }
        }
        segments.reverse();
        segments.push(last.to_string());
        let root = &segments[0];
        if fr.locals.contains_key(root) || self.own_member(root).is_some() {
            return None;
        }
        self.dotted_ok(&segments)
    }

    /// Whether joined `segments` resolve as a dotted class name: an
    /// explicit import of the full dotted name, a same-file class in the
    /// dotted package, or a >=3-segment chain ending in an uppercase
    /// segment (the `flash.events.IEventDispatcher` shape).
    fn dotted_ok(&self, segments: &[String]) -> Option<String> {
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
        if segments.len() >= 3 && last_upper {
            return Some(dotted);
        }
        None
    }
}
