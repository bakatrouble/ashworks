// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
use crate::flash::action::model::enumerated_value_action_item::EnumeratedValueActionItem;
use crate::flash::action::model::strict_pop_items::PopActionItem;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::model::timer_items::GetTimeActionItem;
use crate::flash::action::model::timer_items::GetVersionActionItem;
use crate::graph::graph_target_item::defaults;
use crate::graph::item_arena::ItemId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;

use super::GraphItem;

impl GraphItem {
    /// Java `tokens` dispatch.
    #[must_use]
    pub fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if let Some(r) = Self::tokens_chunk_0(self, local_data) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_1(self, local_data) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_2(self, local_data) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_3(self, local_data) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_4(self, local_data) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_5(self, local_data) {
            return r;
        }
        ItemTokens::empty(true)
    }
    /// Java `tokens_no_parenthesis` dispatch.
    #[must_use]
    pub fn tokens_no_parenthesis(&self, local_data: &LocalData) -> ItemTokens {
        match self {
            Self::SharedItem(b) => b.tokens_no_parenthesis(local_data),
            _ => self.tokens(local_data),
        }
    }
    /// Java `tokens_try_with` dispatch.
    #[must_use]
    pub fn tokens_try_with(
        &self,
        self_id: ItemId,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        match self {
            Self::NotItem(b) => {
                b.tokens_try_with(self_id, local_data, implicit_coerce, no_parenthesis)
            }
            Self::SharedItem(b) => {
                b.tokens_try_with(self_id, local_data, implicit_coerce, no_parenthesis)
            }
            _ => defaults::try_with_tokens(self_id, local_data, implicit_coerce, no_parenthesis),
        }
    }
    /// Java `tokens_try_coerce` dispatch.
    #[must_use]
    pub fn tokens_try_coerce(
        &self,
        self_id: ItemId,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        match self {
            Self::NotItem(b) => {
                b.tokens_try_coerce(self_id, local_data, implicit_coerce, no_parenthesis)
            }
            Self::SharedItem(b) => {
                b.tokens_try_coerce(self_id, local_data, implicit_coerce, no_parenthesis)
            }
            _ => self.tokens_try_with(self_id, local_data, implicit_coerce, no_parenthesis),
        }
    }
    /// Java `tokens_bool` dispatch.
    #[must_use]
    pub fn tokens_bool(&self, self_id: ItemId, local_data: &LocalData) -> ItemTokens {
        match self {
            Self::SharedItem(b) => b.tokens_bool(self_id, local_data),
            _ => self.tokens_try_coerce(self_id, local_data, "Boolean", false),
        }
    }
    fn tokens_chunk_0(&self, local_data: &LocalData) -> Option<ItemTokens> {
        match self {
            Self::AddActionItem(b) => Some(b.tokens(local_data)),
            Self::AddAvm2Item(b) => Some(b.tokens(local_data)),
            Self::AlchemyLoadAvm2Item(b) => Some(b.tokens(local_data)),
            Self::AlchemySignExtendAvm2Item(b) => Some(b.tokens(local_data)),
            Self::AlchemyStoreAvm2Item(b) => Some(b.tokens(local_data)),
            Self::AndActionItem(b) => Some(b.tokens(local_data)),
            Self::AndItem(b) => Some(b.tokens(local_data)),
            Self::AnyItem(b) => Some(b.tokens(local_data)),
            Self::ApplyTypeAvm2Item(b) => Some(b.tokens(local_data)),
            Self::AsTypeAvm2Item(b) => Some(b.tokens(local_data)),
            Self::AsciiToCharActionItem(b) => Some(b.tokens(local_data)),
            Self::BinaryOpItemBase(b) => Some(b.tokens(local_data)),
            Self::BitAndActionItem(b) => Some(b.tokens(local_data)),
            Self::BitAndAvm2Item(b) => Some(b.tokens(local_data)),
            Self::BitNotAvm2Item(b) => Some(b.tokens(local_data)),
            Self::BitOrActionItem(b) => Some(b.tokens(local_data)),
            Self::BitOrAvm2Item(b) => Some(b.tokens(local_data)),
            Self::BitXorActionItem(b) => Some(b.tokens(local_data)),
            Self::BitXorAvm2Item(b) => Some(b.tokens(local_data)),
            Self::BooleanAvm2Item(b) => Some(b.tokens(local_data)),
            Self::BreakItem(b) => Some(b.tokens(local_data)),
            Self::CallActionItem(b) => Some(b.tokens(local_data)),
            Self::CallAvm2Item(b) => Some(b.tokens(local_data)),
            Self::CallFunctionActionItem(b) => Some(b.tokens(local_data)),
            Self::CallMethodActionItem(b) => Some(b.tokens(local_data)),
            Self::CallMethodAvm2Item(b) => Some(b.tokens(local_data)),
            Self::CallPropertyAvm2Item(b) => Some(b.tokens(local_data)),
            Self::CallStaticAvm2Item(b) => Some(b.tokens(local_data)),
            Self::CallSuperAvm2Item(b) => Some(b.tokens(local_data)),
            Self::CastOpActionItem(b) => Some(b.tokens(local_data)),
            Self::CharToAsciiActionItem(b) => Some(b.tokens(local_data)),
            Self::ClassActionItem(b) => Some(b.tokens(local_data)),
            Self::ClassAvm2Item(b) => Some(b.tokens(local_data)),
            Self::CloneSpriteActionItem(b) => Some(b.tokens(local_data)),
            Self::CoerceAvm2Item(b) => Some(b.tokens(local_data)),
            Self::CommentItem(b) => Some(b.tokens(local_data)),
            Self::ConstructAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ConstructPropAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ConstructSuperAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ConvertAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DNanAvm2Item(_) => Some(<DNanAvm2Item>::tokens(local_data)),
            Self::DecLocalAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DecimalValueAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DeclarationAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DecrementActionItem(b) => Some(b.tokens(local_data)),
            Self::DecrementAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DefaultXmlNamespace(b) => Some(b.tokens(local_data)),
            Self::DefineLocalActionItem(b) => Some(b.tokens(local_data)),
            _ => None,
        }
    }
    fn tokens_chunk_1(&self, local_data: &LocalData) -> Option<ItemTokens> {
        match self {
            Self::DeleteActionItem(b) => Some(b.tokens(local_data)),
            Self::DeletePropertyAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DirectValueActionItem(b) => Some(b.tokens(local_data)),
            Self::DivideActionItem(b) => Some(b.tokens(local_data)),
            Self::DivideAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DocCommentItem(b) => Some(b.tokens(local_data)),
            Self::DoubleValueAvm2Item(b) => Some(b.tokens(local_data)),
            Self::DuplicateItem(b) => Some(b.tokens(local_data)),
            Self::DuplicateSourceItem(b) => Some(b.tokens(local_data)),
            Self::EmptyCommand(b) => Some(b.tokens(local_data)),
            Self::EnumerateActionItem(b) => Some(b.tokens(local_data)),
            Self::EnumeratedValueActionItem(_) => {
                Some(<EnumeratedValueActionItem>::tokens(local_data))
            }
            Self::EnumerationAssignmentValueActionItem(b) => Some(b.tokens(local_data)),
            Self::EqActionItem(b) => Some(b.tokens(local_data)),
            Self::EqAvm2Item(b) => Some(b.tokens(local_data)),
            Self::EscapeXAttrAvm2Item(b) => Some(b.tokens(local_data)),
            Self::EscapeXElemAvm2Item(b) => Some(b.tokens(local_data)),
            Self::EvalActionItem(b) => Some(b.tokens(local_data)),
            Self::ExceptionAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ExtendsActionItem(b) => Some(b.tokens(local_data)),
            Self::FSCommand2ActionItem(b) => Some(b.tokens(local_data)),
            Self::FSCommandActionItem(b) => Some(b.tokens(local_data)),
            Self::FalseItem(b) => Some(b.tokens(local_data)),
            Self::FilterAvm2Item(b) => Some(b.tokens(local_data)),
            Self::FilteredCheckAvm2Item(b) => Some(b.tokens(local_data)),
            Self::FindDefAvm2Item(b) => Some(b.tokens(local_data)),
            Self::FindPropertyAvm2Item(b) => Some(b.tokens(local_data)),
            Self::Float4ValueAvm2Item(b) => Some(b.tokens(local_data)),
            Self::FloatValueAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ForEachInAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ForInActionItem(b) => Some(b.tokens(local_data)),
            Self::ForInAvm2Item(b) => Some(b.tokens(local_data)),
            Self::FullMultinameAvm2Item(b) => Some(b.tokens(local_data)),
            Self::FunctionActionItem(b) => Some(b.tokens(local_data)),
            Self::GeActionItem(b) => Some(b.tokens(local_data)),
            Self::GeAvm2Item(b) => Some(b.tokens(local_data)),
            Self::GetDescendantsAvm2Item(b) => Some(b.tokens(local_data)),
            Self::GetLexAvm2Item(b) => Some(b.tokens(local_data)),
            Self::GetMemberActionItem(b) => Some(b.tokens(local_data)),
            Self::GetPropertyActionItem(b) => Some(b.tokens(local_data)),
            Self::GetPropertyAvm2Item(b) => Some(b.tokens(local_data)),
            Self::GetSlotAvm2Item(b) => Some(b.tokens(local_data)),
            Self::GetSuperAvm2Item(b) => Some(b.tokens(local_data)),
            Self::GetTimeActionItem(_) => Some(<GetTimeActionItem>::tokens(local_data)),
            Self::GetURL2ActionItem(b) => Some(b.tokens(local_data)),
            Self::GetURLActionItem(b) => Some(b.tokens(local_data)),
            Self::GetVariableActionItem(b) => Some(b.tokens(local_data)),
            Self::GetVersionActionItem(_) => Some(<GetVersionActionItem>::tokens(local_data)),
            _ => None,
        }
    }
    fn tokens_chunk_2(&self, local_data: &LocalData) -> Option<ItemTokens> {
        match self {
            Self::GlobalAvm2Item(_) => Some(<GlobalAvm2Item>::tokens(local_data)),
            Self::GotoFrame2ActionItem(b) => Some(b.tokens(local_data)),
            Self::GotoFrameActionItem(b) => Some(b.tokens(local_data)),
            Self::GotoLabelActionItem(b) => Some(b.tokens(local_data)),
            Self::GtActionItem(b) => Some(b.tokens(local_data)),
            Self::GtAvm2Item(b) => Some(b.tokens(local_data)),
            Self::HasNextAvm2Item(b) => Some(b.tokens(local_data)),
            Self::IfFrameLoadedActionItem(b) => Some(b.tokens(local_data)),
            Self::ImplementsOpActionItem(b) => Some(b.tokens(local_data)),
            Self::InActionItem(b) => Some(b.tokens(local_data)),
            Self::IncLocalAvm2Item(b) => Some(b.tokens(local_data)),
            Self::IncrementActionItem(b) => Some(b.tokens(local_data)),
            Self::IncrementAvm2Item(b) => Some(b.tokens(local_data)),
            Self::InitArrayActionItem(b) => Some(b.tokens(local_data)),
            Self::InitObjectActionItem(b) => Some(b.tokens(local_data)),
            Self::InitPropertyAvm2Item(b) => Some(b.tokens(local_data)),
            Self::InitVectorAvm2Item(b) => Some(b.tokens(local_data)),
            Self::InstanceOfActionItem(b) => Some(b.tokens(local_data)),
            Self::InstanceOfAvm2Item(b) => Some(b.tokens(local_data)),
            Self::IntegerValueAvm2Item(b) => Some(b.tokens(local_data)),
            Self::IntegerValueItem(b) => Some(b.tokens(local_data)),
            Self::InterfaceActionItem(b) => Some(b.tokens(local_data)),
            Self::InvalidAvm2Item(b) => Some(b.tokens(local_data)),
            Self::IrOnlyItem(b) => Some(b.tokens(local_data)),
            Self::IsTypeAvm2Item(b) => Some(b.tokens(local_data)),
            Self::LShiftActionItem(b) => Some(b.tokens(local_data)),
            Self::LShiftAvm2Item(b) => Some(b.tokens(local_data)),
            Self::LabelItem(b) => Some(b.tokens(local_data)),
            Self::LeActionItem(b) => Some(b.tokens(local_data)),
            Self::LeAvm2Item(b) => Some(b.tokens(local_data)),
            Self::LoadMovieActionItem(b) => Some(b.tokens(local_data)),
            Self::LoadMovieNumActionItem(b) => Some(b.tokens(local_data)),
            Self::LoadVariablesActionItem(b) => Some(b.tokens(local_data)),
            Self::LoadVariablesNumActionItem(b) => Some(b.tokens(local_data)),
            Self::LocalRegAvm2Item(b) => Some(b.tokens(local_data)),
            Self::LtActionItem(b) => Some(b.tokens(local_data)),
            Self::LtAvm2Item(b) => Some(b.tokens(local_data)),
            Self::MBAsciiToCharActionItem(b) => Some(b.tokens(local_data)),
            Self::MBCharToAsciiActionItem(b) => Some(b.tokens(local_data)),
            Self::MBStringExtractActionItem(b) => Some(b.tokens(local_data)),
            Self::MBStringLengthActionItem(b) => Some(b.tokens(local_data)),
            Self::ModelInAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ModuloActionItem(b) => Some(b.tokens(local_data)),
            Self::ModuloAvm2Item(b) => Some(b.tokens(local_data)),
            Self::MultiplyActionItem(b) => Some(b.tokens(local_data)),
            Self::MultiplyAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NameSpaceAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NameValuePair(b) => Some(b.tokens(local_data)),
            _ => None,
        }
    }
    fn tokens_chunk_3(&self, local_data: &LocalData) -> Option<ItemTokens> {
        match self {
            Self::NanAvm2Item(_) => Some(<NanAvm2Item>::tokens(local_data)),
            Self::NegAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NeqActionItem(b) => Some(b.tokens(local_data)),
            Self::NeqAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NewActivationAvm2Item(_) => Some(<NewActivationAvm2Item>::tokens(local_data)),
            Self::NewArrayAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NewFunctionAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NewMethodActionItem(b) => Some(b.tokens(local_data)),
            Self::NewObjectActionItem(b) => Some(b.tokens(local_data)),
            Self::NewObjectAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NextFrameActionItem(b) => Some(b.tokens(local_data)),
            Self::NextNameAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NextValueAvm2Item(b) => Some(b.tokens(local_data)),
            Self::NotCompileTimeItem(b) => Some(b.tokens(local_data)),
            Self::NotItem(b) => Some(b.tokens(local_data)),
            Self::NullAvm2Item(_) => Some(<NullAvm2Item>::tokens(local_data)),
            Self::NullCoalesceAvm2Item(b) => Some(b.tokens(local_data)),
            Self::OperationsInAvm2Item(b) => Some(b.tokens(local_data)),
            Self::OrActionItem(b) => Some(b.tokens(local_data)),
            Self::OrItem(b) => Some(b.tokens(local_data)),
            Self::PlayActionItem(b) => Some(b.tokens(local_data)),
            Self::PopActionItem(_) => Some(<PopActionItem>::tokens(local_data)),
            Self::PopItem(b) => Some(b.tokens(local_data)),
            Self::PostDecrementActionItem(b) => Some(b.tokens(local_data)),
            Self::PostDecrementAvm2Item(b) => Some(b.tokens(local_data)),
            Self::PostIncrementActionItem(b) => Some(b.tokens(local_data)),
            Self::PostIncrementAvm2Item(b) => Some(b.tokens(local_data)),
            Self::PreDecrementActionItem(b) => Some(b.tokens(local_data)),
            Self::PreDecrementAvm2Item(b) => Some(b.tokens(local_data)),
            Self::PreIncrementActionItem(b) => Some(b.tokens(local_data)),
            Self::PreIncrementAvm2Item(b) => Some(b.tokens(local_data)),
            Self::PrevFrameActionItem(b) => Some(b.tokens(local_data)),
            Self::PrintActionItem(b) => Some(b.tokens(local_data)),
            Self::PrintAsBitmapActionItem(b) => Some(b.tokens(local_data)),
            Self::PrintAsBitmapNumActionItem(b) => Some(b.tokens(local_data)),
            Self::PrintNumActionItem(b) => Some(b.tokens(local_data)),
            Self::PushItem(b) => Some(b.tokens(local_data)),
            Self::RShiftActionItem(b) => Some(b.tokens(local_data)),
            Self::RShiftAvm2Item(b) => Some(b.tokens(local_data)),
            Self::RandomNumberActionItem(b) => Some(b.tokens(local_data)),
            Self::RegExpAvm2Item(b) => Some(b.tokens(local_data)),
            Self::RemoveSpriteActionItem(b) => Some(b.tokens(local_data)),
            Self::ReturnActionItem(b) => Some(b.tokens(local_data)),
            Self::ReturnValueAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ReturnVoidAvm2Item(_) => Some(<ReturnVoidAvm2Item>::tokens(local_data)),
            Self::ScriptEndItem(b) => Some(b.tokens(local_data)),
            Self::SetLocalAvm2Item(b) => Some(b.tokens(local_data)),
            Self::SetMemberActionItem(b) => Some(b.tokens(local_data)),
            _ => None,
        }
    }
    fn tokens_chunk_4(&self, local_data: &LocalData) -> Option<ItemTokens> {
        match self {
            Self::SetPropertyActionItem(b) => Some(b.tokens(local_data)),
            Self::SetPropertyAvm2Item(b) => Some(b.tokens(local_data)),
            Self::SetSlotAvm2Item(b) => Some(b.tokens(local_data)),
            Self::SetSuperAvm2Item(b) => Some(b.tokens(local_data)),
            Self::SetTarget2ActionItem(b) => Some(b.tokens(local_data)),
            Self::SetTargetActionItem(b) => Some(b.tokens(local_data)),
            Self::SetTemporaryItem(b) => Some(b.tokens(local_data)),
            Self::SetVariableActionItem(b) => Some(b.tokens(local_data)),
            Self::SharedItem(b) => Some(b.tokens(local_data)),
            Self::StartDragActionItem(b) => Some(b.tokens(local_data)),
            Self::StopActionItem(b) => Some(b.tokens(local_data)),
            Self::StopAllSoundsActionItem(b) => Some(b.tokens(local_data)),
            Self::StopDragActionItem(b) => Some(b.tokens(local_data)),
            Self::StoreNewActivationAvm2Item(_) => {
                Some(<StoreNewActivationAvm2Item>::tokens(local_data))
            }
            Self::StoreRegisterActionItem(b) => Some(b.tokens(local_data)),
            Self::StrictEqActionItem(b) => Some(b.tokens(local_data)),
            Self::StrictEqAvm2Item(b) => Some(b.tokens(local_data)),
            Self::StrictModeActionItem(b) => Some(b.tokens(local_data)),
            Self::StrictNeqActionItem(b) => Some(b.tokens(local_data)),
            Self::StrictNeqAvm2Item(b) => Some(b.tokens(local_data)),
            Self::StringAddActionItem(b) => Some(b.tokens(local_data)),
            Self::StringAvm2Item(b) => Some(b.tokens(local_data)),
            Self::StringEqActionItem(b) => Some(b.tokens(local_data)),
            Self::StringExtractActionItem(b) => Some(b.tokens(local_data)),
            Self::StringGeActionItem(b) => Some(b.tokens(local_data)),
            Self::StringGtActionItem(b) => Some(b.tokens(local_data)),
            Self::StringLeActionItem(b) => Some(b.tokens(local_data)),
            Self::StringLengthActionItem(b) => Some(b.tokens(local_data)),
            Self::StringLtActionItem(b) => Some(b.tokens(local_data)),
            Self::StringNeActionItem(b) => Some(b.tokens(local_data)),
            Self::SubtractActionItem(b) => Some(b.tokens(local_data)),
            Self::SubtractAvm2Item(b) => Some(b.tokens(local_data)),
            Self::TargetPathActionItem(b) => Some(b.tokens(local_data)),
            Self::TellTargetActionItem(b) => Some(b.tokens(local_data)),
            Self::TemporaryItem(b) => Some(b.tokens(local_data)),
            Self::TemporaryRegister(b) => Some(b.tokens(local_data)),
            Self::TemporaryRegisterMark(_) => Some(<TemporaryRegisterMark>::tokens(local_data)),
            Self::ThisAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ThrowActionItem(b) => Some(b.tokens(local_data)),
            Self::ThrowAvm2Item(b) => Some(b.tokens(local_data)),
            Self::ToBooleanActionItem(b) => Some(b.tokens(local_data)),
            Self::ToIntegerActionItem(b) => Some(b.tokens(local_data)),
            Self::ToNumberActionItem(b) => Some(b.tokens(local_data)),
            Self::ToStringActionItem(b) => Some(b.tokens(local_data)),
            Self::ToggleHighQualityActionItem(b) => Some(b.tokens(local_data)),
            Self::TraceActionItem(b) => Some(b.tokens(local_data)),
            Self::TrueItem(b) => Some(b.tokens(local_data)),
            Self::TryActionItem(b) => Some(b.tokens(local_data)),
            _ => None,
        }
    }
    fn tokens_chunk_5(&self, local_data: &LocalData) -> Option<ItemTokens> {
        match self {
            Self::TryAvm2Item(b) => Some(b.tokens(local_data)),
            Self::TypeItem(b) => Some(b.tokens(local_data)),
            Self::TypeOfActionItem(b) => Some(b.tokens(local_data)),
            Self::TypeOfAvm2Item(b) => Some(b.tokens(local_data)),
            Self::URShiftActionItem(b) => Some(b.tokens(local_data)),
            Self::URShiftAvm2Item(b) => Some(b.tokens(local_data)),
            Self::UnLoadMovieActionItem(b) => Some(b.tokens(local_data)),
            Self::UnLoadMovieNumActionItem(b) => Some(b.tokens(local_data)),
            Self::UnPlusAvm2Item(b) => Some(b.tokens(local_data)),
            Self::UnaryOpItemBase(b) => Some(b.tokens(local_data)),
            Self::UnboundedTypeItem(b) => Some(b.tokens(local_data)),
            Self::UndefinedAvm2Item(_) => Some(<UndefinedAvm2Item>::tokens(local_data)),
            Self::UnparsedAvm2Item(b) => Some(b.tokens(local_data)),
            Self::UnresolvedConstantActionItem(b) => Some(b.tokens(local_data)),
            Self::UnsupportedActionItem(b) => Some(b.tokens(local_data)),
            Self::VariableActionItem(b) => Some(b.tokens(local_data)),
            Self::WithActionItem(b) => Some(b.tokens(local_data)),
            Self::WithAvm2Item(b) => Some(b.tokens(local_data)),
            Self::WithEndAvm2Item(_) => Some(<WithEndAvm2Item>::tokens(local_data)),
            Self::WithObjectAvm2Item(_) => Some(<WithObjectAvm2Item>::tokens(local_data)),
            Self::XmlAvm2Item(b) => Some(b.tokens(local_data)),
            _ => None,
        }
    }
}
