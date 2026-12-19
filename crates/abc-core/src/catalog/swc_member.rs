//! flex-swc declared-member/return facts for the catalog.

use super::qname::{dotted_multiname_any, multiname_local, multiname_ns_kind, pool_str};
use super::{CatalogLibraryMember, LibraryMemberKindFact};
use crate::constant_pool::ConstantPool;
use crate::model::{Abc, MultinameIdx, Trait, TraitTag};

fn meta_entry<'a>(abc: &'a Abc, t: &Trait) -> Vec<&'a crate::model::Metadata> {
    t.metadata
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter_map(|idx| abc.metadata.get(idx.get()))
        .collect()
}

fn md_item(pool: &ConstantPool, md: &crate::model::Metadata, key: &str) -> Option<String> {
    md.keys
        .iter()
        .zip(&md.values)
        .find(|(k, _)| pool_str(pool, **k).as_deref() == Some(key))
        .and_then(|(_, v)| pool_str(pool, *v))
}

fn return_base(pool: &ConstantPool, ret: MultinameIdx) -> String {
    if ret.is_zero() {
        "*".to_string()
    } else {
        multiname_local(pool, ret)
            .or_else(|| {
                dotted_multiname_any(pool, ret)
                    .map(|d| d.rsplit('.').next().unwrap_or(&d).to_string())
            })
            .unwrap_or_else(|| "*".to_string())
    }
}

/// flex-swc declared member of one trait: `(local name, member)`.
pub(crate) fn declared_member(
    pool: &ConstantPool,
    abc: &Abc,
    t: &Trait,
) -> Option<(String, CatalogLibraryMember)> {
    let local = multiname_local(pool, t.name)?;
    let (namespace_uri, namespace_kind) = multiname_ns_kind(pool, t.name)?;
    let kind = match t.tag() {
        Some(TraitTag::Method) => LibraryMemberKindFact::Method,
        Some(TraitTag::Getter) => LibraryMemberKindFact::Getter,
        Some(TraitTag::Setter) => LibraryMemberKindFact::Setter,
        Some(TraitTag::Slot | TraitTag::Const) => LibraryMemberKindFact::Field,
        _ => return None,
    };
    let return_type = match t.tag() {
        Some(TraitTag::Method | TraitTag::Getter | TraitTag::Setter) => {
            let m = t.method_idx()?;
            let method = abc.methods.get(m.get())?;
            return_base(pool, method.return_type)
        }
        Some(TraitTag::Slot | TraitTag::Const) => {
            let ty = t.type_name()?;
            if ty.is_zero() {
                "*".to_string()
            } else {
                multiname_local(pool, ty).unwrap_or_else(|| "*".to_string())
            }
        }
        _ => return None,
    };
    Some((
        local,
        CatalogLibraryMember {
            kind,
            return_type,
            namespace_uri,
            namespace_kind,
            is_final: t.is_final(),
            also_getter: false,
            also_setter: false,
        },
    ))
}

/// flex-swc declared return of a method/getter trait:
/// `(local name, return base name)`. Method index 0 yields `None`
/// (historical quirk, preserved).
pub(crate) fn declared_return(
    pool: &ConstantPool,
    abc: &Abc,
    t: &Trait,
) -> Option<(String, String)> {
    let local = multiname_local(pool, t.name)?;
    let method_idx = match t.tag() {
        Some(TraitTag::Method | TraitTag::Getter) => t.method_idx()?,
        _ => return None,
    };
    if method_idx.is_zero() {
        return None;
    }
    let method = abc.methods.get(method_idx.get())?;
    Some((local, return_base(pool, method.return_type)))
}

/// `[SkinPart]` `required=` flag of one trait (`None` = no
/// `SkinPart` metadata).
pub(crate) fn skin_part_required(pool: &ConstantPool, abc: &Abc, t: &Trait) -> Option<bool> {
    for md in meta_entry(abc, t) {
        if pool_str(pool, md.name).as_deref() != Some("SkinPart") {
            continue;
        }
        if let Some(v) = md_item(pool, md, "required") {
            return Some(v == "true");
        }
        return Some(false);
    }
    None
}

/// Insert one declared member into a per-class list, merging
/// complementary accessor traits into the first entry.
pub(crate) fn insert_library_member(
    list: &mut Vec<(String, CatalogLibraryMember)>,
    local: String,
    member: &CatalogLibraryMember,
) {
    if let Some((_, entry)) = list.iter_mut().find(|(n, _)| *n == local) {
        match (entry.kind, member.kind) {
            (LibraryMemberKindFact::Getter, LibraryMemberKindFact::Setter) => {
                entry.also_setter = true;
            }
            (LibraryMemberKindFact::Setter, LibraryMemberKindFact::Getter) => {
                entry.also_getter = true;
            }
            _ => {}
        }
        entry.is_final = entry.is_final || member.is_final;
        return;
    }
    list.push((local, member.clone()));
}
