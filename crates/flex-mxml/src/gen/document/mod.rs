//! Document walk: root wiring, Halo/Spark dispatch, declarations.

use crate::dom::{Attribute, Document, Node};

use super::exprs::attr_value;
use super::manifest::component_class;
use super::names::{color_value, event_type, is_color_prop};
use super::values::{extract_binding_sources, is_binding_value};
use super::{Codegen, GenError, PendingBinding};

mod collect;
mod declarations;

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
        let super_class = component_class(tag).ok_or_else(|| GenError::BaseClassNotFound {
            class_name: self.opts.class_name.clone(),
            // The reference prints the bare local name (`'UnitTester'`,
            // never the `prefix:Name` or namespace form).
            base_class_name: tag.local.clone(),
        })?;
        self.is_2006 = tag.namespace == super::names::MXML_2006;
        self.import(&super_class);
        self.super_class = Some(super_class.clone());
        self.root_class.clone_from(&super_class);
        self.halo = super_class.starts_with("mx.");
        let visual = is_visual_root(&super_class);
        self.root_short.clone_from(&tag.local);
        self.root_tag_n = self.next_num(&tag.local);

        // Compiler-generated class metadata: `[Frame]` companions for
        // applications, `[SWF]` for a root `backgroundColor`.
        if super_class == "mx.core.Application" || super_class == "spark.components.Application" {
            let class = self.opts.class_name.clone();
            self.metadata
                .push(format!("[Frame(extraClass=\"_{class}_FlexInit\")]"));
            self.metadata.push(format!(
                "[Frame(factoryClass=\"_{class}_mx_managers_SystemManager\")]"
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
        // declarations are authoritative; element prefixes fill the gaps.
        self.collect_prefixes(&doc.root);
        // State names are pre-scanned (not collected mid-walk) so
        // `includeIn`/`excludeFrom` on earlier siblings resolve even when
        // `<s:states>` comes later in document order.
        let declared = super::exprs::declared_states(children);
        self.state_based_on = declared
            .iter()
            .filter_map(|(name, based_on)| based_on.clone().map(|b| (name.clone(), b)))
            .collect();
        self.state_names = declared.into_iter().map(|(name, _)| name).collect();
        self.states_declared = !self.state_names.is_empty();
        // Class-level first (scripts/metadata hoisted from anywhere,
        // styles recorded for `_StylesInit`).
        self.collect_specials(children);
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
            self.emit_spark_root(attributes, children)?;
        }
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
    ) -> Result<(), GenError> {
        for child in children {
            if let Node::Declarations { children } = child {
                for decl in children {
                    self.build_declaration(decl)?;
                }
            }
        }
        for attr in attributes {
            self.root_attr("this", attr);
        }
        // Named property values first (the builder buffers default
        // content last), then default content: both numbering and
        // definition order follow this split.
        let mut named: Vec<String> = Vec::new();
        for child in children {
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
        let factory = super::names::uses_content_factory(self.component_info_for(&class).as_ref());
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
        for child in children {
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
                | Node::Reparent { .. }
                | Node::InlineComponent { .. } => {}
                Node::Binding { attributes } => {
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
                            tag,
                            attributes,
                            children,
                            None,
                            None,
                            &preceding,
                        )?;
                        preceding.push(super::ContentSibling {
                            id: attr_value(attributes, "id").unwrap_or_default(),
                            state_specific: true,
                        });
                    } else {
                        let call = self.inline_value(child)?;
                        if let Some(id) = super::content_sibling_id(attributes, &call) {
                            preceding.push(super::ContentSibling {
                                id,
                                state_specific: false,
                            });
                        }
                        content.push(call);
                    }
                }
                _ => {
                    if !matches!(child, Node::Text(_)) {
                        content.push(self.inline_value(child)?);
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
        } else if !content.is_empty() {
            self.root_props_push(format!("this.mxmlContent = [{}];", content.join(", ")));
        }
        Ok(())
    }

    /// Root property lines collected here so declarations (sorted by id)
    /// and content land in the constructor's `// properties` section in
    /// reference order: named props, content line, declaration calls.
    fn root_props_push(&mut self, line: String) {
        self.body.push(line);
    }

    /// Reject MXML 2009+ service nodes (`HTTPService`, `RemoteObject`,
    /// `WebService`) as direct document-root children: the reference
    /// (`DocumentBuilder`) requires them inside `<Declarations>` since
    /// they do not implement `mx.core.IUIComponent`. Services nested in
    /// `<Declarations>` are declarations, not root content.
    fn reject_root_services(children: &[Node], is_2006: bool) -> Result<(), GenError> {
        if is_2006 {
            return Ok(());
        }
        for child in children {
            let (declaration, line) = match child {
                Node::HttpService { line, .. } => ("HTTPService", *line),
                Node::RemoteObject { line, .. } => ("RemoteObject", *line),
                Node::WebService { line, .. } => ("WebService", *line),
                _ => continue,
            };
            return Err(GenError::NestedDeclaration {
                declaration: declaration.to_string(),
                line,
            });
        }
        Ok(())
    }

    /// Halo root: scalar properties to the constructor, visual children
    /// to the descriptor, declarations to supporting functions.
    fn emit_halo_root(
        &mut self,
        attributes: &[Attribute],
        children: &[Node],
        root_line: u32,
    ) -> Result<(), GenError> {
        for attr in attributes {
            self.root_attr("this", attr);
        }
        // Declarations become supporting functions (sorted by id).
        for child in children {
            if let Node::Declarations { children } = child {
                for decl in children {
                    self.build_declaration(decl)?;
                }
            }
        }
        let class = self.root_class.clone();
        let attrs = attributes.to_vec();
        let owned: Vec<Node> = children.to_vec();
        self.descriptor_lines = self.descriptor_declaration(&class, &attrs, &owned, root_line)?;
        Ok(())
    }

    /// One root attribute onto `target` (shared by both paths): state
    /// filters, `backgroundColor` (SWF metadata), bindings, events,
    /// styles, and plain properties.
    pub(crate) fn root_attr(&mut self, target: &str, attr: &Attribute) {
        let info = self.component_info_for(&self.root_class);
        let info = info.as_ref();
        if attr.name == "id" || attr.name == "implements" {
            return;
        }
        if super::manifest::is_state_filter(&attr.name) {
            self.comment(&format!(
                "state filter {}=\"{}\" deferred (StatesGenerator phase)",
                attr.name, attr.value
            ));
            return;
        }
        // Companion pseudo-attributes are consumed by Java
        // `processStateAttributes` (AbstractBuilder.java:440-506),
        // never assigned to the root either.
        if super::manifest::is_state_companion(&attr.name) {
            return;
        }
        if self.record_swf_attr(attr) {
            return;
        }
        if is_binding_value(&attr.value) {
            if let Some(source) = super::values::compose_binding_source(&attr.value) {
                self.bindings.push(PendingBinding {
                    source,
                    dest: format!("{target}.{}", attr.name),
                    explicit_setter: false,
                    two_way: super::TwoWayDest::None,
                });
                return;
            }
            for (source, tw) in extract_binding_sources(&attr.value) {
                self.bindings.push(PendingBinding {
                    source,
                    dest: format!("{target}.{}", attr.name),
                    explicit_setter: false,
                    two_way: if tw {
                        super::TwoWayDest::AttrPath
                    } else {
                        super::TwoWayDest::None
                    },
                });
            }
            return;
        }
        if super::manifest::EVENT_ATTRS.contains(&attr.name.as_str()) {
            // Empty handlers warn (checked in flex-compiler-core) and are
            // not wired, matching ASC's behavior.
            if attr.value.trim().is_empty() {
                return;
            }
            let class_name = self.opts.class_name.clone();
            let method = format!(
                "___{class_name}_{}{}_{}",
                self.root_short, self.root_tag_n, attr.name
            );
            let ty = event_type(&attr.name, info);
            self.import(&super::names::event_import(&attr.name, info));
            self.pending_methods.push(super::EventMethod {
                name: method.clone(),
                event_ty: ty.clone(),
                body: attr.value.trim().to_string(),
            });
            self.root_events.push(format!(
                "{target}.addEventListener(\"{}\", {method});",
                attr.name
            ));
            return;
        }
        if super::names::is_style_attr(&attr.name, info) || attr.name == "backgroundColor" {
            let (prop, expr) = super::values::prop_assignment(&attr.name, &attr.value, info);
            self.root_style_inits
                .push(format!("{target}.{prop} = {expr};"));
            return;
        }
        if is_color_prop(&attr.name, info)
            && let Some(n) = color_value(&attr.value)
        {
            self.root_props_push(format!("{target}.{} = {n};", attr.name));
            return;
        }
        let (prop, expr) = super::values::prop_assignment(&attr.name, &attr.value, info);
        self.root_props_push(format!("{target}.{prop} = {expr};"));
    }
}
