//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.InitVectorAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Init-vector item (Java `InitVectorAVM2Item`).
#[derive(Debug)]
pub struct InitVectorAvm2Item {
    avm2: Avm2ItemBase,
    /// Subtype (Java `subtype`).
    pub subtype: Box<dyn GraphTargetItem>,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<Box<dyn GraphTargetItem>>,
    /// Opened namespaces (Java `openedNamespaces`;
    /// only used by the deferred `toSource`).
    pub opened_namespaces:
        Vec<crate::flash::abc::avm2::parser::script::namespace_item::NamespaceItem>,
}

impl Clone for InitVectorAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            subtype: self.subtype.clone_box(),
            arguments: self.arguments.iter().map(|item| item.clone_box()).collect(),
            opened_namespaces: self.opened_namespaces.clone(),
        }
    }
}

impl InitVectorAvm2Item {
    /// `__AS3__.vec` chain (Java `VECTOR_PACKAGE`).
    #[must_use]
    pub fn vector_package() -> crate::graph::dotted_chain::DottedChain {
        crate::graph::dotted_chain::DottedChain::from_parts(&["__AS3__", "vec"])
    }

    /// `__AS3__.vec.Vector` chain (Java `VECTOR_FQN`).
    #[must_use]
    pub fn vector_fqn() -> crate::graph::dotted_chain::DottedChain {
        crate::graph::dotted_chain::DottedChain::from_parts(&["__AS3__", "vec", "Vector"])
    }

    /// `__AS3__.vec.Vector$int` chain (Java `VECTOR_INT`).
    #[must_use]
    pub fn vector_int() -> crate::graph::dotted_chain::DottedChain {
        crate::graph::dotted_chain::DottedChain::from_parts(&["__AS3__", "vec", "Vector$int"])
    }

    /// `__AS3__.vec.Vector$double` chain (Java
    /// `VECTOR_DOUBLE`).
    #[must_use]
    pub fn vector_double() -> crate::graph::dotted_chain::DottedChain {
        crate::graph::dotted_chain::DottedChain::from_parts(&["__AS3__", "vec", "Vector$double"])
    }

    /// `__AS3__.vec.Vector$uint` chain (Java `VECTOR_UINT`).
    #[must_use]
    pub fn vector_uint() -> crate::graph::dotted_chain::DottedChain {
        crate::graph::dotted_chain::DottedChain::from_parts(&["__AS3__", "vec", "Vector$uint"])
    }

    /// `__AS3__.vec.Vector$object` chain (Java
    /// `VECTOR_OBJECT`).
    #[must_use]
    pub fn vector_object() -> crate::graph::dotted_chain::DottedChain {
        crate::graph::dotted_chain::DottedChain::from_parts(&["__AS3__", "vec", "Vector$object"])
    }

    /// Constructs the item (Java first constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        subtype: Box<dyn GraphTargetItem>,
        arguments: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            subtype,
            arguments,
            opened_namespaces: Vec::new(),
        }
    }

    /// Constructs the item with opened namespaces
    /// (Java second constructor).
    #[must_use]
    pub fn new_with_opened_namespaces(
        subtype: Box<dyn GraphTargetItem>,
        arguments: Vec<Box<dyn GraphTargetItem>>,
        opened_namespaces: Vec<
            crate::flash::abc::avm2::parser::script::namespace_item::NamespaceItem,
        >,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                None,
                None,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            subtype,
            arguments,
            opened_namespaces,
        }
    }

    /// Java `hashCode()` (`31`-based over subtype and
    /// arguments; the list hash is Java's 31-fold).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let list_hash = self.arguments.iter().fold(1i32, |acc, item| {
            acc.wrapping_mul(31)
                .wrapping_add(super::avm2_item::objects_hash_code(Some(item.as_ref())))
        });
        let mut hash = 31 * 5 + super::avm2_item::objects_hash_code(Some(self.subtype.as_ref()));
        hash = 31 * hash + list_hash;
        hash
    }
}

impl GraphTargetItem for InitVectorAvm2Item {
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
        visitor.visit(self.subtype.as_ref());
        for argument in &self.arguments {
            visitor.visit(argument.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        out.append("<");
        out.append(
            self.subtype
                .tokens_try_with(local_data, "", false)
                .into_as3(),
        );
        out.append(">[");
        for (index, argument) in self.arguments.iter().enumerate() {
            if index > 0 {
                out.append(",");
            }
            out.append(argument.tokens_try_with(local_data, "", false).into_as3());
        }
        out.append("]");
        ItemTokens::As3(out)
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        Box::new(super::apply_type_avm2_item::ApplyTypeAvm2Item::new(
            None,
            None,
            Box::new(TypeItem::from_chain(Self::vector_fqn())),
            vec![self.subtype.clone_box()],
        ))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<InitVectorAvm2Item>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::objects_value_equals(
                    self.subtype.as_ref(),
                    other_item.subtype.as_ref(),
                ) && self.arguments.len() == other_item.arguments.len()
                    && self
                        .arguments
                        .iter()
                        .zip(other_item.arguments.iter())
                        .all(|(a, b)| {
                            crate::graph::graph_target_item::objects_value_equals(
                                a.as_ref(),
                                b.as_ref(),
                            )
                        })
            })
    }
}

impl Avm2Item for InitVectorAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for InitVectorAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
