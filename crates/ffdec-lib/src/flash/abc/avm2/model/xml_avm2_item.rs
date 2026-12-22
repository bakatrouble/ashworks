// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.XMLAVM2Item`
//! (`toSource` has no Java counterpart here; the
//! single-string validity check
//! `ActionScript3Parser.checkBasicXmlOnly` is not
//! ported yet, so single-string parts take the valid
//! path unconditionally.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use super::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;
use super::escape_x_elem_avm2_item::EscapeXElemAvm2Item;
use super::string_avm2_item::StringAvm2Item;

/// XML item (Java `XMLAVM2Item`).
#[derive(Debug)]
pub struct XmlAvm2Item {
    avm2: Avm2ItemBase,
    /// Parts (Java `parts`).
    pub parts: Vec<crate::graph::item_arena::ItemId>,
}

impl XmlAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            parts: self
                .parts
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl XmlAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            parts: self.parts.clone(),
        }
    }
}

impl XmlAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        parts: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            parts,
        }
    }

    /// Java `hashCode()` (`59`-based over parts; the
    /// list hash is Java's 31-fold).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let list_hash = self.parts.iter().fold(1i32, |acc, part| {
            acc.wrapping_mul(31)
                .wrapping_add(super::avm2_item::objects_hash_code(Some(
                    &**crate::graph::unit_arena::must_rc(*part),
                )))
        });
        59 * 3 + list_hash
    }
}

/// Whether `c` can start an opening-tag name (Java
/// `OPENING_TAG_NAME` first character class).
fn is_tag_name_start(c: char) -> bool {
    let cp = c as u32;
    matches!(c, ':' | 'A'..='Z' | '_' | 'a'..='z')
        || (0x00C0..=0x00D6).contains(&cp)
        || (0x00D8..=0x00F6).contains(&cp)
        || (0x00F8..=0x02FF).contains(&cp)
        || (0x0370..=0x037D).contains(&cp)
        || cp == 0x037F
        || (0x1FFF..=0x1FFF).contains(&cp)
        || (0x200C..=0x200D).contains(&cp)
        || (0x2070..=0x218F).contains(&cp)
        || (0x2C00..=0x2FEF).contains(&cp)
        || (0x3001..=0xD7FF).contains(&cp)
        || (0xF900..=0xFDCF).contains(&cp)
        || (0xFDF0..=0xFFFD).contains(&cp)
}

/// Whether `c` can continue a tag name (Java
/// `OPENING_TAG_NAME` subsequent character class).
fn is_tag_name_part(c: char) -> bool {
    let cp = c as u32;
    matches!(c, '-' | '.' | '0'..='9' | ':' | 'A'..='Z' | '_' | 'a'..='z')
        || cp == 0x00B7
        || (0x00C0..=0x00D6).contains(&cp)
        || (0x00D8..=0x00F6).contains(&cp)
        || (0x00F8..=0x02FF).contains(&cp)
        || (0x0300..=0x036F).contains(&cp)
        || (0x0370..=0x037D).contains(&cp)
        || (0x037F..=0x1FFF).contains(&cp)
        || (0x200C..=0x200D).contains(&cp)
        || (0x203F..=0x2040).contains(&cp)
        || (0x2070..=0x218F).contains(&cp)
        || (0x2C00..=0x2FEF).contains(&cp)
        || (0x3001..=0xD7FF).contains(&cp)
        || (0xF900..=0xFDCF).contains(&cp)
        || (0xFDF0..=0xFFFD).contains(&cp)
}

impl GraphTargetItem for XmlAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        for part in &self.parts {
            visitor.visit(*part);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut in_attribute = false;
        let mut in_opening_tag = false;
        if self.parts.len() == 1
            && let Some(string_item) = crate::graph::unit_arena::must_rc(self.parts[0])
                .as_any()
                .downcast_ref::<StringAvm2Item>()
        {
            let handled =
                handle_single_xml(&string_item.value, &mut in_attribute, &mut in_opening_tag);
            // Java validates via checkBasicXmlOnly here
            // (parser slice pending) and falls back to
            // `new XML("...")` when invalid; the port
            // takes the valid path.
            return ItemTokens::literal_as3(&handled);
        }
        let mut parts_toks: Vec<String> = Vec::new();
        for index in 0..self.parts.len() {
            let part = &self.parts[index];
            let part_before = index
                .checked_sub(1)
                .map(|i| crate::graph::unit_arena::must_rc(self.parts[i]));
            let part_after = self
                .parts
                .get(index + 1)
                .map(|id| crate::graph::unit_arena::must_rc(*id));
            if let Some(string_item) = crate::graph::unit_arena::must_rc(*part)
                .as_any()
                .downcast_ref::<StringAvm2Item>()
            {
                let mut text = string_item.value.clone();
                if part_after.is_some_and(|item| {
                    item.as_any()
                        .downcast_ref::<EscapeXAttrAvm2Item>()
                        .is_some()
                }) && text.ends_with('"')
                {
                    text.pop();
                }
                if part_before.is_some_and(|item| {
                    item.as_any()
                        .downcast_ref::<EscapeXAttrAvm2Item>()
                        .is_some()
                }) && text.starts_with('"')
                {
                    text.remove(0);
                }
                let handled = handle_single_xml(&text, &mut in_attribute, &mut in_opening_tag);
                parts_toks.push(handled);
            } else if crate::graph::unit_arena::must_rc(*part)
                .as_any()
                .downcast_ref::<EscapeXElemAvm2Item>()
                .is_some()
                || crate::graph::unit_arena::must_rc(*part)
                    .as_any()
                    .downcast_ref::<EscapeXAttrAvm2Item>()
                    .is_some()
            {
                parts_toks.push(
                    crate::graph::item_arena::with_item(*part, |item| item.tokens(local_data))
                        .unwrap_or_default()
                        .render_as3(),
                );
            } else {
                parts_toks.push(format!(
                    "{{{}}}",
                    crate::graph::item_arena::with_item(*part, |item| item.tokens(local_data))
                        .unwrap_or_default()
                        .render_as3()
                ));
            }
        }
        ItemTokens::literal_as3(&parts_toks.join(""))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_chain(
            crate::graph::dotted_chain::DottedChain::xml(),
        )))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<XmlAvm2Item>()
            .is_some_and(|other_item| {
                self.parts.len() == other_item.parts.len()
                    && self
                        .parts
                        .iter()
                        .zip(other_item.parts.iter())
                        .all(|(a, b)| crate::graph::graph_target_item::objects_value_equals(*a, *b))
            })
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for XmlAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for XmlAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Java `handleSingleXml`: attribute-newline entity
/// escaping plus opening-tag tracking (the tag-name
/// regex is ported by direct character classes).
fn handle_single_xml(text: &str, in_attribute: &mut bool, in_opening_tag: &mut bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut ret = String::new();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        match c {
            '"' => {
                if *in_opening_tag {
                    *in_attribute = !*in_attribute;
                }
                ret.push(c);
            }
            '<' => {
                ret.push(c);
                if chars
                    .get(index + 1)
                    .is_some_and(|next| is_tag_name_start(*next))
                {
                    *in_opening_tag = true;
                    let mut end = index + 1;
                    while end < chars.len() && is_tag_name_part(chars[end]) {
                        end += 1;
                    }
                    // First char must satisfy the start
                    // class (checked above); the Java
                    // pattern then consumes part chars.
                    let tag: String = chars[index + 1..end].iter().collect();
                    ret.push_str(&tag);
                    index = end - 1;
                }
            }
            '>' => {
                if *in_opening_tag {
                    *in_opening_tag = false;
                }
                ret.push(c);
            }
            '\r' | '\n' | '\t' if *in_attribute => {
                ret.push_str(match c {
                    '\r' => "&#13;",
                    '\n' => "&#10;",
                    _ => "&#9;",
                });
            }
            _ => ret.push(c),
        }
        index += 1;
    }
    ret
}
