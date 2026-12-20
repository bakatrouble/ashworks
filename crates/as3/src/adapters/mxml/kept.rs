//! Kept-generated-sources writing (`-keep-generated-actionscript`)
//! and document-class derivation for the MXML adapter. Split from
//! `mxml/mod` for the 400-line layout.

use super::MxmlAdapter;

impl MxmlAdapter {
    /// `(package, class)` for `source_name`, relativized to the
    /// source-path roots when present (`DocumentInfo` semantics).
    pub(super) fn derive(&self, source_name: &str) -> (String, String) {
        match &self.source_path {
            Some(path) => {
                flex_prelink::mxml_class::derive_mxml_class_in(source_name, &path.directories)
            }
            None => flex_prelink::mxml_class::derive_mxml_class(source_name),
        }
    }

    /// Write the kept implementation + interface sources for one MXML
    /// unit (`ImplementationCompiler` / `InterfaceCompiler` write
    /// sites), when `-keep-generated-actionscript` is on.
    pub(super) fn write_kept(
        &self,
        package: &str,
        class: &str,
        text: &str,
        opts: &flex_mxml::r#gen::GenOptions,
        code: &str,
    ) {
        let Some(config) = &self.keep_generated else {
            return;
        };
        let main = flex_prelink::codegen::generated_name(package, class, "-generated.as");
        let _ = flex_prelink::codegen::maybe_keep_generated(config, &main, true, code);
        if let Ok(doc) = flex_mxml::parser::parse(text)
            && let Ok(interface) = flex_mxml::generate_interface(&doc, opts)
        {
            let name = flex_prelink::codegen::generated_name(package, class, "-interface.as");
            let _ = flex_prelink::codegen::maybe_keep_generated(config, &name, false, &interface);
        }
    }
}
