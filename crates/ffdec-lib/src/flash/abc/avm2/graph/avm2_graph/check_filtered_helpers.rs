// SPDX-License-Identifier: LGPL-3.0-or-later
//! Backward output searches for the filtered-check
//! path of `AVM2Graph.checkLoop` (layout split):
//! the XMLList-construction register search and the
//! defining `SetLocal` position search.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::push_item::PushItem;

/// Searches backwards for a `SetLocal` constructing an
/// `XMLList` (Java `checkLoop` filtered-branch scan
/// when the register was not found in the loop body).
/// Returns the register index or -1.
pub(super) fn search_xml_list_reg(
    output: &CmdList,
    abc: &Rc<Abc>,
    local_data: &Avm2LocalData,
) -> i32 {
    let mut reg_index = -1;
    let len = output.borrow().len();
    let mut i = len.saturating_sub(2);
    loop {
        let item = output.borrow().items().get(i).map(|item| item.clone_box());
        let Some(item) = item else {
            break;
        };
        if let Some(set_local) = item.as_any().downcast_ref::<SetLocalAvm2Item>() {
            if let Some(value) = set_local.get_value()
                && let Some(construct) = value.as_any().downcast_ref::<ConstructAvm2Item>()
            {
                let mut is_xml_list = false;
                if let Some(get_prop) = construct
                    .object
                    .as_any()
                    .downcast_ref::<GetPropertyAvm2Item>()
                    && let Some(find_prop) = get_prop
                        .object
                        .as_any()
                        .downcast_ref::<FindPropertyAvm2Item>()
                    && let (Some(fpt_mult), Some(gpt_mult)) = (
                        find_prop
                            .property_name
                            .as_any()
                            .downcast_ref::<FullMultinameAvm2Item>(),
                        get_prop
                            .property_name
                            .as_any()
                            .downcast_ref::<FullMultinameAvm2Item>(),
                    )
                {
                    is_xml_list = fpt_mult.is_top_level(
                        "XMLList",
                        abc,
                        &local_data.local_reg_names,
                        &local_data.fully_qualified_names,
                        &local_data.seen_methods,
                    ) && gpt_mult.is_top_level(
                        "XMLList",
                        abc,
                        &local_data.local_reg_names,
                        &local_data.fully_qualified_names,
                        &local_data.seen_methods,
                    );
                }
                if let Some(get_lex) = construct.object.as_any().downcast_ref::<GetLexAvm2Item>() {
                    let constants = local_data.get_constants();
                    if let Some(constants) = &constants {
                        is_xml_list = constants.multiname_get_name(
                            get_lex.multiname_index,
                            &HashSet::new(),
                            &local_data.fully_qualified_names,
                            true,
                            true,
                        ) == "XMLList";
                    }
                }
                if is_xml_list {
                    reg_index = set_local.reg_index;
                }
            }
        } else if item.as_any().downcast_ref::<PushItem>().is_some() {
            // ignored
        } else {
            break;
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    reg_index
}

/// Searches backwards for the defining `SetLocal` of
/// `reg_index` (Java `checkLoop` filtered-branch
/// `setLocalIp` scan). Returns its instruction
/// position or -1.
pub(super) fn search_set_local_ip(
    output: &CmdList,
    reg_index: i32,
    code: &Rc<RefCell<Avm2Code>>,
) -> i32 {
    let mut set_local_ip = -1;
    let len = output.borrow().len();
    let mut i = len.saturating_sub(2);
    loop {
        let item = output.borrow().items().get(i).map(|item| item.clone_box());
        let Some(item) = item else {
            break;
        };
        if let Some(set_local) = item.as_any().downcast_ref::<SetLocalAvm2Item>() {
            if set_local.reg_index == reg_index {
                let address = match set_local.base().src.as_ref() {
                    Some(src) => src.get_address(),
                    None => 0,
                };
                set_local_ip = code.borrow().adr2pos(address).unwrap_or(-1);
                break;
            }
        } else if item.as_any().downcast_ref::<PushItem>().is_some() {
            // allowed
        } else {
            break;
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    set_local_ip
}
