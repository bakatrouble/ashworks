// SPDX-License-Identifier: LGPL-3.0-or-later
//! Index building for `AbcIndexing` (Java
//! `addAbc` + `indexTraits`; see `super`
//! module doc for the split).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::AbcIndexing;
use super::index::TraitMapKind;
use super::multiname_type::{trait_call_return_type, trait_return_type};
use super::types::{
    ClassDefKey, ClassIndexRec, KIND_PACKAGE, PropertyDef, PropertyNsDef, TraitIndexRec,
    type_name_of,
};

/// Arguments for [`index_traits`].
struct IndexTraitsArgs<'a1, 'a2, 'a3> {
    pub abc: &'a1 Rc<Abc>,
    pub pool: &'a2 Avm2ConstantPool,
    pub abc_pos: usize,
    pub name_index: u32,
    pub traits: &'a3 [Trait],
    pub kind: TraitMapKind,
    pub script_index: i32,
}

impl AbcIndexing {
    /// Adds an ABC to the index (Java
    /// `addAbc`): script traits, classes with
    /// instance/static trait maps, then parent
    /// class linking. The ABC becomes selected.
    pub fn add_abc(&mut self, abc: Rc<Abc>) {
        let abc_pos = self.abcs.len();
        let pool = Avm2ConstantPool::new(abc.clone());
        let mut added_classes: Vec<usize> = Vec::new();

        for (script_pos, script) in abc.scripts.iter().enumerate() {
            let script_index = i32::try_from(script_pos).unwrap_or(i32::MAX);
            self.index_traits(&IndexTraitsArgs {
                abc: &abc,
                pool: &pool,
                abc_pos,
                name_index: 0,
                traits: &script.traits,
                kind: TraitMapKind::Script,
                script_index,
            });
            for trait_ in &script.traits {
                if trait_.tag() != 4 {
                    continue;
                }
                let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
                let (Some(instance), Some(class)) =
                    (abc.instances.get(class_pos), abc.classes.get(class_pos))
                else {
                    continue;
                };
                let name_index = i32::try_from(trait_.name).unwrap_or(0);
                let ns_kind = pool.namespace_kind(pool.multiname_namespace_index(name_index));
                let class_script_index = if ns_kind == KIND_PACKAGE {
                    None
                } else {
                    Some(script_index)
                };
                let type_name = type_name_of(&pool, instance.name);
                let key = ClassDefKey {
                    type_name: type_name.clone(),
                    abc_pos,
                    script_index: class_script_index,
                };
                self.classes.insert(
                    key,
                    ClassIndexRec {
                        index: class_pos,
                        abc_pos,
                        parent: None,
                        script_index: class_script_index,
                    },
                );
                added_classes.push(class_pos);
                self.index_traits(&IndexTraitsArgs {
                    abc: &abc,
                    pool: &pool,
                    abc_pos,
                    name_index: instance.name,
                    traits: &instance.traits,
                    kind: TraitMapKind::Instance,
                    script_index,
                });
                self.index_traits(&IndexTraitsArgs {
                    abc: &abc,
                    pool: &pool,
                    abc_pos,
                    name_index: instance.name,
                    traits: &class.traits,
                    kind: TraitMapKind::Class,
                    script_index,
                });
            }
        }

        for class_pos in added_classes {
            let Some(instance) = abc.instances.get(class_pos) else {
                continue;
            };
            if instance.super_name == 0 {
                continue;
            }
            let parent_name = type_name_of(&pool, instance.super_name);
            let parent_link = self
                .find_class(&parent_name, Some(abc_pos), None)
                .map(|rec| (rec.abc_pos, rec.index));
            if let Some(parent_link) = parent_link {
                let keys: Vec<ClassDefKey> = self
                    .classes
                    .iter()
                    .filter(|(_, rec)| rec.abc_pos == abc_pos && rec.index == class_pos)
                    .map(|(key, _)| key.clone())
                    .collect();
                for key in keys {
                    if let Some(rec) = self.classes.get_mut(&key) {
                        rec.parent = Some(parent_link);
                    }
                }
            }
        }

        self.abcs.push(abc);
        self.selected_pos = Some(abc_pos);
    }

    fn index_traits(&mut self, args: &IndexTraitsArgs<'_, '_, '_>) {
        let IndexTraitsArgs {
            abc,
            pool,
            abc_pos,
            name_index,
            traits,
            kind,
            script_index,
        } = *args;
        let parent_name = type_name_of(pool, name_index);
        for trait_ in traits {
            let prop_value = if trait_.tag() == 0 || trait_.tag() == 6 {
                Some((trait_.value, trait_.value_kind))
            } else {
                None
            };
            let record = TraitIndexRec {
                trait_: trait_.clone(),
                abc_pos,
                return_type: trait_return_type(pool, abc, trait_),
                call_return_type: trait_call_return_type(pool, abc, trait_),
                value: prop_value,
                obj_type_multiname: name_index,
                script_index,
            };
            let plain_name = pool.multiname_get_name(
                i32::try_from(trait_.name).unwrap_or(0),
                &HashSet::new(),
                &[],
                true,
                false,
            );
            let ns_index = pool.multiname_namespace_index(i32::try_from(trait_.name).unwrap_or(0));
            let ns_kind = if ns_index == 0 {
                -1
            } else {
                pool.namespace_kind(ns_index)
            };

            // Ambiguous map (Java first block).
            self.index_trait_ambiguous(kind, pool, &plain_name, &parent_name, ns_kind, &record);

            // PropertyDef map (instance/class only upstream).
            if kind != TraitMapKind::Script {
                let def = PropertyDef::new(
                    plain_name.clone(),
                    parent_name.clone(),
                    Some(abc_pos),
                    ns_index,
                    ns_kind,
                );
                match kind {
                    TraitMapKind::Instance => {
                        self.instance_properties.insert(def, record.clone());
                    }
                    TraitMapKind::Class => {
                        self.class_properties.insert(def, record.clone());
                    }
                    TraitMapKind::Script => {}
                }
            }

            // PropertyNsDef map.
            {
                let ns_name = if ns_index == 0 {
                    String::new()
                } else {
                    pool.namespace_name(ns_index).to_string()
                };
                let suffixed = pool.multiname_get_name(
                    i32::try_from(trait_.name).unwrap_or(0),
                    &HashSet::new(),
                    &[],
                    true,
                    true,
                );
                let ndp = PropertyNsDef::new(suffixed, ns_name, Some(abc_pos), ns_index, ns_kind);
                let map = match kind {
                    TraitMapKind::Script => &mut self.script_properties,
                    TraitMapKind::Instance => &mut self.instance_ns_properties,
                    TraitMapKind::Class => &mut self.class_ns_properties,
                };
                map.entry(ndp).or_insert_with(|| record.clone());
            }
        }
    }

    /// Ambiguous-map phase of [`Self::index_traits`] for one trait.
    fn index_trait_ambiguous(
        &mut self,
        kind: TraitMapKind,
        pool: &Avm2ConstantPool,
        plain_name: &str,
        parent_name: &str,
        ns_kind: i32,
        record: &TraitIndexRec,
    ) {
        let ambiguous = match kind {
            TraitMapKind::Script => &mut self.script_ambiguous,
            TraitMapKind::Instance => &mut self.instance_ambiguous,
            TraitMapKind::Class => &mut self.class_ambiguous,
        };
        let key = (plain_name.to_string(), parent_name.to_string());
        match ambiguous.get_mut(&key) {
            None => {
                ambiguous.insert(key, vec![record.clone()]);
            }
            Some(existing) => {
                let only_same = existing.iter().all(|prev| {
                    let prev_ns_index = pool
                        .multiname_namespace_index(i32::try_from(prev.trait_.name).unwrap_or(0));
                    let prev_kind = if prev_ns_index == 0 {
                        -1
                    } else {
                        pool.namespace_kind(prev_ns_index)
                    };
                    prev_kind == ns_kind
                });
                if !only_same {
                    existing.push(record.clone());
                }
            }
        }
    }
}
