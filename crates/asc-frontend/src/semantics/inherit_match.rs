//! Semantics: `hasNames` matching for inherited-definition
//! conflicts (`ObjectValue.java:381-470`, `FlowAnalyzer.java:
//! 3324-3436`): open definition namespaces per var, data-trait
//! access-kind matching, and declaring-class lookup.

use super::inherit_provider::{
    AccessKind, ClassVarBinding, ClassVarRec, OpenEntry, Provider, colon_qname,
};
use super::util::is_keyword_attr;
use crate::typed::{ClassView, NamespaceView, NsKind};
use std::collections::HashSet;

/// Open definition namespaces for one var (`FlowAnalyzer.java:4478-4482`
/// instance-prototype list plus walked interfaces, `:6337-6339`); a
/// user-namespace (`ns var`) definition opens only its own namespace.
pub(crate) fn open_entries(
    provider: &mut Provider<'_>,
    c_view: &ClassView,
    rec: &ClassVarRec,
    attrs: &[String],
) -> Vec<OpenEntry> {
    let user_ns = attrs
        .iter()
        .find(|a| !is_keyword_attr(a))
        .map(|a| format!("user:{}:{a}", rec.package));
    if let Some(key) = &user_ns {
        return vec![OpenEntry::Fixed(NamespaceView {
            kind: NsKind::Custom,
            uri: key.clone(),
        })];
    }
    let colon = colon_qname(&c_view.qname);
    let mut entries = vec![
        OpenEntry::Fixed(NamespaceView {
            kind: NsKind::Private,
            uri: colon.clone(),
        }),
        OpenEntry::Fixed(NamespaceView::public()),
        OpenEntry::Fixed(NamespaceView::internal(&rec.package)),
        OpenEntry::Fixed(NamespaceView::protected(&colon)),
        OpenEntry::Fixed(NamespaceView {
            kind: NsKind::StaticProtected,
            uri: colon,
        }),
    ];
    for iface in provider.walker_interfaces(c_view) {
        entries.push(OpenEntry::Interface(iface));
    }
    entries
}

/// Whether a trait is a data slot (`var`/`const`) rather than a
/// method or accessor: readable, not a method, and writable or
/// const (getters share the get-only shape but are accessors).
pub(crate) fn data_trait(d: &crate::typed::MemberDetail) -> bool {
    d.has_get && !d.has_method && (d.has_set || d.is_const)
}

/// `hasNames` access-kind match for a data trait: the slot carries
/// both GET and SET names in the reference builder (a `const` slot
/// answers SET lookups too, reference-verified setter-vs-const).
pub(crate) fn data_trait_matches(
    provider: &Provider<'_>,
    d: &crate::typed::MemberDetail,
    ns: &NamespaceView,
    kind: AccessKind,
) -> bool {
    let wanted = provider.normalize_user_ns(ns);
    if !d
        .namespaces
        .iter()
        .any(|n| provider.normalize_user_ns(n) == wanted)
    {
        return false;
    }
    match kind {
        AccessKind::Get => d.has_get,
        AccessKind::Set => d.has_set || d.is_const,
    }
}

/// `hasNames` (`ObjectValue.java:381-470`) for one candidate: own
/// matches (earlier own traits + own aliases) then each ancestor's,
/// in open-list order per object. Returns the matched entries and
/// the declaring class of the slot `getSlotIndex(back)` finds
/// (`FlowAnalyzer.java:3396-3397`).
pub(crate) fn collect_matches(
    provider: &mut Provider<'_>,
    chain: &[ClassView],
    rec: &ClassVarRec,
    var: &ClassVarBinding,
    open: &[OpenEntry],
    kind: AccessKind,
    conflicted: &HashSet<u32>,
) -> Option<(Vec<OpenEntry>, String)> {
    let mut matches: Vec<OpenEntry> = Vec::new();
    for (idx, obj) in chain.iter().enumerate() {
        for entry in open {
            let mapped = entry.mapped_for(obj);
            let trait_hit = if idx == 0 {
                rec.own_members.iter().any(|(index, d)| {
                    *index < var.index
                        && !conflicted.contains(index)
                        && d.name == var.name
                        && !d.is_static
                        && provider.trait_matches(d, &mapped, kind, &obj.qname)
                })
            } else {
                obj.member_details.iter().any(|d| {
                    d.name == var.name
                        && !d.is_static
                        && provider.trait_matches(d, &mapped, kind, &obj.qname)
                })
            };
            let alias_hit = matches!(entry, OpenEntry::Interface(_))
                && provider
                    .alias_target(
                        chain,
                        idx,
                        &var.name,
                        match entry {
                            OpenEntry::Interface(iface) => iface,
                            OpenEntry::Fixed(_) => unreachable!(),
                        },
                        kind,
                    )
                    .is_some();
            if trait_hit || alias_hit {
                matches.push(entry.clone());
            }
        }
    }
    if matches.is_empty() {
        return None;
    }
    let back = matches.last()?.clone();
    let declared_by = find_declaring(provider, chain, rec, var, &back, kind, conflicted)?;
    Some((matches, declared_by))
}

pub(crate) fn find_declaring(
    provider: &mut Provider<'_>,
    chain: &[ClassView],
    rec: &ClassVarRec,
    var: &ClassVarBinding,
    back: &OpenEntry,
    kind: AccessKind,
    conflicted: &HashSet<u32>,
) -> Option<String> {
    for (idx, obj) in chain.iter().enumerate() {
        let mapped = back.mapped_for(obj);
        let trait_hit = if idx == 0 {
            rec.own_members.iter().any(|(index, d)| {
                *index < var.index
                    && !conflicted.contains(index)
                    && d.name == var.name
                    && !d.is_static
                    && provider.trait_matches(d, &mapped, kind, &obj.qname)
            })
        } else {
            obj.member_details.iter().any(|d| {
                d.name == var.name
                    && !d.is_static
                    && provider.trait_matches(d, &mapped, kind, &obj.qname)
            })
        };
        if trait_hit {
            return Some(obj.qname.replace(':', "."));
        }
        if let OpenEntry::Interface(iface) = back
            && let Some(target) = provider.alias_target(chain, idx, &var.name, iface, kind)
        {
            return Some(target);
        }
    }
    None
}
