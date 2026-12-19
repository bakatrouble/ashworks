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

mod load;
mod options;

pub use self::options::{CompileOptions, OptimizationOptions, SwfOptions};

use self::load::{call_main_method, load_actionscript};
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
            .promote_variables_to_registers()
            && self.compile_options.swf_version >= 7
        {
            promote_variables_to_registers(self);
        }
    }
    /// Lower HIR to pcode actions (upstream `Program::compile`).
    ///
    /// Deviation (FLEX-324): returns `Err` when the program
    /// contains an inline `@PCode` statement — the `.pcode` text
    /// format is not ported (internal Action IR only), so such
    /// programs are rejected loudly instead of being assembled.
    pub fn compile(mut self) -> Result<CompiledProgram, Error> {
        struct InlinePcodeFinder(bool);
        impl crate::hir::visitor::MutVisitor for InlinePcodeFinder {
            fn visit_statement(&mut self, statement: &mut hir::StatementKind) {
                if matches!(statement, hir::StatementKind::InlinePCode(_)) {
                    self.0 = true;
                }
                crate::hir::visitor::walk_statement(self, statement);
            }

            fn visit_function(&mut self, function: &mut hir::Function) {
                // The default `visit_function` walks bodies via
                // the free `walk_statement`, bypassing our
                // override — route through `visit_statement`.
                for statement in &mut function.body {
                    self.visit_statement(statement);
                }
            }
        }
        let mut finder = InlinePcodeFinder(false);
        crate::hir::visitor::walk_program(&mut finder, &mut self);
        if finder.0 {
            return Err(Error::from_diagnostics(vec![crate::diag::Diagnostic {
                file: None,
                line: None,
                column: None,
                severity: crate::diag::Severity::Error,
                message: "inline @PCode is not supported: the .pcode text format is not ported"
                    .to_string(),
                code: Some("flex-as2.codegen".to_string()),
                span: None,
            }]));
        }
        let initializer = if self.initial_script.is_empty() {
            None
        } else {
            Some(crate::codegen::script_to_actions(&self.initial_script))
        };
        let mut extra_modules = vec![];
        for interface in self.interfaces.into_iter().rev() {
            let actions = crate::codegen::interface_to_actions(&interface);
            extra_modules.push((interface.name, actions));
        }
        for class in self.classes.into_iter().rev() {
            let actions = crate::codegen::class_to_actions(&self.compile_options, &class);
            extra_modules.push((class.name, actions));
        }
        Ok(CompiledProgram {
            initializer,
            extra_modules,
            compile_options: self.compile_options,
            custom_pcodes: self.custom_pcodes,
        })
    }
}

/// HIR lowered to pcode action streams, ready for SWF emission
/// (upstream `CompiledProgram`).
#[derive(Debug, serde::Serialize)]
pub struct CompiledProgram {
    pub(crate) initializer: Option<Actions>,
    pub(crate) extra_modules: Vec<(String, Actions)>,
    pub(crate) compile_options: CompileOptions,
    pub(crate) custom_pcodes: Vec<Actions>,
}

impl CompiledProgram {
    /// The initial script's actions, when the program has one.
    #[must_use]
    pub fn initializer(&self) -> &Option<Actions> {
        &self.initializer
    }

    /// Per-class/interface modules (`__Packages.<name>` sprites).
    #[must_use]
    pub fn extra_modules(&self) -> &[(String, Actions)] {
        &self.extra_modules
    }

    /// Emit a standalone SWF for this program.
    ///
    /// # Errors
    /// Returns [`crate::swf_emit::SwfError`] when action encoding
    /// or tag writing fails.
    pub fn to_swf(&self, swf_options: &SwfOptions) -> Result<Vec<u8>, crate::swf_emit::SwfError> {
        crate::swf_emit::pcode_to_swf(self, swf_options)
    }
}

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
