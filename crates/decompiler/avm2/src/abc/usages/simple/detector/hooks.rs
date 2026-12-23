// SPDX-License-Identifier: LGPL-3.0-or-later
//! Walker hooks of the simple detector (Java
//! anonymous `ABCWalker` overrides in `detect()`,
//! ABCSimpleUsageDetector.java:319-520).

use std::fmt::Write as _;

use ash_abc_core::structured::{Abc, Trait};

use super::super::walker::{
    AbcWalker, HandleMetadataInfoInputs, HandleMethodInfoInputs, HandleTraitFunctionInputs,
    HandleTraitMethodGetterSetterInputs, HandleTraitSlotConstInputs, WalkType,
};
use super::expand::{
    handle_usage_method_info, handle_usage_multiname, handle_usage_namespace,
    handle_usage_value_kind,
};
use super::walk::DetectorWalker;
use super::{ItemKind, handle_usage};

impl AbcWalker for DetectorWalker<'_> {
    /// Java empty `handleScript` override
    /// (ABCSimpleUsageDetector.java:319-322).
    fn handle_script(&mut self, _abc: &Abc, _index: i32) {}

    /// Java `handleMetadataInfo` override
    /// (ABCSimpleUsageDetector.java:324-346). The
    /// description always starts with the script
    /// prefix upstream, even for orphan/Class walks;
    /// preserved as written.
    fn handle_metadata_info(&mut self, inputs: &HandleMetadataInfoInputs<'_>) {
        let abc = inputs.abc;
        let index = inputs.index;
        let script_index = inputs.script_index;
        let script_trait_index = inputs.script_trait_index;
        let trait_index = inputs.trait_index;
        let walk_type = inputs.walk_type;

        let mut description = format!("si{script_index}/traits/t{script_trait_index}");
        if walk_type == WalkType::Class && trait_index > -1 {
            let _ = write!(description, "/class_info/traits/t{trait_index}");
        } else if walk_type == WalkType::Instance && trait_index > -1 {
            let _ = write!(description, "/instance_info/traits/t{trait_index}");
        }
        let _ = write!(description, "/metadata/md{index}");

        if !handle_usage(self.state, ItemKind::MetadataInfo, index, &description) {
            return;
        }
        let Some(md) = usize::try_from(index)
            .ok()
            .and_then(|pos| abc.metadata.get(pos))
        else {
            return;
        };
        handle_usage(
            self.state,
            ItemKind::String,
            i32::try_from(md.name).unwrap_or(i32::MAX),
            &format!("{description}/name"),
        );
        for (i, key) in md.keys.iter().enumerate() {
            handle_usage(
                self.state,
                ItemKind::String,
                i32::try_from(*key).unwrap_or(i32::MAX),
                &format!("{description}/pairs/p{i}/key"),
            );
        }
        for (i, value) in md.values.iter().enumerate() {
            handle_usage(
                self.state,
                ItemKind::String,
                i32::try_from(*value).unwrap_or(i32::MAX),
                &format!("{description}/pairs/p{i}/value"),
            );
        }
    }

    /// Java `handleTraitClass` override
    /// (ABCSimpleUsageDetector.java:348-368; the
    /// cinit/iinit usages are commented out upstream).
    fn handle_trait_class(
        &mut self,
        abc: &Abc,
        trait_: &Trait,
        script_index: i32,
        script_trait_index: i32,
    ) {
        let description = format!("si{script_index}/traits/t{script_trait_index}");
        let class_index = i32::try_from(trait_.type_or_target).unwrap_or(-1);
        if !handle_usage(self.state, ItemKind::Class, class_index, &description) {
            return;
        }
        let Some(instance) = usize::try_from(class_index)
            .ok()
            .and_then(|pos| abc.instances.get(pos))
        else {
            return;
        };
        // Java checks (flags & CLASS_PROTECTEDNS) != 0
        // (InstanceInfo.java:104); has_protected_ns
        // mirrors the decoded bit in-tree.
        if instance.has_protected_ns {
            handle_usage_namespace(
                self.state,
                abc,
                i32::try_from(instance.protected_ns).unwrap_or(i32::MAX),
                &format!("{description}/instance_info/protected_ns"),
            );
        }
        handle_usage_multiname(
            self.state,
            abc,
            i32::try_from(instance.name).unwrap_or(i32::MAX),
            &format!("{description}/instance_info/name"),
        );
        handle_usage_multiname(
            self.state,
            abc,
            i32::try_from(instance.super_name).unwrap_or(i32::MAX),
            &format!("{description}/instance_info/super"),
        );
        for (i, interface) in instance.interfaces.iter().enumerate() {
            handle_usage_multiname(
                self.state,
                abc,
                i32::try_from(*interface).unwrap_or(i32::MAX),
                &format!("{description}/instance_info/interfaces/in{i}"),
            );
        }
    }

    /// Java `handleTraitMethodGetterSetter` override
    /// (ABCSimpleUsageDetector.java:370-373).
    fn handle_trait_method_getter_setter(
        &mut self,
        args: HandleTraitMethodGetterSetterInputs<'_, '_>,
    ) {
        let HandleTraitMethodGetterSetterInputs {
            abc,
            trait_,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            walk_type,
        } = args;
        handle_trait_method_base(HandleTraitMethodBaseInputs {
            usages: self.state,
            abc,
            trait_,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            walk_type,
        });
    }

    /// Java `handleTraitFunction` override
    /// (ABCSimpleUsageDetector.java:397-400).
    fn handle_trait_function(&mut self, args: HandleTraitFunctionInputs<'_, '_>) {
        let HandleTraitFunctionInputs {
            abc,
            trait_,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            walk_type,
        } = args;
        handle_trait_method_base(HandleTraitMethodBaseInputs {
            usages: self.state,
            abc,
            trait_,
            script_index,
            script_trait_index,
            class_index,
            trait_index,
            walk_type,
        });
    }

    /// Java `handleTraitSlotConst` override
    /// (ABCSimpleUsageDetector.java:435-470).
    fn handle_trait_slot_const(
        &mut self,
        walk_type: WalkType,
        call_stack: &[i32],
        inputs: &HandleTraitSlotConstInputs<'_>,
    ) {
        let abc = inputs.abc;
        let trait_ = inputs.trait_;
        let script_index = inputs.script_index;
        let script_trait_index = inputs.script_trait_index;
        let class_index = inputs.class_index;
        let trait_index = inputs.trait_index;
        let body_index = inputs.body_index;
        let body_trait_index = inputs.body_trait_index;

        let mut description = String::new();
        if call_stack.len() > 1 {
            if body_trait_index != -1 {
                let method_info = call_stack.last().copied().unwrap_or(-1);
                let _ = write!(
                    description,
                    "mi{method_info}/method_body/traits/t{body_trait_index}"
                );
            }
        } else if script_index > -1 {
            let _ = write!(description, "si{script_index}/traits/t{script_trait_index}");
            if walk_type == WalkType::Class && trait_index > -1 {
                let _ = write!(description, "/class_info/traits/t{trait_index}");
            } else if walk_type == WalkType::Instance && trait_index > -1 {
                let _ = write!(description, "/instance_info/traits/t{trait_index}");
            }
            if body_trait_index != -1 {
                let _ = write!(
                    description,
                    "/method_info/method_body/traits/t{body_trait_index}"
                );
            }
        } else if walk_type == WalkType::Class && trait_index > -1 {
            let _ = write!(
                description,
                "ci{class_index}/class_info/traits/t{trait_index}"
            );
        } else if walk_type == WalkType::Instance && trait_index > -1 {
            let _ = write!(
                description,
                "ii{class_index}/instance_info/traits/t{trait_index}"
            );
        } else if body_trait_index > -1 {
            let _ = write!(description, "mb{body_index}/traits/t{body_trait_index}");
        }

        handle_usage_multiname(
            self.state,
            abc,
            i32::try_from(trait_.name).unwrap_or(i32::MAX),
            &format!("{description}/name"),
        );
        handle_usage_multiname(
            self.state,
            abc,
            i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX),
            &format!("{description}/type"),
        );
        handle_usage_value_kind(
            self.state,
            abc,
            trait_.value_kind,
            i32::try_from(trait_.value).unwrap_or(i32::MAX),
            &format!("{description}/value_index"),
        );
    }

    /// Java `handleMethodInfo` override
    /// (ABCSimpleUsageDetector.java:472-520).
    fn handle_method_info(&mut self, call_stack: &[i32], inputs: &HandleMethodInfoInputs<'_>) {
        let abc = inputs.abc;
        let index = inputs.index;
        let script_index = inputs.script_index;
        let script_trait_index = inputs.script_trait_index;
        let class_index = inputs.class_index;
        let trait_index = inputs.trait_index;
        let walk_type = inputs.walk_type;
        let initializer = inputs.initializer;

        if call_stack.len() > 1 {
            // Anonymous submethod (Java
            // ABCSimpleUsageDetector.java:474-478).
            let prev_method = call_stack[call_stack.len() - 2];
            handle_usage_method_info(
                self.state,
                abc,
                index,
                &format!("mi{prev_method}/method_body/code"),
            );
            return;
        }
        if initializer {
            let description = match walk_type {
                WalkType::Class => {
                    if script_index == -1 {
                        format!("ci{class_index}/class_info/cinit")
                    } else {
                        format!("si{script_index}/traits/t{script_trait_index}/class_info/cinit")
                    }
                }
                WalkType::Instance => {
                    if script_index == -1 {
                        format!("ii{class_index}/instance_info/iinit")
                    } else {
                        format!("si{script_index}/traits/t{script_trait_index}/instance_info/iinit")
                    }
                }
                WalkType::Script => format!("si{script_index}/init"),
                // Java switch has no Orphan case; the
                // initializer arm still returns.
                WalkType::Orphan => String::new(),
            };
            if walk_type != WalkType::Orphan {
                handle_usage_method_info(self.state, abc, index, &description);
            }
            return;
        }

        let mut description = String::new();
        if script_index > -1 {
            let _ = write!(description, "si{script_index}/traits/t{script_trait_index}");
            if walk_type == WalkType::Class && trait_index > -1 {
                let _ = write!(description, "/class_info/traits/t{trait_index}");
            } else if walk_type == WalkType::Instance && trait_index > -1 {
                let _ = write!(description, "/instance_info/traits/t{trait_index}");
            }
        } else if walk_type == WalkType::Class && trait_index > -1 {
            let _ = write!(
                description,
                "ci{class_index}/class_info/traits/t{trait_index}"
            );
        } else if walk_type == WalkType::Instance && trait_index > -1 {
            let _ = write!(
                description,
                "ii{class_index}/instance_info/traits/t{trait_index}"
            );
        }
        description.push_str("/method_info");
        handle_usage_method_info(self.state, abc, index, &description);
    }
}

/// Arguments for [`handle_trait_method_base`].
struct HandleTraitMethodBaseInputs<'a> {
    pub usages: &'a mut super::UsagesMap,
    pub abc: &'a Abc,
    pub trait_: &'a Trait,
    pub script_index: i32,
    pub script_trait_index: i32,
    pub class_index: i32,
    pub trait_index: i32,
    pub walk_type: WalkType,
}

/// Shared trait-method description + name usage (Java
/// `handleTraitMethodBase`,
/// ABCSimpleUsageDetector.java:375-395; the
/// method-info usage is commented out upstream).
fn handle_trait_method_base(args: HandleTraitMethodBaseInputs) {
    let HandleTraitMethodBaseInputs {
        usages,
        abc,
        trait_,
        script_index,
        script_trait_index,
        class_index,
        trait_index,
        walk_type,
    } = args;
    let mut description = String::new();
    if script_index > -1 {
        let _ = write!(description, "si{script_index}/traits/t{script_trait_index}");
        if walk_type == WalkType::Class && trait_index > -1 {
            let _ = write!(description, "/class_info/traits/t{trait_index}");
        } else if walk_type == WalkType::Instance && trait_index > -1 {
            let _ = write!(description, "/instance_info/traits/t{trait_index}");
        }
    } else if walk_type == WalkType::Class && trait_index > -1 {
        let _ = write!(
            description,
            "ci{class_index}/class_info/traits/t{trait_index}"
        );
    } else if walk_type == WalkType::Instance && trait_index > -1 {
        let _ = write!(
            description,
            "ii{class_index}/instance_info/traits/t{trait_index}"
        );
    }
    handle_usage_multiname(
        usages,
        abc,
        i32::try_from(trait_.name).unwrap_or(i32::MAX),
        &format!("{description}/name"),
    );
}
