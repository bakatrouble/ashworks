//! Semantics: `hasNames` matching for inherited-definition
//! conflicts (`ObjectValue.java:381-470`, `FlowAnalyzer.java:
//! 3324-3436`): open definition namespaces per var, data-trait
//! access-kind matching, and declaring-class lookup.

use super::core::Resolver;
use super::inherit_provider::{
    AccessKind, ClassFuncBinding, ClassVarBinding, ClassVarRec, OpenEntry, Provider, colon_qname,
};
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::typed::{ClassView, MemberDetail, NamespaceView, NsKind};
use ash_asc_parser::ast::Attrs;
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;
use std::collections::HashSet;

/// Statement-level var attribute errors (`FlowAnalyzer.
/// evaluate(VariableDefinitionNode)`, `FlowAnalyzer.java:3036-3049`):
/// dynamic/final/override, at the definition position (the last
/// binding's span, reference-verified on multi-binding statements).
pub(crate) fn var_stmt_attr_diags(attrs: &Attrs, span: Span, path: &str) -> Vec<Diagnostic> {
    let has = |attr: &str| attrs.has_word(attr);
    let checks: [(&str, &str, AscCode); 3] = [
        (
            "dynamic",
            "The dynamic attribute can only be used with class definitions.",
            AscCode::InvalidDynamic,
        ),
        (
            "final",
            "The attribute final can only be used on a method defined in a class.",
            AscCode::InvalidFinalUsage,
        ),
        (
            "override",
            "The override attribute can only be used on a method defined in a class.",
            AscCode::InvalidOverrideUsage,
        ),
    ];
    checks
        .iter()
        .filter(|(attr, _, _)| has(attr))
        .map(|(_, message, code)| Diagnostic {
            path: path.to_string(),
            message: format!("{message}{}", position_trailer(&span)),
            span,
            severity: Severity::Error,
            code: *code,
        })
        .collect()
}

/// Binding-level var attribute errors (`FlowAnalyzer.
/// evaluate(VariableBindingNode)`, `FlowAnalyzer.java:3192-3203`):
/// final+virtual combo, native, virtual — per binding.
pub(crate) fn var_bind_attr_diags(attrs: &Attrs, span: Span, path: &str) -> Vec<Diagnostic> {
    let has = |attr: &str| attrs.has_word(attr);
    let checks: [(&str, &str, AscCode); 3] = [
        (
            "final+virtual",
            "Variables cannot be both final and virtual.",
            AscCode::VarIsFinalAndVirtual,
        ),
        ("native", "Variables cannot be native.", AscCode::NativeVars),
        (
            "virtual",
            "Virtual variables are not supported.",
            AscCode::VirtualVars,
        ),
    ];
    checks
        .iter()
        .filter(|(attr, _, _)| match *attr {
            "final+virtual" => has("final") && has("virtual"),
            other => has(other),
        })
        .map(|(_, message, code)| Diagnostic {
            path: path.to_string(),
            message: format!("{message}{}", position_trailer(&span)),
            span,
            severity: Severity::Error,
            code: *code,
        })
        .collect()
}

/// Open definition namespaces for one var (`FlowAnalyzer.java:4478-4482`
/// instance-prototype list plus walked interfaces, `:6337-6339`); a
/// user-namespace (`ns var`) definition opens only its own namespace.
pub(crate) fn open_entries(
    provider: &mut Provider<'_>,
    c_view: &ClassView,
    rec: &ClassVarRec,
    attrs: &Attrs,
) -> Vec<OpenEntry> {
    let file_imports = provider.file_imports(rec.file);
    let user_ns = super::util::first_user_namespace_word(attrs).map(|a| {
        format!(
            "user:{}:{}",
            file_imports.home(&rec.package, a.as_str()),
            a.as_str()
        )
    });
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

/// `hasNames` access-kind match for a data trait: the slot carries
/// both GET and SET names in the reference builder (a `const` slot
/// answers SET lookups too, reference-verified setter-vs-const).
pub(crate) fn data_trait_matches(
    provider: &Provider<'_>,
    d: &MemberDetail,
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

/// Definition kind of a class function (`node.name.kind`):
/// plain method, getter, or setter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DefKind {
    Method,
    Get,
    Set,
}

/// `hasNames` trait hit for one search kind: data slots answer both
/// sides (a `const` answers SET too, `Builder.java:319-320`); other
/// traits use the recorded get/set/method shape.
pub(crate) fn trait_hit(
    provider: &Provider<'_>,
    d: &MemberDetail,
    mapped: &NamespaceView,
    kind: AccessKind,
    declaring: &str,
) -> bool {
    if d.is_data {
        data_trait_matches(provider, d, mapped, kind)
    } else {
        provider.trait_matches(d, mapped, kind, declaring)
    }
}

pub(crate) fn norm_type(s: &str) -> String {
    s.replace(':', ".")
}

/// Printed-type equality with the written-form suffix tolerance the
/// coercion compares use (`String` written vs `java.lang.String` ABC).
pub(crate) fn types_equal(a: &str, b: &str) -> bool {
    let (a, b) = (norm_type(a), norm_type(b));
    a == b || a.ends_with(&format!(".{b}")) || b.ends_with(&format!(".{a}"))
}

/// Declared type when known (`*`/untyped stays `None`: the Java
/// compares skip `noType` operands, `ConstantEvaluator.java:2707`).
pub(crate) fn known_type(s: Option<&str>) -> Option<String> {
    s.filter(|t| !t.is_empty() && *t != "*").map(norm_type)
}

pub(crate) fn norm_param(p: &str) -> String {
    if p == "..." {
        return p.to_string();
    }
    match p.strip_prefix('?') {
        Some(rest) => format!("?{}", norm_type(rest)),
        None => norm_type(p),
    }
}

pub(crate) fn params_equal(a: &[String], b: &[String]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| types_equal(&norm_param(x), &norm_param(y)))
}

pub(crate) const fn def_kind_of(search: AccessKind) -> DefKind {
    match search {
        AccessKind::Set => DefKind::Set,
        AccessKind::Get => DefKind::Get,
    }
}

/// The slot `getSlotIndex(search, name, back)` finds: own-erlier
/// non-data traits first, then each ancestor's traits, first hit
/// under the back namespace. Returns (is_own, detail, owner_partial).
pub(crate) fn find_found_trait(
    provider: &Provider<'_>,
    chain: &[ClassView],
    rec: &ClassVarRec,
    func: &ClassFuncBinding,
    search: AccessKind,
    back: &NamespaceView,
) -> Option<(bool, MemberDetail, bool)> {
    for (idx, obj) in chain.iter().enumerate() {
        if idx == 0 {
            let hit = rec.own_members.iter().find_map(|(i, d)| {
                (*i < func.index
                    && !d.is_data
                    && d.name == func.name
                    && !d.is_static
                    && trait_hit(provider, d, back, search, &obj.qname))
                .then(|| (true, d.clone(), obj.partial_traits))
            });
            if hit.is_some() {
                return hit;
            }
        } else if let Some(d) = obj.member_details.iter().find(|d| {
            d.name == func.name && !d.is_static && trait_hit(provider, d, back, search, &obj.qname)
        }) {
            return Some((false, d.clone(), obj.partial_traits));
        }
    }
    None
}

/// `matchSignatures` (`ConstantEvaluator.java:2928-2951`): parameter
/// types + decl styles, and the slot (return) type for methods and
/// getters. A marked accessor against a data slot never matches
/// (slot type lists differ, `:2789` reference-verified). Partial
/// (synthesized-surface) trait lists stay silent.
pub(crate) fn signature_mismatch(
    func: &ClassFuncBinding,
    found: &MemberDetail,
    def_kind: DefKind,
    found_partial: bool,
) -> bool {
    if found_partial {
        return false;
    }
    if found.is_data {
        return def_kind != DefKind::Method;
    }
    let ret_of = |v: &Option<String>| norm_type(v.as_deref().unwrap_or("*"));
    match def_kind {
        DefKind::Method => {
            !params_equal(&func.param_types, &found.param_types)
                || !types_equal(&ret_of(&func.value_type), &ret_of(&found.value_type))
        }
        DefKind::Get => !types_equal(&ret_of(&func.value_type), &ret_of(&found.value_type)),
        DefKind::Set => !params_equal(&func.param_types, &found.param_types),
    }
}

impl Resolver {
    /// Var attribute-shape errors at collect time for non-class vars
    /// (class vars defer to the inherited-conflict pass so statement
    /// errors precede the binding's 1152 check): statement-level
    /// dynamic/final/override at the last binding span, then
    /// per-binding final+virtual/native/virtual.
    pub(crate) fn check_var_attr_shapes(
        &mut self,
        file: usize,
        attrs: &Attrs,
        last_span: Span,
        bind_spans: &[Span],
    ) {
        let path = self.files[file].clone();
        self.diagnostics
            .extend(var_stmt_attr_diags(attrs, last_span, &path));
        for span in bind_spans {
            self.diagnostics
                .extend(var_bind_attr_diags(attrs, *span, &path));
        }
    }
}
