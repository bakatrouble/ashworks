// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (base) of
//! `com.jpexs.decompiler.flash.abc.avm2.model.AVM2Item`.
//!
//! Java inheritance maps to the established port pattern:
//! concrete items embed `Avm2ItemBase` as their first field
//! and implement `Avm2Item` (which extends
//! `GraphTargetItem`). Dialect is always the AVM2 dialect
//! singleton; `src`/`line_start_item` carry the instruction
//! (Java `instruction`/`lineStartIns` typed views).
//!
//! `formatProperty` / `getShadowedTraitQualifier` port
//! in the `format_property` submodule and `isIdentical`
//! / `mustStayIntact1/2` in the `identity` submodule
//! (splits of `AVM2Item.java`; Java `formatProperty`
//! never uses its receiver). Still deferred:
//! `getLexicalPackagePropertyName` body (needs
//! `AbcIndexing`; always `None` until then),
//! `mustStayIntact1` type check (needs
//! `ExceptionAVM2Item`; `mustStayIntact2` resolved with
//! the NextName/NextValue items),
//! `getFreeRegister`/`killRegister` (needs
//! `AVM2SourceGenerator`). `localRegName` uses documented
//! stand-ins for `IdentifiersDeobfuscation.printIdentifier`
//! (identity) and `Configuration.registerNameFormat`
//! (`reg<N>`) until those ports land.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, Trait};

pub mod format_property;
pub mod identity;

pub use format_property::{format_property, get_lexical_package_property_name};
pub use identity::{items_are_identical, must_stay_intact1, must_stay_intact2};

/// Whether obfuscated QName properties print in square
/// brackets after a dot (Java
/// `Configuration.as3QNameObfuscatedPropsInSquareBrackets`;
/// shipped default `false` per
/// `@ConfigurationDefaultBoolean(false)` — stand-in until
/// the Configuration port lands).
pub const AS3_QNAME_OBFUSCATED_PROPS_IN_SQUARE_BRACKETS: bool = false;

use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_set_at;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::model::local_data::LocalData;

/// Shared AVM2 item state (Java `AVM2Item` fields).
#[derive(Debug, Clone)]
pub struct Avm2ItemBase {
    /// Target base (Java superclass fields).
    pub base: TargetBase,
    /// Typed instruction view (Java `instruction` field).
    pub instruction: Option<Rc<Avm2Instruction>>,
    /// Typed line-start instruction view (Java
    /// `lineStartIns` field).
    pub line_start_ins: Option<Rc<Avm2Instruction>>,
}

impl Avm2ItemBase {
    /// Constructs from instruction + line-start instruction
    /// (Java constructor; dialect is the AVM2 singleton).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        precedence: i32,
    ) -> Self {
        Self::new_with_value(instruction, line_start_ins, precedence, None)
    }

    /// Constructs with a wrapped value (Java constructor).
    #[must_use]
    pub fn new_with_value(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        precedence: i32,
        value: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            base: TargetBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction
                    .clone()
                    .map(|ins| ins as Rc<dyn GraphSourceItem>),
                line_start_ins
                    .clone()
                    .map(|ins| ins as Rc<dyn GraphSourceItem>),
                precedence,
                value,
            ),
            instruction,
            line_start_ins,
        }
    }

    /// The instruction, when it is an `Avm2Instruction`
    /// (Java `getInstruction`).
    #[must_use]
    pub fn instruction(&self) -> Option<&Avm2Instruction> {
        self.instruction.as_deref()
    }

    /// The line-start instruction, when it is an
    /// `Avm2Instruction` (Java `getLineStartIns`).
    #[must_use]
    pub fn line_start_ins(&self) -> Option<&Avm2Instruction> {
        self.line_start_ins.as_deref()
    }
}

/// AVM2 item interface (Java `AVM2Item`).
pub trait Avm2Item: GraphTargetItem {
    /// Shared AVM2 base state.
    fn avm2_base(&self) -> &Avm2ItemBase;

    /// Mutable shared AVM2 base state.
    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase;

    /// The instruction (Java `getInstruction`).
    fn instruction(&self) -> Option<&Avm2Instruction> {
        self.avm2_base().instruction()
    }

    /// The line-start instruction (Java `getLineStartIns`).
    fn line_start_ins(&self) -> Option<&Avm2Instruction> {
        self.avm2_base().line_start_ins()
    }

    /// Whether this item is identical to another after
    /// unwrapping local registers (Java `isIdentical`).
    fn is_identical(&self, other: &dyn GraphTargetItem) -> bool
    where
        Self: Sized,
    {
        items_are_identical(self, other)
    }
}

/// Renders an item with an empty `LocalData` (Java
/// no-arg `GraphTargetItem.toString()` comparison form,
/// used by the super items' `this` checks).
#[must_use]
pub(crate) fn render_item_empty(item: &dyn GraphTargetItem) -> String {
    let local_data = LocalData::new();
    let mut writer = GraphTextWriter::new();
    item.append_to(&mut writer, &local_data);
    writer.as_str().to_string()
}

/// Appends the `getDefinitionByName` construct form
/// when the multiname is a runtime-name multiname with
/// a single namespace (Java `ConstructAVM2Item` /
/// `ConstructPropAVM2Item` `isGetDefinition` branch);
/// returns whether the form was printed. A missing
/// runtime name item (Java NPE) prints nothing extra.
pub(crate) fn append_get_definition_by_name(
    writer: &mut GraphTextWriter,
    fm: &crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item,
    local_data: &LocalData,
) -> bool {
    use abc::constant_pool::Multiname;

    if fm.multiname_index <= 0 {
        return false;
    }
    let Some(constants) = &local_data.constants_avm2 else {
        return false;
    };
    let Some(Multiname::MultinameL { ns_set }) = constants.get_multiname(fm.multiname_index) else {
        return false;
    };
    if constants
        .namespace_set(i32::try_from(*ns_set).unwrap_or(i32::MAX))
        .len()
        != 1
    {
        return false;
    }
    writer.append("(");
    if local_data.fully_qualified_names.iter().any(|qualified| {
        *qualified
            == crate::graph::dotted_chain::DottedChain::parse_no_suffix(Some(
                "flash.utils.getDefinitionByName",
            ))
    }) {
        writer.append("flash.utils.getDefinitionByName");
    } else {
        writer.append("getDefinitionByName");
    }
    writer.append("(");
    if let Some((_, name_index)) = constants.multiname_single_namespace(fm.multiname_index) {
        let nname = if name_index == 0 {
            String::new()
        } else {
            constants
                .namespace_name_by_name_index(name_index)
                .to_raw_string()
        };
        if !nname.is_empty() {
            writer.append("\"");
            writer.append(
                &crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string(
                    &nname,
                ),
            );
            writer.append("\"+\".\"+");
        }
    }
    if let Some(name) = &fm.name {
        name.append_to(writer, local_data);
    }
    writer.append("))");
    true
}

/// Creates an instruction (Java static `ins`): operands
/// filter out `None` (Java null varargs entries).
#[must_use]
pub fn ins(instruction_code: i32, operands: &[Option<i32>]) -> Avm2Instruction {
    let definition = instruction_set_at(instruction_code)
        .cloned()
        .unwrap_or_else(|| {
            crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition::unknown(
                instruction_code,
            )
        });
    let ops: Vec<i32> = operands.iter().filter_map(|op| *op).collect();
    Avm2Instruction::new(0, definition, ops)
}

/// Local register name (Java static `localRegName`, with the
/// documented stand-ins in the module doc).
#[must_use]
pub fn local_reg_name<S: std::hash::BuildHasher>(
    local_reg_names: &HashMap<i32, String, S>,
    reg: i32,
    _used_deobfuscations: &HashSet<String, S>,
) -> String {
    if let Some(name) = local_reg_names.get(&reg) {
        return name.clone();
    }
    if reg == 0 {
        return "this".to_string();
    }
    format!("reg{reg}")
}

/// Whether a method is a class or script initializer (Java
/// `isInitializer`, on in-tree ABC records).
#[must_use]
pub fn is_initializer(abc: &Abc, method_info: u32) -> bool {
    abc.classes
        .iter()
        .any(|class| class.init_method == method_info)
        || abc
            .scripts
            .iter()
            .any(|script| script.init_method == method_info)
}

/// Whether traits contain a method/getter/setter trait for
/// `method_info` (Java `hasMethod`; in-tree trait tag 1/2/3
/// with `slot_or_disp` = method index).
#[must_use]
pub fn has_method(traits: &[Trait], method_info: u32) -> bool {
    traits
        .iter()
        .any(|trait_| matches!(trait_.tag(), 1..=3) && trait_.slot_or_disp == method_info)
}

/// Whether traits contain a trait with the given name (Java
/// `hasTraitNamed`: trait name multiname resolved to its
/// name string).
#[must_use]
pub fn has_trait_named(abc: &Abc, traits: &[Trait], name: &str) -> bool {
    use abc::constant_pool::Multiname;

    traits.iter().any(|trait_| {
        let multiname = usize::try_from(trait_.name)
            .ok()
            .and_then(|idx| abc.pool.multinames.get(idx));
        let name_index = match multiname {
            Some(
                Multiname::QName { name, .. }
                | Multiname::QNameA { name, .. }
                | Multiname::RTQName { name, .. }
                | Multiname::RTQNameA { name, .. }
                | Multiname::Multiname { name, .. }
                | Multiname::MultinameA { name, .. }
                | Multiname::TypeName { name, .. },
            ) => *name,
            _ => 0,
        };
        name_index > 0
            && usize::try_from(name_index)
                .ok()
                .and_then(|idx| abc.pool.strings.get(idx))
                .is_some_and(|bytes| String::from_utf8_lossy(bytes) == name)
    })
}

/// Finds the class index whose initializers/methods
/// include a method (Java `findMethodClass`).
#[must_use]
pub fn find_method_class(abc: &Abc, method_info: u32) -> i32 {
    for (i, instance) in abc.instances.iter().enumerate() {
        if instance.init_method == method_info
            || has_method(&instance.traits, method_info)
            || abc
                .classes
                .get(i)
                .is_some_and(|class| has_method(&class.traits, method_info))
        {
            return i32::try_from(i).unwrap_or(i32::MAX);
        }
    }
    -1
}

/// Whether a method needs activation (Java
/// `MethodInfo.flagNeed_activation`; wire flag 0x10).
#[must_use]
pub fn method_needs_activation(abc: &Abc, method_info: u32) -> bool {
    abc.methods
        .get(usize::try_from(method_info).unwrap_or(usize::MAX))
        .is_some_and(|method| method.flags & 0x10 != 0)
}

/// Java `Objects.hashCode(item)` for the ported item
/// types that define `hashCode`: `None` hashes to 0 and
/// types without a Java `hashCode` override fall back
/// to their precedence (documented approximation,
/// following the `BinaryOpItemBase` precedent; parity
/// only, not used for Rust hashing by callers that
/// require Java-exact identity hashes).
#[must_use]
pub(crate) fn objects_hash_code(item: Option<&dyn GraphTargetItem>) -> i32 {
    use super::apply_type_avm2_item::ApplyTypeAvm2Item;
    use super::boolean_avm2_item::BooleanAvm2Item;
    use super::call_avm2_item::CallAvm2Item;
    use super::construct_avm2_item::ConstructAvm2Item;
    use super::construct_prop_avm2_item::ConstructPropAvm2Item;
    use super::construct_super_avm2_item::ConstructSuperAvm2Item;
    use super::double_value_avm2_item::DoubleValueAvm2Item;
    use super::find_property_avm2_item::FindPropertyAvm2Item;
    use super::full_multiname_avm2_item::FullMultinameAvm2Item;
    use super::integer_value_avm2_item::IntegerValueAvm2Item;
    use super::local_reg_avm2_item::LocalRegAvm2Item;
    use super::new_array_avm2_item::NewArrayAvm2Item;
    use super::new_function_avm2_item::NewFunctionAvm2Item;
    use super::new_object_avm2_item::NewObjectAvm2Item;
    use super::next_name_avm2_item::NextNameAvm2Item;
    use super::next_value_avm2_item::NextValueAvm2Item;
    use super::null_avm2_item::NullAvm2Item;
    use super::string_avm2_item::StringAvm2Item;
    use super::undefined_avm2_item::UndefinedAvm2Item;

    let Some(item) = item else {
        return 0;
    };
    let any = item.as_any();
    if let Some(value) = any.downcast_ref::<BooleanAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<StringAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<IntegerValueAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<DoubleValueAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<LocalRegAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<FullMultinameAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<FindPropertyAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ApplyTypeAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NextNameAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NextValueAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<CallAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ConstructAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ConstructPropAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ConstructSuperAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NewArrayAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NewFunctionAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NewObjectAvm2Item>() {
        return value.java_hash_code();
    }
    if any.downcast_ref::<NullAvm2Item>().is_some() {
        return crate::flash::abc::avm2::model::null_avm2_item::java_hash_code();
    }
    if any.downcast_ref::<UndefinedAvm2Item>().is_some() {
        return crate::flash::abc::avm2::model::undefined_avm2_item::java_hash_code();
    }
    item.get_precedence()
}
