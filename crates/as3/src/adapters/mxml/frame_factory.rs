//! `[Frame(factoryClass)]` harvest for loader-root decisions
//! (`TypeTable.getLoaderClass`, TypeTable.java:654-664).

use super::super::mxml_model;
use flex_resolve::{CompilationUnit, SymbolTable};

impl super::MxmlAdapter {
    pub(super) fn record_frame_factory(
        &self,
        doc: &flex_mxml::dom::Document,
        unit: &mut CompilationUnit,
        symbols: &SymbolTable,
    ) {
        let root_class = match &doc.root {
            flex_mxml::dom::Node::Application { tag, .. } => {
                // `NameMappings.resolveClassName` (`InterfaceCompiler.
                // java:701-709`): package-form and bare-`*` namespaces
                // concatenate without a manifest row, framework
                // namespaces read the table — the same name the
                // generator resolves the superclass to.
                flex_resolve::resolve::component_qname(
                    &tag.namespace,
                    &tag.local,
                    &flex_resolve::resolve::NamespaceManifests::default(),
                )
                .or_else(|| flex_mxml::r#gen::resolve_tag_class(tag, None))
            }
            _ => None,
        };
        let factory = root_class.as_ref().and_then(|root_class| {
            mxml_model::shared_model(unit)
                .and_then(|model| model.component_info(root_class))
                .and_then(|info| info.frame_factory_class)
                .or_else(|| {
                    // No SWC census row (source-defined superclass):
                    // scrape the definition source's own `[Frame]`
                    // metadata, as the type table would read it.
                    let tables = flex_resolve::resolve::AbcMemberTables::new(
                        symbols.snapshot_arc(),
                        &self.abc,
                    );
                    let (location, _) = tables.owner_def(root_class)?;
                    let text = std::fs::read_to_string(&location).ok()?;
                    flex_prelink::codegen::scrape_frame_factory_class(&text)
                })
        });
        unit.context
            .set("mxml.frame_factory", factory.unwrap_or_default());
    }
}
