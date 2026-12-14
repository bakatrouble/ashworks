//! Spark factory path: `_Class_TagN_c()` / `_i()` supporting functions.
//!
//! Ports the `ClassDef.vm` `definitionIterator` emission: every
//! component value becomes a private function returning a fully wired
//! `temp`, with `temp.document`, `temp.id`, member assignment, and
//! `BindingManager.executeBindings` for `_i` (id'd or endpoint)
//! functions. `TagN` numbers count every node in walk order, including
//! inline arrays that never get a function (like the reference).

use crate::dom::{Attribute, Node, Tag};

use super::manifest::is_object_literal;
use super::model::ComponentInfo;
use super::names::{event_type, uses_bare_member, uses_initialized};
use super::values::{
    extract_binding_sources, is_binding_value, prop_assignment, resource_assignment,
    style_value_expr,
};
use super::{Codegen, GenError};

mod attrs;
mod content;
mod vector;

impl Codegen<'_> {
    /// Short type name for `TagN` numbering (`Button`, `Array`, `Object`).
    pub(crate) fn short_name(tag: &Tag) -> String {
        if is_object_literal(tag) {
            return "Object".to_string();
        }
        tag.local.clone()
    }

    /// Class name for a value's return type (`Object` for `fx:Object`,
    /// `Array` for `fx:Array`, the component class otherwise).
    pub(crate) fn value_class(&self, tag: &Tag) -> Option<String> {
        super::manifest::resolve_tag_class(tag, self.opts.package_classes.as_ref())
    }

    /// Build a supporting function for one component value and return
    /// the call expression (`_Class_TagN_c()` / `_i()`). The definition
    /// is appended to the current support buffer; callers order buffers
    /// (declarations sorted by id, then root sub-definitions).
    pub(crate) fn support_component(
        &mut self,
        tag: &Tag,
        attributes: &[Attribute],
        children: &[Node],
        id: Option<String>,
    ) -> Result<String, GenError> {
        if tag.local == "Vector" {
            return self.support_vector(tag, attributes, children, id);
        }
        // `ComponentBuilder.qualifiedAttribute` (MXML 4): attributes
        // qualified in a namespace that is neither the language nor the
        // component node's own namespace are private annotations and are
        // dropped before building (e.g. `xml:space`).
        let kept =
            attrs::document_attributes(attributes, &self.prefix_ns, self.is_2006, &tag.namespace);
        let attributes = kept.as_slice();
        let class = self
            .value_class(tag)
            .ok_or_else(|| GenError::UnresolvedType {
                qualified: tag.qualified(),
            })?;
        self.import(&class);
        let short = Self::short_name(tag);
        let n = self.next_num(&short);
        let class_name = self.opts.class_name.clone();
        // `ComponentBuilder.java:403` calls `component.ensureDeclaration()`
        // for a state-specific attribute so the override can target the
        // instance by id.
        let auto = id.is_none()
            && (attrs::is_endpoint(attributes)
                || attributes
                    .iter()
                    .any(|a| self.is_state_specific_attr(&a.name)));
        let member = id.or_else(|| auto.then(|| format!("_{class_name}_{short}{n}")));
        let suffix = if member.is_some() { "i" } else { "c" };
        let fname = format!("_{class_name}_{short}{n}_{suffix}");
        if let Some(name) = &member {
            let inspectable = class == "Object";
            self.declare(name, &class, auto, inspectable, tag.line)?;
        }
        // Pre-order: the definition precedes the definitions it
        // references, so a placeholder is pushed before the body is
        // built (nested definitions append after it).
        let slot = self.support.len();
        self.support
            .push(super::SupportEntry::Def(super::SupportDef {
                name: fname.clone(),
                ret: class.clone(),
                body: Vec::new(),
            }));
        let (body, methods) = if class == "Object" {
            let (mut stmts, lit) = self.object_value(attributes, children)?;
            let mut lines = Vec::new();
            lines.append(&mut stmts);
            lines.push(format!("var temp : Object = {lit};"));
            if let Some(name) = &member {
                lines.push(format!("{name} = temp;"));
                lines.push(format!(
                    "mx.binding.BindingManager.executeBindings(this, \"{name}\", {name});"
                ));
            }
            lines.push("return temp;".to_string());
            (lines, Vec::new())
        } else if class == "Array" {
            let lit = self.array_literal(children)?;
            let mut lines = vec![format!("var temp : Array = {lit};")];
            if let Some(name) = &member {
                lines.push(format!("{name} = temp;"));
                lines.push(format!(
                    "mx.binding.BindingManager.executeBindings(this, \"{name}\", {name});"
                ));
            }
            lines.push("return temp;".to_string());
            (lines, Vec::new())
        } else {
            self.fn_body(
                &class,
                &short,
                n,
                tag.line,
                attributes,
                children,
                member.as_deref(),
            )?
        };
        match &mut self.support[slot] {
            super::SupportEntry::Def(def) => def.body = body,
            super::SupportEntry::Method(_) => {
                return Err(GenError::Unsupported {
                    element: fname,
                    production: "supportComponent",
                });
            }
        }
        for method in methods {
            self.support.push(super::SupportEntry::Method(method));
        }
        Ok(format!("{fname}()"))
    }

    /// One factory-function body (indent added at assembly).
    #[allow(
        clippy::too_many_arguments,
        reason = "factory bodies thread the full (class, tag-number, line, attrs, children, member) context"
    )]
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "mirrors the reference property/event/style/named/default/id ordering; splitting would obscure the emission order"
    )]
    pub(crate) fn fn_body(
        &mut self,
        class: &str,
        short: &str,
        n: usize,
        line: u32,
        attributes: &[Attribute],
        children: &[Node],
        member: Option<&str>,
    ) -> Result<(Vec<String>, Vec<super::EventMethod>), GenError> {
        self.validate_element(class, line, attributes, children);
        let info = self.component_info_for(class);
        let info = info.as_ref();
        let mut lines = vec![format!("var temp : {class} = new {class}();")];
        let mut methods = Vec::new();
        // Attribute order in the body is properties, then events, then
        // styles (mirroring the descriptor section order), regardless of
        // MXML order: the builder separates initializers by kind.
        // Bindings are collected in MXML order either way.
        let mut props: Vec<&Attribute> = Vec::new();
        let mut events: Vec<&Attribute> = Vec::new();
        let mut styles: Vec<&Attribute> = Vec::new();
        // `ComponentBuilder.java:389-410` routes `name.state` attributes to
        // state overrides instead of base-instance assignments.
        self.collect_state_overrides(member.unwrap_or("temp"), attributes, info, &mut methods);
        self.split_attributes(
            class,
            member,
            attributes,
            &mut lines,
            &mut props,
            &mut events,
            &mut styles,
            info,
        );
        for attr in props {
            if attr.name == "itemRenderer"
                && !is_binding_value(&attr.value)
                && let Some(expr) = super::renderers::named_factory(self, &attr.value)?
            {
                lines.push(format!("temp.itemRenderer = {expr};"));
                continue;
            }
            if let Some((line, import, metadata)) = resource_assignment(&attr.name, &attr.value) {
                self.import(&import);
                if !self.metadata.contains(&metadata) {
                    // Java emits resource-bundle metadata ahead of the
                    // Frame companion entries in ClassDef.vm.
                    self.metadata.insert(0, metadata);
                }
                lines.push(line);
            } else {
                let (prop, expr) = prop_assignment(&attr.name, &attr.value, info);
                lines.push(format!("temp.{prop} = {expr};"));
            }
        }
        for attr in events {
            // Empty handlers warn (checked in flex-compiler-core) and are
            // not wired, matching ASC's behavior.
            if attr.value.trim().is_empty() {
                continue;
            }
            let method = match member {
                Some(id) => format!("__{id}_{}", attr.name),
                None => {
                    format!(
                        "___{}_{short}{n}_{}",
                        self.opts.class_name.clone(),
                        attr.name
                    )
                }
            };
            let ty = event_type(&attr.name, info);
            self.import(&super::names::event_import(&attr.name, info));
            methods.push(super::EventMethod {
                name: method.clone(),
                event_ty: ty.clone(),
                body: attr.value.trim().to_string(),
            });
            lines.push(format!(
                "temp.addEventListener(\"{}\", {method});",
                attr.name
            ));
        }
        for attr in styles {
            lines.push(format!(
                "temp.setStyle(\"{}\", {});",
                attr.name,
                style_value_expr(&attr.name, &attr.value, info)
            ));
        }
        // Named property values in MXML order first (the builder
        // buffers default content last), then default content: both
        // numbering and body order follow this split.
        for child in children {
            if Self::is_named_property(child) {
                self.emit_named_into(&mut lines, "temp", child, class)?;
            }
        }
        let mut defaults: Vec<&Node> = Vec::new();
        for child in children {
            if !Self::is_named_property(child) {
                defaults.push(child);
            }
        }
        self.emit_default_content(&mut lines, "temp", class, defaults)?;
        // Id wiring.
        if let Some(id) = member {
            if uses_initialized(info) {
                // No trailing semicolon, like the reference.
                lines.push(format!("temp.initialized(this, \"{id}\")"));
            } else if !uses_bare_member(info)
                && class != "Array"
                && !class.starts_with("mx.states.")
            {
                lines.push(format!("temp.id = \"{id}\";"));
                if Self::uses_document(class, info) {
                    lines.push("if (!temp.document) temp.document = this;".to_string());
                }
            }
            lines.push(format!("{id} = temp;"));
            lines.push(format!(
                "mx.binding.BindingManager.executeBindings(this, \"{id}\", {id});"
            ));
        } else if class.starts_with("fxg.views.") {
            // FXG graphic elements publish via `initialized` even
            // without an id (no trailing semicolon, like the reference).
            lines.push("temp.initialized(this, null)".to_string());
        } else if Self::uses_document(class, info) {
            lines.push("if (!temp.document) temp.document = this;".to_string());
        }
        lines.push("return temp;".to_string());
        Ok((lines, methods))
    }

    /// Whether `temp` gets the `if (!temp.document)` line: visual
    /// element classes only (layouts, bare models, and the
    /// `initialized()` / bare-member families never do).
    pub(crate) fn uses_document(class: &str, info: Option<&ComponentInfo>) -> bool {
        // `mx.states.*` overrides extend `OverrideBase`, never
        // `UIComponent`: `ValueInitializer.java:511-542` publishes no id
        // and no document for them.
        if class.starts_with("mx.states.") {
            return false;
        }
        if uses_initialized(info) || uses_bare_member(info) {
            return false;
        }
        if class.starts_with("spark.layouts.") {
            return false;
        }
        if class == "mx.rpc.http.mxml.HTTPService" {
            return false;
        }
        true
    }

    /// True for property elements (`<s:layout>`, `<s:helpContent>`, …):
    /// lowercase locals in a component namespace.
    pub(crate) fn is_named_property(node: &Node) -> bool {
        match node {
            Node::Component { tag, .. } => super::manifest::is_named_property_tag(tag),
            _ => false,
        }
    }
}

impl Codegen<'_> {
    /// Split attributes into properties, events, and styles (mirroring
    /// the descriptor section order), collecting bindings and deferring
    /// state filters. Called from `fn_body`; lives here (not in
    /// `validate.rs`) to keep the validation file under the line cap.
    #[allow(
        clippy::too_many_arguments,
        reason = "attribute split threads the component view alongside the collected property/event/style sinks"
    )]
    pub(crate) fn split_attributes<'b>(
        &mut self,
        class: &str,
        member: Option<&str>,
        attributes: &'b [Attribute],
        lines: &mut Vec<String>,
        props: &mut Vec<&'b Attribute>,
        events: &mut Vec<&'b Attribute>,
        styles: &mut Vec<&'b Attribute>,
        info: Option<&ComponentInfo>,
    ) {
        for attr in attributes {
            if attr.name == "id" || attr.name == "implements" {
                continue;
            }
            if self.is_state_specific_attr(&attr.name) {
                // Registered as a state override by `collect_state_overrides`.
                continue;
            }
            if super::manifest::is_state_filter(&attr.name) {
                lines.push(format!(
                    "// state filter {}=\"{}\" deferred (StatesGenerator phase)",
                    attr.name, attr.value
                ));
                continue;
            }
            if is_binding_value(&attr.value) {
                let root = member.unwrap_or("temp");
                let dest_root = if root == "temp" { "temp" } else { root };
                if let Some(source) = super::values::compose_binding_source(&attr.value) {
                    self.push_attr_binding(source, format!("{dest_root}.{}", attr.name), false);
                    continue;
                }
                for (source, tw) in extract_binding_sources(&attr.value) {
                    self.push_attr_binding(source, format!("{dest_root}.{}", attr.name), tw);
                }
                continue;
            }
            // `DeclarationHandler.invoke` (DeclarationHandler.java:81-89)
            // resolves an attribute against `type.getEvent(localPart)`
            // before property/style/effect. The `[Event]` names harvested
            // from SWC metadata (`ComponentInfo.events`) are part of that
            // table: e.g. `mx.states.SetEventHandler` declares
            // `[Event(name="handler", type="Object")]`
            // (SetEventHandler.as:48).
            // `mx.states.SetEventHandler` declares
            // `[Event(name="handler", type="Object")]` (SetEventHandler.as:48).
            let declared_event = class == "mx.states.SetEventHandler" && attr.name == "handler";
            if super::manifest::EVENT_ATTRS.contains(&attr.name.as_str())
                || info.is_some_and(|i| i.events.contains(&attr.name))
                || declared_event
            {
                events.push(attr);
            } else if super::names::is_style_attr(&attr.name, info) {
                styles.push(attr);
            } else {
                props.push(attr);
            }
        }
    }
}
