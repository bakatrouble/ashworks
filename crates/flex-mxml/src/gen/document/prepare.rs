//! Root prelude of `emit_document` (split from `document/mod.rs`
//! for the 400-line cap): namespace/version checks, base-class
//! resolution, root state seeding, root-text diagnostics.

use crate::dom::{Attribute, Document, Node};

use super::super::Codegen;

impl Codegen<'_> {
    /// Root prelude of `emit_document`: namespace/version checks,
    /// base-class resolution, root state seeding, and the
    /// root-text diagnostics. Split for the function-length cap.
    pub(super) fn prepare_root(
        &mut self,
        doc: &Document,
        tag: &crate::dom::Tag,
        attributes: &[Attribute],
        children: &[Node],
    ) -> Result<(String, Option<super::super::model::ComponentInfo>, bool), super::super::GenError>
    {
        // `checkMxmlNamespace` (`InterfaceCompiler.java:667-678`) runs
        // in `parseMXML` before any base-class resolution.
        super::super::manifest::check_root_namespace(tag)?;
        let super_class =
            super::super::manifest::child_component_class(tag, self.opts.package_classes.as_ref())
                .ok_or_else(|| {
                    super::super::GenError::BaseClassNotFound {
                        class_name: self.opts.class_name.clone(),
                        // The reference prints the bare local name (`'UnitTester'`,
                        // never the `prefix:Name` or namespace form).
                        base_class_name: tag.local.clone(),
                    }
                })?;
        // Document version comes from the declared language
        // namespace, not the root tag namespace
        // (`MxmlScanner.startPrefixMapping` + `getLanguageVersion`,
        // MxmlScanner.java:575-593,947-959): a 2006 `fx:` binding
        // makes even a Spark-namespaced root a version-3 document.
        self.is_2006 = match &doc.language_namespace {
            Some(ns) => ns == super::super::names::MXML_2006,
            None => tag.namespace == super::super::names::MXML_2006,
        };
        self.language_ns = doc.language_namespace.clone().unwrap_or_default();
        self.is_fxg = tag.namespace == super::super::names::FXG_2008;
        self.import_superclass(&super_class);
        self.super_class = Some(super_class.clone());
        self.root_class.clone_from(&super_class);
        self.halo = super_class.starts_with("mx.");
        let root_info = self.component_info_for(&super_class);
        self.check_root_text_runs(
            &super_class,
            root_info.as_ref(),
            attributes,
            children,
            tag.line,
        );
        let visual = super::is_visual_root(&super_class, root_info.as_ref());
        self.root_short.clone_from(&tag.local);
        self.root_tag_n = self.next_num(&tag.local);
        Ok((super_class, root_info, visual))
    }
}
