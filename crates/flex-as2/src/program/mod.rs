//! Program assembly: script/class loading, HIR optimization.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/program.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): crate-local imports;
//! parsing goes through `parser::parse_tokens` (structured
//! diagnostics reach `ErrorSet` as `ParsingError`s); the `.pcode`
//! text loader and `Program::compile`/`CompiledProgram::to_swf`
//! are NOT ported yet — codegen lands in the next slice (the
//! `custom_pcodes` field is kept, always empty, for shape parity).

use crate::error::{Error, ErrorSet};
use crate::hir;
use crate::hir::optimize_virtual_properties::optimize_virtual_properties;
use crate::hir::register_promoter::promote_variables_to_registers;
use crate::hir::scope::Scope;
use crate::pcode::Actions;
use crate::provider::SourceProvider;
use crate::resolver::type_path_to_file_path;
use crate::sources::SourceSet;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SwfOptions {
    pub(crate) frame_rate: f32,
    pub(crate) stage_x_min: f64,
    pub(crate) stage_y_min: f64,
    pub(crate) stage_x_max: f64,
    pub(crate) stage_y_max: f64,
    pub(crate) use_network_sandbox: bool,
}

impl Default for SwfOptions {
    fn default() -> Self {
        Self {
            frame_rate: 24.0,
            stage_x_min: 0.0,
            stage_y_min: 0.0,
            stage_x_max: 100.0,
            stage_y_max: 100.0,
            use_network_sandbox: false,
        }
    }
}

impl SwfOptions {
    #[must_use]
    pub fn with_frame_rate(mut self, frame_rate: f32) -> Self {
        self.frame_rate = frame_rate;
        self
    }

    #[expect(
        clippy::similar_names,
        reason = "stage rectangle field names mirror upstream SwfOptions"
    )]
    #[must_use]
    pub fn with_stage_size(
        mut self,
        stage_x_min: f64,
        stage_y_min: f64,
        stage_x_max: f64,
        stage_y_max: f64,
    ) -> Self {
        self.stage_x_min = stage_x_min;
        self.stage_y_min = stage_y_min;
        self.stage_x_max = stage_x_max;
        self.stage_y_max = stage_y_max;
        self
    }

    #[must_use]
    pub fn with_network_sandbox(mut self, use_network_sandbox: bool) -> Self {
        self.use_network_sandbox = use_network_sandbox;
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CompileOptions {
    pub(crate) swf_version: u8,
    pub(crate) optimizations: OptimizationOptions,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            swf_version: 15,
            optimizations: OptimizationOptions::full(),
        }
    }
}

impl CompileOptions {
    #[must_use]
    pub fn with_swf_version(mut self, swf_version: u8) -> Self {
        self.swf_version = swf_version;
        self
    }

    #[must_use]
    pub fn with_optimizations(mut self, optimizations: OptimizationOptions) -> Self {
        self.optimizations = optimizations;
        self
    }
}

#[derive(Debug, Serialize)]
pub struct Program {
    pub(crate) initial_script: Vec<hir::StatementKind>,
    pub(crate) interfaces: Vec<hir::Interface>,
    pub(crate) classes: Vec<hir::Class>,
    pub(crate) custom_pcodes: Vec<Actions>,
    pub(crate) compile_options: CompileOptions,
}

impl Program {
    pub(crate) fn optimize(&mut self) {
        optimize_virtual_properties(self);
        if self
            .compile_options
            .optimizations
            .promote_variables_to_registers
            && self.compile_options.swf_version >= 7
        {
            promote_variables_to_registers(self);
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OptimizationOptions {
    fold_constants: bool,
    promote_variables_to_registers: bool,
}

impl OptimizationOptions {
    #[must_use]
    pub fn full() -> Self {
        Self {
            fold_constants: true,
            promote_variables_to_registers: true,
        }
    }

    #[must_use]
    pub fn none() -> Self {
        Self {
            fold_constants: false,
            promote_variables_to_registers: false,
        }
    }

    #[must_use]
    pub fn with_fold_constants(mut self, fold_constants: bool) -> Self {
        self.fold_constants = fold_constants;
        self
    }

    #[must_use]
    pub fn fold_constants(&self) -> bool {
        self.fold_constants
    }

    #[must_use]
    pub fn with_promote_variables_to_registers(
        mut self,
        promote_variables_to_registers: bool,
    ) -> Self {
        self.promote_variables_to_registers = promote_variables_to_registers;
        self
    }

    #[must_use]
    pub fn promote_variables_to_registers(&self) -> bool {
        self.promote_variables_to_registers
    }
}

mod load;
use self::load::{call_main_method, load_actionscript};

pub struct ProgramBuilder<P> {
    provider: P,
    scripts: Vec<String>,
    classes: Vec<String>,
    compile_options: CompileOptions,
}

impl<P> ProgramBuilder<P> {
    pub fn add_script(&mut self, path: &str) {
        self.scripts.push(path.to_owned());
    }

    pub fn add_class(&mut self, path: &str) {
        self.classes.push(path.to_owned());
    }

    #[must_use]
    pub fn with_compile_options(mut self, compile_options: CompileOptions) -> Self {
        self.compile_options = compile_options;
        self
    }
}

impl<P: SourceProvider> ProgramBuilder<P> {
    pub fn new(provider: P) -> Self {
        Self {
            provider,
            scripts: vec![],
            classes: vec![],
            compile_options: CompileOptions::default(),
        }
    }

    pub fn build(self) -> Result<Program, Error> {
        let mut root_scope = Scope::default();
        let mut initial_script = vec![];
        let mut interfaces = vec![];
        let mut classes = vec![];
        let mut errors = ErrorSet::new();
        let mut loaded_classes = self.classes.iter().cloned().collect();
        let mut pending_classes = self.classes;
        let custom_pcodes = vec![];
        let known_script_paths = self.scripts.iter().cloned().collect();
        let mut source_set = SourceSet::new();

        for path in self.scripts {
            if let Some(document) = load_actionscript(
                &self.provider,
                &mut errors,
                &mut loaded_classes,
                &mut pending_classes,
                &path,
                "",
                true,
                &known_script_paths,
                &self.compile_options,
                &mut source_set,
            ) && let hir::Document::Script { statements, scope } = document
            {
                root_scope.defined_variables.extend(scope.defined_variables);
                root_scope
                    .referenced_variables
                    .extend(scope.referenced_variables);
                root_scope.could_reference_anything |= scope.could_reference_anything;
                initial_script.extend(statements);
            }
        }

        let mut entry_point_class = vec![];

        while let Some(type_name) = pending_classes.pop() {
            let filename = type_path_to_file_path(&type_name);
            if let Some(document) = load_actionscript(
                &self.provider,
                &mut errors,
                &mut loaded_classes,
                &mut pending_classes,
                &filename,
                &type_name,
                false,
                &known_script_paths,
                &self.compile_options,
                &mut source_set,
            ) {
                match document {
                    hir::Document::Interface(interface) => {
                        interfaces.push(interface);
                    }
                    hir::Document::Class(class) => {
                        if let Some(main) = class.functions.get("main")
                            && main.is_static
                        {
                            entry_point_class.push(class.name.clone());
                        }
                        classes.push(*class);
                    }
                    _ => {}
                }
            }
        }

        match entry_point_class.len() {
            0 => {} // It's fine to have no entry point... even if it _may_ not entirely make sense :D
            1 => {
                if let Some(first) = entry_point_class.first() {
                    initial_script.push(call_main_method(first));
                }
            }
            _ => errors.add_misc_error(format!(
                "Conflicting entry points found on classes: {}",
                entry_point_class.join(", ")
            )),
        }

        errors.error_unless_empty(&source_set)?;

        let mut program = Program {
            initial_script,
            interfaces,
            classes,
            custom_pcodes,
            compile_options: self.compile_options,
        };
        program.optimize();
        Ok(program)
    }
}
