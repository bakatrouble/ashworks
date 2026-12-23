// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2/ActionScript2Classes.java`:
//! the index of ActionScript 2 built-in classes, parsed
//! from the `as2_classes.txt` resource by `initClasses`.
//!
//! Documented deviations:
//! - The resource is parsed at generation time into
//!   [`super::generated::classes_data`] tables (same rules;
//!   see that module); the registry is built lazily from
//!   them on first use (Java `initClasses`).
//! - Java returns the live internal maps; the port
//!   materializes fresh `Rc<dyn Trait>` traits per call
//!   (traits are immutable value objects upstream).
//! - `traitExists` upstream does NOT call `initClasses()`
//!   (it answers from whatever is initialized so far);
//!   preserved as written — it returns false before any
//!   other entry point initialized the registry.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use super::generated::classes_data::{CLASS_INHERITANCE, CLASS_TRAITS, TraitData};
use super::method::Method;
use super::trait_::Trait;
use super::variable::Variable;

/// Class traits in Java order: trait name + trait
/// (Java `Map<String, Trait>` materialized).
pub type ClassTraits = Vec<(String, Rc<dyn Trait>)>;

/// Built-in class registry entry point (Java
/// `ActionScript2Classes`, utility class with private
/// constructor).
pub struct ActionScript2Classes;

struct Registry {
    class_to_traits: HashMap<String, Vec<TraitData>>,
    class_inheritance: HashMap<String, Vec<String>>,
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

fn build_registry() -> Registry {
    let mut class_to_traits: HashMap<String, Vec<TraitData>> = HashMap::new();
    for (class_name, traits) in CLASS_TRAITS {
        // Java puts a fresh TreeMap per `class` line (later
        // duplicates overwrite); the generated table already
        // holds per-class rows sorted by name, duplicates
        // resolved.
        class_to_traits.insert((*class_name).to_string(), traits.to_vec());
    }
    let mut class_inheritance: HashMap<String, Vec<String>> = HashMap::new();
    for (class_name, parents) in CLASS_INHERITANCE {
        class_inheritance.insert(
            (*class_name).to_string(),
            parents.iter().map(|parent| (*parent).to_string()).collect(),
        );
    }
    Registry {
        class_to_traits,
        class_inheritance,
    }
}

/// Registry, initialized on first use (Java `initClasses`).
fn init_classes() -> &'static Registry {
    REGISTRY.get_or_init(build_registry)
}

fn trait_data_to_trait(class_name: &str, data: &TraitData) -> Rc<dyn Trait> {
    match data {
        TraitData::Method {
            is_static,
            name,
            return_type,
        } => Rc::new(Method::new(*is_static, name, return_type, class_name)),
        TraitData::Variable {
            is_static,
            name,
            type_,
        } => Rc::new(Variable::new(*is_static, name, type_, class_name)),
    }
}

impl ActionScript2Classes {
    /// Checks whether the trait exists in the class (Java
    /// `traitExists`; does not initialize the registry —
    /// see the module doc).
    #[must_use]
    pub fn trait_exists(class_name: &str, name: &str, with_inheritance: bool) -> bool {
        let Some(registry) = REGISTRY.get() else {
            return false;
        };
        let Some(traits) = registry.class_to_traits.get(class_name) else {
            return false;
        };
        if traits.iter().any(|trait_data| trait_data.name() == name) {
            return true;
        }
        if with_inheritance && let Some(parents) = registry.class_inheritance.get(class_name) {
            for parent_class_name in parents {
                if let Some(parent_traits) = registry.class_to_traits.get(parent_class_name)
                    && parent_traits
                        .iter()
                        .any(|trait_data| trait_data.name() == name)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Gets the class traits, `None` when the class does not
    /// exist (or is not built-in); entries in Java
    /// `LinkedHashMap` order (own traits sorted by name,
    /// then one inheritance level, names not already
    /// present).
    #[must_use]
    pub fn get_class_traits(class_name: &str, with_inheritance: bool) -> Option<ClassTraits> {
        let registry = init_classes();
        let traits = registry.class_to_traits.get(class_name)?;
        let mut result: ClassTraits = Vec::new();
        for trait_data in traits {
            result.push((
                trait_data.name().to_string(),
                trait_data_to_trait(class_name, trait_data),
            ));
        }
        if with_inheritance && let Some(parents) = registry.class_inheritance.get(class_name) {
            for parent_class_name in parents {
                if let Some(parent_traits) = registry.class_to_traits.get(parent_class_name) {
                    for trait_data in parent_traits {
                        let name = trait_data.name();
                        if !result.iter().any(|(existing, _)| existing == name) {
                            result.push((
                                name.to_string(),
                                trait_data_to_trait(parent_class_name, trait_data),
                            ));
                        }
                    }
                }
            }
        }
        Some(result)
    }

    /// Map of class name to trait lists (Java
    /// `getClassToTraits`; fresh materialization, see the
    /// module doc).
    #[must_use]
    pub fn get_class_to_traits() -> HashMap<String, ClassTraits> {
        let registry = init_classes();
        let mut result: HashMap<String, ClassTraits> = HashMap::new();
        for (class_name, traits) in &registry.class_to_traits {
            result.insert(
                class_name.clone(),
                traits
                    .iter()
                    .map(|trait_data| {
                        (
                            trait_data.name().to_string(),
                            trait_data_to_trait(class_name, trait_data),
                        )
                    })
                    .collect(),
            );
        }
        result
    }

    /// Map of class name to parent class names (Java
    /// `getClassInheritance`).
    #[must_use]
    pub fn get_class_inheritance() -> HashMap<String, Vec<String>> {
        init_classes().class_inheritance.clone()
    }
}
