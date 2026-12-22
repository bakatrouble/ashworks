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
//! `mustStayIntact1` type check (needs
//! `ExceptionAVM2Item`; `mustStayIntact2` resolved with
//! the NextName/NextValue items),
//! `getFreeRegister`/`killRegister` (needs
//! `AVM2SourceGenerator`). `localRegName` delegates
//! to the IdentifiersDeobfuscation port (6e-95;
//! SWF None + cloned used set, see FindDefAVM2Item
//! doc) and the shipped-default
//! `Configuration.registerNameFormat` (`_loc%d_`,
//! Configuration.java:280).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

pub mod format_property;
pub mod get_definition;
pub mod identity;
pub(crate) mod objects_hash_code_module;

pub use format_property::{format_property_tokens, get_lexical_package_property_name};
pub(crate) use get_definition::get_definition_by_name_tokens;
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
        value: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self::new_with_value_rc(instruction, line_start_ins, precedence, value)
    }

    /// Constructs with a shared wrapped value (Java
    /// constructor assignment shares the reference).
    #[must_use]
    pub fn new_with_value_rc(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        precedence: i32,
        value: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            base: TargetBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction
                    .clone()
                    .map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                line_start_ins
                    .clone()
                    .map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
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

    /// Owned typed instruction handle (Java `getSrc()`
    /// narrowed to `AVM2Instruction` where Java casts).
    fn typed_instruction(&self) -> Option<Rc<Avm2Instruction>> {
        self.avm2_base().instruction.clone()
    }

    /// Owned typed line-start handle (Java
    /// `getLineStartItem()` narrowed).
    fn typed_line_start(&self) -> Option<Rc<Avm2Instruction>> {
        self.avm2_base().line_start_ins.clone()
    }

    /// Whether this item is identical to another after
    /// unwrapping local registers (Java `isIdentical`).
    fn is_identical(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        other: crate::graph::item_arena::ItemId,
    ) -> bool
    where
        Self: Sized,
    {
        items_are_identical(self_id, other)
    }
}

/// Renders an item with an empty `LocalData` (Java
/// no-arg `GraphTargetItem.toString()` comparison form,
/// used by the super items' `this` checks).
#[must_use]
pub(crate) fn render_item_empty(item_id: crate::graph::item_arena::ItemId) -> String {
    let local_data = LocalData::new();
    crate::graph::item_arena::with_item(item_id, |item| item.tokens(&local_data).render_as3())
        .unwrap_or_default()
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

/// Local register name (Java static `localRegName`,
/// AVM2Item.java:400-410).
#[must_use]
pub fn local_reg_name<S: std::hash::BuildHasher>(
    local_reg_names: &HashMap<i32, String, S>,
    reg: i32,
    used_deobfuscations: &HashSet<String, S>,
) -> String {
    if let Some(name) = local_reg_names.get(&reg) {
        let mut used: HashSet<String> = used_deobfuscations.iter().cloned().collect();
        return crate::flash::identifiers_deobfuscation::print::print_identifier(
            None,
            &mut used,
            true,
            name,
            &[],
        );
    }
    if reg == 0 {
        return "this".to_string();
    }
    // Configuration.registerNameFormat shipped
    // default "_loc%d_" (Configuration.java:280).
    format!("_loc{reg}_")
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
/// with `method_info` (the trait's second field).
#[must_use]
pub fn has_method(traits: &[Trait], method_info: u32) -> bool {
    traits
        .iter()
        .any(|trait_| matches!(trait_.tag(), 1..=3) && trait_.method_info() == method_info)
}

/// Whether traits contain a trait with the given name (Java
/// `hasTraitNamed`: trait name multiname resolved to its
/// name string).
#[must_use]
pub fn has_trait_named(abc: &Abc, traits: &[Trait], name: &str) -> bool {
    use ash_abc_core::constant_pool::Multiname;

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
                .is_some_and(|bytes| crate::flash::helpers::utf8_helper::utf8_decode(bytes) == name)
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

pub(crate) use objects_hash_code_module::objects_hash_code;
