//! Setter-time and `validate()`-time checks, in reference order.
//!
//! Setter validations run at buffer commit in introspection order
//! (`cfgExamplesPath`/`cfgPackageDescriptionFile`,
//! `ASDocConfiguration.java:222-230,453-461`) and carry the
//! `command line` source. `validate()` (`ASDocConfiguration
//! .java:57-106`) then checks the templates directory
//! (`NotDirectory`, no source), the output path (`NotDirectory`,
//! no source), `NoASDocInputs` and `BadExcludeDependencies` (both
//! no-source, `ConfigurationException.java:536-555`).
//!
//! One ordering divergence: the reference `mkdirs()` the output
//! before the input checks; this port checks first and creates
//! directories only when writing outputs (hermetic test runs must
//! not litter the working directory on error paths).

use std::path::Path;

use crate::asdoc::args::AsdocArgs;

impl AsdocArgs {
    /// First reference-shaped error line (without the help suffix),
    /// or `None` when the invocation may proceed.
    #[must_use]
    pub fn validation_error(&self) -> Option<String> {
        // Setter-time (commit): examples-path must be a directory.
        if let Some(path) = &self.examples_path
            && !Path::new(path).is_dir()
        {
            return Some(format!("command line: Error: '{path}' is not a directory"));
        }
        // Setter-time (commit): package-description-file must be a file.
        if let Some(path) = &self.package_description_file
            && !Path::new(path).is_file()
        {
            return Some(format!("command line: Error: '{path}' is not a file"));
        }
        // validate(): an explicitly given templates path must be a
        // directory. (The default `${flexlib}/asdoc/templates` is
        // not required here: template rendering is deferred and
        // hermetic runs have no framework tree — documented gap.)
        if let Some(path) = &self.templates_path
            && !Path::new(path).is_dir()
        {
            return Some(format!("Error: '{path}' is not a directory"));
        }
        // validate(): output must not be an existing non-directory.
        let output = self.output_dir();
        let output_path = Path::new(output);
        if output_path.exists() && !output_path.is_dir() {
            return Some(format!("Error: '{output}' is not a directory"));
        }
        // validate(): an input set is required.
        if self.doc_sources.is_empty()
            && self.doc_classes.is_empty()
            && self.doc_namespaces.is_empty()
        {
            return Some(
                "Error: must specify doc-sources, doc-classes, or doc-namespaces.".to_string(),
            );
        }
        // validate(): exclude-dependencies cannot combine with doc-sources.
        if !self.doc_sources.is_empty() && self.exclude_dependencies {
            return Some(
                "Error: exclude-dependencies can not be used with doc-sources.".to_string(),
            );
        }
        None
    }
}
