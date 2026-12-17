//! Halo-root helpers + root-service rejection (split from `document`).

use crate::dom::{Attribute, Node};

use super::super::names::{color_value, event_type, is_color_prop};
use super::super::values::{extract_binding_sources, is_binding_value};
use super::super::{Codegen, GenError, PendingBinding};

impl Codegen<'_> {
    /// Root property lines collected here so declarations (sorted by id)
    /// and content land in the constructor's `// properties` section in
    /// reference order: named props, content line, declaration calls.
    pub(super) fn root_props_push(&mut self, line: String) {
        self.body.push(line);
    }

    /// Reject MXML 2009+ service nodes (`HTTPService`, `RemoteObject`,
    /// `WebService`) as direct document-root children: the reference
    /// (`DocumentBuilder`) requires them inside `<Declarations>` since
    /// they do not implement `mx.core.IUIComponent`. Services nested in
    /// `<Declarations>` are declarations, not root content.
    pub(super) fn reject_root_services(children: &[Node], is_2006: bool) -> Result<(), GenError> {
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

    /// Root non-visual component children (`DocumentBuilder.
    /// defaultPropertyElement`/`nestedDeclaration`,
    /// DocumentBuilder.java:637-711): with a component model, a direct
    /// root child whose class is neither `mx.core.IVisualElement`-
    /// assignable nor assignable to the root default property (or its
    /// `Array` element type) logs the nested-declaration wording
    /// (`SingleRValueNestedDeclaration` for one child,
    /// `MultiRValueNestedDeclaration` for several;
    /// `compiler_en.properties:205-206`). RadioButtonGroup children
    /// are exempt (`DocumentBuilder.java:686-693`). Without a model
    /// the check stays silent (existing lenient lowering).
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per assignability exception, mirroring the reference nested-declaration dispatch"
    )]
    pub(super) fn reject_root_nonvisual(&mut self, children: &[Node]) -> Result<(), GenError> {
        let Some(root_info) = self.component_info_for(&self.root_class.clone()) else {
            return Ok(());
        };
        let default_name = root_info.default_property.clone().unwrap_or_default();
        // No declared default property at all: the reference routes
        // root value-node children to `nestedDeclaration()`
        // (`ChildNodeHandler.unknown`, `ChildNodeHandler.java:171-184`)
        // whose document override logs the does-not-implement wording
        // (`DocumentBuilder.java:666-711`,
        // `compiler_en.properties:204`) — see `reject_root_no_default`.
        // Halo `mx:Application`/`mx:Canvas` roots land here; spark
        // `GroupBase` descendants declare `mxmlContent` instead.
        if root_info.default_property.is_none() {
            return self.reject_root_no_default(children, &root_info);
        }
        // An `Array` default without an element type (or a
        // non-`Array`/non-visual default the harvest types
        // differently): the reference dispatch below has nothing
        // reliable to compare against — stay silent like the other
        // lenient checks. The framework shape this guards
        // (`mxmlContent: Array[IVisualElement]` on `GroupBase`
        // descendants) always carries both.
        if default_name.is_empty() {
            return Ok(());
        }
        let default_prop = root_info.properties.get(&default_name).cloned();
        // `Property.getLValueType` (`TypeTable.java:1007-1021`):
        // `IDeferredInstance`-typed defaults name their
        // `[InstanceType]` (`mxmlContent` → `Array`).
        let default_ty = default_prop.as_ref().map_or_else(String::new, |p| {
            if matches!(
                p.type_name.as_deref(),
                Some("mx.core.IDeferredInstance" | "mx.core.ITransientDeferredInstance")
            ) {
                p.instance_type
                    .clone()
                    .unwrap_or_else(|| "Object".to_string())
            } else {
                p.type_name.clone().unwrap_or_default()
            }
        });
        let elem_ty = default_prop
            .as_ref()
            .and_then(|p| p.array_element_type.clone())
            .unwrap_or_default();
        if default_prop.is_none() || default_ty.is_empty() {
            return Ok(());
        }
        if default_ty == "Array" && elem_ty.is_empty() {
            return Ok(());
        }
        // Direct component children only (DesignLayer splices).
        let flat: Vec<&Node> = super::super::flatten(children)
            .into_iter()
            .map(|fc| fc.node)
            .collect();
        let components: Vec<&Node> = flat
            .iter()
            .filter(|n| matches!(n, Node::Component { .. }))
            .copied()
            .collect();
        let singleton = components.len() == 1;
        let mut errors: Vec<super::super::model::ValidationError> = Vec::new();
        for child in &components {
            let Node::Component { tag, .. } = child else {
                continue;
            };
            if Self::is_named_property(child) {
                continue;
            }
            let Some(class) =
                super::super::manifest::resolve_tag_class(tag, self.opts.package_classes.as_ref())
            else {
                continue;
            };
            if class == "Object" || class == "Array" {
                continue;
            }
            let info = self.component_info_for(&class);
            let assignable = |target: &str| {
                !target.is_empty()
                    && super::super::names::is_assignable_to(&class, info.as_ref(), target)
            };
            if assignable("mx.core.IVisualElement")
                || assignable("mx.controls.RadioButtonGroup")
                || assignable("spark.components.RadioButtonGroup")
                || assignable(&default_ty)
                || assignable(&elem_ty)
            {
                continue;
            }
            // Only fire when the model knows the child class (a view
            // exists): the reference decides assignability from the
            // child's resolved type (`AbstractBuilder.java:1210-1215`:
            // `nodeTypeResolver.resolveType` +
            // `TypeCompatibility.check`), so a missing view means the
            // port has no type information — `None` answers stay
            // silent like the other lenient checks (`model.rs`
            // `ComponentModel` contract). Existence alone is not a
            // type view: a known definition whose view was never
            // collected (e.g. a `DesignLayer`-spliced tag before the
            // collector spliced it too, `SyntaxAnalyzer.java:497-506`)
            // must not read as "not assignable".
            if info.is_none() {
                continue;
            }
            let _ = default_name;
            // The reference logs per offending child (exit == count).
            errors.push(super::super::model::ValidationError {
                line: tag.line,
                message: if singleton {
                    format!(
                        "'{}' declaration must be contained within the <Declarations> tag, since it is not assignable to the default property's type '{default_ty}' or element type '{elem_ty}'.",
                        tag.local
                    )
                } else {
                    format!(
                        "'{}' declaration must be contained within the <Declarations> tag, since it is not assignable to the default property's element type '{elem_ty}'.",
                        tag.local
                    )
                },
            });
        }
        // Value-node children take the same root nested-declaration
        // dispatch (root_default_value_errors); MXML 2006 documents
        // register them as declarations instead, so the arm stays
        // version-gated.
        if !self.is_2006 {
            let component_count = components
                .iter()
                .filter(|c| {
                    !Self::is_named_property(c)
                        && !matches!(c, Node::Component { tag, .. } if super::super::manifest::is_object_literal(tag))
                })
                .count();
            errors.extend(super::root_default_value_errors(
                &flat,
                component_count,
                &default_ty,
                &elem_ty,
            ));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(GenError::Validation { errors })
        }
    }

    /// Root children of a default-property-less root: delegates to
    /// the shared placement rule (`root_placement::
    /// no_default_root_errors`, also run by the parse1 builder
    /// checks ahead of binding validation).
    fn reject_root_no_default(
        &mut self,
        children: &[Node],
        root_info: &super::super::model::ComponentInfo,
    ) -> Result<(), GenError> {
        let errors = super::no_default_root_errors(
            children,
            &self.root_class.clone(),
            root_info,
            self.is_2006,
            self.opts.package_classes.as_ref(),
            &|q| self.component_info_for(q),
        );
        if errors.is_empty() {
            Ok(())
        } else {
            Err(GenError::Validation { errors })
        }
    }

    /// Halo root: scalar properties to the constructor, visual children
    /// to the descriptor, declarations to supporting functions.
    pub(super) fn emit_halo_root(
        &mut self,
        attributes: &[Attribute],
        children: &[Node],
        root_line: u32,
    ) -> Result<(), GenError> {
        self.collect_root_state_overrides(attributes, root_line);
        for attr in attributes {
            if self.is_state_specific_attr(&attr.name) {
                continue;
            }
            self.root_attr("this", attr, root_line);
        }
        // Declarations become supporting functions (sorted by id).
        // Direct non-visual root children are declarations too in
        // MXML 2006 documents (`DocumentBuilder.java:646-664`):
        // built here in document order and kept out of the root
        // descriptor below.
        let mut routed: std::collections::HashSet<*const Node> = std::collections::HashSet::new();
        for fc in super::super::flatten(children) {
            match fc.node {
                Node::Declarations { children } => {
                    for decl in super::super::flatten(children) {
                        self.build_declaration(decl.node, &decl.chain)?;
                    }
                }
                node if self.is_2006
                    && fc.chain.is_empty()
                    && super::halo_root_is_declaration(
                        node,
                        self.opts.package_classes.as_ref(),
                        &|q| self.component_info_for(q),
                    ) =>
                {
                    routed.insert(std::ptr::from_ref::<Node>(fc.node));
                    self.build_declaration(fc.node, &fc.chain)?;
                }
                _ => {}
            }
        }
        let class = self.root_class.clone();
        let attrs = attributes.to_vec();
        let owned: Vec<Node> = children
            .iter()
            .filter(|child| !routed.contains(&std::ptr::from_ref::<Node>(*child)))
            .cloned()
            .collect();
        self.descriptor_lines = self.descriptor_declaration(&class, &attrs, &owned, root_line)?;
        Ok(())
    }

    /// One root attribute onto `target` (shared by both paths):
    /// `parseRootAttributes` specials (DocumentBuilder.java:944-1180),
    /// state overrides (FLEX-79), bindings, events, styles, properties.
    pub(crate) fn root_attr(&mut self, target: &str, attr: &Attribute, line: u32) {
        let info = self.component_info_for(&self.root_class);
        let info = info.as_ref();
        if attr.name == "id" || attr.name == "implements" {
            return;
        }
        if super::super::manifest::is_state_filter(&attr.name) {
            self.comment(&format!(
                "state filter {}=\"{}\" deferred (StatesGenerator phase)",
                attr.name, attr.value
            ));
            return;
        }
        // Companion pseudo-attributes are consumed by Java
        // `processStateAttributes` (AbstractBuilder.java:440-506),
        // never assigned to the root either.
        if super::super::manifest::is_state_companion(&attr.name) {
            return;
        }
        // `ComponentAttributeHandler.invoke` scoped-name checks
        // (ComponentBuilder.java:385-422); declared state overrides are
        // collected by `collect_root_state_overrides` above.
        self.check_root_scoped_attr(attr, line, info);
        if self.record_swf_attr(attr, line) {
            return;
        }
        // Events resolve before the binding check
        // (`DeclarationHandler.java:81-89`); event text is ActionScript
        // and skips binding detection (`AbstractBuilder.java:616-621`),
        // so a handler body containing `{…}` stays a handler.
        if super::super::manifest::EVENT_ATTRS.contains(&attr.name.as_str()) {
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
            self.import(&super::super::names::event_import(&attr.name, info));
            self.pending_methods.push(super::super::EventMethod {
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
        if is_binding_value(&attr.value) {
            if let Some(source) = super::super::values::compose_binding_source(&attr.value) {
                self.bindings.push(PendingBinding {
                    source,
                    dest: format!("{target}.{}", attr.name),
                    explicit_setter: false,
                    two_way: super::super::TwoWayDest::None,
                    line,
                });
                return;
            }
            for (source, tw) in extract_binding_sources(&attr.value) {
                self.bindings.push(PendingBinding {
                    source,
                    dest: format!("{target}.{}", attr.name),
                    explicit_setter: false,
                    two_way: if tw {
                        super::super::TwoWayDest::AttrPath
                    } else {
                        super::super::TwoWayDest::None
                    },
                    line,
                });
            }
            return;
        }
        if attr.value.trim().starts_with("@Embed(") {
            let ty = super::super::values::resolved_value_type(&attr.name, info);
            if let Some(prop) = self.attr_embed_expr(&attr.value, ty.as_deref()) {
                if super::super::names::is_style_attr(&attr.name, info)
                    || attr.name == "backgroundColor"
                {
                    self.root_style_inits
                        .push(format!("{target}.{} = {prop};", attr.name));
                } else {
                    self.root_props_push(format!("{target}.{} = {prop};", attr.name));
                }
                return;
            }
        }
        if super::super::names::is_style_attr(&attr.name, info) || attr.name == "backgroundColor" {
            let (prop, expr) =
                super::super::values::prop_assignment(&attr.name, &attr.value, info, self.is_fxg);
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
        let (prop, expr) =
            super::super::values::prop_assignment(&attr.name, &attr.value, info, self.is_fxg);
        self.root_props_push(format!("{target}.{prop} = {expr};"));
    }
}
