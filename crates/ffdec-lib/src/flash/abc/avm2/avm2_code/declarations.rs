// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `handleDeclareReg` / `slotListIndexOf`
//! / `Slot` split of `AVM2Code.java` (Java lines
//! 2209-2391). Java `declaredSlots` is passed to
//! `handleDeclareReg` but never read upstream; the
//! parameter is dropped (documented). Java object
//! identity of the declared type vs `TypeItem.UNBOUNDED`
//! ports as an `UnboundedTypeItem` downcast; the
//! `SetTypeAVM2Item.setDeclaration` back-link stores a
//! clone of the master declaration (port-wide clone
//! limitation, as elsewhere).

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::type_item::TypeItem;

/// Declaration registry list (Java
/// `List<DeclarationAVM2Item>`).
pub type DeclarationList = Vec<Box<DeclarationAvm2Item>>;

/// Declared slot (Java inner class `Slot`): scope item
/// plus the slot multiname. Java equality is through-
/// register scope equality plus multiname identity;
/// the port keys the multiname by pool index
/// (documented proxy, as with other identity keys).
pub struct Slot {
    /// Scope (Java `scope`).
    pub scope: Box<dyn GraphTargetItem>,
    /// Multiname pool index (Java `multiname`).
    pub multiname_index: i32,
}

impl Slot {
    /// Constructs a slot (Java constructor).
    #[must_use]
    pub fn new(scope: Box<dyn GraphTargetItem>, multiname_index: i32) -> Self {
        Self {
            scope,
            multiname_index,
        }
    }

    /// Java `equals`: through-register scopes equal and
    /// same multiname.
    #[must_use]
    pub fn slot_equals(&self, other: &Slot) -> bool {
        self.multiname_index == other.multiname_index
            && objects_value_equals(
                self.scope.get_through_register().as_ref(),
                other.scope.get_through_register().as_ref(),
            )
    }
}

/// Boxed type item (Java `TypeItem` statics).
fn type_boxed(type_item: TypeItem) -> Box<dyn GraphTargetItem> {
    Box::new(type_item)
}

/// Whether the item is the unbounded type (Java
/// `type == TypeItem.UNBOUNDED` identity check).
#[must_use]
pub fn is_unbounded_type(item: &dyn GraphTargetItem) -> bool {
    item.as_any().downcast_ref::<UnboundedTypeItem>().is_some()
}

/// Whether the item is the unknown type (Java
/// `vtype == TypeItem.UNKNOWN` identity check).
fn is_unknown_type(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<TypeItem>()
        .is_some_and(|type_item| type_item.type_eq(&TypeItem::unknown()))
}

/// Java `equals` over type items.
fn types_equal(left: &dyn GraphTargetItem, right: &dyn GraphTargetItem) -> bool {
    match (
        left.as_any().downcast_ref::<TypeItem>(),
        right.as_any().downcast_ref::<TypeItem>(),
    ) {
        (Some(a), Some(b)) => a.type_eq(b),
        _ => objects_value_equals(left, right),
    }
}

/// Value of a set-type assignment, cloned (Java
/// `assignment.value` on `SetTypeAVM2Item`).
fn set_value_clone(item: &dyn GraphTargetItem) -> Option<Box<dyn GraphTargetItem>> {
    use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
    use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
    use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;

    let any = item.as_any();
    if let Some(set_local) = any.downcast_ref::<SetLocalAvm2Item>() {
        return set_local
            .get_value()
            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
    }
    if let Some(set_property) = any.downcast_ref::<SetPropertyAvm2Item>() {
        return set_property
            .get_value()
            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
    }
    if let Some(set_slot) = any.downcast_ref::<SetSlotAvm2Item>() {
        return set_slot
            .get_value()
            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
    }
    if let Some(set_super) = any.downcast_ref::<SetSuperAvm2Item>() {
        return set_super
            .get_value()
            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
    }
    if let Some(init_property) = any.downcast_ref::<InitPropertyAvm2Item>() {
        return init_property
            .get_value()
            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
    }
    None
}

/// Sets the declaration back-link on a set-type item
/// (Java `((SetTypeAVM2Item) assignment).setDeclaration`).
pub fn set_declaration_on(item: &mut dyn GraphTargetItem, declaration: &DeclarationAvm2Item) {
    use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
    use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
    use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;

    let any = item.as_any_mut();
    let declaration = || Some(Box::new(declaration.clone()));
    if let Some(set_local) = any.downcast_mut::<SetLocalAvm2Item>() {
        set_local.set_declaration(declaration());
    } else if let Some(set_property) = any.downcast_mut::<SetPropertyAvm2Item>() {
        set_property.set_declaration(declaration());
    } else if let Some(set_slot) = any.downcast_mut::<SetSlotAvm2Item>() {
        set_slot.set_declaration(declaration());
    } else if let Some(set_super) = any.downcast_mut::<SetSuperAvm2Item>() {
        set_super.set_declaration(declaration());
    } else if let Some(init_property) = any.downcast_mut::<InitPropertyAvm2Item>() {
        init_property.set_declaration(declaration());
    }
}

/// `handleDeclareReg` returning also whether the
/// register was declared by this call (Java callers
/// test `dec != subItem` identity).
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::expect_used,
    reason = "faithful port of the Java handleDeclareReg type-inference branches; the dereferenced slot was just null-checked in the same branch"
)]
pub(crate) fn handle_declare_reg_inner(
    minreg: i32,
    assignment: Box<dyn GraphTargetItem>,
    declared_registers: &mut Vec<Option<Box<DeclarationAvm2Item>>>,
    reg: i32,
) -> (Box<dyn GraphTargetItem>, bool) {
    // do not add declarations for reserved local
    // registers like function arguments
    if reg < minreg {
        return (assignment, false);
    }
    let reg_index = usize::try_from(reg).unwrap_or(0);
    if declared_registers.len() <= reg_index {
        declared_registers.resize_with(reg_index + 1, || None);
    }

    let any = assignment.as_any();
    let is_local_reg = any.downcast_ref::<LocalRegAvm2Item>().is_some();
    let is_get_slot = any.downcast_ref::<GetSlotAvm2Item>().is_some();
    let value = set_value_clone(assignment.as_ref());

    #[allow(
        clippy::if_same_then_else,
        reason = "Java checks PreIncrementAVM2Item twice (upstream duplicate, subsumed here)"
    )]
    let mut vtype: Box<dyn GraphTargetItem> =
        if any.downcast_ref::<PostIncrementAvm2Item>().is_some()
            || any.downcast_ref::<PostDecrementAvm2Item>().is_some()
            || any.downcast_ref::<PreIncrementAvm2Item>().is_some()
        {
            assignment.return_type()
        } else if let Some(convert) = value
            .as_ref()
            .and_then(|item| item.as_any().downcast_ref::<ConvertAvm2Item>())
        {
            convert.type_item.clone_box()
        } else if let Some(coerce) = value
            .as_ref()
            .and_then(|item| item.as_any().downcast_ref::<CoerceAvm2Item>())
        {
            coerce.type_obj.clone_box()
        } else if let Some(local_reg) = any.downcast_ref::<LocalRegAvm2Item>() {
            // for..in
            match &local_reg.type_item {
                Some(type_item) => type_item.clone_box(),
                None => TypeItem::unbounded_boxed(),
            }
        } else if let Some(get_slot) = any.downcast_ref::<GetSlotAvm2Item>() {
            // for..in
            match &get_slot.slot_type {
                Some(slot_type) => slot_type.clone_box(),
                None => TypeItem::unbounded_boxed(),
            }
        } else if let Some(value_item) = &value {
            if value_item.is_simple_value() {
                value_item.return_type()
            } else if value_item
                .as_any()
                .downcast_ref::<crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item>()
                .is_some()
                || is_local_reg_value(value_item.as_ref())
            {
                value_item.return_type()
            } else {
                let returned = value_item.return_type();
                if is_unknown_type(returned.as_ref()) {
                    TypeItem::unbounded_boxed()
                } else {
                    returned
                }
            }
        } else {
            // Java would dereference a null value here;
            // the port falls back to unbounded (documented).
            TypeItem::unbounded_boxed()
        };

    let mut is_null = false;
    if types_equal(
        vtype.as_ref(),
        type_boxed(TypeItem::from_chain(DottedChain::null())).as_ref(),
    ) {
        vtype = TypeItem::unbounded_boxed();
        is_null = true;
    }

    // ASC2 declares a typed local without initializer
    // as pushundefined; setlocal (var chain:Vector.<T>;),
    // and so is an untyped var x;. Only a coerce in the
    // next assignment tells the type.
    let is_undefined = !is_local_reg
        && !is_get_slot
        && value
            .as_ref()
            .is_some_and(|item| item.as_any().downcast_ref::<UndefinedAvm2Item>().is_some());
    let is_coerced = is_local_reg
        || value
            .as_ref()
            .is_some_and(|item| item.as_any().downcast_ref::<ConvertAvm2Item>().is_some())
        || value
            .as_ref()
            .is_some_and(|item| item.as_any().downcast_ref::<CoerceAvm2Item>().is_some());
    if is_undefined {
        vtype = TypeItem::unbounded_boxed();
    }
    // var cv:uint; is pushbyte 0; setlocal, typed int,
    // then each assignment converts to uint
    let is_numeric_default = !is_local_reg
        && !is_get_slot
        && value.as_ref().is_some_and(|item| {
            let any = item.as_any();
            any.downcast_ref::<IntegerValueAvm2Item>()
                .is_some_and(|int_item| int_item.value == 0)
                || any.downcast_ref::<NanAvm2Item>().is_some()
        });

    if declared_registers[reg_index].is_none() {
        // Java sets the declaration back-link on the
        // shared assignment object, then wraps it; the
        // port clones the assignment, back-links the
        // clone, and wraps that (documented).
        let mut inner_assignment = assignment.clone_box();
        let mut declaration =
            DeclarationAvm2Item::new(inner_assignment.clone_box(), Some(vtype.clone_box()));
        if is_set_type_item(assignment.as_ref()) {
            set_declaration_on(inner_assignment.as_mut(), &declaration.clone());
            declaration = DeclarationAvm2Item::new(inner_assignment, Some(vtype.clone_box()));
        }
        declaration.type_is_null = is_null;
        declaration.type_is_undefined = is_undefined;
        declaration.type_is_numeric_default = is_numeric_default;
        declared_registers[reg_index] = Some(Box::new(declaration.clone()));
        let boxed: Box<dyn GraphTargetItem> = Box::new(declaration);
        return (boxed, true);
    }

    // Existing declaration: refine its type/flags.
    let master = declared_registers[reg_index]
        .as_mut()
        .expect("declared register present");
    if master.type_is_numeric_default && !is_numeric_default {
        master.type_is_numeric_default = false;
        if is_coerced
            && (types_equal(vtype.as_ref(), type_boxed(TypeItem::int()).as_ref())
                || types_equal(vtype.as_ref(), type_boxed(TypeItem::uint()).as_ref())
                || types_equal(vtype.as_ref(), type_boxed(TypeItem::number()).as_ref()))
        {
            master.type_item = Some(vtype.clone_box());
        }
    }
    if master.type_is_undefined {
        if !is_undefined {
            master.type_is_undefined = false;
            master.type_item = Some(if is_coerced {
                vtype.clone_box()
            } else {
                TypeItem::unbounded_boxed()
            });
        }
    } else if master.type_is_null {
        master.type_item = Some(vtype.clone_box());
        master.type_is_null = is_null;
    } else if master
        .type_item
        .as_ref()
        .is_some_and(|type_item| is_unbounded_type(type_item.as_ref()))
    {
        // empty
    } else if !master
        .type_item
        .as_ref()
        .is_some_and(|type_item| types_equal(type_item.as_ref(), vtype.as_ref()))
    {
        // already declared with different type
        master.type_item = Some(TypeItem::unbounded_boxed());
    }

    if is_set_type_item(assignment.as_ref()) {
        let master_clone = declared_registers[reg_index]
            .as_ref()
            .expect("declared register present")
            .as_ref()
            .clone();
        let mut assignment = assignment;
        set_declaration_on(assignment.as_mut(), &master_clone);
        return (assignment, false);
    }
    (assignment, false)
}

fn is_local_reg_value(item: &dyn GraphTargetItem) -> bool {
    item.as_any().downcast_ref::<LocalRegAvm2Item>().is_some()
}

/// Handles declaration of a register (Java
/// `handleDeclareReg`; see module doc).
pub fn handle_declare_reg(
    minreg: i32,
    assignment: Box<dyn GraphTargetItem>,
    declared_registers: &mut Vec<Option<Box<DeclarationAvm2Item>>>,
    reg: i32,
) -> Box<dyn GraphTargetItem> {
    handle_declare_reg_inner(minreg, assignment, declared_registers, reg).0
}

/// Index of a property name in the slot list (Java
/// `slotListIndexOf`), comparing pool strings.
#[must_use]
pub fn slot_list_index_of(list: &[Slot], property_name: &str, constants: &Avm2ConstantPool) -> i32 {
    for (index, slot) in (0..i32::try_from(list.len()).unwrap_or(i32::MAX)).zip(list.iter()) {
        if constants.get_string(slot.multiname_index) == property_name {
            return index;
        }
    }
    -1
}
