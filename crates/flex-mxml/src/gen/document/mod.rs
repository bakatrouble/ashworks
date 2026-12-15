//! Document walk: root wiring, Halo/Spark dispatch, declarations.

use crate::dom::{Attribute, Document, Node};

use super::exprs::attr_value;
use super::manifest::{check_root_namespace, component_class};
use super::{Codegen, GenError};

mod collect;
mod declarations;
mod halo;
mod model_decl;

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
        // `checkMxmlNamespace` (`InterfaceCompiler.java:667-678`) runs
        // in `parseMXML` before any base-class resolution.
        check_root_namespace(tag)?;
        let super_class = component_class(tag).ok_or_else(|| GenError::BaseClassNotFound {
            class_name: self.opts.class_name.clone(),
            // The reference prints the bare local name (`'UnitTester'`,
            // never the `prefix:Name` or namespace form).
            base_class_name: tag.local.clone(),
        })?;
        // Document version comes from the declared language
        // namespace, not the root tag namespace
        // (`MxmlScanner.startPrefixMapping` + `getLanguageVersion`,
        // MxmlScanner.java:575-593,947-959): a 2006 `fx:` binding
        // makes even a Spark-namespaced root a version-3 document.
        self.is_2006 = match &doc.language_namespace {
            Some(ns) => ns == super::names::MXML_2006,
            None => tag.namespace == super::names::MXML_2006,
        };
        self.language_ns = doc.language_namespace.clone().unwrap_or_default();
        self.is_fxg = tag.namespace == super::names::FXG_2008;
        self.import(&super_class);
        self.super_class = Some(super_class.clone());
        self.root_class.clone_from(&super_class);
        self.halo = super_class.starts_with("mx.");
        let root_info = self.component_info_for(&super_class);
        let visual = is_visual_root(&super_class, root_info.as_ref());
        self.root_short.clone_from(&tag.local);
        self.root_tag_n = self.next_num(&tag.local);

        // `DocumentBuilder.checkInvalidRootAttributes`
        // (DocumentBuilder.java:1354-1376, called first in `analyze`).
        self.validation_errors
            .extend(super::builder_state::root_invalid_attr_errors(
                attributes, tag.line,
            ));

        // `rootPostProcess`/`generateLoaderInfo` (:1242-1273): user
        // `[Frame]` metadata suppresses generation (`FlexInit` fallback);
        // emitted ahead of collected metadata (`02_script_style`).
        let frame_factory = root_info
            .as_ref()
            .and_then(|info| info.frame_factory_class.as_deref());
        self.metadata
            .extend(super::builder_state::frame_metadata_lines(
                super::builder_dispatch::subtree_has_frame_metadata(&doc.root),
                frame_factory,
                &self.opts.class_name,
            ));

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
                self.state_props
                    .insert(decl.name.clone(), decl.props.clone());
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
        Self::reject_nested_states(children)?;
        // MXML 2006 `<mx:State>` overrides are component declarations:
        // build them before the root walk so their factories precede the
        // transitions in the support stream.
        self.collect_explicit_states(children)?;
        // Services at the document root belong in `<Declarations>`
        // (`DocumentBuilder.DocumentChildNodeHandler.languageNode` logs
        // `NestedDeclaration` for MXML 2009+ service nodes).
        Self::reject_root_services(children, self.is_2006)?;
        if self.halo {
            self.emit_halo_root(attributes, children, tag.line)?;
        } else {
            self.emit_spark_root(attributes, children, tag.line)?;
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

    /// Spark root: declarations first (numbered in document order, emitted
    /// sorted by id), then root attributes and content.
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::match_same_arms,
        reason = "mirrors the reference root emitter (declarations, named props, content walk); the guard arm cannot merge without changing semantics, and splitting would obscure the port"
    )]
    fn emit_spark_root(
        &mut self,
        attributes: &[Attribute],
        children: &[Node],
        root_line: u32,
    ) -> Result<(), GenError> {
        for fc in super::flatten(children) {
            if let Node::Declarations { children } = fc.node {
                for decl in super::flatten(children) {
                    self.build_declaration(decl.node, &decl.chain)?;
                }
            }
        }
        self.collect_root_state_overrides(attributes);
        for attr in attributes {
            if self.is_state_specific_attr(&attr.name) {
                continue;
            }
            self.root_attr("this", attr, root_line);
        }
        // Named property values first (the builder buffers default
        // content last), then default content: both numbering and
        // definition order follow this split.
        let mut named: Vec<String> = Vec::new();
        for fc in super::flatten(children) {
            let child = fc.node;
            match child {
                Node::Component { .. } if Self::is_named_property(child) => {
                    if let Node::Component {
                        tag,
                        children: states_children,
                        ..
                    } = child
                        && tag.local == "states"
                    {
                        // The `states` property value is built as a
                        // synthetic `Array` model like any other
                        // implicit array (`OkCoerceToArray`,
                        // AbstractBuilder.java:949-955), consuming one
                        // `ArrayN` number (`MxmlDocument.ensureId`,
                        // MxmlDocument.java:807-835) even though
                        // `StatesGenerator` renders the array directly.
                        // The explicit-override (2006) path builds
                        // states as ordinary components instead and
                        // is left untouched.
                        if self.explicit_states.is_none()
                            && states_children
                                .iter()
                                .any(|c| matches!(c, Node::State { .. }))
                        {
                            let _ = self.next_num("Array");
                        }
                        continue;
                    }
                    let mut lines = Vec::new();
                    let root_class = self.root_class.clone();
                    self.emit_named_into(&mut lines, "this", child, &root_class)?;
                    named.extend(lines);
                }
                _ => {}
            }
        }
        for line in named {
            self.root_props_push(line);
        }
        let class = self.root_class.clone();
        // Version < 4 roots route default-property children to
        // `nestedDeclaration` instead of the default property
        // (`DocumentBuilder.defaultPropertyElement`,
        // DocumentBuilder.java:646-664): children are instantiated
        // directly in the constructor, with no deferred factory and
        // no `ArrayN` number consumed.
        let direct_content = self.is_2006;
        let factory = !direct_content
            && super::names::uses_content_factory(self.component_info_for(&class).as_ref());
        // Pre-order: the array definition precedes the element
        // definitions, so the number is reserved up front and the
        // definition is inserted before the items built below.
        let array_mark = if factory {
            let n = self.next_num("Array");
            let class_name = self.opts.class_name.clone();
            Some((format!("_{class_name}_Array{n}_c"), self.support.len()))
        } else {
            None
        };
        let mut content: Vec<String> = Vec::new();
        // Default-content siblings built so far, for `AddItems`
        // relative placement of root-level filtered children.
        let mut preceding: Vec<super::ContentSibling> = Vec::new();
        for fc in super::flatten(children) {
            let child = fc.node;
            match child {
                Node::Declarations { .. }
                | Node::Script { .. }
                | Node::Metadata { .. }
                | Node::Style { .. } => {}
                Node::Component { .. } if Self::is_named_property(child) => {}
                Node::State { .. } => {}
                Node::Library { .. }
                | Node::Definition { .. }
                | Node::Private { .. }
                | Node::DesignLayer { .. }
                | Node::Model { .. }
                | Node::Xml { .. }
                | Node::XmlList { .. }
                | Node::Vector { .. }
                | Node::RemoteObject { .. }
                | Node::WebService { .. }
                | Node::Operation { .. }
                | Node::Method { .. }
                | Node::Arguments { .. }
                | Node::InlineComponent { .. } => {}
                Node::Reparent {
                    attributes, line, ..
                } => {
                    // Root-level reparent (`DocumentBuilder.java:685-689`
                    // analyzes it like a nested declaration): filtered
                    // from the content array (`Array.java:113-122`),
                    // queued for the deferred `AddItems` pass with the
                    // document root as context (destination and
                    // propertyName both null, as for root filtered
                    // children).
                    self.queue_reparent(attributes, *line, None, None, &preceding, false);
                    preceding.push(super::ContentSibling {
                        id: attr_value(attributes, "target").unwrap_or_default(),
                        state_specific: true,
                        states: self.sibling_states(attributes),
                    });
                }
                Node::Binding { attributes, .. } => {
                    let source = super::values::strip_braces(
                        &attr_value(attributes, "source").unwrap_or_default(),
                    );
                    let dest = attr_value(attributes, "destination").unwrap_or_default();
                    if !source.is_empty() && !dest.is_empty() {
                        self.has_binding_tags = true;
                        self.bindings.push(super::PendingBinding {
                            source,
                            dest,
                            explicit_setter: true,
                            two_way: if attr_value(attributes, "twoWay").as_deref() == Some("true")
                            {
                                super::TwoWayDest::FxRootOnly
                            } else {
                                super::TwoWayDest::None
                            },
                        });
                    }
                }
                Node::Component {
                    tag,
                    attributes,
                    children,
                } => {
                    if self.is_state_filtered(tag, attributes, children) {
                        self.emit_filtered(
                            tag, attributes, children, None, None, &preceding, false, &fc.chain,
                        )?;
                        preceding.push(super::ContentSibling {
                            id: attr_value(attributes, "id").unwrap_or_default(),
                            state_specific: true,
                            states: self.sibling_states(attributes),
                        });
                    } else {
                        let call = self.inline_value(child, &fc.chain)?;
                        if let Some(id) = super::content_sibling_id(attributes, &call) {
                            preceding.push(super::ContentSibling {
                                id,
                                state_specific: false,
                                states: Vec::new(),
                            });
                        }
                        content.push(call);
                    }
                }
                _ => {
                    if !matches!(child, Node::Text(_)) {
                        content.push(self.inline_value(child, &fc.chain)?);
                    }
                }
            }
        }
        for method in std::mem::take(&mut self.pending_methods) {
            self.support.push(super::SupportEntry::Method(method));
        }
        if let Some((fname, mark)) = array_mark {
            let call = content.join(", ");
            if !call.is_empty() {
                self.support.insert(
                    mark,
                    super::SupportEntry::Def(super::SupportDef {
                        name: fname.clone(),
                        ret: "Array".to_string(),
                        body: vec![
                            format!("var temp : Array = [{call}];"),
                            "return temp;".to_string(),
                        ],
                    }),
                );
                self.root_props_push(format!(
                    "this.mxmlContentFactory = new mx.core.DeferredInstanceFromFunction({fname});"
                ));
            }
            // An empty content array materializes nothing (the reserved
            // number stays unused); state-filtered children built during
            // the walk keep their own definitions.
        } else if direct_content {
            // Version < 4 (`nestedDeclaration` routing): instantiate
            // each default-content child directly in the constructor
            // properties section, in document order.
            for call in &content {
                self.root_props_push(format!("{call};"));
            }
        } else if !content.is_empty() {
            self.root_props_push(format!("this.mxmlContent = [{}];", content.join(", ")));
        }
        Ok(())
    }
}
