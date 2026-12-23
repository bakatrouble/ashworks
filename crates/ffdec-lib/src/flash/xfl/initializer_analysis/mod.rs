// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (analysis core) of the AS3 component
//! initializer analysis inside FFDec's
//! `flash/xfl/ComponentConverter.java` (`analyze` /
//! `readInitializer` / `blockedClasses`, Java lines
//! 118-600): recognizes complete literal
//! `__setProp_*` parameter initializers emitted by
//! Flash for placed component instances, decides
//! which classes are blocked from parameter
//! restoration, and records per-owner/per-instance
//! initializer changes for the XFL writer.
//!
//! Split: `analyze` (per-class analysis),
//! `read_initializer` (single-method initializer
//! recognition + scalar values + inspector guard);
//! shared name helpers live here (Java statics of
//! `ComponentConverter`).
//!
//! Consumer seam (documented): the Java
//! `ComponentConverter` constructor also preselects
//! definitions/components from SWF characters and
//! feeds the results to the XFL library writer; the
//! preselection loop is ported here as
//! `analyze_as3_components` (AS3 branch only — the
//! AS2 branch lives in
//! `crate::flash::xfl::as2_registration`), and the
//! library-name/XML emission remains with the XFL
//! converter follow-up. Character identity ports as
//! character ids (Java `CharacterTag` map keys).
//!
//! Documented deviations:
//! - `convertMethod` returns items unconditionally
//!   (Java `null` on `convertException`; the port
//!   conversion has no exception channel — the
//!   `firstLevel=true` Java parameter has no port
//!   counterpart and is dropped at the seam).
//! - `MethodBody` identity keys port as
//!   `(abc Rc pointer, method_info index)` pairs
//!   (Java `HashMap<MethodBody, ...>`).
//! - `scalarValue` number rendering uses ECMA
//!   number-to-string (Java `String.valueOf(Double)`
//!   appends `.0` for integral values — see
//!   `read_initializer`).

/// Per-class analysis (Java `analyze`).
pub mod analyze;
pub(crate) mod helpers;
pub(crate) use helpers::{stmt_assign_parts, stmt_set_local_parts, uncoerced};
/// Single-initializer recognition (Java
/// `readInitializer`).
pub mod read_initializer;

use crate::flash::abc::types::method_body::to_source::{
    ConvertMethodBodyItemsInputs, ConvertMethodBodyItemsOutputs,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::to_source::convert_method_body_items;
use crate::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;
use crate::flash::abc::types::traits::trait_convert::script_pack::{ScriptPack, find_body_rc};
use crate::flash::swf::Swf;
use crate::flash::swf_abc::SwfAbcExt;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::ir::{ExprKind, ExprRef, Lit};

use super::component_definition::ComponentDefinition;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;

/// Method-body identity key (Java `MethodBody`
/// object identity): owning ABC pointer plus
/// method-info index.
pub type MethodBodyKey = (usize, u32);

/// One recognized parameter initializer (Java
/// `Initializer`).
#[derive(Debug, Clone)]
pub struct Initializer {
    /// Instance the parameters were set on (Java
    /// `instanceName`).
    pub instance_name: Option<String>,
    /// Initializer method body (Java `body`).
    pub body: std::sync::Arc<MethodBody>,
    /// Component definition (Java `definition`).
    pub definition: std::sync::Arc<ComponentDefinition>,
    /// Parameter values in source order (Java
    /// `values` LinkedHashMap).
    pub values: Vec<(String, String)>,
}

/// AS3 initializer analysis outcome (Java
/// `ComponentConverter` fields `blockedClasses` /
/// `initializers` / `methodDefinitions` /
/// `ignoredMethods` plus the preselected
/// `components` map keyed by character id).
#[derive(Debug, Default)]
pub struct InitializerAnalysis {
    /// Classes whose parameters must not be restored
    /// (Java `blockedClasses`).
    pub blocked_classes: HashSet<String>,
    /// Owner class name -> instance name -> frame ->
    /// initializer (Java `initializers`).
    pub initializers: HashMap<String, HashMap<String, BTreeMap<i32, Initializer>>>,
    /// Initializer method definitions (Java
    /// `methodDefinitions`).
    pub method_definitions: HashMap<MethodBodyKey, std::sync::Arc<ComponentDefinition>>,
    /// Methods consumed as initializers (Java
    /// `ignoredMethods`).
    pub ignored_methods: HashSet<MethodBodyKey>,
    /// Preselected component characters by id
    /// (Java `components`).
    pub components: HashMap<i32, std::sync::Arc<ComponentDefinition>>,
}

/// Body identity key for a pack body (Java
/// `MethodBody` object key).
#[must_use]
pub fn body_key(abc: &Rc<Abc>, method_index: u32) -> MethodBodyKey {
    (Rc::as_ptr(abc).cast::<u8>() as usize, method_index)
}

/// Plain name of a multiname item (Java static
/// `ComponentConverter.name`).
#[must_use]
pub fn item_name(item: &ExprRef) -> Option<String> {
    match &item.kind {
        ExprKind::Member {
            name: Some(name), ..
        } => expr_string_value(name).or_else(|| match &item.kind {
            ExprKind::Member {
                eval_name: Some(resolved),
                ..
            } => Some(resolved.to_string()),
            _ => None,
        }),
        ExprKind::Member {
            eval_name: Some(name),
            ..
        } => Some(name.to_string()),
        ExprKind::NameExpr { text, .. } => Some(unquote_name(text)),
        ExprKind::Lit(Lit::Str(text)) => Some(text.to_string()),
        _ => None,
    }
}

/// String value of a runtime-name expression (Java
/// `StringAvm2Item.getResult`).
fn expr_string_value(expr: &ExprRef) -> Option<String> {
    match &expr.kind {
        ExprKind::Lit(Lit::Str(text)) => Some(text.to_string()),
        ExprKind::NameExpr { text, .. } => Some(unquote_name(text)),
        _ => None,
    }
}

/// Strips surrounding quotes from a rendered name text.
fn unquote_name(text: &str) -> String {
    let bytes = text.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        return text[1..text.len() - 1].to_string();
    }
    text.to_string()
}

/// Qualified multiname string (Java static
/// `ComponentConverter.qualifiedName`).
#[must_use]
pub fn qualified_name(pool: &Avm2ConstantPool, index: i32) -> String {
    pool.multiname_get_name_with_namespace(index, &HashSet::new(), true)
        .to_raw_string()
}

/// Display name of a multiname (Java
/// `Multiname.getName(usedDeobfuscations, abc,
/// constants, fullyQualifiedNames, false, false)`
/// as used by `nameOfTrait` and frame-method
/// resolution).
#[must_use]
pub fn multiname_display_name(pool: &Avm2ConstantPool, index: i32) -> String {
    pool.multiname_get_name(index, &HashSet::new(), &[], false, false)
}

/// Trait display name (Java `nameOfTrait`).
#[must_use]
pub fn name_of_trait(pool: &Avm2ConstantPool, trait_: &Trait) -> String {
    multiname_display_name(pool, i32::try_from(trait_.name).unwrap_or(i32::MAX))
}

/// `this.<name>` instance name (Java static
/// `ComponentConverter.instanceName`).
#[must_use]
pub fn instance_name(item: &ExprRef) -> Option<String> {
    if let ExprKind::Member {
        base: Some(base), ..
    } = &item.kind
        && matches!(base.kind, ExprKind::This { .. })
    {
        item_name(item)
    } else {
        None
    }
}

/// Converts one method to graph items (Java
/// `convertMethod`: fresh `ConvertData`, call stack
/// seeded with the body, path `"component
/// parameters"`).
///
/// Documented deviation: Java returns `null` when
/// conversion recorded a `convertException`; the
/// port conversion has no exception channel, so
/// items are always returned (`None` only when the
/// method has no body).
#[must_use]
pub fn convert_method(
    swf: &Swf,
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    class_index: i32,
    method_index: u32,
    deobfuscation_mode: i32,
) -> Option<crate::ir::Body> {
    let body = find_body_rc(&pack.abc, method_index)?;
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    convert_data.deobfuscation_mode = deobfuscation_mode;
    let items = convert_method_body_items(
        &[],
        false,
        0,
        Some(Vec::new()),
        &HashSet::new(),
        &ConvertMethodBodyItemsInputs {
            abc: &pack.abc,
            abc_index,
            body: &body,
            swf_version: swf.version,
            script_index: pack.script_index,
            class_index,
            call_stack: vec![body.clone()],
            path: "component parameters",
        },
        &mut ConvertMethodBodyItemsOutputs {
            convert_data: &mut convert_data,
            seen_methods: &mut HashSet::new(),
        },
    );
    Some(items)
}

/// `instanceof NumberValueAVM2Item` (Java abstract
/// class; registry over its five concrete
/// subclasses).
#[must_use]
pub(crate) fn is_number_value_item(item: &ExprRef) -> bool {
    matches!(
        item.kind,
        ExprKind::Lit(
            Lit::Int(..) | Lit::Number(_) | Lit::Float(_) | Lit::Decimal(_) | Lit::Float4(_)
        )
    )
}

/// Character id of a resolved tag (Java
/// `CharacterTag.getCharacterId` for the sprite
/// shapes the analysis dereferences).
#[must_use]
pub fn character_id_of(tag: &ResolvedTag) -> Option<i32> {
    match tag {
        ResolvedTag::DefineSprite(sprite) => Some(sprite.sprite_id),
        _ => None,
    }
}

impl InitializerAnalysis {
    /// Runs the AS3 preselection + per-class
    /// analysis (Java `ComponentConverter`
    /// constructor AS3 branch): definitions whose
    /// character is a sprite and whose required
    /// classes are all present become components;
    /// every `TraitClass` pack is analyzed.
    #[must_use]
    pub fn analyze_as3_components(
        swf: &Swf,
        packs: &[ScriptPack],
        deobfuscation_mode: i32,
    ) -> InitializerAnalysis {
        let mut result = Self::default();
        let mut definitions: HashMap<String, std::sync::Arc<ComponentDefinition>> = HashMap::new();
        for definition in ComponentDefinition::load_default(swf) {
            let Some(character) = swf.get_character_by_class(&definition.class_name) else {
                continue;
            };
            if !matches!(character, ResolvedTag::DefineSprite(_)) {
                continue;
            }
            let dependencies_present = definition.required_classes.split(',').all(|dependency| {
                dependency.is_empty() || swf.get_character_by_class(dependency).is_some()
            });
            if !dependencies_present {
                continue;
            }
            let Some(character_id) = character_id_of(character) else {
                continue;
            };
            let definition = std::sync::Arc::new(definition);
            definitions.insert(definition.class_name.clone(), definition.clone());
            result.components.insert(character_id, definition);
        }
        if result.components.is_empty() {
            return result;
        }
        let abc_index = swf.abc_index();
        for pack in packs {
            let Some(script) = pack
                .abc
                .scripts
                .get(usize::try_from(pack.script_index).unwrap_or(usize::MAX))
            else {
                continue;
            };
            for &trait_index in &pack.trait_indices {
                let Some(trait_) = script.traits.get(trait_index) else {
                    continue;
                };
                // TraitClass: kind tag 4, type_or_target = class index.
                if trait_.tag() == 4 {
                    let class_index = i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX);
                    analyze::analyze(
                        swf,
                        &abc_index,
                        pack,
                        class_index,
                        &definitions,
                        &mut result,
                        deobfuscation_mode,
                    );
                }
            }
        }
        let blocked: Vec<MethodBodyKey> = result
            .method_definitions
            .iter()
            .filter(|(key, _)| !result.ignored_methods.contains(key))
            .map(|(key, _)| *key)
            .collect();
        for key in blocked {
            if let Some(definition) = result.method_definitions.get(&key) {
                result.blocked_classes.insert(definition.class_name.clone());
            }
        }
        result
            .components
            .retain(|_, definition| !result.blocked_classes.contains(&definition.class_name));
        result
            .ignored_methods
            .retain(|key| match result.method_definitions.get(key) {
                Some(definition) => !result.blocked_classes.contains(&definition.class_name),
                None => true,
            });
        result
    }

    /// Whether the character was preselected as a
    /// component (Java `isComponent` AS3 branch).
    #[must_use]
    pub fn is_component(&self, character_id: i32) -> bool {
        self.components.contains_key(&character_id)
    }
}
