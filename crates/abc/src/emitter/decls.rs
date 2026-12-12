//! Member-declaration tables, trait encoding and numeric-constant interning.

use super::{
    Emitter, MemberDecl, TRAIT_CLASS, TRAIT_CONST, TRAIT_FUNCTION, TRAIT_GETTER, TRAIT_METHOD,
    TRAIT_SETTER, TRAIT_SLOT, TraitRec,
};
use crate::reader::Writer;
use asc_frontend::ast as A;

/// Member declarations of a class body, in source order (for the
/// same-file member index and the emitter's own-member table).
pub(super) fn class_member_decls(members: &[A::Stmt]) -> Vec<MemberDecl> {
    let mut out = Vec::new();
    for m in members {
        match m {
            A::Stmt::Function(f) => {
                if let Some(name) = f.name.clone() {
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
                        name,
                        attrs: f.attrs.clone(),
                        is_static: f.attrs.iter().any(|a| a == "static"),
                        kind,
                        ty: None,
                        ret: f.sig.return_type.clone(),
                    });
                }
            }
            A::Stmt::Var(v) => {
                let is_static = v.attrs.iter().any(|a| a == "static");
                for b in &v.bindings {
                    out.push(MemberDecl {
                        name: b.name.clone(),
                        attrs: v.attrs.clone(),
                        is_static,
                        kind: if v.is_const { TRAIT_CONST } else { TRAIT_SLOT },
                        ty: b.ty.clone(),
                        ret: None,
                    });
                }
            }
            A::Stmt::Class(k) => out.push(MemberDecl {
                name: k.name.clone(),
                attrs: k.attrs.clone(),
                is_static: k.attrs.iter().any(|a| a == "static"),
                kind: TRAIT_CLASS,
                ty: None,
                ret: None,
            }),
            A::Stmt::Interface(k) => out.push(MemberDecl {
                name: k.name.clone(),
                attrs: k.attrs.clone(),
                is_static: k.attrs.iter().any(|a| a == "static"),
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
            attrs, name, sig, ..
        } = m
            && let Some(name) = name.clone()
        {
            let kind = if attrs.iter().any(|a| a == "get") {
                TRAIT_GETTER
            } else if attrs.iter().any(|a| a == "set") {
                TRAIT_SETTER
            } else {
                TRAIT_METHOD
            };
            out.push(MemberDecl {
                name,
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

pub(super) fn method_trait_flags(attrs: &[String]) -> u8 {
    let mut f = 0u8;
    if attrs.iter().any(|a| a == "final") {
        f |= 0x01;
    }
    if attrs.iter().any(|a| a == "override") {
        f |= 0x02;
    }
    f
}

pub(super) fn number_const(em: &mut Emitter<'_>, raw: &str) -> Option<(u32, u8)> {
    let r = raw.trim();
    if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return if i32::try_from(v).is_ok() {
                Some((em.pool.int(v as i32), 0x03))
            } else {
                Some((em.pool.uint(v), 0x04))
            };
        }
        return None;
    }
    let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
    if !is_float {
        if let Ok(v) = r.parse::<i32>() {
            return Some((em.pool.int(v), 0x03));
        }
        if let Ok(v) = r.parse::<u32>() {
            return Some((em.pool.uint(v), 0x04));
        }
        return None;
    }
    r.parse::<f64>()
        .ok()
        .map(|v| (em.pool.double_bits(v.to_bits()), 0x06))
}
