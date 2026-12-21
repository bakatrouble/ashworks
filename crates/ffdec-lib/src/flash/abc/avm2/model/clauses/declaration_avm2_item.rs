// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.DeclarationAVM2Item`
//! (`toSource` has no Java counterpart here. The
//! `HighlightData` source-info assignments landed
//! in 6e-103 over `TargetBase.src_data`; the
//! `SetTypeIns.handleSetCoerce` value wrapping
//! landed in 6e-106. Branch declaredType timing
//! mirrors Java DeclarationAVM2Item.java:104-212
//! and value/fallback prints go through the span
//! funnel.)

use std::any::Any;

use crate::flash::abc::avm2::instructions::set_type_ins::handle_set_coerce;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::avm2_item::{Avm2Item, Avm2ItemBase, local_reg_name};
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;

/// Declaration item (Java `DeclarationAVM2Item`).
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Java DeclarationAVM2Item carries four independent boolean flags"
)]
pub struct DeclarationAvm2Item {
    avm2: Avm2ItemBase,
    /// Assignment (Java `assignment`).
    pub assignment: Box<dyn GraphTargetItem>,
    /// Declared type (Java `type`; nullable in Java).
    pub type_item: Option<Box<dyn GraphTargetItem>>,
    /// Type-is-null flag (Java `typeIsNull`).
    pub type_is_null: bool,
    /// Type-is-undefined flag (Java `typeIsUndefined`).
    pub type_is_undefined: bool,
    /// Type-is-numeric-default flag (Java
    /// `typeIsNumericDefault`).
    pub type_is_numeric_default: bool,
    /// Show-value flag (Java `showValue`).
    pub show_value: bool,
}

impl Clone for DeclarationAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            assignment: self.assignment.clone_box(),
            type_item: self.type_item.as_ref().map(|item| item.clone_box()),
            type_is_null: self.type_is_null,
            type_is_undefined: self.type_is_undefined,
            type_is_numeric_default: self.type_is_numeric_default,
            show_value: self.show_value,
        }
    }
}

impl DeclarationAvm2Item {
    /// Constructs the item (Java constructor; source
    /// and precedence come from the assignment).
    #[must_use]
    pub fn new(
        assignment: Box<dyn GraphTargetItem>,
        type_item: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        let precedence = assignment.get_precedence();
        let mut avm2 = Avm2ItemBase::new_with_value(None, None, precedence, None);
        avm2.base.src = assignment.get_src();
        avm2.base.line_start_item = assignment.get_line_start_item();
        Self {
            avm2,
            assignment,
            type_item,
            type_is_null: false,
            type_is_undefined: false,
            type_is_numeric_default: false,
            show_value: true,
        }
    }

    /// Constructs the item without a type (Java
    /// single-argument constructor).
    #[must_use]
    pub fn new_without_type(assignment: Box<dyn GraphTargetItem>) -> Self {
        Self::new(assignment, None)
    }
}

/// Whether a declared type is bounded (Java
/// `type != null && !type.equals(TypeItem.UNBOUNDED) &&
/// !type.equals(TypeItem.UNKNOWN)`).
fn type_is_bounded(item: &dyn GraphTargetItem) -> bool {
    match item.as_any().downcast_ref::<TypeItem>() {
        None => true,
        Some(type_item) => {
            !type_item.type_eq(&TypeItem::unknown())
                && !type_item.type_eq(&TypeItem::from_name(Some("*")))
        }
    }
}

/// Declared type for src-data (Java
/// `(type instanceof TypeItem) ? ((TypeItem) type)
/// .fullTypeName: DottedChain.ALL`).
fn declared_type_of(type_item: Option<&dyn GraphTargetItem>) -> DottedChain {
    match type_item.and_then(|item| item.as_any().downcast_ref::<TypeItem>()) {
        Some(type_item) => type_item.full_type_name.clone(),
        None => DottedChain::all(),
    }
}

impl GraphTargetItem for DeclarationAvm2Item {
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
        if let Some(type_item) = &self.type_item {
            visitor.visit(type_item.as_ref());
        }
        visitor.visit(self.assignment.as_ref());
    }

    #[expect(
        clippy::too_many_lines,
        reason = "single Java method port (DeclarationAVM2Item.appendTo branches)"
    )]
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let assignment_any = self.assignment.as_any();
        if let Some(local_reg) = assignment_any.downcast_ref::<LocalRegAvm2Item>() {
            let local_name = local_reg_name(
                &local_data.local_reg_names,
                local_reg.reg_index,
                &local_data.used_deobfuscations,
            );
            // Java DeclarationAVM2Item (:108-120).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(local_name.clone());
                src_data.declaration = true;
                src_data.reg_index = local_reg.reg_index;
            }
            let type_toks: String = (if let Some(type_item) = &self.type_item
                && type_is_bounded(type_item.as_ref())
            {
                self.base().src_data_mut().declared_type =
                    Some(declared_type_of(Some(type_item.as_ref())));
                Some(format!(
                    ":{}",
                    type_item
                        .tokens_try_with(local_data, "", false)
                        .render_as3()
                ))
            } else {
                self.base().src_data_mut().declared_type = Some(DottedChain::all());
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!("var {local_name}{type_toks}"));
        }
        if let Some(get_slot) = assignment_any.downcast_ref::<GetSlotAvm2Item>() {
            // Java DeclarationAVM2Item (:127-133).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(get_slot.get_name_as_str(local_data));
                src_data.declaration = true;
            }
            let type_toks: String = (if let Some(type_item) = &self.type_item
                && type_is_bounded(type_item.as_ref())
            {
                self.base().src_data_mut().declared_type =
                    Some(declared_type_of(Some(type_item.as_ref())));
                Some(format!(
                    ":{}",
                    type_item
                        .tokens_try_with(local_data, "", false)
                        .render_as3()
                ))
            } else {
                self.base().src_data_mut().declared_type = Some(DottedChain::all());
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!(
                "var {}{type_toks}",
                get_slot.name_tokens(local_data).render_as3()
            ));
        }
        if let Some(set_local) = assignment_any.downcast_ref::<SetLocalAvm2Item>() {
            let local_name = local_reg_name(
                &local_data.local_reg_names,
                set_local.reg_index,
                &local_data.used_deobfuscations,
            );
            // Java DeclarationAVM2Item (:145-152).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(local_name.clone());
                src_data.declaration = true;
                src_data.reg_index = set_local.reg_index;
                src_data.declared_type = Some(declared_type_of(self.type_item.as_deref()));
            }
            let set_item = set_local;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                type_item
                    .tokens_try_with(local_data, "", false)
                    .render_as3()
            });
            let value_toks: String = (if self.show_value {
                set_item.get_value().map(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    let value_toks_inner = handle_set_coerce(
                        crate::graph::item_arena::clone_id(value),
                        self.type_item.as_ref().map(|item| item.clone_box()),
                    )
                    .tokens_try_with(local_data, "", false)
                    .render_as3();
                    format!(" = {value_toks_inner}")
                })
            } else {
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!("var {local_name}:{type_toks}{value_toks}"));
        }
        if let Some(set_slot) = assignment_any.downcast_ref::<SetSlotAvm2Item>() {
            // Java DeclarationAVM2Item (:163-169).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(set_slot.get_name_as_str(local_data));
                src_data.declaration = true;
                src_data.declared_type = Some(declared_type_of(self.type_item.as_deref()));
            }
            let set_item = set_slot;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                type_item
                    .tokens_try_with(local_data, "", false)
                    .render_as3()
            });
            let value_toks: String = (if self.show_value {
                set_item.get_value().map(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    let value_toks_inner = handle_set_coerce(
                        crate::graph::item_arena::clone_id(value),
                        self.type_item.as_ref().map(|item| item.clone_box()),
                    )
                    .tokens_try_with(local_data, "", false)
                    .render_as3();
                    format!(" = {value_toks_inner}")
                })
            } else {
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!(
                "var {}:{type_toks}{value_toks}",
                set_slot.name_tokens(local_data).render_as3()
            ));
        }
        if let Some(set_property) = assignment_any.downcast_ref::<SetPropertyAvm2Item>() {
            let resolved_name = set_property
                .property_name
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
                .and_then(|item| item.resolved_multiname_name.clone());
            // Java DeclarationAVM2Item (:184-190): src-data
            // localName = resolvedMultinameName; printed via
            // printIdentifier (SWF None + cloned used set).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name.clone_from(&resolved_name);
                src_data.declaration = true;
                src_data.declared_type = Some(declared_type_of(self.type_item.as_deref()));
            }
            let mut used = local_data.used_deobfuscations.clone();
            let printed = crate::flash::identifiers_deobfuscation::print::print_identifier(
                None,
                &mut used,
                true,
                resolved_name.as_deref().unwrap_or(""),
                &[],
            );
            let set_item = set_property;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                type_item
                    .tokens_try_with(local_data, "", false)
                    .render_as3()
            });
            let value_toks: String = (if self.show_value {
                set_item.get_value().map(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    let value_toks_inner = handle_set_coerce(
                        crate::graph::item_arena::clone_id(value),
                        self.type_item.as_ref().map(|item| item.clone_box()),
                    )
                    .tokens_try_with(local_data, "", false)
                    .render_as3();
                    format!(" = {value_toks_inner}")
                })
            } else {
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!("var {printed}:{type_toks}{value_toks}"));
        }
        let assignment_toks = self
            .assignment
            .tokens_try_with(local_data, "", false)
            .render_as3();
        let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
            type_item
                .tokens_try_with(local_data, "", false)
                .render_as3()
        });
        ItemTokens::literal_as3(&format!("var {assignment_toks}:{type_toks}"))
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        match &self.type_item {
            Some(type_item) => type_item.clone_box(),
            None => TypeItem::unbounded_boxed(),
        }
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<DeclarationAvm2Item>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::objects_value_equals(
                    self.assignment.as_ref(),
                    other_item.assignment.as_ref(),
                ) && match (&self.type_item, &other_item.type_item) {
                    (None, None) => true,
                    (Some(a), Some(b)) => crate::graph::graph_target_item::objects_value_equals(
                        a.as_ref(),
                        b.as_ref(),
                    ),
                    _ => false,
                }
            })
    }
}

impl Avm2Item for DeclarationAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for DeclarationAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
