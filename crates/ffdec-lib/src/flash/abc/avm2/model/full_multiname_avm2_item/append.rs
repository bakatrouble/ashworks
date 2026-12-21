// SPDX-License-Identifier: LGPL-3.0-or-later
//! Printing port (split of
//! `full_multiname_avm2_item`): Java
//! `FullMultinameAVM2Item.appendTo` overload plus its
//! `getGeneratedNamespace` / unsigned-decimal helpers.
//! See the parent module for the stand-in list.

use std::collections::HashSet;

use crate::flash::abc::avm2::avm2_constant_pool::{
    Avm2ConstantPool, KIND_NAMESPACE, namespace_kind_to_prefix,
};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;

use super::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::avm2_item::AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS;
use crate::flash::abc::avm2::model::avm2_item::format_property::{
    get_lexical_package_property_name, is_valid_as3_name,
};
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;

impl FullMultinameAvm2Item {
    /// Appends the full multiname form (Java `appendTo`
    /// overload). `parent_type` feeds the Java
    /// `AbcIndexing.isPropertyAmbiguous` check when it
    /// is a `TypeItem` and the caller set
    /// `LocalData.abc_index`.
    #[expect(
        clippy::too_many_lines,
        reason = "Java appendTo overload kept whole (single algorithm)"
    )]
    pub fn tokens_full(
        &self,
        local_data: &LocalData,
        after_dot: bool,
        parent_type: Option<&dyn GraphTargetItem>,
        _is_static: bool,
    ) -> ItemTokens {
        let constants = local_data.constants_avm2.as_deref();
        let at_toks: String = (if self.is_runtime_name_attribute(constants) {
            Some("@".to_string())
        } else {
            None
        })
        .unwrap_or_default();
        let ns_toks: String = self.namespace.as_ref().map_or_default(|namespace| {
            format!(
                "{}::",
                crate::graph::item_arena::with_item(*namespace, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3()
            )
        });
        if let Some(name) = &self.name {
            // Java has separate IntegerValueAVM2Item /
            // other branches with identical bodies.
            return ItemTokens::literal_as3(&format!(
                "{at_toks}{ns_toks}[{}]",
                crate::graph::item_arena::with_item(*name, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3()
            ));
        }
        let Some(constants) = constants else {
            // Java dereferences constantsAvm2 here (NPE);
            // the port falls back to the out-of-range form.
            let multiname_index = self.multiname_index.to_string();
            return ItemTokens::literal_as3(&format!(
                "{at_toks}{ns_toks}§§multiname({multiname_index})"
            ));
        };
        let fully_qualified_names: &[DottedChain] = if after_dot {
            &[]
        } else {
            &local_data.fully_qualified_names
        };
        if self.multiname_index > 0 && self.multiname_index < constants.get_multiname_count() {
            if !after_dot
                && !self.property
                && let Some(package_property) =
                    get_lexical_package_property_name(self.multiname_index, local_data)
            {
                return ItemTokens::literal_as3(&format!("{at_toks}{ns_toks}{package_property}"));
            }
            let used_empty: HashSet<String> = HashSet::new();
            let simple_name = constants.multiname_get_name(
                self.multiname_index,
                &used_empty,
                fully_qualified_names,
                true,
                false,
            );
            if simple_name == "*" {
                return ItemTokens::literal_as3(&format!("{at_toks}{ns_toks}*"));
            }
            let is_attribute = constants.multiname_is_attribute(self.multiname_index);
            let namespace_suffix = constants.multiname_namespace_suffix(self.multiname_index);
            let (local_name, mut custom_ns) = if !is_attribute
                && after_dot
                && namespace_suffix.is_empty()
                && AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS
            {
                constants.multiname_get_name_and_custom_namespace(
                    self.multiname_index,
                    &used_empty,
                    fully_qualified_names,
                    true,
                    true,
                    local_data.script_index,
                )
            } else {
                constants.multiname_get_name_and_custom_namespace(
                    self.multiname_index,
                    &local_data.used_deobfuscations,
                    fully_qualified_names,
                    false,
                    true,
                    local_data.script_index,
                )
            };
            let mut local_namespace = false;
            let global_namespace =
                constants.find_custom_ns_of_multiname(self.multiname_index, -1, -1);
            if custom_ns.is_none()
                && global_namespace
                    .as_ref()
                    .is_none_or(crate::graph::dotted_chain::DottedChain::is_empty)
            {
                let mut resolved = constants.find_custom_ns_of_multiname(
                    self.multiname_index,
                    local_data.class_index,
                    -1,
                );
                if resolved
                    .as_ref()
                    .is_none_or(crate::graph::dotted_chain::DottedChain::is_empty)
                {
                    resolved = generated_namespace_for_multiname(
                        local_data,
                        constants,
                        self.multiname_index,
                    );
                }
                if let Some(chain) = resolved.filter(|chain| !chain.is_empty()) {
                    custom_ns = Some(chain);
                    local_namespace = true;
                }
            }
            // Java isAmbiguous via AbcIndexing when the
            // parent type is a TypeItem
            // (FullMultinameAVM2Item.java:259-264).
            let is_ambiguous: Option<bool> = parent_type
                .and_then(|parent| {
                    parent
                        .as_any()
                        .downcast_ref::<crate::graph::type_item::TypeItem>()
                })
                .and_then(|parent_item| {
                    let raw_name = constants.multiname_get_name(
                        self.multiname_index,
                        &local_data.used_deobfuscations,
                        fully_qualified_names,
                        true,
                        true,
                    );
                    let parent_name = parent_item.full_type_name.to_string();
                    let abc_index = local_data.abc_index.as_ref()?;
                    let abc_pos = local_data
                        .abc
                        .as_ref()
                        .and_then(|abc| abc_index.abc_pos_of(abc));
                    abc_index.is_property_ambiguous(abc_pos, &raw_name, &parent_name, true, true)
                });
            let mut prefix_toks: String = String::new();
            if local_namespace || is_ambiguous.is_none() || is_ambiguous == Some(true) {
                if let Some(custom) = &custom_ns {
                    let ns_name = custom.get_last().to_string();
                    // Java FullMultinameAVM2Item.java:274:
                    // printIdentifier(swf, used, true, nsname);
                    // SWF None + cloned used set (FindDef doc).
                    let mut used = local_data.used_deobfuscations.clone();
                    let identifier =
                        crate::flash::identifiers_deobfuscation::print::print_identifier(
                            None,
                            &mut used,
                            true,
                            &ns_name,
                            &[],
                        );
                    prefix_toks = format!("{identifier}::");
                } else if is_ambiguous.is_some()
                    && let Some((kind, _)) =
                        constants.multiname_single_namespace(self.multiname_index)
                    && let Some(prefix) = namespace_kind_to_prefix(kind)
                {
                    prefix_toks = format!("{prefix}::");
                }
            }
            let name_toks: String = if !is_attribute
                && after_dot
                && namespace_suffix.is_empty()
                && AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS
            {
                if is_valid_as3_name(&local_name) {
                    ItemTokens::literal_as3(&local_name).render_as3()
                } else if is_unsigned_decimal(&local_name) {
                    format!("[{local_name}]")
                } else {
                    let text = format!("\"{}\"", escape_action_script_string(&local_name));
                    format!("[{text}]")
                }
            } else {
                ItemTokens::literal_as3(&local_name).render_as3()
            };
            ItemTokens::literal_as3(&format!("{at_toks}{ns_toks}{prefix_toks}{name_toks}"))
        } else {
            let multiname_index = self.multiname_index.to_string();
            ItemTokens::literal_as3(&format!("{at_toks}{ns_toks}§§multiname({multiname_index})"))
        }
    }
}

/// Generated namespace for a multiname (Java
/// `getGeneratedNamespace(Multiname,
/// constants)`).
fn generated_namespace_for_multiname(
    local_data: &LocalData,
    constants: &Avm2ConstantPool,
    multiname_index: i32,
) -> Option<DottedChain> {
    if constants.multiname_simple_namespace_kind(multiname_index) != KIND_NAMESPACE {
        return None;
    }
    let uri = constants
        .multiname_simple_namespace_name(multiname_index)?
        .to_raw_string();
    local_data.generated_namespace(&uri).cloned()
}

/// Java regex `^0|[1-9][0-9]*$` (note: alternation, so a
/// leading `0` alone also matches).
fn is_unsigned_decimal(text: &str) -> bool {
    if text.starts_with('0') {
        return true;
    }
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if ('1'..='9').contains(&first) => chars.all(|ch| ch.is_ascii_digit()),
        _ => false,
    }
}
