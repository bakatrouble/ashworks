//! Program-wide type/field definitions derived from HIR classes.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/definitions.rs`,
//! commit `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): crate-local imports.

use crate::Program;
use crate::hir::Class;
use indexmap::IndexMap;
use std::collections::HashMap;

pub struct FieldDefinition {
    pub name: String,
    pub type_name: Option<String>,
    pub is_virtual: bool,
}

pub struct ClassDefinition {
    pub extends: Option<String>,
    pub fields: HashMap<String, FieldDefinition>,
}

impl From<&Class> for ClassDefinition {
    fn from(value: &Class) -> Self {
        let mut fields = HashMap::new();
        for (field_name, field) in &value.fields {
            fields.insert(
                field_name.clone(),
                FieldDefinition {
                    name: field_name.clone(),
                    type_name: field.type_name.clone().map(|v| v.value),
                    is_virtual: false,
                },
            );
        }
        for (field_name, _field) in &value.virtual_properties {
            fields.insert(
                field_name.clone(),
                FieldDefinition {
                    name: field_name.clone(),
                    type_name: None,
                    is_virtual: true,
                },
            );
        }
        ClassDefinition {
            extends: value.extends.clone(),
            fields,
        }
    }
}

pub enum TypeDefinition {
    Class(ClassDefinition),
}

pub struct ProgramDefinition {
    pub types: IndexMap<String, TypeDefinition>,
}

impl From<&Program> for ProgramDefinition {
    fn from(program: &Program) -> Self {
        let mut result = Self {
            types: IndexMap::default(),
        };

        for class_def in &program.classes {
            result.types.insert(
                class_def.name.clone(),
                TypeDefinition::Class(ClassDefinition::from(class_def)),
            );
        }

        result
    }
}

impl ProgramDefinition {
    pub fn get_field<'a>(
        &'a self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&'a FieldDefinition> {
        let mut current_type = Some(type_name);
        while let Some(type_name) = current_type {
            if let Some(type_def) = self.types.get(type_name)
                && let TypeDefinition::Class(class_def) = type_def
            {
                if let Some(field) = class_def.fields.get(field_name) {
                    return Some(field);
                }
                current_type = class_def.extends.as_deref();
                continue;
            }
            current_type = None;
        }
        None
    }
}
