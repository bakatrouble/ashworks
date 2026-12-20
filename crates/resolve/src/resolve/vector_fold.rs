//! Player-generic `Vector$*` specialization fold for
//! `abc_tables` (split for the layout cap): merge the
//! specializations' members into `__AS3__.vec.Vector`.

use std::collections::HashMap;

use super::catalog_map::StoredClass;

/// Player-generic fold: merge `playerglobal`'s `Vector$*` specialization
/// members into `__AS3__.vec.Vector` (which carries no traits) so
/// `Vector.<T>` calls do not error as possibly-undefined.
pub(super) fn fold_vector_specializations(out: &mut HashMap<String, StoredClass>) {
    use super::catalog_map::MemberInfo;
    const GENERIC: &str = "__AS3__.vec.Vector";
    let mut extra = Vec::new();
    for suffix in ["$int", "$uint", "$double", "$object"] {
        let key = format!("{GENERIC}{suffix}");
        if let Some(spec) = out.get(&key) {
            for member in &spec.members {
                if !extra
                    .iter()
                    .any(|known: &MemberInfo| known.name == member.name)
                {
                    extra.push(member.clone());
                }
            }
        }
    }
    let mut extra_details = Vec::new();
    for suffix in ["$int", "$uint", "$double", "$object"] {
        let key = format!("{GENERIC}{suffix}");
        if let Some(spec) = out.get(&key) {
            for detail in &spec.member_details {
                if !extra_details
                    .iter()
                    .any(|known: &ash_asc_semantics::typed::MemberDetail| {
                        known.name == detail.name && known.is_static == detail.is_static
                    })
                {
                    extra_details.push(detail.clone());
                }
            }
        }
    }
    if let Some(generic) = out.get_mut(GENERIC) {
        for member in extra {
            if !generic
                .members
                .iter()
                .any(|known| known.name == member.name)
            {
                generic.members.push(member);
            }
        }
        for detail in extra_details {
            if !generic
                .member_details
                .iter()
                .any(|known| known.name == detail.name && known.is_static == detail.is_static)
            {
                generic.member_details.push(detail);
            }
        }
    }
}
