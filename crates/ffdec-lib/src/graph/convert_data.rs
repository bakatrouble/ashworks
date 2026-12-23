// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.types.ConvertData`.
//! The Java `LinkedHashMap<TraitSlotConst,
//! AssignedValue>` ports as an insertion-ordered pair
//! vec keyed by a structural trait key (Java identity
//! keys; documented deviation, as with other
//! identity-keyed port structures). The
//! `deobfuscationMode` constructor default reads
//! `Configuration.autoDeobfuscate`, not yet ported;
//! the port default is 0 (documented).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use ash_abc_core::structured::{Abc, Trait};

use crate::graph::ir::{ExprKind, Stmt};

use super::assigned_value::AssignedValueIr;
use super::method_cache::{CachedMethod, CachedMethodRef, MethodCacheKey, MethodRenderSeed};
use super::trait_convert_hooks::TraitConvertHooks;
use crate::graph::avm2_constant_pool::Avm2ConstantPool;

/// Structural identity of a trait for
/// `assigned_values` keys (Java object identity).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TraitKey {
    /// Trait name multiname index (Java `name_index`).
    pub name_index: u32,
    /// Trait kind byte (Java `kind`).
    pub kind: u8,
    /// Slot/disp id (Java `slot_or_disp`).
    pub slot_or_disp: u32,
    /// Type/target index (Java `type_or_target`).
    pub type_or_target: u32,
    /// Constant value index (Java `value`).
    pub value: u32,
    /// Value kind (Java `value_kind`).
    pub value_kind: u8,
}

impl TraitKey {
    /// Keys a trait (Java identity keying).
    #[must_use]
    pub fn of(trait_: &Trait) -> Self {
        Self {
            name_index: trait_.name,
            kind: trait_.kind,
            slot_or_disp: trait_.slot_or_disp,
            type_or_target: trait_.type_or_target,
            value: trait_.value,
            value_kind: trait_.value_kind,
        }
    }
}

/// Restored-statement filter (Java
/// `restoredStatementFilter` functional interface).
pub type RestoredStatementFilter =
    Rc<dyn Fn(&ash_abc_core::structured::MethodBody, &mut Vec<Stmt>)>;

/// Data for conversion (Java `ConvertData`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "ConvertData mirror: prepass/ignoreFrameScripts/ignoreAccessibility/embed toggles/heuristic names are set and read independently across conversion phases"
)]
pub struct ConvertData {
    /// Deobfuscation mode (Java `deobfuscationMode`):
    /// 0 = off (Java `autoDeobfuscate=false`
    /// default, `ConvertData.java:72`), 1 =
    /// `DeobfuscationLevel` remove-dead-code,
    /// 2 = remove-traps. Consumed by
    /// `convert_method_body_items`.
    pub deobfuscation_mode: i32,
    /// Assigned trait values in insertion order (Java
    /// `assignedValues`, a `LinkedHashMap`).
    pub assigned_values: Vec<(TraitKey, AssignedValueIr)>,
    /// Default-to-primitive flag (Java
    /// `thisHasDefaultToPrimitive`).
    pub this_has_default_to_primitive: bool,
    /// Ignore frame scripts (Java `ignoreFrameScripts`).
    pub ignore_frame_scripts: bool,
    /// Ignore accessibility (Java `ignoreAccessibility`).
    pub ignore_accessibility: bool,
    /// Ignored instance methods (Java
    /// `ignoredInstanceMethods`, MethodBody identity
    /// set; ported as method indices).
    pub ignored_instance_methods: HashSet<u32>,
    /// Ignored instance traits (Java
    /// `ignoredInstanceTraits`).
    pub ignored_instance_traits: HashSet<TraitKey>,
    /// Restored statement filter (Java
    /// `restoredStatementFilter`; FLA-only, unset in
    /// the port until the exporter slice).
    pub restored_statement_filter: Option<RestoredStatementFilter>,
    /// Export embed flag (Java `exportEmbed`).
    pub export_embed: bool,
    /// FLA export mode flag (Java `exportEmbedFlaMode`).
    pub export_embed_fla_mode: bool,
    /// Assets directory (Java `assetsDir`).
    pub assets_dir: String,
    /// Synthesized `[Embed(...)]` header lines by
    /// raw class name (Java resolves them via
    /// `abc.getSwf().getCharacterByClass` in
    /// `InstanceInfo.getClassHeaderStr`,
    /// InstanceInfo.java:173-296, gated by
    /// `TraitClass.toString`, TraitClass.java:225-257;
    /// the port ABC has no SWF back-ref, so the
    /// exporter precomputes them here). Empty =
    /// no SWF (Java `abc.getSwf() == null`).
    pub embed_lines: HashMap<String, Vec<String>>,
    /// Heuristic local variable naming (port extension, no
    /// Java counterpart):
    /// when true, unnamed AS3 registers get
    /// heuristic names instead of `_loc{reg}_`.
    /// Default false = current output unchanged.
    pub heuristic_local_names: bool,
    /// Converted method-body cache (Java `MethodBody.convertedItems`
    /// reuse between the pre-pass and the print pass).
    pub method_cache: HashMap<MethodCacheKey, CachedMethodRef>,
    /// Parallel render seed (set only by the parallel batch).
    pub parallel_seed: Option<Arc<MethodRenderSeed>>,
    /// Position of this pack's ABC in the seed snapshot.
    pub abc_pos: usize,
    /// True during the `ScriptPack.convert` pre-pass: method-body
    /// conversions run for side effects only and skip printing.
    pub prepass: bool,
    /// Synthesized `[SWF(...)]` document-class line by
    /// raw class name (Java TraitClass.java:220,
    /// :711-744 reconstructs it from `abc.getSwf()`
    /// header data at print time; the port ABC has no
    /// SWF back-ref, so the exporter precomputes it
    /// here like `embed_lines`). Empty = no SWF.
    pub swf_metadata_lines: HashMap<String, String>,
    /// Dialect-side trait-conversion hooks (installed by
    /// the flash driver at conversion entry; `None` off
    /// that path).
    pub trait_convert_hooks: Option<Rc<dyn TraitConvertHooks>>,
}

impl Default for ConvertData {
    fn default() -> Self {
        Self::new()
    }
}

impl ConvertData {
    /// Constructs conversion data (Java constructor;
    /// see module doc for the deobfuscation default).
    #[must_use]
    pub fn new() -> Self {
        Self {
            deobfuscation_mode: 0,
            assigned_values: Vec::new(),
            this_has_default_to_primitive: false,
            ignore_frame_scripts: false,
            ignore_accessibility: false,
            ignored_instance_methods: HashSet::new(),
            ignored_instance_traits: HashSet::new(),
            restored_statement_filter: None,
            export_embed: false,
            export_embed_fla_mode: false,
            assets_dir: "/_assets/".to_string(),
            embed_lines: HashMap::new(),
            heuristic_local_names: false,
            method_cache: HashMap::new(),
            parallel_seed: None,
            abc_pos: 0,
            prepass: false,
            swf_metadata_lines: HashMap::new(),
            trait_convert_hooks: None,
        }
    }

    /// Installed trait-conversion hooks (the flash driver
    /// installs them at conversion entry).
    #[must_use]
    pub fn hooks(&self) -> Rc<dyn TraitConvertHooks> {
        match &self.trait_convert_hooks {
            Some(hooks) => hooks.clone(),
            None => panic!("trait convert hooks installed by the flash driver"),
        }
    }

    /// Cached converted method body, if already converted.
    #[must_use]
    pub fn cached_method(&self, key: &MethodCacheKey) -> Option<CachedMethodRef> {
        self.method_cache.get(key).cloned()
    }

    /// Stores a converted method body and returns the shared entry.
    pub fn store_method(&mut self, key: MethodCacheKey, cached: CachedMethod) -> CachedMethodRef {
        let shared = Rc::new(cached);
        self.method_cache.insert(key, shared.clone());
        shared
    }

    /// Assigned value for a trait key, if any (Java
    /// `assignedValues.get`).
    #[must_use]
    pub fn assigned_value(&self, key: &TraitKey) -> Option<&AssignedValueIr> {
        self.assigned_values
            .iter()
            .find(|(existing, _)| existing == key)
            .map(|(_, value)| value)
    }

    /// Whether a trait key has an assigned value
    /// (Java `assignedValues.containsKey`).
    #[must_use]
    pub fn has_assigned_value(&self, key: &TraitKey) -> bool {
        self.assigned_values
            .iter()
            .any(|(existing, _)| existing == key)
    }

    /// Inserts/replaces an assigned value keeping
    /// insertion order (Java `LinkedHashMap.put`).
    pub fn put_assigned_value(&mut self, key: TraitKey, value: AssignedValueIr) {
        if let Some(existing) = self
            .assigned_values
            .iter_mut()
            .find(|(existing_key, _)| *existing_key == key)
        {
            existing.1 = value;
        } else {
            self.assigned_values.push((key, value));
        }
    }

    /// Java `removeIgnoredMethodCalls`: removes direct
    /// no-arg `this` calls to ignored instance methods
    /// from the top-level item list.
    pub fn remove_ignored_method_calls(&self, abc: &Abc, class_index: i32, items: &mut Vec<Stmt>) {
        if self.ignored_instance_methods.is_empty() || class_index < 0 {
            return;
        }
        let constants = Avm2ConstantPool::new(Rc::new(abc.clone()));
        let mut names: HashSet<String> = HashSet::new();
        let Some(instance) = abc
            .instances
            .get(usize::try_from(class_index).unwrap_or(usize::MAX))
        else {
            return;
        };
        for trait_ in &instance.traits {
            // Method/getter/setter traits (tags 1/2/3)
            // whose method body is ignored.
            if matches!(trait_.tag(), 1..=3)
                && self
                    .ignored_instance_methods
                    .contains(&trait_.method_info())
            {
                let name_index = i32::try_from(trait_.name).unwrap_or(i32::MAX);
                names.insert(constants.multiname_get_name(
                    name_index,
                    &HashSet::new(),
                    &[],
                    false,
                    false,
                ));
            }
        }
        items.retain(|item| {
            let Stmt::Expr(e) = item else {
                return true;
            };
            // No-arg `this.<name>()` call forms (CallMethod
            // and Call over a member callee).
            let (is_this, method_name, argc) = match &e.kind {
                ExprKind::CallMethod {
                    receiver,
                    method,
                    args,
                } => (
                    matches!(receiver.kind, ExprKind::This { .. }),
                    Some(method.clone()),
                    args.len(),
                ),
                ExprKind::Call { callee, args, .. } => match &callee.kind {
                    ExprKind::Member {
                        base: Some(base),
                        eval_name,
                        ..
                    } => (
                        matches!(base.kind, ExprKind::This { .. }),
                        eval_name.clone(),
                        args.len(),
                    ),
                    _ => (false, None, args.len()),
                },
                _ => return true,
            };
            if !is_this || argc != 0 {
                return true;
            }
            let Some(method_name) = method_name else {
                return true;
            };
            !names.contains(method_name.as_ref())
        });
    }
}
