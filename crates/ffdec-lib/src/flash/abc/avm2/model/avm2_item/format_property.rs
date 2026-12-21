// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (split of `AVM2Item.java` at the printing seam):
//! `formatProperty`, `getShadowedTraitQualifier`,
//! `getLexicalPackagePropertyName`, `isIdentical`
//! (reference-walk helpers), `mustStayIntact1/2`.
//!
//! Java's `formatProperty` never uses its `this`
//! receiver, so it ports as a free function. Documented
//! stand-ins until their slices land:
//! `Configuration.as3QNameObfuscatedPropsInSquareBrackets`
//! is the shipped default `false` (see `super`);
//! `IdentifiersDeobfuscation.isValidName` is a stand-in
//! predicate (both callers are gated by the shipped
//! config default, where its result is overridden /
//! unreachable); highlight data and `allowWrapHere`
//! line-length wrapping are dropped by the plain-core
//! writer; the lexical
//! package property lookup runs when the caller
//! sets `LocalData.abc_index` (Java `abcIndex`)
//! and `getShadowedTraitQualifier`'s class/script
//! resolution runs over the in-tree ABC only; the
//! Java side effect
//! `fp.propertyName.property = false` is not applied
//! (printing takes `&self`); `mustStayIntact1` returns
//! false until `ExceptionAVM2Item` (clauses) ports.

use std::collections::HashSet;

use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::type_item::TypeItem;

pub(crate) use super::identity::{
    Unwrapped, same_item_object, through_duplicate_ref, unwrap_local_reg_chain_ref,
};

use super::{
    AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS, find_method_class, has_trait_named,
    is_initializer, method_needs_activation,
};

/// AS3 name validity for square-bracket decisions
/// (Java `IdentifiersDeobfuscation.isValidName(true,
/// localName)`, FullMultinameAVM2Item.java:290;
/// delegated since 6e-93).
pub(crate) fn is_valid_as3_name(name: &str) -> bool {
    crate::flash::identifiers_deobfuscation::valid::is_valid_name(true, name, &[])
}

/// Lexical package property name (Java
/// `getLexicalPackagePropertyName`,
/// AVM2Item.java:377-388): null without an
/// `abcIndex`; otherwise the lexical package
/// property from `AbcIndexing`, printable when
/// the last segment is fully qualified
/// (`toPrintableString` with SWF None + cloned
/// used set — see FindDefAVM2Item doc), else the
/// plain multiname name.
#[must_use]
pub fn get_lexical_package_property_name(
    multiname_index: i32,
    local_data: &LocalData,
) -> Option<String> {
    let abc_index = local_data.abc_index.as_ref()?;
    let abc = local_data.abc.as_ref()?;
    let package_property =
        abc_index.find_lexical_package_property(abc, local_data.script_index, multiname_index)?;
    let last = crate::graph::dotted_chain::DottedChain::parse_with_suffix(Some(
        package_property.get_last(),
    ));
    if local_data.fully_qualified_names.contains(&last) {
        let mut used = local_data.used_deobfuscations.clone();
        return Some(package_property.to_printable_string(&mut used, None, true));
    }
    let constants = local_data.constants_avm2.as_ref()?;
    Some(constants.multiname_get_name(
        multiname_index,
        &local_data.used_deobfuscations,
        &[],
        false,
        true,
    ))
}

/// Shadowed-trait qualifier (Java
/// `getShadowedTraitQualifier`): `"this"`, the class
/// name, or `None` when no qualification is needed.
fn get_shadowed_trait_qualifier(
    local_data: &LocalData,
    property_name: &dyn GraphTargetItem,
) -> Option<String> {
    let full = property_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()?;
    let abc = local_data.abc.as_ref()?;
    let constants = local_data.constants_avm2.as_ref()?;
    let body = local_data.call_stack.last()?;
    // In an activation, the scope chain finds the local
    // variable itself.
    if method_needs_activation(abc, body.method) {
        return None;
    }
    let multiname_index = full.multiname_index;
    if multiname_index <= 0 || multiname_index >= constants.get_multiname_count() {
        return None;
    }
    let name_index = constants.multiname_name_index(multiname_index);
    if name_index <= 0 {
        return None;
    }
    let name = constants.get_string(name_index);
    if !local_data
        .local_reg_names
        .values()
        .any(|value| *value == name)
    {
        return None;
    }
    if is_initializer(abc, body.method) {
        // Flex names registers of the static code like
        // the static vars it sets.
        return None;
    }
    let class_index = if local_data.class_index > -1 {
        local_data.class_index
    } else {
        find_method_class(abc, body.method)
    };
    if class_index < 0 {
        return None;
    }
    let class_idx = usize::try_from(class_index).ok()?;
    if abc
        .instances
        .get(class_idx)
        .is_some_and(|instance| has_trait_named(abc, &instance.traits, &name))
    {
        return Some("this".to_string());
    }
    if abc
        .classes
        .get(class_idx)
        .is_some_and(|class| has_trait_named(abc, &class.traits, &name))
    {
        let instance = abc.instances.get(class_idx)?;
        let instance_name_index = i32::try_from(instance.name).unwrap_or(i32::MAX);
        return Some(constants.multiname_name(instance_name_index));
    }
    None
}

/// Formats `object.propertyName` (Java `formatProperty`).
/// The Java `HighlightData` payload and `allowWrapHere`
/// calls are dropped by the plain-core writer (see
/// module doc).
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::expect_used,
    unused_assignments,
    reason = "Java formatProperty kept whole (single algorithm); holder overwritten before first read when no find-property"
)]
pub fn format_property_tokens(
    object: &dyn GraphTargetItem,
    property_name: &dyn GraphTargetItem,
    local_data: &LocalData,
    is_static: bool,
    null_condition: bool,
) -> ItemTokens {
    let mut empty = through_duplicate_ref(object)
        .as_dyn()
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some();
    if let Some(reg) = object.as_any().downcast_ref::<LocalRegAvm2Item>()
        && let Some(computed) = &reg.computed_value
    {
        let through = crate::graph::item_arena::with_item(*computed, |item| {
            item.get_through_not_compilable(crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(*computed),
            ))
        })
        .expect("unit arena installed")
        .unwrap_or_else(|| {
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(*computed))
        });
        if crate::graph::unit_arena::must_rc(through)
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            .is_some()
        {
            empty = true;
        }
    }

    // Java rebinds propertyName to the findproperty's
    // own name item (and clears its `property` flag for
    // constructprop; the flag mutation is a printing
    // side effect on a shared item and is not applied in
    // the port — see module doc).
    let mut effective_name: &dyn GraphTargetItem = property_name;
    let mut fp_holder: Option<crate::graph::item_arena::ItemRc> = None;
    let unwrapped = through_duplicate_ref(object);
    if let Some(fp) = unwrapped
        .as_dyn()
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        && crate::graph::unit_arena::must_rc(fp.property_name)
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .is_some()
    {
        fp_holder = Some(crate::graph::unit_arena::must_rc(fp.property_name));
        if let Some(rc) = fp_holder.as_ref() {
            effective_name = &***rc;
        }
    }

    let mut head: Option<String> = None;
    if !empty {
        let object_tokens = object.tokens(local_data);
        let renders_empty = object_tokens.renders_empty();
        if object.get_precedence() > PRECEDENCE_PRIMARY
            || object
                .as_any()
                .downcast_ref::<IntegerValueAvm2Item>()
                .is_some()
        {
            let object_tokens = object_tokens.render_as3();
            head = Some(format!("({object_tokens})"));
        } else if renders_empty {
            empty = true;
        } else {
            head = Some(object_tokens.render_as3());
        }
    }

    if empty {
        let mut parent_type: Option<TypeItem> = None;
        if local_data.class_index > -1
            && let (Some(abc), Some(constants)) = (&local_data.abc, &local_data.constants_avm2)
            && let Some(instance) = usize::try_from(local_data.class_index)
                .ok()
                .and_then(|idx| abc.instances.get(idx))
        {
            let instance_name_index = i32::try_from(instance.name).unwrap_or(i32::MAX);
            let chain = constants.multiname_get_name_with_namespace(
                instance_name_index,
                &local_data.used_deobfuscations,
                false,
            );
            parent_type = Some(TypeItem::from_chain(chain));
        }
        let qualifier_toks: String = get_shadowed_trait_qualifier(local_data, effective_name)
            .map_or_else(String::new, |qualifier| format!("{qualifier}."));
        // Java casts here for the name; unreachable when
        // `empty` came from a findproperty chain. Defensive
        // plain printing where Java would throw.
        let name_toks: String = if let Some(full) = effective_name
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
        {
            full.tokens_full(
                local_data,
                false,
                parent_type
                    .as_ref()
                    .map(|item| item as &dyn GraphTargetItem),
                is_static,
            )
            .render_as3()
        } else {
            effective_name.tokens(local_data).render_as3()
        };
        return ItemTokens::literal_as3(&format!("{qualifier_toks}{name_toks}"));
    }

    if let Some(full) = effective_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()
    {
        let return_type = object.return_type();
        let operator = if null_condition { "?." } else { "." };
        let multiname_index = full.multiname_index;
        let constants = local_data.constants_avm2.as_deref();
        let mut is_attribute = false;
        let mut is_valid_name = false;
        if let Some(constants) = constants
            && multiname_index >= 0
            && multiname_index < constants.get_multiname_count()
        {
            is_attribute = constants.multiname_is_attribute(multiname_index);
            let (local_name, _) = constants.multiname_get_name_and_custom_namespace(
                multiname_index,
                &HashSet::new(),
                &[],
                true,
                true,
                local_data.script_index,
            );
            if local_name == "*" {
                is_valid_name = true;
            }
            if is_attribute {
                is_valid_name = true;
            }
            if !constants
                .multiname_namespace_suffix(multiname_index)
                .is_empty()
            {
                is_valid_name = true;
            }
            if is_valid_as3_name(&local_name) {
                is_valid_name = true;
            }
        } else {
            // Java dereferences constantsAvm2; the port
            // keeps the out-of-range valid-name outcome.
            is_valid_name = true;
        }
        if !AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS {
            is_valid_name = true;
        }

        if is_attribute && let Some(namespace) = &full.namespace {
            // E4X namespace qualifiers cannot contain
            // property expressions such as
            // this.xmlNamespace. A QName keeps the runtime
            // namespace and also works for attribute
            // assignment and deletion.
            let name_toks: String = if let Some(name_item) = &full.name {
                crate::graph::item_arena::with_item(*name_item, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3()
            } else {
                let name_index =
                    constants.map_or(-1, |pool| pool.multiname_name_index(multiname_index));
                let text = match name_index.cmp(&0) {
                    std::cmp::Ordering::Greater => {
                        constants.map_or_else(String::new, |pool| pool.get_string(name_index))
                    }
                    std::cmp::Ordering::Equal => "*".to_string(),
                    std::cmp::Ordering::Less => String::new(),
                };
                StringAvm2Item::new(None, None, text)
                    .tokens(local_data)
                    .render_as3()
            };
            let head: String = head.unwrap_or_default();
            return ItemTokens::literal_as3(&format!(
                "{head}{operator}@[new QName({},{name_toks})]",
                crate::graph::item_arena::with_item(*namespace, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3()
            ));
        }

        // x[name] needs no dot, but x.ns::[name] and
        // x.@[name] do.
        let operator_toks: String =
            if is_valid_name && (full.name.is_none() || full.namespace.is_some() || is_attribute) {
                operator.to_string()
            } else {
                String::new()
            };
        let full_toks = full
            .tokens_full(
                local_data,
                true,
                Some(&**crate::graph::unit_arena::must_rc(return_type)),
                is_static,
            )
            .render_as3();
        let head: String = head.unwrap_or_default();
        return ItemTokens::literal_as3(&format!("{head}{operator_toks}{full_toks}"));
    }

    ItemTokens::literal_as3(&format!(
        "{}[{}]",
        head.unwrap_or_default(),
        effective_name.tokens(local_data).render_as3()
    ))
}
