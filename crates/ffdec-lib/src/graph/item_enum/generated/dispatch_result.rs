// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::action::model::timer_items::GetTimeActionItem;
use crate::flash::action::model::unresolved_constant_action_item::UnresolvedConstantActionItem;
use crate::graph::graph_target_item::append_try;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::model::true_item::TrueItem;

use super::GraphItem;

impl GraphItem {
    /// Java `get_result` dispatch.
    #[must_use]
    pub fn get_result(&self) -> Option<EcmaValue> {
        if let Some(r) = Self::get_result_chunk_0(self) {
            return Some(r);
        }
        if let Some(r) = Self::get_result_chunk_1(self) {
            return Some(r);
        }
        if let Some(r) = Self::get_result_chunk_2(self) {
            return Some(r);
        }
        None
    }
    /// Java `get_result_as_boolean` dispatch.
    #[must_use]
    pub fn get_result_as_boolean(&self) -> bool {
        match self {
            Self::ClassAvm2Item(_) => <ClassAvm2Item>::get_result_as_boolean(),
            Self::NotItem(b) => b.get_result_as_boolean(),
            Self::SharedItem(b) => b.get_result_as_boolean(),
            Self::ThisAvm2Item(_) => <ThisAvm2Item>::get_result_as_boolean(),
            _ => append_try::result_as_boolean(self),
        }
    }
    /// Java `get_result_as_string` dispatch.
    #[must_use]
    pub fn get_result_as_string(&self) -> String {
        match self {
            Self::GetPropertyAvm2Item(b) => b.get_result_as_string(),
            Self::SharedItem(b) => b.get_result_as_string(),
            _ => append_try::result_as_string(self),
        }
    }
    /// Java `get_as_long` dispatch.
    #[must_use]
    pub fn get_as_long(&self) -> i64 {
        match self {
            Self::DirectValueActionItem(b) => b.get_as_long(),
            Self::SharedItem(b) => b.get_as_long(),
            _ => 0,
        }
    }
    fn get_result_chunk_0(&self) -> Option<EcmaValue> {
        match self {
            Self::AddActionItem(b) => b.get_result(),
            Self::AddAvm2Item(b) => b.get_result(),
            Self::AndActionItem(b) => b.get_result(),
            Self::AsciiToCharActionItem(b) => b.get_result(),
            Self::BitAndActionItem(b) => b.get_result(),
            Self::BitAndAvm2Item(b) => b.get_result(),
            Self::BitNotAvm2Item(b) => b.get_result(),
            Self::BitOrActionItem(b) => b.get_result(),
            Self::BitOrAvm2Item(b) => b.get_result(),
            Self::BitXorActionItem(b) => b.get_result(),
            Self::BitXorAvm2Item(b) => b.get_result(),
            Self::BooleanAvm2Item(b) => Some(b.get_result()),
            Self::CallAvm2Item(b) => b.get_result(),
            Self::CallFunctionActionItem(b) => b.get_result(),
            Self::CharToAsciiActionItem(b) => b.get_result(),
            Self::CoerceAvm2Item(b) => b.get_result(),
            Self::ConvertAvm2Item(b) => b.get_result(),
            Self::DecimalValueAvm2Item(b) => Some(b.get_result()),
            Self::DecrementActionItem(b) => b.get_result(),
            Self::DecrementAvm2Item(b) => b.get_result(),
            Self::DirectValueActionItem(b) => b.get_result(),
            Self::DivideActionItem(b) => b.get_result(),
            Self::DivideAvm2Item(b) => b.get_result(),
            Self::DoubleValueAvm2Item(b) => Some(b.get_result()),
            Self::DuplicateItem(b) => b.get_result(),
            Self::DuplicateSourceItem(b) => b.get_result(),
            Self::EqActionItem(b) => b.get_result(),
            Self::EqAvm2Item(b) => b.get_result(),
            Self::FalseItem(_) => Some(<FalseItem>::get_result()),
            Self::Float4ValueAvm2Item(b) => Some(b.get_result()),
            Self::FloatValueAvm2Item(b) => Some(b.get_result()),
            Self::FunctionActionItem(b) => b.get_result(),
            Self::GeActionItem(b) => b.get_result(),
            Self::GeAvm2Item(b) => b.get_result(),
            Self::GetPropertyAvm2Item(b) => b.get_result(),
            Self::GetTimeActionItem(_) => Some(<GetTimeActionItem>::get_result()),
            Self::GlobalAvm2Item(_) => Some(<GlobalAvm2Item>::get_result()),
            Self::GtActionItem(b) => b.get_result(),
            Self::GtAvm2Item(b) => b.get_result(),
            Self::InActionItem(b) => b.get_result(),
            Self::IncrementActionItem(b) => b.get_result(),
            Self::IncrementAvm2Item(b) => b.get_result(),
            Self::InstanceOfActionItem(b) => b.get_result(),
            Self::IntegerValueAvm2Item(b) => Some(b.get_result()),
            Self::IntegerValueItem(b) => Some(b.get_result()),
            Self::LShiftActionItem(b) => b.get_result(),
            Self::LShiftAvm2Item(b) => b.get_result(),
            Self::LeActionItem(b) => b.get_result(),
            _ => None,
        }
    }
    fn get_result_chunk_1(&self) -> Option<EcmaValue> {
        match self {
            Self::LeAvm2Item(b) => b.get_result(),
            Self::LocalRegAvm2Item(b) => b.get_result(),
            Self::LtActionItem(b) => b.get_result(),
            Self::LtAvm2Item(b) => b.get_result(),
            Self::MBAsciiToCharActionItem(b) => b.get_result(),
            Self::MBCharToAsciiActionItem(b) => b.get_result(),
            Self::MBStringExtractActionItem(b) => b.get_result(),
            Self::MBStringLengthActionItem(b) => b.get_result(),
            Self::ModuloActionItem(b) => b.get_result(),
            Self::ModuloAvm2Item(b) => b.get_result(),
            Self::MultiplyActionItem(b) => b.get_result(),
            Self::MultiplyAvm2Item(b) => b.get_result(),
            Self::NegAvm2Item(b) => b.get_result(),
            Self::NeqActionItem(b) => b.get_result(),
            Self::NeqAvm2Item(b) => b.get_result(),
            Self::NewArrayAvm2Item(b) => b.get_result(),
            Self::NewObjectAvm2Item(b) => Some(b.get_result()),
            Self::NotItem(b) => Some(b.get_result()),
            Self::NullAvm2Item(_) => Some(<NullAvm2Item>::get_result()),
            Self::OrActionItem(b) => b.get_result(),
            Self::PopItem(b) => Some(b.get_result()),
            Self::PostDecrementActionItem(b) => b.get_result(),
            Self::PostIncrementActionItem(b) => b.get_result(),
            Self::PreDecrementActionItem(b) => b.get_result(),
            Self::PreIncrementActionItem(b) => b.get_result(),
            Self::RShiftActionItem(b) => b.get_result(),
            Self::RShiftAvm2Item(b) => b.get_result(),
            Self::RandomNumberActionItem(b) => b.get_result(),
            Self::SetTemporaryItem(b) => b.get_result(),
            Self::SharedItem(b) => b.get_result(),
            Self::StoreRegisterActionItem(b) => b.get_result(),
            Self::StrictEqActionItem(b) => b.get_result(),
            Self::StrictEqAvm2Item(b) => b.get_result(),
            Self::StrictNeqActionItem(b) => b.get_result(),
            Self::StrictNeqAvm2Item(b) => b.get_result(),
            Self::StringAddActionItem(b) => b.get_result(),
            Self::StringAvm2Item(b) => Some(b.get_result()),
            Self::StringEqActionItem(b) => b.get_result(),
            Self::StringExtractActionItem(b) => b.get_result(),
            Self::StringGeActionItem(b) => b.get_result(),
            Self::StringGtActionItem(b) => b.get_result(),
            Self::StringLeActionItem(b) => b.get_result(),
            Self::StringLengthActionItem(b) => b.get_result(),
            Self::StringLtActionItem(b) => b.get_result(),
            Self::StringNeActionItem(b) => b.get_result(),
            Self::SubtractActionItem(b) => b.get_result(),
            Self::SubtractAvm2Item(b) => b.get_result(),
            Self::SwapItem(_) => Some(<SwapItem>::get_result()),
            _ => None,
        }
    }
    fn get_result_chunk_2(&self) -> Option<EcmaValue> {
        match self {
            Self::TargetPathActionItem(b) => b.get_result(),
            Self::TemporaryItem(b) => b.get_result(),
            Self::TemporaryRegister(b) => b.get_result(),
            Self::ThisAvm2Item(b) => b.get_result(),
            Self::ToBooleanActionItem(b) => b.get_result(),
            Self::ToIntegerActionItem(b) => b.get_result(),
            Self::ToNumberActionItem(b) => b.get_result(),
            Self::ToStringActionItem(b) => b.get_result(),
            Self::TrueItem(_) => Some(<TrueItem>::get_result()),
            Self::TypeOfActionItem(b) => b.get_result(),
            Self::TypeOfAvm2Item(b) => Some(b.get_result()),
            Self::URShiftActionItem(b) => b.get_result(),
            Self::URShiftAvm2Item(b) => b.get_result(),
            Self::UnPlusAvm2Item(b) => b.get_result(),
            Self::UndefinedAvm2Item(_) => Some(<UndefinedAvm2Item>::get_result()),
            Self::UnresolvedConstantActionItem(_) => {
                Some(<UnresolvedConstantActionItem>::get_result())
            }
            _ => None,
        }
    }
}
