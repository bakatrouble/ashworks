// SPDX-License-Identifier: LGPL-3.0-or-later
//! `From` conversions into `GraphItem` (one per item type).

use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item;
use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;
use crate::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;
use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use crate::flash::abc::avm2::model::find_def_avm2_item::FindDefAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::operations::delete_property_avm2_item::DeletePropertyAvm2Item;
use crate::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;
use crate::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
use crate::flash::action::model::define_local_action_item::DefineLocalActionItem;
use crate::flash::action::model::delete_action_item::DeleteActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::enumerate_action_item::EnumerateActionItem;
use crate::flash::action::model::enumerated_value_action_item::EnumeratedValueActionItem;
use crate::flash::action::model::extends_implements_items::ExtendsActionItem;
use crate::flash::action::model::fscommand_items::FSCommand2ActionItem;
use crate::flash::action::model::fscommand_items::FSCommandActionItem;
use crate::flash::action::model::increment_action_item::DecrementActionItem;
use crate::flash::action::model::literal_commands::EnumerationAssignmentValueActionItem;
use crate::flash::action::model::operand_items::EvalActionItem;
use crate::flash::action::model::operations::arithmetic::DivideActionItem;
use crate::flash::action::model::operations::comparisons::EqActionItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::empty_command::EmptyCommand;
use crate::graph::model::false_item::FalseItem;

use super::GraphItem;

impl From<ConstructSuperAvm2Item> for GraphItem {
    fn from(item: ConstructSuperAvm2Item) -> Self {
        Self::ConstructSuperAvm2Item(Box::new(item))
    }
}
impl From<Box<ConstructSuperAvm2Item>> for GraphItem {
    fn from(item: Box<ConstructSuperAvm2Item>) -> Self {
        Self::ConstructSuperAvm2Item(item)
    }
}
impl From<ContinueItem> for GraphItem {
    fn from(item: ContinueItem) -> Self {
        Self::ContinueItem(Box::new(item))
    }
}
impl From<Box<ContinueItem>> for GraphItem {
    fn from(item: Box<ContinueItem>) -> Self {
        Self::ContinueItem(item)
    }
}
impl From<ConvertAvm2Item> for GraphItem {
    fn from(item: ConvertAvm2Item) -> Self {
        Self::ConvertAvm2Item(Box::new(item))
    }
}
impl From<Box<ConvertAvm2Item>> for GraphItem {
    fn from(item: Box<ConvertAvm2Item>) -> Self {
        Self::ConvertAvm2Item(item)
    }
}
impl From<DNanAvm2Item> for GraphItem {
    fn from(item: DNanAvm2Item) -> Self {
        Self::DNanAvm2Item(Box::new(item))
    }
}
impl From<Box<DNanAvm2Item>> for GraphItem {
    fn from(item: Box<DNanAvm2Item>) -> Self {
        Self::DNanAvm2Item(item)
    }
}
impl From<DecLocalAvm2Item> for GraphItem {
    fn from(item: DecLocalAvm2Item) -> Self {
        Self::DecLocalAvm2Item(Box::new(item))
    }
}
impl From<Box<DecLocalAvm2Item>> for GraphItem {
    fn from(item: Box<DecLocalAvm2Item>) -> Self {
        Self::DecLocalAvm2Item(item)
    }
}
impl From<DecimalValueAvm2Item> for GraphItem {
    fn from(item: DecimalValueAvm2Item) -> Self {
        Self::DecimalValueAvm2Item(Box::new(item))
    }
}
impl From<Box<DecimalValueAvm2Item>> for GraphItem {
    fn from(item: Box<DecimalValueAvm2Item>) -> Self {
        Self::DecimalValueAvm2Item(item)
    }
}
impl From<DeclarationAvm2Item> for GraphItem {
    fn from(item: DeclarationAvm2Item) -> Self {
        Self::DeclarationAvm2Item(Box::new(item))
    }
}
impl From<Box<DeclarationAvm2Item>> for GraphItem {
    fn from(item: Box<DeclarationAvm2Item>) -> Self {
        Self::DeclarationAvm2Item(item)
    }
}
impl From<DecrementActionItem> for GraphItem {
    fn from(item: DecrementActionItem) -> Self {
        Self::DecrementActionItem(Box::new(item))
    }
}
impl From<Box<DecrementActionItem>> for GraphItem {
    fn from(item: Box<DecrementActionItem>) -> Self {
        Self::DecrementActionItem(item)
    }
}
impl From<DecrementAvm2Item> for GraphItem {
    fn from(item: DecrementAvm2Item) -> Self {
        Self::DecrementAvm2Item(Box::new(item))
    }
}
impl From<Box<DecrementAvm2Item>> for GraphItem {
    fn from(item: Box<DecrementAvm2Item>) -> Self {
        Self::DecrementAvm2Item(item)
    }
}
impl From<DefaultItem> for GraphItem {
    fn from(item: DefaultItem) -> Self {
        Self::DefaultItem(Box::new(item))
    }
}
impl From<Box<DefaultItem>> for GraphItem {
    fn from(item: Box<DefaultItem>) -> Self {
        Self::DefaultItem(item)
    }
}
impl From<DefaultXmlNamespace> for GraphItem {
    fn from(item: DefaultXmlNamespace) -> Self {
        Self::DefaultXmlNamespace(Box::new(item))
    }
}
impl From<Box<DefaultXmlNamespace>> for GraphItem {
    fn from(item: Box<DefaultXmlNamespace>) -> Self {
        Self::DefaultXmlNamespace(item)
    }
}
impl From<DefineLocalActionItem> for GraphItem {
    fn from(item: DefineLocalActionItem) -> Self {
        Self::DefineLocalActionItem(Box::new(item))
    }
}
impl From<Box<DefineLocalActionItem>> for GraphItem {
    fn from(item: Box<DefineLocalActionItem>) -> Self {
        Self::DefineLocalActionItem(item)
    }
}
impl From<DeleteActionItem> for GraphItem {
    fn from(item: DeleteActionItem) -> Self {
        Self::DeleteActionItem(Box::new(item))
    }
}
impl From<Box<DeleteActionItem>> for GraphItem {
    fn from(item: Box<DeleteActionItem>) -> Self {
        Self::DeleteActionItem(item)
    }
}
impl From<DeletePropertyAvm2Item> for GraphItem {
    fn from(item: DeletePropertyAvm2Item) -> Self {
        Self::DeletePropertyAvm2Item(Box::new(item))
    }
}
impl From<Box<DeletePropertyAvm2Item>> for GraphItem {
    fn from(item: Box<DeletePropertyAvm2Item>) -> Self {
        Self::DeletePropertyAvm2Item(item)
    }
}
impl From<DirectValueActionItem> for GraphItem {
    fn from(item: DirectValueActionItem) -> Self {
        Self::DirectValueActionItem(Box::new(item))
    }
}
impl From<Box<DirectValueActionItem>> for GraphItem {
    fn from(item: Box<DirectValueActionItem>) -> Self {
        Self::DirectValueActionItem(item)
    }
}
impl From<DivideActionItem> for GraphItem {
    fn from(item: DivideActionItem) -> Self {
        Self::DivideActionItem(Box::new(item))
    }
}
impl From<Box<DivideActionItem>> for GraphItem {
    fn from(item: Box<DivideActionItem>) -> Self {
        Self::DivideActionItem(item)
    }
}
impl From<DivideAvm2Item> for GraphItem {
    fn from(item: DivideAvm2Item) -> Self {
        Self::DivideAvm2Item(Box::new(item))
    }
}
impl From<Box<DivideAvm2Item>> for GraphItem {
    fn from(item: Box<DivideAvm2Item>) -> Self {
        Self::DivideAvm2Item(item)
    }
}
impl From<DoWhileItem> for GraphItem {
    fn from(item: DoWhileItem) -> Self {
        Self::DoWhileItem(Box::new(item))
    }
}
impl From<Box<DoWhileItem>> for GraphItem {
    fn from(item: Box<DoWhileItem>) -> Self {
        Self::DoWhileItem(item)
    }
}
impl From<DocCommentItem> for GraphItem {
    fn from(item: DocCommentItem) -> Self {
        Self::DocCommentItem(Box::new(item))
    }
}
impl From<Box<DocCommentItem>> for GraphItem {
    fn from(item: Box<DocCommentItem>) -> Self {
        Self::DocCommentItem(item)
    }
}
impl From<DoubleValueAvm2Item> for GraphItem {
    fn from(item: DoubleValueAvm2Item) -> Self {
        Self::DoubleValueAvm2Item(Box::new(item))
    }
}
impl From<Box<DoubleValueAvm2Item>> for GraphItem {
    fn from(item: Box<DoubleValueAvm2Item>) -> Self {
        Self::DoubleValueAvm2Item(item)
    }
}
impl From<DuplicateItem> for GraphItem {
    fn from(item: DuplicateItem) -> Self {
        Self::DuplicateItem(Box::new(item))
    }
}
impl From<Box<DuplicateItem>> for GraphItem {
    fn from(item: Box<DuplicateItem>) -> Self {
        Self::DuplicateItem(item)
    }
}
impl From<DuplicateSourceItem> for GraphItem {
    fn from(item: DuplicateSourceItem) -> Self {
        Self::DuplicateSourceItem(Box::new(item))
    }
}
impl From<Box<DuplicateSourceItem>> for GraphItem {
    fn from(item: Box<DuplicateSourceItem>) -> Self {
        Self::DuplicateSourceItem(item)
    }
}
impl From<EmptyCommand> for GraphItem {
    fn from(item: EmptyCommand) -> Self {
        Self::EmptyCommand(Box::new(item))
    }
}
impl From<Box<EmptyCommand>> for GraphItem {
    fn from(item: Box<EmptyCommand>) -> Self {
        Self::EmptyCommand(item)
    }
}
impl From<EnumerateActionItem> for GraphItem {
    fn from(item: EnumerateActionItem) -> Self {
        Self::EnumerateActionItem(Box::new(item))
    }
}
impl From<Box<EnumerateActionItem>> for GraphItem {
    fn from(item: Box<EnumerateActionItem>) -> Self {
        Self::EnumerateActionItem(item)
    }
}
impl From<EnumeratedValueActionItem> for GraphItem {
    fn from(item: EnumeratedValueActionItem) -> Self {
        Self::EnumeratedValueActionItem(Box::new(item))
    }
}
impl From<Box<EnumeratedValueActionItem>> for GraphItem {
    fn from(item: Box<EnumeratedValueActionItem>) -> Self {
        Self::EnumeratedValueActionItem(item)
    }
}
impl From<EnumerationAssignmentValueActionItem> for GraphItem {
    fn from(item: EnumerationAssignmentValueActionItem) -> Self {
        Self::EnumerationAssignmentValueActionItem(Box::new(item))
    }
}
impl From<Box<EnumerationAssignmentValueActionItem>> for GraphItem {
    fn from(item: Box<EnumerationAssignmentValueActionItem>) -> Self {
        Self::EnumerationAssignmentValueActionItem(item)
    }
}
impl From<EqActionItem> for GraphItem {
    fn from(item: EqActionItem) -> Self {
        Self::EqActionItem(Box::new(item))
    }
}
impl From<Box<EqActionItem>> for GraphItem {
    fn from(item: Box<EqActionItem>) -> Self {
        Self::EqActionItem(item)
    }
}
impl From<EqAvm2Item> for GraphItem {
    fn from(item: EqAvm2Item) -> Self {
        Self::EqAvm2Item(Box::new(item))
    }
}
impl From<Box<EqAvm2Item>> for GraphItem {
    fn from(item: Box<EqAvm2Item>) -> Self {
        Self::EqAvm2Item(item)
    }
}
impl From<EscapeXAttrAvm2Item> for GraphItem {
    fn from(item: EscapeXAttrAvm2Item) -> Self {
        Self::EscapeXAttrAvm2Item(Box::new(item))
    }
}
impl From<Box<EscapeXAttrAvm2Item>> for GraphItem {
    fn from(item: Box<EscapeXAttrAvm2Item>) -> Self {
        Self::EscapeXAttrAvm2Item(item)
    }
}
impl From<EscapeXElemAvm2Item> for GraphItem {
    fn from(item: EscapeXElemAvm2Item) -> Self {
        Self::EscapeXElemAvm2Item(Box::new(item))
    }
}
impl From<Box<EscapeXElemAvm2Item>> for GraphItem {
    fn from(item: Box<EscapeXElemAvm2Item>) -> Self {
        Self::EscapeXElemAvm2Item(item)
    }
}
impl From<EvalActionItem> for GraphItem {
    fn from(item: EvalActionItem) -> Self {
        Self::EvalActionItem(Box::new(item))
    }
}
impl From<Box<EvalActionItem>> for GraphItem {
    fn from(item: Box<EvalActionItem>) -> Self {
        Self::EvalActionItem(item)
    }
}
impl From<ExceptionAvm2Item> for GraphItem {
    fn from(item: ExceptionAvm2Item) -> Self {
        Self::ExceptionAvm2Item(Box::new(item))
    }
}
impl From<Box<ExceptionAvm2Item>> for GraphItem {
    fn from(item: Box<ExceptionAvm2Item>) -> Self {
        Self::ExceptionAvm2Item(item)
    }
}
impl From<ExtendsActionItem> for GraphItem {
    fn from(item: ExtendsActionItem) -> Self {
        Self::ExtendsActionItem(Box::new(item))
    }
}
impl From<Box<ExtendsActionItem>> for GraphItem {
    fn from(item: Box<ExtendsActionItem>) -> Self {
        Self::ExtendsActionItem(item)
    }
}
impl From<FSCommand2ActionItem> for GraphItem {
    fn from(item: FSCommand2ActionItem) -> Self {
        Self::FSCommand2ActionItem(Box::new(item))
    }
}
impl From<Box<FSCommand2ActionItem>> for GraphItem {
    fn from(item: Box<FSCommand2ActionItem>) -> Self {
        Self::FSCommand2ActionItem(item)
    }
}
impl From<FSCommandActionItem> for GraphItem {
    fn from(item: FSCommandActionItem) -> Self {
        Self::FSCommandActionItem(Box::new(item))
    }
}
impl From<Box<FSCommandActionItem>> for GraphItem {
    fn from(item: Box<FSCommandActionItem>) -> Self {
        Self::FSCommandActionItem(item)
    }
}
impl From<FalseItem> for GraphItem {
    fn from(item: FalseItem) -> Self {
        Self::FalseItem(Box::new(item))
    }
}
impl From<Box<FalseItem>> for GraphItem {
    fn from(item: Box<FalseItem>) -> Self {
        Self::FalseItem(item)
    }
}
impl From<FilterAvm2Item> for GraphItem {
    fn from(item: FilterAvm2Item) -> Self {
        Self::FilterAvm2Item(Box::new(item))
    }
}
impl From<Box<FilterAvm2Item>> for GraphItem {
    fn from(item: Box<FilterAvm2Item>) -> Self {
        Self::FilterAvm2Item(item)
    }
}
impl From<FilteredCheckAvm2Item> for GraphItem {
    fn from(item: FilteredCheckAvm2Item) -> Self {
        Self::FilteredCheckAvm2Item(Box::new(item))
    }
}
impl From<Box<FilteredCheckAvm2Item>> for GraphItem {
    fn from(item: Box<FilteredCheckAvm2Item>) -> Self {
        Self::FilteredCheckAvm2Item(item)
    }
}
impl From<FindDefAvm2Item> for GraphItem {
    fn from(item: FindDefAvm2Item) -> Self {
        Self::FindDefAvm2Item(Box::new(item))
    }
}
impl From<Box<FindDefAvm2Item>> for GraphItem {
    fn from(item: Box<FindDefAvm2Item>) -> Self {
        Self::FindDefAvm2Item(item)
    }
}
impl From<FindPropertyAvm2Item> for GraphItem {
    fn from(item: FindPropertyAvm2Item) -> Self {
        Self::FindPropertyAvm2Item(Box::new(item))
    }
}
impl From<Box<FindPropertyAvm2Item>> for GraphItem {
    fn from(item: Box<FindPropertyAvm2Item>) -> Self {
        Self::FindPropertyAvm2Item(item)
    }
}
