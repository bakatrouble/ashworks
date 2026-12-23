// SPDX-License-Identifier: LGPL-3.0-or-later
//! Printing port (split of `full_multiname_avm2_item`): Java
//! `FullMultinameAVM2Item.appendTo` overload. See parent module.

use std::collections::HashSet;
use std::fmt::Write as _;

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};
use ash_ids::Symbol;

use crate::flash::abc::avm2::avm2_constant_pool::{
    Avm2ConstantPool, KIND_NAMESPACE, namespace_kind_to_prefix,
};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};

use super::FullMultinameAvm2Item;
use super::qualifier::{NameForm, combined_qualifier, qualified_expr};
use crate::flash::abc::avm2::model::avm2_item::AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS;
use crate::flash::abc::avm2::model::avm2_item::format_property::{
    get_lexical_package_property_name, is_valid_as3_name,
};
use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::graph::item_arena::with_item;
use crate::graph::type_item::TypeItem;

#[derive(Clone, Copy)]
struct LocalNamePairInputs<'a> {
    constants: &'a Avm2ConstantPool,
    fully_qualified_names: &'a [DottedChain],
    is_attribute: bool,
    after_dot: bool,
    namespace_suffix: &'a str,
}
#[derive(Clone, Copy)]
struct TokensIndexedInputs<'a> {
    constants: &'a Avm2ConstantPool,
    fully_qualified_names: &'a [DottedChain],
    after_dot: bool,
    parent_type: Option<&'a TypeItem>,
    head: &'a (bool, Option<As3Expr>),
}

impl FullMultinameAvm2Item {
    /// Attribute flag and namespace qualifier expression.
    fn tokens_head(&self, shared: &SharedContext, state: &RenderState) -> (bool, Option<As3Expr>) {
        let constants = shared.constants_avm2.as_deref();
        let is_attr = self.is_runtime_name_attribute(constants);
        let qualifier = self.namespace.as_ref().and_then(|namespace| {
            with_item(*namespace, |item| item.tokens(shared, state)).map(ItemTokens::expr_as3)
        });
        (is_attr, qualifier)
    }

    /// Local name and custom namespace of an indexed multiname.
    fn tokens_local_name_pair(
        &self,
        shared: &SharedContext,
        state: &RenderState,
        args: &LocalNamePairInputs<'_>,
    ) -> (String, Option<DottedChain>) {
        let LocalNamePairInputs {
            constants,
            fully_qualified_names,
            is_attribute,
            after_dot,
            namespace_suffix,
        } = *args;
        let used_empty: HashSet<String> = HashSet::new();
        if !is_attribute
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
                shared.script_index,
            )
        } else {
            constants.multiname_get_name_and_custom_namespace(
                self.multiname_index,
                &state.used_deobfuscations,
                fully_qualified_names,
                false,
                true,
                shared.script_index,
            )
        }
    }

    /// Resolves the custom namespace when none is recorded.
    fn tokens_custom_ns(
        &self,
        shared: &SharedContext,
        state: &RenderState,
        constants: &Avm2ConstantPool,
        custom_ns: Option<DottedChain>,
    ) -> (Option<DottedChain>, bool) {
        let mut custom_ns = custom_ns;
        let mut local_namespace = false;
        let global_namespace = constants.find_custom_ns_of_multiname(self.multiname_index, -1, -1);
        if custom_ns.is_none() && global_namespace.as_ref().is_none_or(DottedChain::is_empty) {
            let mut resolved =
                constants.find_custom_ns_of_multiname(self.multiname_index, shared.class_index, -1);
            if resolved.as_ref().is_none_or(DottedChain::is_empty) {
                resolved = generated_namespace_for_multiname(
                    shared,
                    state,
                    constants,
                    self.multiname_index,
                );
            }
            if let Some(chain) = resolved.filter(|chain| !chain.is_empty()) {
                custom_ns = Some(chain);
                local_namespace = true;
            }
        }
        (custom_ns, local_namespace)
    }

    /// Ambiguity probe via the ABC index (Java
    /// `FullMultinameAVM2Item.java:259-264`).
    fn tokens_is_ambiguous(
        &self,
        shared: &SharedContext,
        state: &RenderState,
        constants: &Avm2ConstantPool,
        fully_qualified_names: &[DottedChain],
        parent_type: Option<&TypeItem>,
    ) -> Option<bool> {
        parent_type.and_then(|parent_item| {
            let raw_name = constants.multiname_get_name(
                self.multiname_index,
                &state.used_deobfuscations,
                fully_qualified_names,
                true,
                true,
            );
            let parent_name = parent_item.full_type_name.to_string();
            let abc_index = shared.abc_index.as_ref()?;
            let abc_pos = shared
                .abc
                .as_ref()
                .and_then(|abc| abc_index.abc_pos_of(abc));
            abc_index.is_property_ambiguous(abc_pos, &raw_name, &parent_name, true, true)
        })
    }

    /// Namespace qualifier expression of an indexed
    /// multiname.
    fn tokens_prefix(
        &self,
        _shared: &SharedContext,
        state: &RenderState,
        constants: &Avm2ConstantPool,
        custom_ns: Option<&DottedChain>,
        local_namespace: bool,
        is_ambiguous: Option<bool>,
    ) -> Option<As3Expr> {
        if local_namespace || is_ambiguous.is_none() || is_ambiguous == Some(true) {
            if let Some(custom) = custom_ns {
                let ns_name = custom.get_last().to_string();
                // Java FullMultinameAVM2Item.java:274:
                // printIdentifier(swf, used, true, nsname);
                // SWF None + cloned used set (FindDef doc).
                let mut used = state.used_deobfuscations.clone();
                let identifier = print_identifier(None, &mut used, true, &ns_name, &[]);
                return Some(ItemTokens::as3_parsed(&identifier));
            }
            if is_ambiguous.is_some()
                && let Some((kind, _)) = constants.multiname_single_namespace(self.multiname_index)
                && let Some(prefix) = namespace_kind_to_prefix(kind)
            {
                return Some(ItemTokens::as3_parsed(prefix));
            }
        }
        None
    }

    /// Name tokens of an indexed multiname.
    fn tokens_name(
        local_name: &str,
        is_attribute: bool,
        namespace_suffix: &str,
        after_dot: bool,
    ) -> NameForm {
        if !is_attribute
            && after_dot
            && namespace_suffix.is_empty()
            && AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS
        {
            if is_valid_as3_name(local_name) {
                NameForm::Plain(Symbol::intern(
                    &ItemTokens::as3_expr(ItemTokens::as3_parsed(local_name)).render_as3(),
                ))
            } else if is_unsigned_decimal(local_name) {
                NameForm::Computed(As3Expr::spanless(As3ExprKind::Number(
                    local_name.to_string(),
                )))
            } else {
                NameForm::Computed(As3Expr::spanless(As3ExprKind::Str(local_name.to_string())))
            }
        } else {
            NameForm::Plain(Symbol::intern(
                &ItemTokens::as3_expr(ItemTokens::as3_parsed(local_name)).render_as3(),
            ))
        }
    }

    /// In-range indexed multiname form.
    fn tokens_indexed(
        &self,
        shared: &SharedContext,
        state: &RenderState,
        args: &TokensIndexedInputs<'_>,
    ) -> ItemTokens {
        let TokensIndexedInputs {
            constants,
            fully_qualified_names,
            after_dot,
            parent_type,
            head,
        } = *args;
        let (is_attr, ns_qualifier) = head;
        if !after_dot
            && !self.property
            && let Some(package_property) =
                get_lexical_package_property_name(self.multiname_index, shared, state)
        {
            return ItemTokens::as3_expr(qualified_expr(
                ns_qualifier.clone(),
                Some(Symbol::intern(&package_property)),
                None,
                *is_attr,
            ));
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
            return ItemTokens::as3_expr(qualified_expr(
                ns_qualifier.clone(),
                None,
                None,
                *is_attr,
            ));
        }
        let is_attribute = constants.multiname_is_attribute(self.multiname_index);
        let namespace_suffix = constants.multiname_namespace_suffix(self.multiname_index);
        let (local_name, custom_ns) = self.tokens_local_name_pair(
            shared,
            state,
            &LocalNamePairInputs {
                constants,
                fully_qualified_names,
                is_attribute,
                after_dot,
                namespace_suffix: &namespace_suffix,
            },
        );
        let (custom_ns, local_namespace) =
            self.tokens_custom_ns(shared, state, constants, custom_ns);
        let is_ambiguous =
            self.tokens_is_ambiguous(shared, state, constants, fully_qualified_names, parent_type);
        let prefix = self.tokens_prefix(
            shared,
            state,
            constants,
            custom_ns.as_ref(),
            local_namespace,
            is_ambiguous,
        );
        let qualifier = combined_qualifier(ns_qualifier.clone(), prefix);
        let (name_symbol, computed) =
            match Self::tokens_name(&local_name, is_attribute, &namespace_suffix, after_dot) {
                NameForm::Plain(symbol) => (Some(symbol), None),
                NameForm::Computed(expr) => (None, Some(expr)),
            };
        ItemTokens::as3_expr(qualified_expr(qualifier, name_symbol, computed, *is_attr))
    }

    /// Appends the full multiname form (Java `appendTo`
    /// overload). `parent_type` feeds the Java
    /// `AbcIndexing.isPropertyAmbiguous` check when it
    /// is a `TypeItem` and the caller set
    /// `LocalData.abc_index`.
    #[must_use]
    pub fn tokens_full(
        &self,
        shared: &SharedContext,
        state: &RenderState,
        after_dot: bool,
        parent_type: Option<&TypeItem>,
        _is_static: bool,
    ) -> ItemTokens {
        let (is_attr, ns_qualifier) = self.tokens_head(shared, state);
        if let Some(name) = &self.name {
            // Java has separate IntegerValueAVM2Item /
            // other branches with identical bodies.
            let computed = with_item(*name, |item| item.tokens(shared, state)).map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            );
            return ItemTokens::as3_expr(qualified_expr(
                ns_qualifier.clone(),
                None,
                Some(computed),
                is_attr,
            ));
        }
        let constants = shared.constants_avm2.as_deref();
        let Some(constants) = constants else {
            // Java dereferences constantsAvm2 here (NPE);
            // the port falls back to the out-of-range form.
            return multiname_fallback(self.multiname_index, is_attr, ns_qualifier.as_ref());
        };
        let fully_qualified_names: &[DottedChain] = if after_dot {
            &[]
        } else {
            &state.fully_qualified_names
        };
        if self.multiname_index > 0 && self.multiname_index < constants.get_multiname_count() {
            self.tokens_indexed(
                shared,
                state,
                &TokensIndexedInputs {
                    constants,
                    fully_qualified_names,
                    after_dot,
                    parent_type,
                    head: &(is_attr, ns_qualifier),
                },
            )
        } else {
            multiname_fallback(self.multiname_index, is_attr, ns_qualifier.as_ref())
        }
    }
}

/// Generated namespace for a multiname (Java
/// `getGeneratedNamespace(Multiname,
/// constants)`).
fn generated_namespace_for_multiname(
    shared: &SharedContext,
    _state: &RenderState,
    constants: &Avm2ConstantPool,
    multiname_index: i32,
) -> Option<DottedChain> {
    if constants.multiname_simple_namespace_kind(multiname_index) != KIND_NAMESPACE {
        return None;
    }
    let uri = constants
        .multiname_simple_namespace_name(multiname_index)?
        .to_raw_string();
    shared.generated_namespace(&uri).cloned()
}

/// Out-of-range multiname fallback (`§§multiname(i)`).
fn multiname_fallback(index: i32, is_attr: bool, qualifier: Option<&As3Expr>) -> ItemTokens {
    let pseudo = As3Expr::spanless(As3ExprKind::PseudoCall {
        name: "§§multiname".to_string(),
        args: vec![As3Expr::spanless(As3ExprKind::Number(index.to_string()))],
    });
    if !is_attr && qualifier.is_none() {
        return ItemTokens::as3_expr(pseudo);
    }
    let mut text = String::new();
    if is_attr {
        text.push('@');
    }
    if let Some(expr) = qualifier {
        text.push_str(&ItemTokens::as3_expr(expr.clone()).render_as3());
        text.push_str("::");
    }
    let _ = write!(text, "§§multiname({index})");
    ItemTokens::as3_expr(ItemTokens::as3_parsed(&text))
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
