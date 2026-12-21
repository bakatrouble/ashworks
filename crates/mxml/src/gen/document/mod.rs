//! Document walk: root wiring, Halo/Spark dispatch, declarations.

use crate::dom::{Document, Node};

use super::{Codegen, GenError};

mod collect;
mod declarations;
mod declarations_xml;
mod halo;
mod model_decl;
mod prepare;
mod root_placement;
mod spark_root;

pub use root_placement::{halo_root_is_declaration, no_default_root_errors, root_default_errors};

pub(crate) use collect::{is_flex_module_root, is_visual_root};

impl Codegen<'_> {
    pub(crate) fn emit_document(&mut self, doc: &Document) -> Result<(), GenError> {
        let Node::Application {
            tag,
            attributes,
            children,
        } = &doc.root
        else {
            // The parser only ever returns `Application` roots, so this is
            // defensive (mirrors `RootMustBeComponent` one level up).
            return Err(GenError::Unsupported {
                element: "(document)".to_string(),
                production: "parseApplication",
            });
        };
        let (_super_class, root_info, visual) =
            self.prepare_root(doc, tag, attributes, children)?;

        // Inline companions declare their host reference as a real
        // member (`DocumentNode.inlineDocumentNode`, `:81-84`), so
        // bindings rooted at `outerDocument` resolve like any id
        // member instead of falling out of the watcher slice.
        if let Some(outer) = self.opts.inline_outer.clone() {
            self.import(&outer);
            self.declare("outerDocument", &outer, false, false, tag.line)?;
        }

        // `DocumentBuilder.checkInvalidRootAttributes` (DocumentBuilder.java:1354-1376, called first in `analyze`).
        self.validation_errors
            .extend(super::builder_state::root_invalid_attr_errors(
                attributes, tag.line,
            ));

        // `rootPostProcess`/`generateLoaderInfo` (:1242-1273): user
        // `[Frame]` metadata suppresses generation (`FlexInit` fallback);
        // emitted ahead of collected metadata (`02_script_style`).
        // The whole post-process runs only for the root unit
        // (`unit.isRoot()` gate, `:201-204`, `MxmlDocument.getIsMain`
        // `MxmlDocument.java:170`): secondary documents (a sibling
        // `.mxml` superclass) carry no `[Frame]` lines and reference
        // no FlexInit/Styles companions.
        if self.opts.main_document {
            let frame_factory = root_info
                .as_ref()
                .and_then(|info| info.frame_factory_class.as_deref());
            self.metadata
                .extend(super::builder_state::frame_metadata_lines(
                    super::builder_dispatch::subtree_has_frame_metadata(&doc.root),
                    frame_factory,
                    &self.opts.class_name,
                ));
        }

        // `implements="A, B"` on the root (createDocumentInfo reads it).
        for attr in attributes {
            if attr.name == "implements" {
                for iface in attr
                    .value
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    self.import(iface);
                    self.interfaces.push(iface.to_string());
                }
            }
        }

        // Prefix map for `prefix|Type` CSS selectors: `@namespace`
        // declarations are authoritative; the root `xmlns` map seeds
        // attribute-only prefixes, element prefixes fill the gaps.
        self.seed_root_prefixes(&doc.prefix_ns);
        self.collect_prefixes(&doc.root);
        // State names are pre-scanned (not collected mid-walk) so
        // `includeIn`/`excludeFrom` on earlier siblings resolve even when
        // `<s:states>` comes later in document order.
        let declared = super::exprs::declared_states(children);
        for decl in &declared {
            if !decl.props.is_empty() {
                self.state_props.insert(
                    decl.name.clone(),
                    decl.props
                        .iter()
                        .map(|(k, v)| (k.clone(), super::genco_render::raw(v)))
                        .collect(),
                );
            }
            // `DocumentInfo.addStateGroup` (DocumentInfo.java:310-322).
            for group in &decl.groups {
                let idx = if let Some(idx) = self.state_groups.iter().position(|(g, _)| g == group)
                {
                    idx
                } else {
                    self.state_groups.push((group.clone(), Vec::new()));
                    self.state_groups.len() - 1
                };
                if !self.state_groups[idx].1.contains(&decl.name) {
                    self.state_groups[idx].1.push(decl.name.clone());
                }
            }
        }
        self.state_names = declared.into_iter().map(|d| d.name).collect();
        self.states_declared = !self.state_names.is_empty();
        // `StatesModel.setInitialState` (StatesModel.java:139-150)
        // defaults `currentState` to the first state only when the
        // root does not already carry the property (attribute or
        // property element).
        self.root_has_current_state = attributes.iter().any(|a| a.name == "currentState")
            || children.iter().any(|child| {
                matches!(child, Node::Component { tag, .. } if tag.local == "currentState" && Self::is_named_property(child))
            });
        // Class-level first (scripts/metadata hoisted from anywhere,
        // styles recorded for `_StylesInit`).
        self.collect_specials(children);
        self.check_states_elements(&doc.root);
        // Nested `State` content is a reference rejection (legacy
        // overrides syntax); fail loudly instead of commenting.
        self.reject_nested_states(children)?;
        // MXML 2006 `<mx:State>` overrides are component declarations:
        // build them before the root walk so their factories precede the
        // transitions in the support stream.
        self.collect_explicit_states(children)?;
        // Services at the document root belong in `<Declarations>`
        // (`DocumentBuilder.DocumentChildNodeHandler.languageNode` logs
        // `NestedDeclaration` for MXML 2009+ service nodes).
        Self::reject_root_services(children, self.is_2006)?;
        // Non-visual component children at the root are declarations
        // (`DocumentBuilder.defaultPropertyElement` /
        // `nestedDeclaration`): when the child type is not assignable
        // to the root default property (or its `Array` element type),
        // the reference logs `SingleRValueNestedDeclaration` /
        // `MultiRValueNestedDeclaration` (`DocumentBuilder.java:432,449`;
        // `compiler_en.properties:205-206`). Visual children
        // (`mx.core.IVisualElement`-assignable) are accepted as content.
        self.reject_root_nonvisual(children)?;
        if self.halo {
            self.emit_halo_root(attributes, children, tag.line)?;
        } else {
            self.emit_spark_root(attributes, children, tag.line, tag.end_line)?;
        }
        // Deferred reparents resolve against the finished document
        // (`MxmlDocument.postProcessStates`, MxmlDocument.java:956-964)
        // before the states array renders their AddItems overrides.
        self.process_reparents();
        // Orphan layers materialize last (`postProcessDesignLayers`,
        // DocumentBuilder.java:196-199,571-585).
        self.process_orphan_layers(&doc.root)?;
        // State factories + the `states` array come last: they reference
        // every state-specific child, which may appear anywhere above.
        self.finish_states();
        let _ = visual;
        Ok(())
    }
}
