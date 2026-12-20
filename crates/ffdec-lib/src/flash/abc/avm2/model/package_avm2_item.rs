//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.PackageAVM2Item`
//! (`toSource` has no Java counterpart here; Java `returnType()` returns null — the port substitutes the unbounded type, as elsewhere.)

use genco::quote;
use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Package item (Java `PackageAVM2Item`).
#[derive(Debug)]
pub struct PackageAvm2Item {
    avm2: Avm2ItemBase,
    /// Package items (Java `items`).
    pub items: Vec<Box<dyn GraphTargetItem>>,
    /// Package name (Java `packageName`).
    pub package_name: String,
}

impl Clone for PackageAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            items: self.items.iter().map(|item| item.clone_box()).collect(),
            package_name: self.package_name.clone(),
        }
    }
}

impl PackageAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(items: Vec<Box<dyn GraphTargetItem>>, package_name: String) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                None,
                None,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            items,
            package_name,
        }
    }

    /// Package name (Java `getPackageName`).
    #[must_use]
    pub fn get_package_name(&self) -> &str {
        &self.package_name
    }

    /// Adds an item (Java `addItem`).
    pub fn add_item(&mut self, item: Box<dyn GraphTargetItem>) {
        self.items.push(item);
    }
}

impl GraphTargetItem for PackageAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        for item in &self.items {
            visitor.visit(item.as_ref());
        }
    }

    fn visit_children_no_block(&self, _visitor: &mut dyn GraphTargetVisitorInterface) {}

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Java PackageAVM2Item.appendTo (:52-55):
        // appendNoHilight("package") + appendNoHilight(" " +
        // printable name) (appendNoHilight landed 6e-101;
        // SWF None + cloned used set — see FindDef doc).
        let name_toks: Option<genco_lang_as3::Tokens> = if self.package_name.is_empty() {
            None
        } else {
            let chain = crate::graph::dotted_chain::DottedChain::parse_with_suffix(Some(
                &self.package_name,
            ));
            let mut used = local_data.used_deobfuscations.clone();
            let printed = chain.to_printable_string(&mut used, None, true);
            Some(quote!($[' ']$printed))
        };
        let items_toks =
            crate::graph::graph::Graph::graph_to_tokens(&self.items, local_data).into_as3();
        ItemTokens::As3(quote! {
            package$name_toks {
                $(ref toks { toks.indent(); }) $['\r']
                $items_toks
                $(ref toks { toks.unindent(); }) $['\r']
            }
            $['\r']
        })
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<PackageAvm2Item>()
            .is_some_and(|other_item| {
                self.package_name == other_item.package_name
                    && self.items.len() == other_item.items.len()
                    && self
                        .items
                        .iter()
                        .zip(other_item.items.iter())
                        .all(|(a, b)| {
                            crate::graph::graph_target_item::objects_value_equals(
                                a.as_ref(),
                                b.as_ref(),
                            )
                        })
            })
    }
}

impl Avm2Item for PackageAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for PackageAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
