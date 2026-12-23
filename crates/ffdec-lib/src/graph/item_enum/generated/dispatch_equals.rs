// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::action::model::enumerated_value_action_item::EnumeratedValueActionItem;
use crate::flash::action::model::strict_pop_items::PopActionItem;
use crate::flash::action::model::timer_items::GetTimeActionItem;
use crate::flash::action::model::timer_items::GetVersionActionItem;
use crate::graph::item_arena::ItemRc;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::shared_item::SharedItem;
use crate::graph::model::true_item::TrueItem;

use super::GraphItem;

impl GraphItem {
    /// Java `item_equals` dispatch.
    #[must_use]
    pub fn item_equals(&self, other: &ItemRc) -> bool {
        if let Some(r) = Self::item_equals_chunk_0(self, other) {
            return r;
        }
        if let Some(r) = Self::item_equals_chunk_1(self, other) {
            return r;
        }
        if let Some(r) = Self::item_equals_chunk_2(self, other) {
            return r;
        }
        if let Some(r) = Self::item_equals_chunk_3(self, other) {
            return r;
        }
        if let Some(r) = Self::item_equals_chunk_4(self, other) {
            return r;
        }
        false
    }
    /// Java `value_equals` dispatch.
    #[must_use]
    pub fn value_equals(&self, other: &ItemRc) -> bool {
        if let Some(r) = Self::value_equals_chunk_0(self, other) {
            return r;
        }
        if let Some(r) = Self::value_equals_chunk_1(self, other) {
            return r;
        }
        if let Some(r) = Self::value_equals_chunk_2(self, other) {
            return r;
        }
        if let Some(r) = Self::value_equals_chunk_3(self, other) {
            return r;
        }
        self.item_equals(other)
    }
    /// Java `is_shared_carrier` dispatch.
    #[must_use]
    pub fn is_shared_carrier(&self) -> bool {
        match self {
            Self::SharedItem(_) => <SharedItem>::is_shared_carrier(),
            _ => false,
        }
    }
    /// Java `shared_inner_rc` dispatch.
    #[must_use]
    pub fn shared_inner_rc(&self) -> Option<ItemRc> {
        match self {
            Self::SharedItem(b) => b.shared_inner_rc(),
            _ => None,
        }
    }
    fn item_equals_chunk_0(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::AddActionItem(b) => Some(b.item_equals(other)),
            Self::AddAvm2Item(b) => Some(b.item_equals(other)),
            Self::AlchemyLoadAvm2Item(b) => Some(b.item_equals(other)),
            Self::AlchemySignExtendAvm2Item(b) => Some(b.item_equals(other)),
            Self::AlchemyStoreAvm2Item(b) => Some(b.item_equals(other)),
            Self::AndActionItem(b) => Some(b.item_equals(other)),
            Self::AndItem(b) => Some(b.item_equals(other)),
            Self::ApplyTypeAvm2Item(b) => Some(b.item_equals(other)),
            Self::AsTypeAvm2Item(b) => Some(b.item_equals(other)),
            Self::AsciiToCharActionItem(b) => Some(b.item_equals(other)),
            Self::BinaryOpItemBase(b) => Some(b.item_equals(other)),
            Self::BitAndActionItem(b) => Some(b.item_equals(other)),
            Self::BitAndAvm2Item(b) => Some(b.item_equals(other)),
            Self::BitNotAvm2Item(b) => Some(b.item_equals(other)),
            Self::BitOrActionItem(b) => Some(b.item_equals(other)),
            Self::BitOrAvm2Item(b) => Some(b.item_equals(other)),
            Self::BitXorActionItem(b) => Some(b.item_equals(other)),
            Self::BitXorAvm2Item(b) => Some(b.item_equals(other)),
            Self::BooleanAvm2Item(b) => Some(b.item_equals(other)),
            Self::CallActionItem(b) => Some(b.item_equals(other)),
            Self::CallAvm2Item(b) => Some(b.item_equals(other)),
            Self::CallFunctionActionItem(b) => Some(b.item_equals(other)),
            Self::CallMethodActionItem(b) => Some(b.item_equals(other)),
            Self::CallMethodAvm2Item(b) => Some(b.item_equals(other)),
            Self::CallPropertyAvm2Item(b) => Some(b.item_equals(other)),
            Self::CallStaticAvm2Item(b) => Some(b.item_equals(other)),
            Self::CallSuperAvm2Item(b) => Some(b.item_equals(other)),
            Self::CastOpActionItem(b) => Some(b.item_equals(other)),
            Self::CharToAsciiActionItem(b) => Some(b.item_equals(other)),
            Self::ClassAvm2Item(b) => Some(b.item_equals(other)),
            Self::CloneSpriteActionItem(b) => Some(b.item_equals(other)),
            Self::CoerceAvm2Item(b) => Some(b.item_equals(other)),
            Self::ConstructAvm2Item(b) => Some(b.item_equals(other)),
            Self::ConstructPropAvm2Item(b) => Some(b.item_equals(other)),
            Self::ConstructSuperAvm2Item(b) => Some(b.item_equals(other)),
            Self::ConvertAvm2Item(b) => Some(b.item_equals(other)),
            Self::DNanAvm2Item(_) => Some(<DNanAvm2Item>::item_equals(other)),
            Self::DecLocalAvm2Item(b) => Some(b.item_equals(other)),
            Self::DecimalValueAvm2Item(b) => Some(b.item_equals(other)),
            Self::DeclarationAvm2Item(b) => Some(b.item_equals(other)),
            Self::DecrementActionItem(b) => Some(b.item_equals(other)),
            Self::DecrementAvm2Item(b) => Some(b.item_equals(other)),
            Self::DefaultXmlNamespace(b) => Some(b.item_equals(other)),
            Self::DefineLocalActionItem(b) => Some(b.item_equals(other)),
            Self::DeleteActionItem(b) => Some(b.item_equals(other)),
            Self::DeletePropertyAvm2Item(b) => Some(b.item_equals(other)),
            Self::DirectValueActionItem(b) => Some(b.item_equals(other)),
            Self::DivideActionItem(b) => Some(b.item_equals(other)),
            _ => None,
        }
    }
    fn item_equals_chunk_1(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::DivideAvm2Item(b) => Some(b.item_equals(other)),
            Self::DoubleValueAvm2Item(b) => Some(b.item_equals(other)),
            Self::EnumerateActionItem(b) => Some(b.item_equals(other)),
            Self::EnumeratedValueActionItem(_) => {
                Some(<EnumeratedValueActionItem>::item_equals(other))
            }
            Self::EnumerationAssignmentValueActionItem(b) => Some(b.item_equals(other)),
            Self::EqActionItem(b) => Some(b.item_equals(other)),
            Self::EqAvm2Item(b) => Some(b.item_equals(other)),
            Self::EscapeXAttrAvm2Item(b) => Some(b.item_equals(other)),
            Self::EscapeXElemAvm2Item(b) => Some(b.item_equals(other)),
            Self::EvalActionItem(b) => Some(b.item_equals(other)),
            Self::ExceptionAvm2Item(b) => Some(b.item_equals(other)),
            Self::ExtendsActionItem(b) => Some(b.item_equals(other)),
            Self::FSCommand2ActionItem(b) => Some(b.item_equals(other)),
            Self::FSCommandActionItem(b) => Some(b.item_equals(other)),
            Self::FalseItem(_) => Some(<FalseItem>::item_equals(other)),
            Self::FilterAvm2Item(b) => Some(b.item_equals(other)),
            Self::FilteredCheckAvm2Item(b) => Some(b.item_equals(other)),
            Self::FindDefAvm2Item(b) => Some(b.item_equals(other)),
            Self::FindPropertyAvm2Item(b) => Some(b.item_equals(other)),
            Self::Float4ValueAvm2Item(b) => Some(b.item_equals(other)),
            Self::FloatValueAvm2Item(b) => Some(b.item_equals(other)),
            Self::ForEachInAvm2Item(b) => Some(b.item_equals(other)),
            Self::ForInAvm2Item(b) => Some(b.item_equals(other)),
            Self::FullMultinameAvm2Item(b) => Some(b.item_equals(other)),
            Self::GeActionItem(b) => Some(b.item_equals(other)),
            Self::GeAvm2Item(b) => Some(b.item_equals(other)),
            Self::GetDescendantsAvm2Item(b) => Some(b.item_equals(other)),
            Self::GetLexAvm2Item(b) => Some(b.item_equals(other)),
            Self::GetMemberActionItem(b) => Some(b.item_equals(other)),
            Self::GetPropertyActionItem(b) => Some(b.item_equals(other)),
            Self::GetPropertyAvm2Item(b) => Some(b.item_equals(other)),
            Self::GetSlotAvm2Item(b) => Some(b.item_equals(other)),
            Self::GetSuperAvm2Item(b) => Some(b.item_equals(other)),
            Self::GetTimeActionItem(_) => Some(<GetTimeActionItem>::item_equals(other)),
            Self::GetURL2ActionItem(b) => Some(b.item_equals(other)),
            Self::GetURLActionItem(b) => Some(b.item_equals(other)),
            Self::GetVariableActionItem(b) => Some(b.item_equals(other)),
            Self::GetVersionActionItem(_) => Some(<GetVersionActionItem>::item_equals(other)),
            Self::GlobalAvm2Item(_) => Some(<GlobalAvm2Item>::item_equals(other)),
            Self::GotoFrame2ActionItem(b) => Some(b.item_equals(other)),
            Self::GotoFrameActionItem(b) => Some(b.item_equals(other)),
            Self::GotoLabelActionItem(b) => Some(b.item_equals(other)),
            Self::GtActionItem(b) => Some(b.item_equals(other)),
            Self::GtAvm2Item(b) => Some(b.item_equals(other)),
            Self::HasNextAvm2Item(b) => Some(b.item_equals(other)),
            Self::ImplementsOpActionItem(b) => Some(b.item_equals(other)),
            Self::InActionItem(b) => Some(b.item_equals(other)),
            Self::IncLocalAvm2Item(b) => Some(b.item_equals(other)),
            _ => None,
        }
    }
    fn item_equals_chunk_2(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::IncrementActionItem(b) => Some(b.item_equals(other)),
            Self::IncrementAvm2Item(b) => Some(b.item_equals(other)),
            Self::InitArrayActionItem(b) => Some(b.item_equals(other)),
            Self::InitObjectActionItem(b) => Some(b.item_equals(other)),
            Self::InitPropertyAvm2Item(b) => Some(b.item_equals(other)),
            Self::InitVectorAvm2Item(b) => Some(b.item_equals(other)),
            Self::InstanceOfActionItem(b) => Some(b.item_equals(other)),
            Self::InstanceOfAvm2Item(b) => Some(b.item_equals(other)),
            Self::IntegerValueAvm2Item(b) => Some(b.item_equals(other)),
            Self::IntegerValueItem(b) => Some(b.item_equals(other)),
            Self::InvalidAvm2Item(b) => Some(b.item_equals(other)),
            Self::IrOnlyItem(b) => Some(b.item_equals(other)),
            Self::IsTypeAvm2Item(b) => Some(b.item_equals(other)),
            Self::LShiftActionItem(b) => Some(b.item_equals(other)),
            Self::LShiftAvm2Item(b) => Some(b.item_equals(other)),
            Self::LeActionItem(b) => Some(b.item_equals(other)),
            Self::LeAvm2Item(b) => Some(b.item_equals(other)),
            Self::LoadMovieActionItem(b) => Some(b.item_equals(other)),
            Self::LoadMovieNumActionItem(b) => Some(b.item_equals(other)),
            Self::LoadVariablesActionItem(b) => Some(b.item_equals(other)),
            Self::LoadVariablesNumActionItem(b) => Some(b.item_equals(other)),
            Self::LocalRegAvm2Item(b) => Some(b.item_equals(other)),
            Self::LtActionItem(b) => Some(b.item_equals(other)),
            Self::LtAvm2Item(b) => Some(b.item_equals(other)),
            Self::MBAsciiToCharActionItem(b) => Some(b.item_equals(other)),
            Self::MBCharToAsciiActionItem(b) => Some(b.item_equals(other)),
            Self::MBStringExtractActionItem(b) => Some(b.item_equals(other)),
            Self::MBStringLengthActionItem(b) => Some(b.item_equals(other)),
            Self::ModelInAvm2Item(b) => Some(b.item_equals(other)),
            Self::ModuloActionItem(b) => Some(b.item_equals(other)),
            Self::ModuloAvm2Item(b) => Some(b.item_equals(other)),
            Self::MultiplyActionItem(b) => Some(b.item_equals(other)),
            Self::MultiplyAvm2Item(b) => Some(b.item_equals(other)),
            Self::NameSpaceAvm2Item(b) => Some(b.item_equals(other)),
            Self::NameValuePair(b) => Some(b.item_equals(other)),
            Self::NanAvm2Item(_) => Some(<NanAvm2Item>::item_equals(other)),
            Self::NegAvm2Item(b) => Some(b.item_equals(other)),
            Self::NeqActionItem(b) => Some(b.item_equals(other)),
            Self::NeqAvm2Item(b) => Some(b.item_equals(other)),
            Self::NewActivationAvm2Item(_) => Some(<NewActivationAvm2Item>::item_equals(other)),
            Self::NewArrayAvm2Item(b) => Some(b.item_equals(other)),
            Self::NewFunctionAvm2Item(b) => Some(b.item_equals(other)),
            Self::NewMethodActionItem(b) => Some(b.item_equals(other)),
            Self::NewObjectActionItem(b) => Some(b.item_equals(other)),
            Self::NewObjectAvm2Item(b) => Some(b.item_equals(other)),
            Self::NextFrameActionItem(b) => Some(b.item_equals(other)),
            Self::NextNameAvm2Item(b) => Some(b.item_equals(other)),
            Self::NextValueAvm2Item(b) => Some(b.item_equals(other)),
            _ => None,
        }
    }
    fn item_equals_chunk_3(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::NullAvm2Item(_) => Some(<NullAvm2Item>::item_equals(other)),
            Self::NullCoalesceAvm2Item(b) => Some(b.item_equals(other)),
            Self::OperationsInAvm2Item(b) => Some(b.item_equals(other)),
            Self::OrActionItem(b) => Some(b.item_equals(other)),
            Self::OrItem(b) => Some(b.item_equals(other)),
            Self::PlayActionItem(b) => Some(b.item_equals(other)),
            Self::PopActionItem(_) => Some(<PopActionItem>::item_equals(other)),
            Self::PostDecrementActionItem(b) => Some(b.item_equals(other)),
            Self::PostDecrementAvm2Item(b) => Some(b.item_equals(other)),
            Self::PostIncrementActionItem(b) => Some(b.item_equals(other)),
            Self::PostIncrementAvm2Item(b) => Some(b.item_equals(other)),
            Self::PreDecrementActionItem(b) => Some(b.item_equals(other)),
            Self::PreDecrementAvm2Item(b) => Some(b.item_equals(other)),
            Self::PreIncrementActionItem(b) => Some(b.item_equals(other)),
            Self::PreIncrementAvm2Item(b) => Some(b.item_equals(other)),
            Self::PrevFrameActionItem(b) => Some(b.item_equals(other)),
            Self::PrintActionItem(b) => Some(b.item_equals(other)),
            Self::PrintAsBitmapActionItem(b) => Some(b.item_equals(other)),
            Self::PrintAsBitmapNumActionItem(b) => Some(b.item_equals(other)),
            Self::PrintNumActionItem(b) => Some(b.item_equals(other)),
            Self::PushItem(b) => Some(b.item_equals(other)),
            Self::RShiftActionItem(b) => Some(b.item_equals(other)),
            Self::RShiftAvm2Item(b) => Some(b.item_equals(other)),
            Self::RandomNumberActionItem(b) => Some(b.item_equals(other)),
            Self::RegExpAvm2Item(b) => Some(b.item_equals(other)),
            Self::RemoveSpriteActionItem(b) => Some(b.item_equals(other)),
            Self::ReturnActionItem(b) => Some(b.item_equals(other)),
            Self::ReturnValueAvm2Item(b) => Some(b.item_equals(other)),
            Self::ReturnVoidAvm2Item(_) => Some(<ReturnVoidAvm2Item>::item_equals(other)),
            Self::SetLocalAvm2Item(b) => Some(b.item_equals(other)),
            Self::SetMemberActionItem(b) => Some(b.item_equals(other)),
            Self::SetPropertyActionItem(b) => Some(b.item_equals(other)),
            Self::SetSlotAvm2Item(b) => Some(b.item_equals(other)),
            Self::SetSuperAvm2Item(b) => Some(b.item_equals(other)),
            Self::SetTarget2ActionItem(b) => Some(b.item_equals(other)),
            Self::SetTargetActionItem(b) => Some(b.item_equals(other)),
            Self::SetVariableActionItem(b) => Some(b.item_equals(other)),
            Self::SharedItem(b) => Some(b.item_equals(other)),
            Self::StartDragActionItem(b) => Some(b.item_equals(other)),
            Self::StopActionItem(b) => Some(b.item_equals(other)),
            Self::StopAllSoundsActionItem(b) => Some(b.item_equals(other)),
            Self::StopDragActionItem(b) => Some(b.item_equals(other)),
            Self::StoreNewActivationAvm2Item(b) => Some(b.item_equals(other)),
            Self::StoreRegisterActionItem(b) => Some(b.item_equals(other)),
            Self::StrictEqActionItem(b) => Some(b.item_equals(other)),
            Self::StrictEqAvm2Item(b) => Some(b.item_equals(other)),
            Self::StrictModeActionItem(b) => Some(b.item_equals(other)),
            Self::StrictNeqActionItem(b) => Some(b.item_equals(other)),
            _ => None,
        }
    }
    fn item_equals_chunk_4(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::StrictNeqAvm2Item(b) => Some(b.item_equals(other)),
            Self::StringAddActionItem(b) => Some(b.item_equals(other)),
            Self::StringAvm2Item(b) => Some(b.item_equals(other)),
            Self::StringEqActionItem(b) => Some(b.item_equals(other)),
            Self::StringExtractActionItem(b) => Some(b.item_equals(other)),
            Self::StringGeActionItem(b) => Some(b.item_equals(other)),
            Self::StringGtActionItem(b) => Some(b.item_equals(other)),
            Self::StringLeActionItem(b) => Some(b.item_equals(other)),
            Self::StringLengthActionItem(b) => Some(b.item_equals(other)),
            Self::StringLtActionItem(b) => Some(b.item_equals(other)),
            Self::StringNeActionItem(b) => Some(b.item_equals(other)),
            Self::SubtractActionItem(b) => Some(b.item_equals(other)),
            Self::SubtractAvm2Item(b) => Some(b.item_equals(other)),
            Self::TargetPathActionItem(b) => Some(b.item_equals(other)),
            Self::TernarOpItem(b) => Some(b.item_equals(other)),
            Self::ThisAvm2Item(_) => Some(<ThisAvm2Item>::item_equals(other)),
            Self::ThrowActionItem(b) => Some(b.item_equals(other)),
            Self::ThrowAvm2Item(b) => Some(b.item_equals(other)),
            Self::ToBooleanActionItem(b) => Some(b.item_equals(other)),
            Self::ToIntegerActionItem(b) => Some(b.item_equals(other)),
            Self::ToNumberActionItem(b) => Some(b.item_equals(other)),
            Self::ToStringActionItem(b) => Some(b.item_equals(other)),
            Self::ToggleHighQualityActionItem(b) => Some(b.item_equals(other)),
            Self::TraceActionItem(b) => Some(b.item_equals(other)),
            Self::TrueItem(_) => Some(<TrueItem>::item_equals(other)),
            Self::TryAvm2Item(b) => Some(b.item_equals(other)),
            Self::TypeFunctionItem(b) => Some(b.item_equals(other)),
            Self::TypeItem(b) => Some(b.item_equals(other)),
            Self::TypeOfActionItem(b) => Some(b.item_equals(other)),
            Self::TypeOfAvm2Item(b) => Some(b.item_equals(other)),
            Self::URShiftActionItem(b) => Some(b.item_equals(other)),
            Self::URShiftAvm2Item(b) => Some(b.item_equals(other)),
            Self::UnLoadMovieActionItem(b) => Some(b.item_equals(other)),
            Self::UnLoadMovieNumActionItem(b) => Some(b.item_equals(other)),
            Self::UnPlusAvm2Item(b) => Some(b.item_equals(other)),
            Self::UnaryOpItemBase(b) => Some(b.item_equals(other)),
            Self::UndefinedAvm2Item(_) => Some(<UndefinedAvm2Item>::item_equals(other)),
            Self::UnparsedAvm2Item(b) => Some(b.item_equals(other)),
            Self::UnresolvedConstantActionItem(b) => Some(b.item_equals(other)),
            Self::UnsupportedActionItem(b) => Some(b.item_equals(other)),
            Self::WithAvm2Item(b) => Some(b.item_equals(other)),
            Self::WithEndAvm2Item(b) => Some(b.item_equals(other)),
            Self::WithObjectAvm2Item(b) => Some(b.item_equals(other)),
            Self::XmlAvm2Item(b) => Some(b.item_equals(other)),
            _ => None,
        }
    }
    fn value_equals_chunk_0(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::AddActionItem(b) => Some(b.value_equals(other)),
            Self::AddAvm2Item(b) => Some(b.value_equals(other)),
            Self::AndActionItem(b) => Some(b.value_equals(other)),
            Self::AndItem(b) => Some(b.value_equals(other)),
            Self::AsTypeAvm2Item(b) => Some(b.value_equals(other)),
            Self::AsciiToCharActionItem(b) => Some(b.value_equals(other)),
            Self::BinaryOpItemBase(b) => Some(b.value_equals(other)),
            Self::BitAndActionItem(b) => Some(b.value_equals(other)),
            Self::BitAndAvm2Item(b) => Some(b.value_equals(other)),
            Self::BitNotAvm2Item(b) => Some(b.value_equals(other)),
            Self::BitOrActionItem(b) => Some(b.value_equals(other)),
            Self::BitOrAvm2Item(b) => Some(b.value_equals(other)),
            Self::BitXorActionItem(b) => Some(b.value_equals(other)),
            Self::BitXorAvm2Item(b) => Some(b.value_equals(other)),
            Self::CallActionItem(b) => Some(b.value_equals(other)),
            Self::CallFunctionActionItem(b) => Some(b.value_equals(other)),
            Self::CallMethodActionItem(b) => Some(b.value_equals(other)),
            Self::CastOpActionItem(b) => Some(b.value_equals(other)),
            Self::CharToAsciiActionItem(b) => Some(b.value_equals(other)),
            Self::CloneSpriteActionItem(b) => Some(b.value_equals(other)),
            Self::DecrementActionItem(b) => Some(b.value_equals(other)),
            Self::DefineLocalActionItem(b) => Some(b.value_equals(other)),
            Self::DeleteActionItem(b) => Some(b.value_equals(other)),
            Self::DirectValueActionItem(b) => Some(b.value_equals(other)),
            Self::DivideActionItem(b) => Some(b.value_equals(other)),
            Self::DivideAvm2Item(b) => Some(b.value_equals(other)),
            Self::EnumerateActionItem(b) => Some(b.value_equals(other)),
            Self::EnumerationAssignmentValueActionItem(b) => Some(b.value_equals(other)),
            Self::EqActionItem(b) => Some(b.value_equals(other)),
            Self::EqAvm2Item(b) => Some(b.value_equals(other)),
            Self::EvalActionItem(b) => Some(b.value_equals(other)),
            Self::ExtendsActionItem(b) => Some(b.value_equals(other)),
            Self::FSCommand2ActionItem(b) => Some(b.value_equals(other)),
            Self::FSCommandActionItem(b) => Some(b.value_equals(other)),
            Self::GeActionItem(b) => Some(b.value_equals(other)),
            Self::GeAvm2Item(b) => Some(b.value_equals(other)),
            Self::GetMemberActionItem(b) => Some(b.value_equals(other)),
            Self::GetPropertyActionItem(b) => Some(b.value_equals(other)),
            Self::GetTimeActionItem(_) => Some(<GetTimeActionItem>::value_equals(other)),
            Self::GetURL2ActionItem(b) => Some(b.value_equals(other)),
            Self::GetURLActionItem(b) => Some(b.value_equals(other)),
            Self::GetVariableActionItem(b) => Some(b.value_equals(other)),
            Self::GetVersionActionItem(_) => Some(<GetVersionActionItem>::value_equals(other)),
            Self::GotoFrame2ActionItem(b) => Some(b.value_equals(other)),
            Self::GotoFrameActionItem(b) => Some(b.value_equals(other)),
            Self::GotoLabelActionItem(b) => Some(b.value_equals(other)),
            Self::GtActionItem(b) => Some(b.value_equals(other)),
            Self::GtAvm2Item(b) => Some(b.value_equals(other)),
            _ => None,
        }
    }
    fn value_equals_chunk_1(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::ImplementsOpActionItem(b) => Some(b.value_equals(other)),
            Self::InActionItem(b) => Some(b.value_equals(other)),
            Self::IncrementActionItem(b) => Some(b.value_equals(other)),
            Self::InitArrayActionItem(b) => Some(b.value_equals(other)),
            Self::InitObjectActionItem(b) => Some(b.value_equals(other)),
            Self::InstanceOfActionItem(b) => Some(b.value_equals(other)),
            Self::InstanceOfAvm2Item(b) => Some(b.value_equals(other)),
            Self::IsTypeAvm2Item(b) => Some(b.value_equals(other)),
            Self::LShiftActionItem(b) => Some(b.value_equals(other)),
            Self::LShiftAvm2Item(b) => Some(b.value_equals(other)),
            Self::LeActionItem(b) => Some(b.value_equals(other)),
            Self::LeAvm2Item(b) => Some(b.value_equals(other)),
            Self::LoadMovieActionItem(b) => Some(b.value_equals(other)),
            Self::LoadMovieNumActionItem(b) => Some(b.value_equals(other)),
            Self::LoadVariablesActionItem(b) => Some(b.value_equals(other)),
            Self::LoadVariablesNumActionItem(b) => Some(b.value_equals(other)),
            Self::LtActionItem(b) => Some(b.value_equals(other)),
            Self::LtAvm2Item(b) => Some(b.value_equals(other)),
            Self::MBAsciiToCharActionItem(b) => Some(b.value_equals(other)),
            Self::MBCharToAsciiActionItem(b) => Some(b.value_equals(other)),
            Self::MBStringExtractActionItem(b) => Some(b.value_equals(other)),
            Self::MBStringLengthActionItem(b) => Some(b.value_equals(other)),
            Self::ModuloActionItem(b) => Some(b.value_equals(other)),
            Self::ModuloAvm2Item(b) => Some(b.value_equals(other)),
            Self::MultiplyActionItem(b) => Some(b.value_equals(other)),
            Self::MultiplyAvm2Item(b) => Some(b.value_equals(other)),
            Self::NegAvm2Item(b) => Some(b.value_equals(other)),
            Self::NeqActionItem(b) => Some(b.value_equals(other)),
            Self::NeqAvm2Item(b) => Some(b.value_equals(other)),
            Self::NewMethodActionItem(b) => Some(b.value_equals(other)),
            Self::NewObjectActionItem(b) => Some(b.value_equals(other)),
            Self::NextFrameActionItem(b) => Some(b.value_equals(other)),
            Self::NullCoalesceAvm2Item(b) => Some(b.value_equals(other)),
            Self::OperationsInAvm2Item(b) => Some(b.value_equals(other)),
            Self::OrActionItem(b) => Some(b.value_equals(other)),
            Self::OrItem(b) => Some(b.value_equals(other)),
            Self::PlayActionItem(b) => Some(b.value_equals(other)),
            Self::PopActionItem(_) => Some(<PopActionItem>::value_equals(other)),
            Self::PostDecrementActionItem(b) => Some(b.value_equals(other)),
            Self::PostIncrementActionItem(b) => Some(b.value_equals(other)),
            Self::PreDecrementActionItem(b) => Some(b.value_equals(other)),
            Self::PreDecrementAvm2Item(b) => Some(b.value_equals(other)),
            Self::PreIncrementActionItem(b) => Some(b.value_equals(other)),
            Self::PreIncrementAvm2Item(b) => Some(b.value_equals(other)),
            Self::PrevFrameActionItem(b) => Some(b.value_equals(other)),
            Self::PrintActionItem(b) => Some(b.value_equals(other)),
            Self::PrintAsBitmapActionItem(b) => Some(b.value_equals(other)),
            Self::PrintAsBitmapNumActionItem(b) => Some(b.value_equals(other)),
            _ => None,
        }
    }
    fn value_equals_chunk_2(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::PrintNumActionItem(b) => Some(b.value_equals(other)),
            Self::RShiftActionItem(b) => Some(b.value_equals(other)),
            Self::RShiftAvm2Item(b) => Some(b.value_equals(other)),
            Self::RandomNumberActionItem(b) => Some(b.value_equals(other)),
            Self::RemoveSpriteActionItem(b) => Some(b.value_equals(other)),
            Self::ReturnActionItem(b) => Some(b.value_equals(other)),
            Self::SetMemberActionItem(b) => Some(b.value_equals(other)),
            Self::SetPropertyActionItem(b) => Some(b.value_equals(other)),
            Self::SetTarget2ActionItem(b) => Some(b.value_equals(other)),
            Self::SetTargetActionItem(b) => Some(b.value_equals(other)),
            Self::SetVariableActionItem(b) => Some(b.value_equals(other)),
            Self::SharedItem(b) => Some(b.value_equals(other)),
            Self::StartDragActionItem(b) => Some(b.value_equals(other)),
            Self::StopActionItem(b) => Some(b.value_equals(other)),
            Self::StopAllSoundsActionItem(b) => Some(b.value_equals(other)),
            Self::StopDragActionItem(b) => Some(b.value_equals(other)),
            Self::StoreRegisterActionItem(b) => Some(b.value_equals(other)),
            Self::StrictEqActionItem(b) => Some(b.value_equals(other)),
            Self::StrictEqAvm2Item(b) => Some(b.value_equals(other)),
            Self::StrictModeActionItem(b) => Some(b.value_equals(other)),
            Self::StrictNeqActionItem(b) => Some(b.value_equals(other)),
            Self::StrictNeqAvm2Item(b) => Some(b.value_equals(other)),
            Self::StringAddActionItem(b) => Some(b.value_equals(other)),
            Self::StringEqActionItem(b) => Some(b.value_equals(other)),
            Self::StringExtractActionItem(b) => Some(b.value_equals(other)),
            Self::StringGeActionItem(b) => Some(b.value_equals(other)),
            Self::StringGtActionItem(b) => Some(b.value_equals(other)),
            Self::StringLeActionItem(b) => Some(b.value_equals(other)),
            Self::StringLengthActionItem(b) => Some(b.value_equals(other)),
            Self::StringLtActionItem(b) => Some(b.value_equals(other)),
            Self::StringNeActionItem(b) => Some(b.value_equals(other)),
            Self::SubtractActionItem(b) => Some(b.value_equals(other)),
            Self::SubtractAvm2Item(b) => Some(b.value_equals(other)),
            Self::TargetPathActionItem(b) => Some(b.value_equals(other)),
            Self::ThrowActionItem(b) => Some(b.value_equals(other)),
            Self::ToBooleanActionItem(b) => Some(b.value_equals(other)),
            Self::ToIntegerActionItem(b) => Some(b.value_equals(other)),
            Self::ToNumberActionItem(b) => Some(b.value_equals(other)),
            Self::ToStringActionItem(b) => Some(b.value_equals(other)),
            Self::ToggleHighQualityActionItem(b) => Some(b.value_equals(other)),
            Self::TraceActionItem(b) => Some(b.value_equals(other)),
            Self::TypeOfActionItem(b) => Some(b.value_equals(other)),
            Self::TypeOfAvm2Item(b) => Some(b.value_equals(other)),
            Self::URShiftActionItem(b) => Some(b.value_equals(other)),
            Self::URShiftAvm2Item(b) => Some(b.value_equals(other)),
            Self::UnLoadMovieActionItem(b) => Some(b.value_equals(other)),
            Self::UnLoadMovieNumActionItem(b) => Some(b.value_equals(other)),
            Self::UnPlusAvm2Item(b) => Some(b.value_equals(other)),
            _ => None,
        }
    }
    fn value_equals_chunk_3(&self, other: &ItemRc) -> Option<bool> {
        match self {
            Self::UnaryOpItemBase(b) => Some(b.value_equals(other)),
            Self::UnresolvedConstantActionItem(b) => Some(b.value_equals(other)),
            Self::UnsupportedActionItem(b) => Some(b.value_equals(other)),
            _ => None,
        }
    }
}
