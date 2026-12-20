//! Hand-built-node support impls kept out of `member.rs` for the
//! layout cap: identity-insensitive equality for interface members
//! (the `id` field is node identity, not content) alongside the
//! spanless constructors for synthesized trees.

use super::member::InterfaceMember;

impl PartialEq for InterfaceMember {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Method {
                    attrs: a_attrs,
                    metadata: a_meta,
                    name: a_name,
                    name_span: a_span,
                    sig: a_sig,
                    is_getter: a_get,
                    is_setter: a_set,
                    ..
                },
                Self::Method {
                    attrs: b_attrs,
                    metadata: b_meta,
                    name: b_name,
                    name_span: b_span,
                    sig: b_sig,
                    is_getter: b_get,
                    is_setter: b_set,
                    ..
                },
            ) => {
                a_attrs == b_attrs
                    && a_meta == b_meta
                    && a_name == b_name
                    && a_span == b_span
                    && a_sig == b_sig
                    && a_get == b_get
                    && a_set == b_set
            }
            (Self::Init(a), Self::Init(b)) => a == b,
            _ => false,
        }
    }
}
