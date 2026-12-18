// SPDX-License-Identifier: LGPL-3.0-or-later
//! MXML method scans (split of `mxml` for the
//! layout gate): Java `handleMxmlMethod`
//! (AS3ScriptExporter.java:138-211) and
//! `handleMxmlArrMethod` (:213-251) over the
//! converted method bodies.

use std::collections::HashSet;
use std::fmt::Write as _;

use abc::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::ScriptPack;

use crate::graph::graph_target_item::GraphTargetItem;

use super::{Namespaces, convert_for_mxml, ecma_to_string, get_tag_name, matching_method_traits};

/// MXML for one method's constructed object (Java
/// `handleMxmlMethod`, AS3ScriptExporter.java:138-211).
#[allow(
    clippy::too_many_lines,
    reason = "single Java method port (handleMxmlMethod)"
)]
pub(super) fn handle_mxml_method(
    swf_version: i32,
    abc_index: &AbcIndexing,
    namespaces: &mut Namespaces,
    pack: &ScriptPack,
    class_index: i32,
    trait_: &Trait,
    deobfuscation_mode: i32,
) -> String {
    let mut out = String::new();
    let items = convert_for_mxml(
        abc_index,
        pack,
        trait_.method_info(),
        class_index,
        trait_,
        swf_version,
        deobfuscation_mode,
    );
    let Some(first) = items.first() else {
        return out;
    };
    let Some(declaration) = first.as_any().downcast_ref::<DeclarationAvm2Item>() else {
        return out;
    };
    let Some(asg) = declaration
        .assignment
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()
    else {
        return out;
    };
    let Some(value) = asg.base().value.as_ref() else {
        return out;
    };
    let Some(coerce) = value.as_any().downcast_ref::<CoerceAvm2Item>() else {
        return out;
    };
    let Some(inner) = coerce.base().value.as_ref() else {
        return out;
    };
    let Some(construct) = inner.as_any().downcast_ref::<ConstructPropAvm2Item>() else {
        return out;
    };
    let Some(cp_name) = construct
        .property_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()
    else {
        return out;
    };
    let construct_name = cp_name.multiname_index;
    let tag_name = get_tag_name(pack, construct_name, construct_name, namespaces);
    let mut props = String::new();
    let mut tag_content = String::new();
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    for item in items.iter().skip(1) {
        let Some(sp) = item.as_any().downcast_ref::<SetPropertyAvm2Item>() else {
            continue;
        };
        let Some(local) = sp.object.as_any().downcast_ref::<LocalRegAvm2Item>() else {
            continue;
        };
        if local.reg_index != asg.reg_index {
            continue;
        }
        let Some(sp_name) = sp
            .property_name
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
        else {
            continue;
        };
        let prop_name =
            pool.multiname_get_name(sp_name.multiname_index, &HashSet::new(), &[], true, true);
        let Some(val) = sp.base().value.as_ref() else {
            continue;
        };
        if let Some(call) = val.as_any().downcast_ref::<CallPropertyAvm2Item>() {
            if let Some(call_name) = call
                .property_name
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
            {
                for matched in matching_method_traits(pack, class_index, call_name.multiname_index)
                {
                    tag_content.push_str(&handle_mxml_method(
                        swf_version,
                        abc_index,
                        namespaces,
                        pack,
                        class_index,
                        matched,
                        deobfuscation_mode,
                    ));
                }
            }
        } else if val
            .as_any()
            .downcast_ref::<ConstructPropAvm2Item>()
            .is_some()
        {
            // Java: //??? (no-op)
        } else {
            let _ = write!(
                props,
                " {prop_name}=\"{}\"",
                ecma_to_string(val.get_result())
            );
        }
    }
    out.push('<');
    out.push_str(&tag_name);
    out.push_str(&props);
    if tag_content.is_empty() {
        out.push_str(" />");
    } else {
        out.push('>');
        out.push_str(&tag_content);
        out.push_str("</");
        out.push_str(&tag_name);
        out.push('>');
    }
    out
}

/// MXML for an array-returning method (Java
pub(super) fn handle_mxml_arr_method(
    swf_version: i32,
    abc_index: &AbcIndexing,
    namespaces: &mut Namespaces,
    pack: &ScriptPack,
    class_index: i32,
    trait_: &Trait,
    deobfuscation_mode: i32,
) -> String {
    let mut out = String::new();
    let items = convert_for_mxml(
        abc_index,
        pack,
        trait_.method_info(),
        class_index,
        trait_,
        swf_version,
        deobfuscation_mode,
    );
    let Some(first) = items.first() else {
        return out;
    };
    let Some(declaration) = first.as_any().downcast_ref::<DeclarationAvm2Item>() else {
        return out;
    };
    let Some(asg) = declaration
        .assignment
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()
    else {
        return out;
    };
    let Some(value) = asg.base().value.as_ref() else {
        return out;
    };
    let array = value.get_not_coerced();
    let Some(nav) = array.as_any().downcast_ref::<NewArrayAvm2Item>() else {
        return out;
    };
    for entry in &nav.values {
        let Some(call) = entry.as_any().downcast_ref::<CallPropertyAvm2Item>() else {
            continue;
        };
        if call
            .receiver
            .as_any()
            .downcast_ref::<ThisAvm2Item>()
            .is_none()
        {
            continue;
        }
        let Some(call_name) = call
            .property_name
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
        else {
            continue;
        };
        for matched in matching_method_traits(pack, class_index, call_name.multiname_index) {
            out.push_str(&handle_mxml_method(
                swf_version,
                abc_index,
                namespaces,
                pack,
                class_index,
                matched,
                deobfuscation_mode,
            ));
        }
    }
    out
}
