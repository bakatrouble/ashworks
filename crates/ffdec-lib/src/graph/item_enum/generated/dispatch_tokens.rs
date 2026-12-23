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
use crate::graph::model::local_data::RenderState;
use crate::graph::model::local_data::SharedContext;

use super::GraphItem;

impl GraphItem {
    /// Java `tokens` dispatch.
    #[must_use]
    pub fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        if let Some(r) = Self::tokens_chunk_0(self, shared, state) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_1(self, shared, state) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_2(self, shared, state) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_3(self, shared, state) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_4(self, shared, state) {
            return r;
        }
        if let Some(r) = Self::tokens_chunk_5(self, shared, state) {
            return r;
        }
        ItemTokens::empty(true)
    }
    /// Java `tokens_no_parenthesis` dispatch.
    #[must_use]
    pub fn tokens_no_parenthesis(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        match self {
            Self::SharedItem(b) => b.tokens_no_parenthesis(shared, state),
            _ => self.tokens(shared, state),
        }
    }
    /// Java `tokens_try_with` dispatch.
    #[must_use]
    pub fn tokens_try_with(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        match self {
            Self::NotItem(b) => {
                b.tokens_try_with(self_id, shared, state, implicit_coerce, no_parenthesis)
            }
            Self::SharedItem(b) => {
                b.tokens_try_with(self_id, shared, state, implicit_coerce, no_parenthesis)
            }
            _ => defaults::try_with_tokens(self_id, shared, state, implicit_coerce, no_parenthesis),
        }
    }
    /// Java `tokens_try_coerce` dispatch.
    #[must_use]
    pub fn tokens_try_coerce(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        match self {
            Self::NotItem(b) => {
                b.tokens_try_coerce(self_id, shared, state, implicit_coerce, no_parenthesis)
            }
            Self::SharedItem(b) => {
                b.tokens_try_coerce(self_id, shared, state, implicit_coerce, no_parenthesis)
            }
            _ => self.tokens_try_with(self_id, shared, state, implicit_coerce, no_parenthesis),
        }
    }
    /// Java `tokens_bool` dispatch.
    #[must_use]
    pub fn tokens_bool(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
    ) -> ItemTokens {
        match self {
            Self::SharedItem(b) => b.tokens_bool(self_id, shared, state),
            _ => self.tokens_try_coerce(self_id, shared, state, "Boolean", false),
        }
    }
    fn tokens_chunk_0(&self, shared: &SharedContext, state: &RenderState) -> Option<ItemTokens> {
        match self {
            Self::AddActionItem(b) => Some(b.tokens(shared, state)),
            Self::AddAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::AlchemyLoadAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::AlchemySignExtendAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::AlchemyStoreAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::AndActionItem(b) => Some(b.tokens(shared, state)),
            Self::AndItem(b) => Some(b.tokens(shared, state)),
            Self::AnyItem(b) => Some(b.tokens(shared, state)),
            Self::ApplyTypeAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::AsTypeAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::AsciiToCharActionItem(b) => Some(b.tokens(shared, state)),
            Self::BinaryOpItemBase(b) => Some(b.tokens(shared, state)),
            Self::BitAndActionItem(b) => Some(b.tokens(shared, state)),
            Self::BitAndAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::BitNotAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::BitOrActionItem(b) => Some(b.tokens(shared, state)),
            Self::BitOrAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::BitXorActionItem(b) => Some(b.tokens(shared, state)),
            Self::BitXorAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::BooleanAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::BreakItem(b) => Some(b.tokens(shared, state)),
            Self::CallActionItem(b) => Some(b.tokens(shared, state)),
            Self::CallAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::CallFunctionActionItem(b) => Some(b.tokens(shared, state)),
            Self::CallMethodActionItem(b) => Some(b.tokens(shared, state)),
            Self::CallMethodAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::CallPropertyAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::CallStaticAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::CallSuperAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::CastOpActionItem(b) => Some(b.tokens(shared, state)),
            Self::CharToAsciiActionItem(b) => Some(b.tokens(shared, state)),
            Self::ClassActionItem(b) => Some(b.tokens(shared, state)),
            Self::ClassAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::CloneSpriteActionItem(b) => Some(b.tokens(shared, state)),
            Self::CoerceAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::CommentItem(b) => Some(b.tokens(shared, state)),
            Self::ConstructAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ConstructPropAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ConstructSuperAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ConvertAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DNanAvm2Item(_) => Some(<DNanAvm2Item>::tokens(shared, state)),
            Self::DecLocalAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DecimalValueAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DeclarationAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DecrementActionItem(b) => Some(b.tokens(shared, state)),
            Self::DecrementAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DefaultXmlNamespace(b) => Some(b.tokens(shared, state)),
            Self::DefineLocalActionItem(b) => Some(b.tokens(shared, state)),
            _ => None,
        }
    }
    fn tokens_chunk_1(&self, shared: &SharedContext, state: &RenderState) -> Option<ItemTokens> {
        match self {
            Self::DeleteActionItem(b) => Some(b.tokens(shared, state)),
            Self::DeletePropertyAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DirectValueActionItem(b) => Some(b.tokens(shared, state)),
            Self::DivideActionItem(b) => Some(b.tokens(shared, state)),
            Self::DivideAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DocCommentItem(b) => Some(b.tokens(shared, state)),
            Self::DoubleValueAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::DuplicateItem(b) => Some(b.tokens(shared, state)),
            Self::DuplicateSourceItem(b) => Some(b.tokens(shared, state)),
            Self::EmptyCommand(b) => Some(b.tokens(shared, state)),
            Self::EnumerateActionItem(b) => Some(b.tokens(shared, state)),
            Self::EnumeratedValueActionItem(_) => {
                Some(<EnumeratedValueActionItem>::tokens(shared, state))
            }
            Self::EnumerationAssignmentValueActionItem(b) => Some(b.tokens(shared, state)),
            Self::EqActionItem(b) => Some(b.tokens(shared, state)),
            Self::EqAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::EscapeXAttrAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::EscapeXElemAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::EvalActionItem(b) => Some(b.tokens(shared, state)),
            Self::ExceptionAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ExtendsActionItem(b) => Some(b.tokens(shared, state)),
            Self::FSCommand2ActionItem(b) => Some(b.tokens(shared, state)),
            Self::FSCommandActionItem(b) => Some(b.tokens(shared, state)),
            Self::FalseItem(b) => Some(b.tokens(shared, state)),
            Self::FilterAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::FilteredCheckAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::FindDefAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::FindPropertyAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::Float4ValueAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::FloatValueAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ForEachInAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ForInActionItem(b) => Some(b.tokens(shared, state)),
            Self::ForInAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::FullMultinameAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::FunctionActionItem(b) => Some(b.tokens(shared, state)),
            Self::GeActionItem(b) => Some(b.tokens(shared, state)),
            Self::GeAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::GetDescendantsAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::GetLexAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::GetMemberActionItem(b) => Some(b.tokens(shared, state)),
            Self::GetPropertyActionItem(b) => Some(b.tokens(shared, state)),
            Self::GetPropertyAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::GetSlotAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::GetSuperAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::GetTimeActionItem(_) => Some(<GetTimeActionItem>::tokens(shared, state)),
            Self::GetURL2ActionItem(b) => Some(b.tokens(shared, state)),
            Self::GetURLActionItem(b) => Some(b.tokens(shared, state)),
            Self::GetVariableActionItem(b) => Some(b.tokens(shared, state)),
            Self::GetVersionActionItem(_) => Some(<GetVersionActionItem>::tokens(shared, state)),
            _ => None,
        }
    }
    fn tokens_chunk_2(&self, shared: &SharedContext, state: &RenderState) -> Option<ItemTokens> {
        match self {
            Self::GlobalAvm2Item(_) => Some(<GlobalAvm2Item>::tokens(shared, state)),
            Self::GotoFrame2ActionItem(b) => Some(b.tokens(shared, state)),
            Self::GotoFrameActionItem(b) => Some(b.tokens(shared, state)),
            Self::GotoLabelActionItem(b) => Some(b.tokens(shared, state)),
            Self::GtActionItem(b) => Some(b.tokens(shared, state)),
            Self::GtAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::HasNextAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::IfFrameLoadedActionItem(b) => Some(b.tokens(shared, state)),
            Self::ImplementsOpActionItem(b) => Some(b.tokens(shared, state)),
            Self::InActionItem(b) => Some(b.tokens(shared, state)),
            Self::IncLocalAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::IncrementActionItem(b) => Some(b.tokens(shared, state)),
            Self::IncrementAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::InitArrayActionItem(b) => Some(b.tokens(shared, state)),
            Self::InitObjectActionItem(b) => Some(b.tokens(shared, state)),
            Self::InitPropertyAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::InitVectorAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::InstanceOfActionItem(b) => Some(b.tokens(shared, state)),
            Self::InstanceOfAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::IntegerValueAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::IntegerValueItem(b) => Some(b.tokens(shared, state)),
            Self::InterfaceActionItem(b) => Some(b.tokens(shared, state)),
            Self::InvalidAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::IrOnlyItem(b) => Some(b.tokens(shared, state)),
            Self::IsTypeAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::LShiftActionItem(b) => Some(b.tokens(shared, state)),
            Self::LShiftAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::LabelItem(b) => Some(b.tokens(shared, state)),
            Self::LeActionItem(b) => Some(b.tokens(shared, state)),
            Self::LeAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::LoadMovieActionItem(b) => Some(b.tokens(shared, state)),
            Self::LoadMovieNumActionItem(b) => Some(b.tokens(shared, state)),
            Self::LoadVariablesActionItem(b) => Some(b.tokens(shared, state)),
            Self::LoadVariablesNumActionItem(b) => Some(b.tokens(shared, state)),
            Self::LocalRegAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::LtActionItem(b) => Some(b.tokens(shared, state)),
            Self::LtAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::MBAsciiToCharActionItem(b) => Some(b.tokens(shared, state)),
            Self::MBCharToAsciiActionItem(b) => Some(b.tokens(shared, state)),
            Self::MBStringExtractActionItem(b) => Some(b.tokens(shared, state)),
            Self::MBStringLengthActionItem(b) => Some(b.tokens(shared, state)),
            Self::ModelInAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ModuloActionItem(b) => Some(b.tokens(shared, state)),
            Self::ModuloAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::MultiplyActionItem(b) => Some(b.tokens(shared, state)),
            Self::MultiplyAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NameSpaceAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NameValuePair(b) => Some(b.tokens(shared, state)),
            _ => None,
        }
    }
    fn tokens_chunk_3(&self, shared: &SharedContext, state: &RenderState) -> Option<ItemTokens> {
        match self {
            Self::NanAvm2Item(_) => Some(<NanAvm2Item>::tokens(shared, state)),
            Self::NegAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NeqActionItem(b) => Some(b.tokens(shared, state)),
            Self::NeqAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NewActivationAvm2Item(_) => Some(<NewActivationAvm2Item>::tokens(shared, state)),
            Self::NewArrayAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NewFunctionAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NewMethodActionItem(b) => Some(b.tokens(shared, state)),
            Self::NewObjectActionItem(b) => Some(b.tokens(shared, state)),
            Self::NewObjectAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NextFrameActionItem(b) => Some(b.tokens(shared, state)),
            Self::NextNameAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NextValueAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::NotCompileTimeItem(b) => Some(b.tokens(shared, state)),
            Self::NotItem(b) => Some(b.tokens(shared, state)),
            Self::NullAvm2Item(_) => Some(<NullAvm2Item>::tokens(shared, state)),
            Self::NullCoalesceAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::OperationsInAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::OrActionItem(b) => Some(b.tokens(shared, state)),
            Self::OrItem(b) => Some(b.tokens(shared, state)),
            Self::PlayActionItem(b) => Some(b.tokens(shared, state)),
            Self::PopActionItem(_) => Some(<PopActionItem>::tokens(shared, state)),
            Self::PopItem(b) => Some(b.tokens(shared, state)),
            Self::PostDecrementActionItem(b) => Some(b.tokens(shared, state)),
            Self::PostDecrementAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::PostIncrementActionItem(b) => Some(b.tokens(shared, state)),
            Self::PostIncrementAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::PreDecrementActionItem(b) => Some(b.tokens(shared, state)),
            Self::PreDecrementAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::PreIncrementActionItem(b) => Some(b.tokens(shared, state)),
            Self::PreIncrementAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::PrevFrameActionItem(b) => Some(b.tokens(shared, state)),
            Self::PrintActionItem(b) => Some(b.tokens(shared, state)),
            Self::PrintAsBitmapActionItem(b) => Some(b.tokens(shared, state)),
            Self::PrintAsBitmapNumActionItem(b) => Some(b.tokens(shared, state)),
            Self::PrintNumActionItem(b) => Some(b.tokens(shared, state)),
            Self::PushItem(b) => Some(b.tokens(shared, state)),
            Self::RShiftActionItem(b) => Some(b.tokens(shared, state)),
            Self::RShiftAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::RandomNumberActionItem(b) => Some(b.tokens(shared, state)),
            Self::RegExpAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::RemoveSpriteActionItem(b) => Some(b.tokens(shared, state)),
            Self::ReturnActionItem(b) => Some(b.tokens(shared, state)),
            Self::ReturnValueAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ReturnVoidAvm2Item(_) => Some(<ReturnVoidAvm2Item>::tokens(shared, state)),
            Self::ScriptEndItem(b) => Some(b.tokens(shared, state)),
            Self::SetLocalAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::SetMemberActionItem(b) => Some(b.tokens(shared, state)),
            _ => None,
        }
    }
    fn tokens_chunk_4(&self, shared: &SharedContext, state: &RenderState) -> Option<ItemTokens> {
        match self {
            Self::SetPropertyActionItem(b) => Some(b.tokens(shared, state)),
            Self::SetPropertyAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::SetSlotAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::SetSuperAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::SetTarget2ActionItem(b) => Some(b.tokens(shared, state)),
            Self::SetTargetActionItem(b) => Some(b.tokens(shared, state)),
            Self::SetTemporaryItem(b) => Some(b.tokens(shared, state)),
            Self::SetVariableActionItem(b) => Some(b.tokens(shared, state)),
            Self::SharedItem(b) => Some(b.tokens(shared, state)),
            Self::StartDragActionItem(b) => Some(b.tokens(shared, state)),
            Self::StopActionItem(b) => Some(b.tokens(shared, state)),
            Self::StopAllSoundsActionItem(b) => Some(b.tokens(shared, state)),
            Self::StopDragActionItem(b) => Some(b.tokens(shared, state)),
            Self::StoreNewActivationAvm2Item(_) => {
                Some(<StoreNewActivationAvm2Item>::tokens(shared, state))
            }
            Self::StoreRegisterActionItem(b) => Some(b.tokens(shared, state)),
            Self::StrictEqActionItem(b) => Some(b.tokens(shared, state)),
            Self::StrictEqAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::StrictModeActionItem(b) => Some(b.tokens(shared, state)),
            Self::StrictNeqActionItem(b) => Some(b.tokens(shared, state)),
            Self::StrictNeqAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::StringAddActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::StringEqActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringExtractActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringGeActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringGtActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringLeActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringLengthActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringLtActionItem(b) => Some(b.tokens(shared, state)),
            Self::StringNeActionItem(b) => Some(b.tokens(shared, state)),
            Self::SubtractActionItem(b) => Some(b.tokens(shared, state)),
            Self::SubtractAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::TargetPathActionItem(b) => Some(b.tokens(shared, state)),
            Self::TellTargetActionItem(b) => Some(b.tokens(shared, state)),
            Self::TemporaryItem(b) => Some(b.tokens(shared, state)),
            Self::TemporaryRegister(b) => Some(b.tokens(shared, state)),
            Self::TemporaryRegisterMark(_) => Some(<TemporaryRegisterMark>::tokens(shared, state)),
            Self::ThisAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ThrowActionItem(b) => Some(b.tokens(shared, state)),
            Self::ThrowAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::ToBooleanActionItem(b) => Some(b.tokens(shared, state)),
            Self::ToIntegerActionItem(b) => Some(b.tokens(shared, state)),
            Self::ToNumberActionItem(b) => Some(b.tokens(shared, state)),
            Self::ToStringActionItem(b) => Some(b.tokens(shared, state)),
            Self::ToggleHighQualityActionItem(b) => Some(b.tokens(shared, state)),
            Self::TraceActionItem(b) => Some(b.tokens(shared, state)),
            Self::TrueItem(b) => Some(b.tokens(shared, state)),
            Self::TryActionItem(b) => Some(b.tokens(shared, state)),
            _ => None,
        }
    }
    fn tokens_chunk_5(&self, shared: &SharedContext, state: &RenderState) -> Option<ItemTokens> {
        match self {
            Self::TryAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::TypeItem(b) => Some(b.tokens(shared, state)),
            Self::TypeOfActionItem(b) => Some(b.tokens(shared, state)),
            Self::TypeOfAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::URShiftActionItem(b) => Some(b.tokens(shared, state)),
            Self::URShiftAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::UnLoadMovieActionItem(b) => Some(b.tokens(shared, state)),
            Self::UnLoadMovieNumActionItem(b) => Some(b.tokens(shared, state)),
            Self::UnPlusAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::UnaryOpItemBase(b) => Some(b.tokens(shared, state)),
            Self::UnboundedTypeItem(b) => Some(b.tokens(shared, state)),
            Self::UndefinedAvm2Item(_) => Some(<UndefinedAvm2Item>::tokens(shared, state)),
            Self::UnparsedAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::UnresolvedConstantActionItem(b) => Some(b.tokens(shared, state)),
            Self::UnsupportedActionItem(b) => Some(b.tokens(shared, state)),
            Self::VariableActionItem(b) => Some(b.tokens(shared, state)),
            Self::WithActionItem(b) => Some(b.tokens(shared, state)),
            Self::WithAvm2Item(b) => Some(b.tokens(shared, state)),
            Self::WithEndAvm2Item(_) => Some(<WithEndAvm2Item>::tokens(shared, state)),
            Self::WithObjectAvm2Item(_) => Some(<WithObjectAvm2Item>::tokens(shared, state)),
            Self::XmlAvm2Item(b) => Some(b.tokens(shared, state)),
            _ => None,
        }
    }
}
