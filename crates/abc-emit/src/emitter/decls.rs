//! Member-declaration tables, trait encoding and numeric-constant interning.

use super::frame::Frame;
use super::scan::scan_body_flags;
use super::{
    Emitter, MemberDecl, Result, TRAIT_CLASS, TRAIT_CONST, TRAIT_FUNCTION, TRAIT_GETTER,
    TRAIT_METHOD, TRAIT_SETTER, TRAIT_SLOT, TraitRec,
};
use ash_abc_core::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS};
use ash_abc_core::reader::Writer;
use ash_asc_parser::ast as A;

/// Member declarations of a class body, in source order (for the
/// same-file member index and the emitter's own-member table).
pub(super) fn class_member_decls(members: &[A::Stmt]) -> Vec<MemberDecl> {
    let mut out = Vec::new();
    for m in members {
        match &m.kind {
            A::StmtKind::Function(f) => {
                if let Some(name) = f.name {
                    // The constructor reads as an instance method here; the
                    // class builder treats it as iinit separately.
                    let kind = if f.is_getter {
                        TRAIT_GETTER
                    } else if f.is_setter {
                        TRAIT_SETTER
                    } else {
                        TRAIT_METHOD
                    };
                    out.push(MemberDecl {
                        name: name.to_string(),
                        attrs: f.attrs.clone(),
                        is_static: f.attrs.has_modifier(A::Modifiers::STATIC),
                        kind,
                        ty: None,
                        ret: f.sig.return_type.clone(),
                    });
                }
            }
            A::StmtKind::Var(v) => {
                let is_static = v.attrs.has_modifier(A::Modifiers::STATIC);
                for b in &v.bindings {
                    out.push(MemberDecl {
                        name: b.name.to_string(),
                        attrs: v.attrs.clone(),
                        is_static,
                        kind: if v.is_const { TRAIT_CONST } else { TRAIT_SLOT },
                        ty: b.ty.clone(),
                        ret: None,
                    });
                }
            }
            A::StmtKind::Class(k) => out.push(MemberDecl {
                name: k.name.to_string(),
                attrs: k.attrs.clone(),
                is_static: k.attrs.has_modifier(A::Modifiers::STATIC),
                kind: TRAIT_CLASS,
                ty: None,
                ret: None,
            }),
            A::StmtKind::Interface(k) => out.push(MemberDecl {
                name: k.name.to_string(),
                attrs: k.attrs.clone(),
                is_static: k.attrs.has_modifier(A::Modifiers::STATIC),
                kind: TRAIT_CLASS,
                ty: None,
                ret: None,
            }),
            _ => {}
        }
    }
    out
}

/// Member declarations of an interface body, in source order.
pub(super) fn interface_member_decls(members: &[A::InterfaceMember]) -> Vec<MemberDecl> {
    let mut out = Vec::new();
    for m in members {
        if let A::InterfaceMember::Method {
            attrs,
            name,
            sig,
            is_getter,
            is_setter,
            ..
        } = m
            && let Some(name) = *name
        {
            let kind = if *is_getter {
                TRAIT_GETTER
            } else if *is_setter {
                TRAIT_SETTER
            } else {
                TRAIT_METHOD
            };
            out.push(MemberDecl {
                name: name.to_string(),
                attrs: attrs.clone(),
                is_static: false,
                kind,
                ty: None,
                ret: sig.return_type.clone(),
            });
        }
    }
    out
}

/// `ATTR_Metadata` high-nibble bit (`TraitInfo` tag flags).
const TRAIT_ATTR_METADATA: u8 = 0x04;

pub(super) fn encode_traits(w: &mut Writer, traits: &[TraitRec]) {
    w.write_u30(traits.len() as u32);
    for t in traits {
        w.write_u30(t.name_idx);
        let mut tag = (t.kind & 0x0f) | (t.method_flags << 4);
        if t.metadata.is_some() {
            tag |= TRAIT_ATTR_METADATA << 4;
        }
        w.write_u8(tag);
        match t.kind {
            TRAIT_SLOT | TRAIT_CONST => {
                w.write_u30(t.data1);
                w.write_u30(t.data2);
                w.write_u30(t.vindex);
                if t.vindex != 0 {
                    w.write_u8(t.vkind);
                }
            }
            TRAIT_METHOD | TRAIT_GETTER | TRAIT_SETTER | TRAIT_CLASS | TRAIT_FUNCTION => {
                w.write_u30(t.data1);
                w.write_u30(t.data2);
            }
            _ => {}
        }
        if let Some(list) = &t.metadata {
            w.write_u30(list.len() as u32);
            for idx in list {
                w.write_u30(*idx);
            }
        }
    }
}

pub(super) fn method_trait_flags(attrs: &A::Attrs) -> u8 {
    let mut f = 0u8;
    if attrs.has_modifier(A::Modifiers::FINAL) {
        f |= 0x01;
    }
    if attrs.has_modifier(A::Modifiers::OVERRIDE) {
        f |= 0x02;
    }
    f
}

pub(super) fn number_const(em: &mut Emitter<'_>, raw: &str) -> Option<(u32, u8)> {
    let r = raw.trim();
    // `i`/`u` suffix forcing (see `gen_number`).
    let (r, force) = super::decimal128::strip_int_suffix(r);
    if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return match force {
                Some(super::decimal128::IntForce::Uint) => Some((em.pool.uint(v), 0x04)),
                Some(super::decimal128::IntForce::Int) => Some((
                    em.pool.int(super::decimal128::forced_int(u128::from(v))),
                    0x03,
                )),
                None => {
                    if i32::try_from(v).is_ok() {
                        Some((em.pool.int(v as i32), 0x03))
                    } else {
                        Some((em.pool.uint(v), 0x04))
                    }
                }
            };
        }
        return None;
    }
    if let Some(core) = super::decimal128::decimal_core(r) {
        let rep = super::decimal128::rep_for(core, false)?;
        return Some((em.pool.decimal(rep), 0x02));
    }
    let r = super::decimal128::strip_double_suffix(r);
    let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
    if !is_float {
        match force {
            Some(super::decimal128::IntForce::Uint) => {
                let mag: u128 = r.parse().ok()?;
                return Some((em.pool.uint(super::decimal128::forced_uint(mag)), 0x04));
            }
            Some(super::decimal128::IntForce::Int) => {
                let mag: u128 = r.parse().ok()?;
                return Some((em.pool.int(super::decimal128::forced_int(mag)), 0x03));
            }
            None => {
                if let Ok(v) = r.parse::<i32>() {
                    return Some((em.pool.int(v), 0x03));
                }
                if let Ok(v) = r.parse::<u32>() {
                    return Some((em.pool.uint(v), 0x04));
                }
                return None;
            }
        }
    }
    r.parse::<f64>()
        .ok()
        .map(|v| (em.pool.double_bits(v.to_bits()), 0x06))
}

/// Namespace-default for a class-body namespace definition, mirroring
/// the reference const trait: no initializer → a `PackageInternal`
/// namespace named after the class (`<class>/<name>`, private →
/// `<class>/private:<name>`, internal → `<class>/<pkg>:<name>` with
/// the pkg segment dropped at root); a string-literal initializer →
/// a plain `Namespace` with that URI. `None` for non-literal
/// initializers (those keep the slot + ctor-init shape).
pub(super) fn ns_def_default(
    attrs: &A::Attrs,
    pkg_uri: &str,
    class: &str,
    name: &str,
    value: Option<&A::Expr>,
) -> Option<(u8, String)> {
    if let Some(e) = value {
        return match &e.kind {
            A::ExprKind::Str(uri) => Some((C_NAMESPACE, uri.clone())),
            _ => None,
        };
    }
    let base = if pkg_uri.is_empty() {
        class.to_string()
    } else {
        format!("{pkg_uri}:{class}")
    };
    let suffix = if attrs.has_modifier(A::Modifiers::PRIVATE) {
        format!("private:{name}")
    } else if attrs.has_modifier(A::Modifiers::PUBLIC) || pkg_uri.is_empty() {
        name.to_string()
    } else {
        format!("{pkg_uri}:{name}")
    };
    Some((C_PACKAGE_INTERNAL_NS, format!("{base}/{suffix}")))
}

impl Emitter<'_> {
    /// Const trait for a class-body namespace definition (reference
    /// shape: static const, type `*`, namespace default value). `None`
    /// for non-literal initializers (slot + ctor-init fallback).
    #[expect(
        clippy::too_many_arguments,
        reason = "namespace const trait threads visibility, package, class and slot context"
    )]
    pub(super) fn ns_def_ctrait(
        &mut self,
        attrs: &A::Attrs,
        n: &str,
        value: Option<&A::Expr>,
        pkg_uri: &str,
        class: &str,
        private_ns: u32,
        slot: u32,
    ) -> Option<TraitRec> {
        let (kind, uri) = ns_def_default(attrs, pkg_uri, class, n, value)?;
        let mns = self.member_ns_of(attrs, pkg_uri, class, private_ns);
        let nm = self.pool.qname(mns, n);
        let s = self.pool.string(&uri);
        let vindex = self.pool.namespace(kind, s);
        Some(TraitRec {
            name_idx: nm,
            kind: TRAIT_CONST,
            method_flags: 0,
            data1: slot,
            data2: 0,
            vindex,
            vkind: C_NAMESPACE,
            metadata: None,
        })
    }

    /// `(kind, URI)` of the enclosing class's namespace definition
    /// `short`, when `short` is a bare qualifier not shadowed by a
    /// local/captured binding (the reference resolves `NS::name`
    /// against the definition's namespace value statically).
    pub(super) fn class_ns_def_for(&self, fr: &Frame, short: &str) -> Option<(u8, String)> {
        if fr.locals.contains_key(short)
            || fr.act_slot_map.contains_key(short)
            || self.captured_var(short).is_some()
        {
            return None;
        }
        let cur = self.cur_class.as_ref()?;
        self.class_ns_def_value(&cur.pkg_uri, &cur.short, short)
    }

    /// Whether `q` is a bare `NS::name` access whose qualifier is a
    /// class-body namespace definition of the enclosing class.
    pub(super) fn is_class_def_qualifier(&self, fr: &Frame, q: &A::Qualified) -> bool {
        if q.computed.is_some() {
            return false;
        }
        let Some(x) = &q.qualifier else {
            return false;
        };
        let A::ExprKind::Ident(n) = &x.kind else {
            return false;
        };
        self.class_ns_def_for(fr, n).is_some()
    }

    /// Pool namespace index for a class-def qualifier in `q`, when it
    /// resolves to one.
    pub(super) fn class_def_ns_idx(&mut self, fr: &Frame, q: &A::Qualified) -> Option<u32> {
        if !self.is_class_def_qualifier(fr, q) {
            return None;
        }
        let x = q.qualifier.as_ref()?;
        let A::ExprKind::Ident(n) = &x.kind else {
            return None;
        };
        let (kind, uri) = self.class_ns_def_for(fr, n)?;
        let s = self.pool.string(&uri);
        Some(self.pool.namespace(kind, s))
    }

    /// Originating-method register maps for a propagated dxns
    /// sequence: the reference re-emits the directive expression in
    /// the ctor with the defining method's allocation (a param reads
    /// as its origin register), so rebuild that map with the same
    /// steps `emit_function` uses.
    fn dxns_origin_maps(
        &self,
        f: &A::FunctionDef,
    ) -> (
        std::collections::HashMap<ash_asc_parser::Symbol, u32>,
        std::collections::HashMap<ash_asc_parser::Symbol, u32>,
        std::collections::HashMap<ash_asc_parser::Symbol, A::TypeRef>,
    ) {
        let body = f.body.clone().unwrap_or_default();
        let has_rest = f.sig.params.iter().any(|p| p.rest);
        let (_nested, scan_arguments, needs_act, _dxns) = scan_body_flags(&body);
        let uses_arguments = scan_arguments || self.sticky_flag(f);
        // Scratch register-map frame only (no ops escape): plain frame.
        let mut fr = Frame::new(f.sig.params.len() as u32, false);
        for (i, p) in f.sig.params.iter().enumerate() {
            fr.bind_param(i as u32, &p.name);
            if let Some(ty) = &p.ty
                && !ty.is_star()
            {
                fr.local_types.insert(p.name, ty.clone());
            }
        }
        let has_arguments = uses_arguments && !has_rest;
        if has_arguments {
            fr.next_local += 1;
            if !needs_act {
                fr.locals.insert(
                    ash_asc_parser::Symbol::intern("arguments"),
                    f.sig.params.len() as u32 + 1,
                );
            }
        }
        if needs_act {
            Self::setup_act_slots(&mut fr, &f.sig.params, &body, has_arguments);
        } else {
            let hoisted = super::scan::collect_hoisted_vars(&body);
            Self::declare_hoisted(&mut fr, &hoisted);
        }
        (fr.locals, fr.act_slot_map, fr.local_types)
    }

    /// Emit a propagated dxns sequence under the origin method's
    /// register maps, then restore the ctor frame's maps.
    pub(super) fn gen_dxns_seq(
        &mut self,
        fr: &mut Frame,
        e: &A::Expr,
        origin: &A::FunctionDef,
    ) -> Result<()> {
        let (locals, act_map, local_types) = self.dxns_origin_maps(origin);
        let saved_locals = std::mem::replace(&mut fr.locals, locals);
        let saved_act = std::mem::replace(&mut fr.act_slot_map, act_map);
        let saved_types = std::mem::replace(&mut fr.local_types, local_types);
        let r = self.gen_default_xml_ns(fr, e);
        fr.locals = saved_locals;
        fr.act_slot_map = saved_act;
        fr.local_types = saved_types;
        r
    }
}
