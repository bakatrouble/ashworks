//! `GenOptions` for MXML generation (split from `mod` for the layout cap).

use super::{PackageClassCheck, RendererSource};

#[derive(Debug, Clone)]
pub struct GenOptions {
    pub package: String,
    pub class_name: String,
    pub source_path: String,
    /// Package-form child resolution (see [`PackageClassCheck`]); `None`
    /// keeps the reference's single-document rejection.
    pub package_classes: Option<PackageClassCheck>,
    /// Component type table for attribute validation (`None` keeps the
    /// unchecked spike behavior: every attribute lowers blindly).
    pub component_model: Option<std::sync::Arc<dyn super::model::ComponentModel>>,
    /// Absolute path of the MXML document for `@font-face` embed
    /// params (`_file`/`_resolvedSource` + the mangled-name hash).
    /// `None` keeps the legacy reduced embed params.
    pub embed_base: Option<String>,
    /// Source-text resolver for string-valued `itemRenderer` classes
    /// (`MyRenderer` → the MXML text on the source path).
    pub renderer_source: Option<RendererSource>,
    /// Companion renderer class: suppress ambient style-init scaffolding
    /// (the reference renderer classes don't emit it).
    pub renderer: bool,
    /// Inline-companion host class qname (`DocumentNode.
    /// inlineDocumentNode`): the generated class declares a real
    /// `outerDocument` member of this type (`None` for ordinary and
    /// named-renderer documents).
    pub inline_outer: Option<String>,
    /// The document is the compile target (`MxmlDocument.getIsMain()`),
    /// which gates `_StylesInit` for Flex applications.
    pub main_document: bool,
    /// Compiling against `airglobal.swc`
    /// (`CompilerConfiguration.getCompilingForAIR`): seeds the AIR-only
    /// implicit imports (`InterfaceCompiler.java:742,760`).
    pub compiling_for_air: bool,
}

impl GenOptions {
    #[must_use]
    pub fn new(package: &str, class_name: &str) -> Self {
        GenOptions {
            package: package.to_string(),
            class_name: class_name.to_string(),
            source_path: String::new(),
            package_classes: None,
            component_model: None,
            embed_base: None,
            renderer_source: None,
            renderer: false,
            inline_outer: None,
            main_document: true,
            compiling_for_air: false,
        }
    }

    /// Mark a secondary MXML document (not the compile target).
    #[must_use]
    pub fn with_secondary_document(mut self) -> Self {
        self.main_document = false;
        self
    }

    /// Set the absolute document path used for `@font-face` embed
    /// params and the embed-name hash suffix.
    #[must_use]
    pub fn with_embed_base(mut self, path: &str) -> Self {
        self.embed_base = Some(path.to_string());
        self
    }

    /// Let package-form child tags resolve through `check`.
    #[must_use]
    pub fn with_package_classes(mut self, check: PackageClassCheck) -> Self {
        self.package_classes = Some(check);
        self
    }

    /// Set the `Source:` header line in the generated class file.
    #[must_use]
    pub fn with_source(mut self, source_path: &str) -> Self {
        self.source_path = source_path.to_string();
        self
    }

    /// Mark the compile as targeting AIR (airglobal on the external
    /// path): seeds the AIR-only implicit imports.
    #[must_use]
    pub fn with_compiling_for_air(mut self, air: bool) -> Self {
        self.compiling_for_air = air;
        self
    }
}
