// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/as2/UninitializedClassFieldsDetector.java`:
//! calculates traits that AS2 classes use but never
//! declare (`this.x = ...` in constructors and
//! `ClassName.x = ...` assignments elsewhere), seeded
//! from the built-in class index.
//!
//! Split: `scan` (package registration + assignment
//! scans), `entry` (script enumeration, translation and
//! the merge).
//!
//! Documented deviations:
//! - Parallel streams / cancellation worker port as a
//!   plain sequential walk (results are order-equivalent
//!   up to the HashMap boundaries noted below).
//! - The SWF entry enumerates top-level `DoInitAction` /
//!   `DoAction` scripts (Java `getASMs` also yields
//!   button/sprite/morph scripts; those enumerations are
//!   container-side and deferred). Progress listeners are
//!   not modeled (no port progress plumbing yet).
//! - Per-class result maps are accumulated sorted by the
//!   natural-order comparator (Java `TreeMap`), then
//!   collected into the port's `HashMap` alias (order is
//!   lost at that boundary, as with every port registry).
//! - `Variable` traits with Java `null` type store an
//!   empty type string.
//! - `SWF.uncache` of package scripts after the scan is
//!   not modeled (no port script cache).

pub mod entry;
pub mod scan;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::action::action_local_data::UninitializedClassTraits;
use crate::flash::action::as2::trait_::Trait;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::delete_action_item::DeleteActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::GraphTargetItem;

/// Detector entry point (Java
/// `UninitializedClassFieldsDetector`).
pub struct UninitializedClassFieldsDetector;

/// Class name to trait name to trait (Java
/// `Map<String, Map<String, Trait>>`).
pub(super) type ClassTraitsMap = HashMap<String, HashMap<String, Rc<dyn Trait>>>;
/// Class name to parent class names (Java
/// `Map<String, List<String>>`).
pub(super) type ClassInheritanceMap = HashMap<String, Vec<String>>;
/// Accumulating uninitialized traits per class (Java
/// result maps before the natural-order sort).
pub(super) type TraitAccumulator = HashMap<String, Vec<(String, Rc<dyn Trait>)>>;

impl UninitializedClassFieldsDetector {
    /// Calculates uninitialized class traits for an SWF
    /// (Java `calculateAs2UninitializedClassTraits`).
    #[must_use]
    pub fn calculate_as2_uninitialized_class_traits(
        swf: &crate::flash::swf::Swf,
    ) -> UninitializedClassTraits {
        entry::calculate(swf)
    }
}

fn direct_string(item: &dyn GraphTargetItem) -> Option<String> {
    let dv = item.as_any().downcast_ref::<DirectValueActionItem>()?;
    if dv.is_string() {
        dv.get_as_string()
    } else {
        None
    }
}

/// Members path including the `this` register root
/// (Java `getMembersPath` of this class).
#[must_use]
#[expect(
    unused_assignments,
    reason = "reset ends the arena holder borrow before reassignment"
)]
pub fn get_members_path(item: &dyn GraphTargetItem) -> Option<Vec<String>> {
    let mut ret: Vec<String> = Vec::new();
    let mut current: &dyn GraphTargetItem = item;
    let mut holder: Option<crate::graph::item_arena::ItemRc> = None;
    while let Some(mem) = current.as_any().downcast_ref::<GetMemberActionItem>() {
        let member_name = direct_string(&**crate::graph::unit_arena::must_rc(mem.member_name))?;
        ret.insert(0, member_name);
        let object_id = mem.object;
        current = item;
        holder = Some(crate::graph::unit_arena::must_rc(object_id));
        if let Some(rc) = holder.as_ref() {
            current = &***rc;
        }
    }
    if let Some(dv) = current.as_any().downcast_ref::<DirectValueActionItem>()
        && let PushValue::Register(rn) = &dv.value
        && rn.name.as_deref() == Some("this")
    {
        ret.insert(0, "this".to_string());
        return Some(ret);
    }
    let var = current.as_any().downcast_ref::<GetVariableActionItem>()?;
    let var_name = direct_string(&**crate::graph::unit_arena::must_rc(var.name))?;
    ret.insert(0, var_name);
    Some(ret)
}

/// Full assignment path of an item (Java `getFullPath`).
#[expect(
    clippy::question_mark,
    reason = "Java else-if classification kept sequential"
)]
#[must_use]
pub fn get_full_path(item: &dyn GraphTargetItem) -> Option<Vec<String>> {
    if item
        .as_any()
        .downcast_ref::<GetMemberActionItem>()
        .is_some()
    {
        return get_members_path(item);
    }
    if let Some(sv) = item.as_any().downcast_ref::<SetVariableActionItem>() {
        let name = direct_string(&**crate::graph::unit_arena::must_rc(sv.name))?;
        return Some(vec![name]);
    }
    let (name_item, object_name): (&dyn GraphTargetItem, Option<Box<dyn GraphTargetItem>>) =
        if let Some(sm) = item.as_any().downcast_ref::<SetMemberActionItem>() {
            (
                &**crate::graph::unit_arena::must_rc(sm.object_name),
                Some(crate::graph::item_arena::clone_id(sm.object)),
            )
        } else if let Some(cm) = item.as_any().downcast_ref::<CallMethodActionItem>() {
            (
                &**crate::graph::unit_arena::must_rc(cm.method_name),
                Some(crate::graph::item_arena::clone_id(cm.script_object)),
            )
        } else if let Some(nm) = item.as_any().downcast_ref::<NewMethodActionItem>() {
            (
                &**crate::graph::unit_arena::must_rc(nm.method_name),
                Some(crate::graph::item_arena::clone_id(nm.script_object)),
            )
        } else if let Some(d) = item.as_any().downcast_ref::<DeleteActionItem>() {
            (
                &**crate::graph::unit_arena::must_rc(d.property_name),
                d.object
                    .as_ref()
                    .map(|o| crate::graph::item_arena::clone_id(*o)),
            )
        } else {
            return None;
        };
    let current_member_name = direct_string(name_item)?;
    let object = object_name?;
    let mut path = get_members_path(object.as_ref())?;
    path.push(current_member_name);
    Some(path)
}

/// Whether the class (or one parent level) declares the
/// trait (Java `containsTrait`; absent inheritance
/// entries answer false here where Java would NPE —
/// callers guard, see the module doc).
pub(super) fn contains_trait(
    class_traits: &ClassTraitsMap,
    class_inheritance: &ClassInheritanceMap,
    class_name: &str,
    name: &str,
) -> bool {
    let Some(traits) = class_traits.get(class_name) else {
        return false;
    };
    if traits.contains_key(name) {
        return true;
    }
    if let Some(parents) = class_inheritance.get(class_name) {
        for parent in parents {
            if class_traits
                .get(parent)
                .is_some_and(|parent_traits| parent_traits.contains_key(name))
            {
                return true;
            }
        }
    }
    false
}

/// Natural-order comparison (Java
/// `natorder/NaturalOrderComparator.compare`, Dave
/// Koelle's algorithm; digit runs compare numerically,
/// leading spaces/zeros are skipped with zero counts as
/// the final tie-break).
#[must_use]
pub(crate) fn natural_compare(a: &str, b: &str) -> Ordering {
    fn char_at(chars: &[char], i: usize) -> char {
        chars.get(i).copied().unwrap_or('\0')
    }
    fn is_digit(c: char) -> bool {
        c.is_numeric() || c == '.' || c == ','
    }
    fn compare_right(a: &[char], b: &[char]) -> Ordering {
        let mut bias = Ordering::Equal;
        let (mut ia, mut ib) = (0usize, 0usize);
        loop {
            let ca = char_at(a, ia);
            let cb = char_at(b, ib);
            if !is_digit(ca) && !is_digit(cb) {
                return bias;
            }
            if !is_digit(ca) {
                return Ordering::Less;
            }
            if !is_digit(cb) {
                return Ordering::Greater;
            }
            if ca == '\0' && cb == '\0' {
                return bias;
            }
            if bias == Ordering::Equal {
                bias = ca.cmp(&cb);
            }
            ia += 1;
            ib += 1;
        }
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let (mut ia, mut ib) = (0usize, 0usize);
    loop {
        let (mut nza, mut nzb) = (0i32, 0i32);
        let mut ca = char_at(&a_chars, ia);
        let mut cb = char_at(&b_chars, ib);
        while ca == ' ' || ca.is_whitespace() || ca == '0' {
            if ca == '0' {
                nza += 1;
            } else {
                nza = 0;
            }
            ia += 1;
            ca = char_at(&a_chars, ia);
        }
        while cb == ' ' || cb.is_whitespace() || cb == '0' {
            if cb == '0' {
                nzb += 1;
            } else {
                nzb = 0;
            }
            ib += 1;
            cb = char_at(&b_chars, ib);
        }
        if is_digit(ca) && is_digit(cb) {
            let bias = compare_right(&a_chars[ia..], &b_chars[ib..]);
            if bias != Ordering::Equal {
                return bias;
            }
        }
        if ca == '\0' && cb == '\0' {
            if nza != nzb {
                return nza.cmp(&nzb);
            }
            if a_chars.len() != b_chars.len() && a != b {
                return a_chars.len().cmp(&b_chars.len());
            }
            return a.cmp(b);
        }
        match ca.cmp(&cb) {
            Ordering::Equal => {}
            non_equal => return non_equal,
        }
        ia += 1;
        ib += 1;
    }
}
