// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::default_needed_sources;
use crate::graph::graph_target_item::defaults;
use crate::graph::graph_target_item::helpers;
use crate::graph::graph_target_item::simplify_something;
use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::model::and_or_items::AndItem;
use crate::graph::model::and_or_items::OrItem;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;

use super::GraphItem;

impl GraphItem {
    /// Java `visit_children` dispatch.
    pub fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if Self::visit_children_chunk_0(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_1(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_2(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_3(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_4(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_5(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_6(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_7(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_8(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_9(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_10(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_11(self, visitor) {
            return;
        }
        if Self::visit_children_chunk_12(self, visitor) {
            return;
        }
        defaults::visit_children(self.base(), visitor);
    }
    /// Java `visit_children_no_block` dispatch.
    pub fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        match self {
            Self::DoWhileItem(b) => b.visit_children_no_block(visitor),
            Self::ForEachInAvm2Item(b) => b.visit_children_no_block(visitor),
            Self::ForInAvm2Item(b) => b.visit_children_no_block(visitor),
            Self::ForItem(b) => b.visit_children_no_block(visitor),
            Self::GotoItem(_) => <GotoItem>::visit_children_no_block(visitor),
            Self::IfItem(b) => b.visit_children_no_block(visitor),
            Self::SharedItem(b) => b.visit_children_no_block(visitor),
            Self::SwitchItem(b) => b.visit_children_no_block(visitor),
            Self::TryAvm2Item(b) => b.visit_children_no_block(visitor),
            Self::WhileItem(b) => b.visit_children_no_block(visitor),
            Self::WithAvm2Item(b) => b.visit_children_no_block(visitor),
            _ => self.visit_children(visitor),
        }
    }
    /// Java `visit_recursively` dispatch.
    pub fn visit_recursively(
        &self,
        self_id: ItemId,
        visitor: &mut dyn GraphTargetVisitorInterface,
    ) {
        match self {
            Self::SharedItem(b) => b.visit_recursively(self_id, visitor),
            _ => helpers::visit_recursively(self, visitor),
        }
    }
    /// Java `visit_recursively_no_block` dispatch.
    pub fn visit_recursively_no_block(
        &self,
        self_id: ItemId,
        visitor: &mut dyn GraphTargetRecursiveVisitorInterface,
    ) {
        match self {
            Self::SharedItem(b) => b.visit_recursively_no_block(self_id, visitor),
            _ => helpers::visit_recursively_no_block(self_id, visitor),
        }
    }
    /// Java `get_all_sub_items` dispatch.
    #[must_use]
    pub fn get_all_sub_items(&self) -> Vec<ItemId> {
        match self {
            Self::AndItem(b) => <AndItem as BinaryOp>::get_all_sub_items(b),
            Self::OrItem(b) => <OrItem as BinaryOp>::get_all_sub_items(b),
            Self::SharedItem(b) => b.get_all_sub_items(),
            _ => helpers::get_all_sub_items(self),
        }
    }
    /// Java `get_all_sub_items_recursively` dispatch.
    #[must_use]
    pub fn get_all_sub_items_recursively(&self) -> Vec<ItemId> {
        match self {
            Self::SharedItem(b) => b.get_all_sub_items_recursively(),
            _ => helpers::get_all_sub_items_recursively(self),
        }
    }
    /// Java `get_not_coerced` dispatch.
    #[must_use]
    pub fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        match self {
            Self::CoerceAvm2Item(b) => b.get_not_coerced(self_id),
            Self::ConvertAvm2Item(b) => b.get_not_coerced(self_id),
            Self::DuplicateItem(b) => b.get_not_coerced(self_id),
            Self::DuplicateSourceItem(b) => b.get_not_coerced(self_id),
            Self::PushItem(b) => b.get_not_coerced(self_id),
            Self::SetTemporaryItem(b) => b.get_not_coerced(self_id),
            Self::SharedItem(b) => b.get_not_coerced(self_id),
            Self::TemporaryItem(b) => b.get_not_coerced(self_id),
            _ => self_id,
        }
    }
    /// Java `get_not_coerced_no_dup` dispatch.
    #[must_use]
    pub fn get_not_coerced_no_dup(&self, self_id: ItemId) -> ItemId {
        match self {
            Self::CoerceAvm2Item(b) => b.get_not_coerced_no_dup(self_id),
            Self::ConvertAvm2Item(b) => b.get_not_coerced_no_dup(self_id),
            Self::DuplicateItem(_) => <DuplicateItem>::get_not_coerced_no_dup(self_id),
            Self::DuplicateSourceItem(_) => <DuplicateSourceItem>::get_not_coerced_no_dup(self_id),
            Self::PushItem(b) => b.get_not_coerced_no_dup(self_id),
            Self::SetTemporaryItem(_) => <SetTemporaryItem>::get_not_coerced_no_dup(self_id),
            Self::SharedItem(b) => b.get_not_coerced_no_dup(self_id),
            Self::TemporaryItem(_) => <TemporaryItem>::get_not_coerced_no_dup(self_id),
            _ => self_id,
        }
    }
    /// Java `get_through_register` dispatch.
    #[must_use]
    pub fn get_through_register(&self, self_id: ItemId) -> ItemId {
        match self {
            Self::DuplicateItem(b) => b.get_through_register(self_id),
            Self::DuplicateSourceItem(b) => b.get_through_register(self_id),
            Self::LocalRegAvm2Item(b) => b.get_through_register(self_id),
            Self::PushItem(b) => b.get_through_register(self_id),
            Self::SetTemporaryItem(b) => b.get_through_register(self_id),
            Self::SharedItem(b) => b.get_through_register(self_id),
            Self::TemporaryItem(b) => b.get_through_register(self_id),
            _ => self_id,
        }
    }
    /// Java `get_through_duplicate` dispatch.
    #[must_use]
    pub fn get_through_duplicate(&self, self_id: ItemId) -> ItemId {
        match self {
            Self::DuplicateItem(b) => b.get_through_duplicate(self_id),
            Self::DuplicateSourceItem(b) => b.get_through_duplicate(self_id),
            Self::PushItem(b) => b.get_through_duplicate(self_id),
            Self::SetTemporaryItem(b) => b.get_through_duplicate(self_id),
            Self::SharedItem(b) => b.get_through_duplicate(self_id),
            Self::TemporaryItem(b) => b.get_through_duplicate(self_id),
            _ => self_id,
        }
    }
    /// Java `get_needed_sources` dispatch.
    #[must_use]
    pub fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        if let Some(r) = Self::get_needed_sources_chunk_0(self) {
            return r;
        }
        if let Some(r) = Self::get_needed_sources_chunk_1(self) {
            return r;
        }
        if let Some(r) = Self::get_needed_sources_chunk_2(self) {
            return r;
        }
        if let Some(r) = Self::get_needed_sources_chunk_3(self) {
            return r;
        }
        if let Some(r) = Self::get_needed_sources_chunk_4(self) {
            return r;
        }
        if let Some(r) = Self::get_needed_sources_chunk_5(self) {
            return r;
        }
        if let Some(r) = Self::get_needed_sources_chunk_6(self) {
            return r;
        }
        default_needed_sources(self.base())
    }
    /// Java `invert` dispatch.
    #[must_use]
    pub fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId {
        match self {
            Self::EqAvm2Item(b) => b.invert(src, self_id),
            Self::FalseItem(b) => b.invert(src, self_id),
            Self::GeAvm2Item(b) => b.invert(src, self_id),
            Self::GtAvm2Item(b) => b.invert(src, self_id),
            Self::LeAvm2Item(b) => b.invert(src, self_id),
            Self::LtAvm2Item(b) => b.invert(src, self_id),
            Self::NeqAvm2Item(b) => b.invert(src, self_id),
            Self::NotItem(b) => b.invert(src, self_id),
            Self::SharedItem(b) => b.invert(src, self_id),
            Self::StrictEqAvm2Item(b) => b.invert(src, self_id),
            Self::StrictNeqAvm2Item(b) => b.invert(src, self_id),
            Self::ToBooleanActionItem(b) => b.invert(src, self_id),
            Self::TrueItem(b) => b.invert(src, self_id),
            _ => defaults::invert(self_id, src),
        }
    }
    /// Java `simplify` dispatch.
    #[must_use]
    pub fn simplify(&self, implicit_coerce: &str, self_id: ItemId) -> ItemId {
        match self {
            Self::BinaryOpItemBase(b) => b.simplify(implicit_coerce, self_id),
            Self::DuplicateItem(_) => <DuplicateItem>::simplify(implicit_coerce, self_id),
            Self::DuplicateSourceItem(_) => {
                <DuplicateSourceItem>::simplify(implicit_coerce, self_id)
            }
            Self::NewArrayAvm2Item(_) => <NewArrayAvm2Item>::simplify(implicit_coerce, self_id),
            Self::NewObjectAvm2Item(_) => <NewObjectAvm2Item>::simplify(implicit_coerce, self_id),
            Self::SetTemporaryItem(_) => <SetTemporaryItem>::simplify(implicit_coerce, self_id),
            Self::SharedItem(b) => b.simplify(implicit_coerce, self_id),
            Self::TemporaryItem(_) => <TemporaryItem>::simplify(implicit_coerce, self_id),
            Self::UnaryOpItemBase(b) => b.simplify(implicit_coerce, self_id),
            _ => simplify_something(self_id, implicit_coerce),
        }
    }
    fn visit_children_chunk_0(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::AddActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::AddAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::AlchemyLoadAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::AlchemyStoreAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::AndActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::AndItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ApplyTypeAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::AsTypeAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::AsciiToCharActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BinaryOpItemBase(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BitAndActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BitAndAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BitNotAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BitOrActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BitOrAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BitXorActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_1(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::BitXorAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::BlockItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallFunctionActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallMethodActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallMethodAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallPropertyAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallStaticAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CallSuperAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CastOpActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CharToAsciiActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ClassActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CloneSpriteActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CoerceAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::CommaExpressionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_2(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::ConstructAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ConstructPropAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ConstructSuperAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ConvertAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DeclarationAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DecrementActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DefaultXmlNamespace(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DefineLocalActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DeleteActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DeletePropertyAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DivideActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DivideAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DoWhileItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::DuplicateItem(_) => {
                <DuplicateItem>::visit_children(visitor);
                true
            }
            Self::EnumerateActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::EqActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_3(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::EqAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::EvalActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ExtendsActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::FSCommand2ActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::FSCommandActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::FilterAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::FilteredCheckAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::FindPropertyAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ForEachInAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ForInActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ForInAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ForItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::FullMultinameAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::FunctionActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GeActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GeAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_4(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::GetDescendantsAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GetMemberActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GetPropertyActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GetPropertyAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GetSlotAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GetSuperAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GetURL2ActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GetVariableActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GotoFrame2ActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GotoItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GtActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::GtAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::HasNextAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::IfFrameLoadedActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::IfItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ImplementsOpActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_5(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::InActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::IncrementActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::InitArrayActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::InitObjectActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::InitPropertyAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::InitVectorAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::InstanceOfActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::InstanceOfAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::InterfaceActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::IsTypeAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LShiftActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LShiftAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LeActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LeAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LoadMovieActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LoadMovieNumActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_6(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::LoadVariablesActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LoadVariablesNumActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LtActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::LtAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::MBAsciiToCharActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::MBCharToAsciiActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::MBStringExtractActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::MBStringLengthActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ModelInAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ModuloActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ModuloAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::MultiplyActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::MultiplyAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NameValuePair(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NegAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NeqActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_7(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::NeqAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NewArrayAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NewMethodActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NewObjectActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NewObjectAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NextNameAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NextValueAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::NullCoalesceAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::OperationsInAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::OrActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::OrItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PopItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PostDecrementActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PostDecrementAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PostIncrementActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PostIncrementAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_8(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::PreDecrementActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PreDecrementAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PreIncrementActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PreIncrementAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PrintActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PrintAsBitmapActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PrintAsBitmapNumActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::PrintNumActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::RShiftActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::RShiftAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::RandomNumberActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::RemoveSpriteActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ReturnActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SetLocalAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SetMemberActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SetPropertyActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_9(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::SetPropertyAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SetSlotAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SetSuperAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SetTarget2ActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SetVariableActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SharedItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StartDragActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StoreRegisterActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StrictEqActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StrictEqAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StrictNeqActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StrictNeqAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringAddActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringEqActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringExtractActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringGeActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_10(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::StringGtActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringLeActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringLengthActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringLtActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::StringNeActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SubtractActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SubtractAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::SwitchItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TargetPathActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TellTargetActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TemporaryItem(_) => {
                <TemporaryItem>::visit_children(visitor);
                true
            }
            Self::TemporaryRegister(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TernarOpItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ThrowActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ToBooleanActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ToIntegerActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_11(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::ToNumberActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::ToStringActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TraceActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TryActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TryAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TypeOfActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::TypeOfAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::URShiftActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::URShiftAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::UnLoadMovieActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::UnLoadMovieNumActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::UnPlusAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::UnaryOpItemBase(b) => {
                b.visit_children(visitor);
                true
            }
            Self::UniversalLoopItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::VariableActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::WhileItem(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn visit_children_chunk_12(&self, visitor: &mut dyn GraphTargetVisitorInterface) -> bool {
        match self {
            Self::WithActionItem(b) => {
                b.visit_children(visitor);
                true
            }
            Self::WithAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::WithEndAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::WithObjectAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            Self::XmlAvm2Item(b) => {
                b.visit_children(visitor);
                true
            }
            _ => false,
        }
    }
    fn get_needed_sources_chunk_0(&self) -> Option<Vec<GraphSourceItemPos>> {
        match self {
            Self::AddActionItem(b) => Some(b.get_needed_sources()),
            Self::AddAvm2Item(b) => Some(b.get_needed_sources()),
            Self::AndActionItem(b) => Some(b.get_needed_sources()),
            Self::AndItem(b) => Some(b.get_needed_sources()),
            Self::AsTypeAvm2Item(b) => Some(b.get_needed_sources()),
            Self::BitAndActionItem(b) => Some(b.get_needed_sources()),
            Self::BitAndAvm2Item(b) => Some(b.get_needed_sources()),
            Self::BitOrActionItem(b) => Some(b.get_needed_sources()),
            Self::BitOrAvm2Item(b) => Some(b.get_needed_sources()),
            Self::BitXorActionItem(b) => Some(b.get_needed_sources()),
            Self::BitXorAvm2Item(b) => Some(b.get_needed_sources()),
            Self::CallActionItem(b) => Some(b.get_needed_sources()),
            Self::CallFunctionActionItem(b) => Some(b.get_needed_sources()),
            Self::CallMethodActionItem(b) => Some(b.get_needed_sources()),
            Self::CastOpActionItem(b) => Some(b.get_needed_sources()),
            Self::CloneSpriteActionItem(b) => Some(b.get_needed_sources()),
            _ => None,
        }
    }
    fn get_needed_sources_chunk_1(&self) -> Option<Vec<GraphSourceItemPos>> {
        match self {
            Self::DecrementActionItem(b) => Some(b.get_needed_sources()),
            Self::DefineLocalActionItem(b) => Some(b.get_needed_sources()),
            Self::DeleteActionItem(b) => Some(b.get_needed_sources()),
            Self::DivideActionItem(b) => Some(b.get_needed_sources()),
            Self::DivideAvm2Item(b) => Some(b.get_needed_sources()),
            Self::EnumerateActionItem(b) => Some(b.get_needed_sources()),
            Self::EqActionItem(b) => Some(b.get_needed_sources()),
            Self::EqAvm2Item(b) => Some(b.get_needed_sources()),
            Self::EvalActionItem(b) => Some(b.get_needed_sources()),
            Self::ExtendsActionItem(b) => Some(b.get_needed_sources()),
            Self::FSCommand2ActionItem(b) => Some(b.get_needed_sources()),
            Self::FSCommandActionItem(b) => Some(b.get_needed_sources()),
            Self::FunctionActionItem(b) => Some(b.get_needed_sources()),
            Self::GeActionItem(b) => Some(b.get_needed_sources()),
            Self::GeAvm2Item(b) => Some(b.get_needed_sources()),
            Self::GetMemberActionItem(b) => Some(b.get_needed_sources()),
            _ => None,
        }
    }
    fn get_needed_sources_chunk_2(&self) -> Option<Vec<GraphSourceItemPos>> {
        match self {
            Self::GetPropertyActionItem(b) => Some(b.get_needed_sources()),
            Self::GetURL2ActionItem(b) => Some(b.get_needed_sources()),
            Self::GetVariableActionItem(b) => Some(b.get_needed_sources()),
            Self::GotoFrame2ActionItem(b) => Some(b.get_needed_sources()),
            Self::GtActionItem(b) => Some(b.get_needed_sources()),
            Self::GtAvm2Item(b) => Some(b.get_needed_sources()),
            Self::ImplementsOpActionItem(b) => Some(b.get_needed_sources()),
            Self::InActionItem(b) => Some(b.get_needed_sources()),
            Self::IncrementActionItem(b) => Some(b.get_needed_sources()),
            Self::InitArrayActionItem(b) => Some(b.get_needed_sources()),
            Self::InitObjectActionItem(b) => Some(b.get_needed_sources()),
            Self::InstanceOfActionItem(b) => Some(b.get_needed_sources()),
            Self::InstanceOfAvm2Item(b) => Some(b.get_needed_sources()),
            Self::IsTypeAvm2Item(b) => Some(b.get_needed_sources()),
            Self::LShiftActionItem(b) => Some(b.get_needed_sources()),
            Self::LShiftAvm2Item(b) => Some(b.get_needed_sources()),
            _ => None,
        }
    }
    fn get_needed_sources_chunk_3(&self) -> Option<Vec<GraphSourceItemPos>> {
        match self {
            Self::LeActionItem(b) => Some(b.get_needed_sources()),
            Self::LeAvm2Item(b) => Some(b.get_needed_sources()),
            Self::LoadMovieActionItem(b) => Some(b.get_needed_sources()),
            Self::LoadMovieNumActionItem(b) => Some(b.get_needed_sources()),
            Self::LoadVariablesActionItem(b) => Some(b.get_needed_sources()),
            Self::LoadVariablesNumActionItem(b) => Some(b.get_needed_sources()),
            Self::LtActionItem(b) => Some(b.get_needed_sources()),
            Self::LtAvm2Item(b) => Some(b.get_needed_sources()),
            Self::MBStringExtractActionItem(b) => Some(b.get_needed_sources()),
            Self::ModuloActionItem(b) => Some(b.get_needed_sources()),
            Self::ModuloAvm2Item(b) => Some(b.get_needed_sources()),
            Self::MultiplyActionItem(b) => Some(b.get_needed_sources()),
            Self::MultiplyAvm2Item(b) => Some(b.get_needed_sources()),
            Self::NeqActionItem(b) => Some(b.get_needed_sources()),
            Self::NeqAvm2Item(b) => Some(b.get_needed_sources()),
            Self::NewMethodActionItem(b) => Some(b.get_needed_sources()),
            _ => None,
        }
    }
    fn get_needed_sources_chunk_4(&self) -> Option<Vec<GraphSourceItemPos>> {
        match self {
            Self::NewObjectActionItem(b) => Some(b.get_needed_sources()),
            Self::NullCoalesceAvm2Item(b) => Some(b.get_needed_sources()),
            Self::OperationsInAvm2Item(b) => Some(b.get_needed_sources()),
            Self::OrActionItem(b) => Some(b.get_needed_sources()),
            Self::OrItem(b) => Some(b.get_needed_sources()),
            Self::PrintActionItem(b) => Some(b.get_needed_sources()),
            Self::PrintAsBitmapActionItem(b) => Some(b.get_needed_sources()),
            Self::PrintAsBitmapNumActionItem(b) => Some(b.get_needed_sources()),
            Self::PrintNumActionItem(b) => Some(b.get_needed_sources()),
            Self::RShiftActionItem(b) => Some(b.get_needed_sources()),
            Self::RShiftAvm2Item(b) => Some(b.get_needed_sources()),
            Self::RemoveSpriteActionItem(b) => Some(b.get_needed_sources()),
            Self::ReturnActionItem(b) => Some(b.get_needed_sources()),
            Self::SetMemberActionItem(b) => Some(b.get_needed_sources()),
            Self::SetPropertyActionItem(b) => Some(b.get_needed_sources()),
            Self::SetTarget2ActionItem(b) => Some(b.get_needed_sources()),
            _ => None,
        }
    }
    fn get_needed_sources_chunk_5(&self) -> Option<Vec<GraphSourceItemPos>> {
        match self {
            Self::SetVariableActionItem(b) => Some(b.get_needed_sources()),
            Self::SharedItem(b) => Some(b.get_needed_sources()),
            Self::StartDragActionItem(b) => Some(b.get_needed_sources()),
            Self::StoreRegisterActionItem(b) => Some(b.get_needed_sources()),
            Self::StrictEqActionItem(b) => Some(b.get_needed_sources()),
            Self::StrictEqAvm2Item(b) => Some(b.get_needed_sources()),
            Self::StrictNeqActionItem(b) => Some(b.get_needed_sources()),
            Self::StrictNeqAvm2Item(b) => Some(b.get_needed_sources()),
            Self::StringAddActionItem(b) => Some(b.get_needed_sources()),
            Self::StringEqActionItem(b) => Some(b.get_needed_sources()),
            Self::StringExtractActionItem(b) => Some(b.get_needed_sources()),
            Self::StringGeActionItem(b) => Some(b.get_needed_sources()),
            Self::StringGtActionItem(b) => Some(b.get_needed_sources()),
            Self::StringLeActionItem(b) => Some(b.get_needed_sources()),
            Self::StringLtActionItem(b) => Some(b.get_needed_sources()),
            Self::StringNeActionItem(b) => Some(b.get_needed_sources()),
            _ => None,
        }
    }
    fn get_needed_sources_chunk_6(&self) -> Option<Vec<GraphSourceItemPos>> {
        match self {
            Self::SubtractActionItem(b) => Some(b.get_needed_sources()),
            Self::SubtractAvm2Item(b) => Some(b.get_needed_sources()),
            Self::ThrowActionItem(b) => Some(b.get_needed_sources()),
            Self::ToBooleanActionItem(b) => Some(b.get_needed_sources()),
            Self::TraceActionItem(b) => Some(b.get_needed_sources()),
            Self::URShiftActionItem(b) => Some(b.get_needed_sources()),
            Self::URShiftAvm2Item(b) => Some(b.get_needed_sources()),
            Self::UnLoadMovieActionItem(b) => Some(b.get_needed_sources()),
            Self::UnLoadMovieNumActionItem(b) => Some(b.get_needed_sources()),
            _ => None,
        }
    }
}
