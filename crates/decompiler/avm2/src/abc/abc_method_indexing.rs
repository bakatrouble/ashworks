// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.ABCMethodIndexing`
//! over in-tree `ash_abc_core::structured::Abc` records.
//!
//! Documented deviations:
//! - Java keys the body map by `MethodInfo` object
//!   identity; the port keys by method index (the
//!   in-tree identity), keeping Java's last-wins
//!   overwrite for duplicate method bodies.
//! - `findMethodTraits` takes the script index and
//!   trait indices directly (Java `ScriptPack`
//!   fields `scriptIndex`/`traitIndices`).
//! - Out-of-range body/script/trait indices yield
//!   empty results instead of Java's exceptions.

use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

/// ABC method indexing (Java `ABCMethodIndexing`).
#[derive(Debug, Clone)]
pub struct AbcMethodIndexing {
    abc: Rc<Abc>,
    body_idx_from_method: HashMap<usize, usize>,
}

impl AbcMethodIndexing {
    /// Constructs the indexing (Java constructor).
    #[must_use]
    pub fn new(abc: &Rc<Abc>) -> Self {
        let mut indexing = Self {
            abc: abc.clone(),
            body_idx_from_method: HashMap::new(),
        };
        indexing.create_body_idx_from_method_idx_map(abc);
        indexing
    }

    /// Rebuilds the body map from an ABC (Java
    /// `createBodyIdxFromMethodIdxMap`).
    pub fn create_body_idx_from_method_idx_map(&mut self, abc: &Rc<Abc>) {
        let mut map: HashMap<usize, usize> = HashMap::with_capacity(abc.bodies.len());
        for (index, body) in abc.bodies.iter().enumerate() {
            // Java map.put overwrites: last body wins.
            map.insert(usize::try_from(body.method).unwrap_or(usize::MAX), index);
        }
        self.body_idx_from_method = map;
    }

    /// Method body index for a method info index
    /// (Java `findMethodBodyIndex(int)`; `-1` when
    /// out of range or no body found).
    #[must_use]
    pub fn find_method_body_index(&self, method_info: usize) -> i32 {
        if method_info >= self.abc.methods.len() {
            return -1;
        }
        self.body_idx_from_method
            .get(&method_info)
            .map_or(-1, |pos| i32::try_from(*pos).unwrap_or(i32::MAX))
    }

    /// Method body for a method info index (Java
    /// `findMethodBody(int)`).
    #[must_use]
    pub fn find_method_body(&self, method_info: usize) -> Option<&MethodBody> {
        let found = self.find_method_body_index(method_info);
        if found < 0 {
            return None;
        }
        self.abc.bodies.get(usize::try_from(found).ok()?)
    }

    /// Traits bound to a method body (Java
    /// `findMethodTraits(ScriptPack, int)` over the
    /// pack's script traits).
    #[must_use]
    pub fn find_method_traits(
        &self,
        script_index: usize,
        trait_indices: &[usize],
        body_index: usize,
    ) -> Vec<Trait> {
        let mut result = Vec::new();
        let Some(body) = self.abc.bodies.get(body_index) else {
            return result;
        };
        let method_info = body.method;
        let Some(script) = self.abc.scripts.get(script_index) else {
            return result;
        };
        for trait_index in trait_indices {
            let Some(trait_) = script.traits.get(*trait_index) else {
                continue;
            };
            self.find_traits(trait_, method_info, &mut result);
        }
        result
    }

    /// Recursive trait search (Java `findTraits`).
    fn find_traits(&self, trait_: &Trait, method_info: u32, result: &mut Vec<Trait>) {
        match trait_.tag() {
            // TraitFunction / TraitMethodGetterSetter
            // (method, getter, setter tags 1-3).
            1..=3 | 5 => {
                if trait_.method_info() == method_info {
                    result.push(trait_.clone());
                }
            }
            // TraitClass: descend into instance and
            // static traits.
            4 => {
                let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
                if let Some(instance) = self.abc.instances.get(class_pos) {
                    for nested in &instance.traits {
                        self.find_traits(nested, method_info, result);
                    }
                }
                if let Some(class) = self.abc.classes.get(class_pos) {
                    for nested in &class.traits {
                        self.find_traits(nested, method_info, result);
                    }
                }
            }
            // TraitSlotConst and others: no match.
            _ => {}
        }
    }
}
