// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.FullMultinameAVM2Item`.
//!
//! Name resolution ports onto the constant-pool adapter
//! (`avm2_constant_pool::name_resolution`). Documented
//! stand-ins (see that module):
//! `Configuration.as3QNameObfuscatedPropsInSquareBrackets`
//! holds its shipped default `false` (the isValidName
//! branches are unreachable under it; the predicate
//! itself delegated in 6e-93);
//! `DottedChain.toPrintableString` delegates since
//! 6e-95/6e-99 with SWF `None` (the adapter/LocalData
//! carry no SWF reference — see FindDefAVM2Item doc);
//! `AbcIndexing` ambiguity (`isPropertyAmbiguous`) and
//! `getLexicalPackagePropertyName` run when the caller
//! sets `LocalData.abc_index` (Java `abcIndex`), else
//! stay `None`; `toSource` deferred with
//! `AVM2SourceGenerator`.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::format_property::{
    same_item_object, through_duplicate_ref, unwrap_local_reg_chain_ref,
};
use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};

mod append;

/// Fully resolved multiname item (Java
/// `FullMultinameAVM2Item`).
#[derive(Debug)]
pub struct FullMultinameAvm2Item {
    avm2: Avm2ItemBase,
    /// Multiname pool index (Java `multinameIndex`).
    pub multiname_index: i32,
    /// Runtime name item (Java `name`).
    pub name: Option<Box<dyn GraphTargetItem>>,
    /// Runtime namespace item (Java `namespace`).
    pub namespace: Option<Box<dyn GraphTargetItem>>,
    /// Property flag (Java `property`).
    pub property: bool,
    /// Resolved multiname name (Java
    /// `resolvedMultinameName`).
    pub resolved_multiname_name: Option<String>,
}

impl Clone for FullMultinameAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            multiname_index: self.multiname_index,
            name: self.name.as_ref().map(|name| name.clone_box()),
            namespace: self.namespace.as_ref().map(|ns| ns.clone_box()),
            property: self.property,
            resolved_multiname_name: self.resolved_multiname_name.clone(),
        }
    }
}

impl FullMultinameAvm2Item {
    /// Constructs the item (Java constructor with name).
    #[must_use]
    pub fn new(
        property: bool,
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        multiname_index: i32,
        resolved_multiname_name: Option<String>,
        name: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            multiname_index,
            name,
            namespace: None,
            property,
            resolved_multiname_name,
        }
    }

    /// Constructs the item without a runtime name (Java
    /// constructor overload).
    #[must_use]
    pub fn new_no_name(
        property: bool,
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        multiname_index: i32,
        resolved_multiname_name: Option<String>,
    ) -> Self {
        Self::new(
            property,
            instruction,
            line_start_ins,
            multiname_index,
            resolved_multiname_name,
            None,
        )
    }

    /// Constructs the item with name and namespace (Java
    /// constructor overload).
    #[must_use]
    pub fn new_with_namespace(
        property: bool,
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        multiname_index: i32,
        resolved_multiname_name: Option<String>,
        name: Option<Box<dyn GraphTargetItem>>,
        namespace: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            multiname_index,
            name,
            namespace,
            property,
            resolved_multiname_name,
        }
    }

    /// Whether this is a runtime multiname (Java
    /// `isRuntime`).
    #[must_use]
    pub fn is_runtime(&self) -> bool {
        self.name.is_some() || self.namespace.is_some()
    }

    /// Whether this is an attribute with a runtime name
    /// (Java `isRuntimeNameAttribute`); a missing pool
    /// (Java would NPE) counts as false.
    #[must_use]
    pub fn is_runtime_name_attribute(&self, constants: Option<&Avm2ConstantPool>) -> bool {
        self.name.is_some()
            && constants.is_some_and(|constants| {
                self.multiname_index > 0
                    && self.multiname_index < constants.get_multiname_count()
                    && constants.multiname_is_attribute(self.multiname_index)
            })
    }

    /// Whether this is a top-level name (Java
    /// `isTopLevel`). The Java `LocalData.create(...)`
    /// factory is constructed directly over the port
    /// fields (the ABC is cloned into an `Rc` for the
    /// port `LocalData`); the namespace chain uses its
    /// raw form (Java `toPrintableString` — indistinguishable
    /// here: the result feeds only the `isEmpty` check).
    #[must_use]
    pub fn is_top_level(
        &self,
        tname: &str,
        abc: &Rc<Abc>,
        local_reg_names: &HashMap<i32, String>,
        fully_qualified_names: &[DottedChain],
        seen_methods: &HashSet<i32>,
    ) -> bool {
        let abc_rc = abc.clone();
        let constants = Avm2ConstantPool::new(abc_rc.clone());
        let mut local_data = LocalData::new();
        local_data.local_reg_names.clone_from(local_reg_names);
        local_data.fully_qualified_names = fully_qualified_names.to_vec();
        local_data.seen_methods = seen_methods.iter().copied().collect();
        local_data.abc = Some(abc_rc);
        let constants_rc = Rc::new(constants);
        local_data.constants_avm2 = Some(constants_rc.clone());
        let constants_ref: &Avm2ConstantPool = &constants_rc;
        let cname = if let Some(name) = &self.name {
            let mut writer = GraphTextWriter::new();
            name.append_to(&mut writer, &local_data);
            writer.as_str().to_string()
        } else {
            let used: HashSet<String> = HashSet::new();
            constants_ref.multiname_get_name(
                self.multiname_index,
                &used,
                fully_qualified_names,
                true,
                true,
            )
        };
        let mut cns = String::new();
        if let Some(namespace) = &self.namespace {
            let mut writer = GraphTextWriter::new();
            namespace.append_to(&mut writer, &local_data);
            cns = writer.as_str().to_string();
        } else {
            let ns_index = constants_ref.multiname_namespace_index(self.multiname_index);
            if ns_index != 0
                && constants_ref
                    .multiname_namespace(self.multiname_index)
                    .is_some_and(|(_, name_index)| name_index != 0)
            {
                cns = constants_ref.namespace_name(ns_index).to_raw_string();
            }
        }
        cname == tname && cns.is_empty()
    }

    /// Whether this is the XML class name (Java `isXML`).
    #[must_use]
    pub fn is_xml(
        &self,
        abc: &Rc<Abc>,
        local_reg_names: &HashMap<i32, String>,
        fully_qualified_names: &[DottedChain],
        seen_methods: &HashSet<i32>,
    ) -> bool {
        self.is_top_level(
            "XML",
            abc,
            local_reg_names,
            fully_qualified_names,
            seen_methods,
        )
    }

    /// Java `hashCode()` (`29`-based over index, name,
    /// namespace, property; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash = 29 * hash + self.multiname_index;
        hash = 29 * hash + objects_hash_code(self.name.as_deref());
        hash = 29 * hash + objects_hash_code(self.namespace.as_deref());
        hash = 29 * hash + i32::from(self.property);
        hash
    }

    /// Compares same multiname (Java `compareSame`).
    /// Identity through local registers / duplicates is
    /// by data-pointer of the unwrapped references (Java
    /// `!=`, via `same_item_object`); cloned items
    /// therefore compare unequal, matching the port-wide
    /// clone limitation. The Java
    /// namespace-side walk lacks the null-computed break
    /// (it would spin); the port helper breaks instead
    /// (documented deviation).
    #[must_use]
    pub fn compare_same(&self, other: &Self) -> bool {
        if self.multiname_index != other.multiname_index {
            return false;
        }
        let name_a = self.name.as_deref().map(unwrap_local_reg_chain_ref);
        let name_b = other.name.as_deref().map(unwrap_local_reg_chain_ref);
        if !same_item_ref(name_a, name_b) {
            return false;
        }
        let ns_a = self
            .namespace
            .as_deref()
            .map(|ns| unwrap_local_reg_chain_ref(through_duplicate_ref(ns)));
        let ns_b = other
            .namespace
            .as_deref()
            .map(|ns| unwrap_local_reg_chain_ref(through_duplicate_ref(ns)));
        same_item_ref(ns_a, ns_b)
    }
}

/// Whether two optional item references are the same
/// object (Java `==` on unwrapped items; both absent
/// counts as same here, mirroring Java null == null).
fn same_item_ref(a: Option<&dyn GraphTargetItem>, b: Option<&dyn GraphTargetItem>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a_item), Some(b_item)) => same_item_object(a_item, b_item),
        _ => false,
    }
}

impl GraphTargetItem for FullMultinameAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(name) = &self.name {
            visitor.visit(name.as_ref());
        }
        if let Some(namespace) = &self.namespace {
            visitor.visit(namespace.as_ref());
        }
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_to_full(writer, local_data, false, None, false);
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .is_some_and(|other_item| {
                self.multiname_index == other_item.multiname_index
                    && self.property == other_item.property
                    && objects_value_equals_opt(self.name.as_deref(), other_item.name.as_deref())
                    && objects_value_equals_opt(
                        self.namespace.as_deref(),
                        other_item.namespace.as_deref(),
                    )
            })
    }
}

fn objects_value_equals_opt(
    a: Option<&dyn GraphTargetItem>,
    b: Option<&dyn GraphTargetItem>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a_item), Some(b_item)) => objects_value_equals(a_item, b_item),
        _ => false,
    }
}

impl Avm2Item for FullMultinameAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for FullMultinameAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
