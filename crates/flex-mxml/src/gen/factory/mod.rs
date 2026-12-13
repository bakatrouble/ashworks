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
use super::names::{event_type, uses_bare_member, uses_initialized};
use super::values::{
    escape_as3_string, extract_binding_sources, is_binding_value, prop_assignment, value_expr,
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
        let auto = id.is_none() && Self::is_endpoint(attributes);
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

    /// Whether an id-less component must be promoted to a member: it is
    /// a binding endpoint, and `_bindingsSetup` cannot see constructor
    /// locals (the reference auto-generates `_Class_TagN`). Event
    /// endpoints do NOT promote (the reference wires those through
    /// `___Class_TagN_event` methods on locals).
    fn is_endpoint(attributes: &[Attribute]) -> bool {
        attributes
            .iter()
            .any(|a| is_binding_value(&a.value) && a.name != "id" && a.name != "implements")
    }

    /// One factory-function body (indent added at assembly).
    #[allow(
        clippy::too_many_arguments,
        reason = "factory bodies thread the full (class, tag-number, line, attrs, children, member) context"
    )]
    #[allow(
        clippy::cognitive_complexity,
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
        let mut lines = vec![format!("var temp : {class} = new {class}();")];
        let mut methods = Vec::new();
        // Attribute order in the body is properties, then events, then
        // styles (mirroring the descriptor section order), regardless of
        // MXML order: the builder separates initializers by kind.
        // Bindings are collected in MXML order either way.
        let mut props: Vec<&Attribute> = Vec::new();
        let mut events: Vec<&Attribute> = Vec::new();
        let mut styles: Vec<&Attribute> = Vec::new();
        self.split_attributes(
            member,
            attributes,
            &mut lines,
            &mut props,
            &mut events,
            &mut styles,
        );
        for attr in props {
            let (prop, expr) = prop_assignment(&attr.name, &attr.value);
            lines.push(format!("temp.{prop} = {expr};"));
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
            let ty = event_type(&attr.name);
            self.import(super::names::event_import(&attr.name));
            methods.push(super::EventMethod {
                name: method.clone(),
                event_ty: ty.to_string(),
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
                value_expr(&attr.value)
            ));
        }
        // Named property values in MXML order first (the builder
        // buffers default content last), then default content: both
        // numbering and body order follow this split.
        for child in children {
            if Self::is_named_property(child) {
                self.emit_named_into(&mut lines, "temp", child)?;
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
            if uses_initialized(class) {
                // No trailing semicolon, like the reference.
                lines.push(format!("temp.initialized(this, \"{id}\")"));
            } else if !uses_bare_member(class) && class != "Array" {
                lines.push(format!("temp.id = \"{id}\";"));
                if Self::uses_document(class) {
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
        } else if Self::uses_document(class) {
            lines.push("if (!temp.document) temp.document = this;".to_string());
        }
        lines.push("return temp;".to_string());
        Ok((lines, methods))
    }

    /// Whether `temp` gets the `if (!temp.document)` line: visual
    /// element classes only (layouts, bare models, and the
    /// `initialized()` / bare-member families never do).
    pub(crate) fn uses_document(class: &str) -> bool {
        if uses_initialized(class) || uses_bare_member(class) {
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

    /// Assign one named property onto `target` inside a factory body.
    pub(crate) fn emit_named_into(
        &mut self,
        lines: &mut Vec<String>,
        target: &str,
        node: &Node,
    ) -> Result<(), GenError> {
        let Node::Component {
            tag,
            attributes,
            children,
        } = node
        else {
            return Ok(());
        };
        let _ = attributes;
        if tag.local == "states" {
            return Ok(());
        }
        let elements: Vec<&Node> = children
            .iter()
            .filter(|c| !matches!(c, Node::Text(_)))
            .collect();
        let text = children.iter().find_map(|c| match c {
            Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
            _ => None,
        });
        match elements.as_slice() {
            [] => {
                if let Some(t) = text {
                    lines.push(format!(
                        "{target}.{} = \"{}\";",
                        tag.local,
                        escape_as3_string(&t)
                    ));
                }
            }
            [single] => {
                let expr = self.inline_value(single)?;
                if super::names::is_array_prop(&tag.local) {
                    // Array-typed properties wrap even one child (and the
                    // materialized array consumes a number, like the
                    // reference).
                    let _ = self.next_num("Array");
                    lines.push(format!("{target}.{} = [{expr}];", tag.local));
                } else {
                    lines.push(format!("{target}.{} = {expr};", tag.local));
                }
            }
            many => {
                // An implicit array of children consumes a number.
                let _ = self.next_num("Array");
                let mut parts = Vec::new();
                for child in many {
                    parts.push(self.inline_value(child)?);
                }
                lines.push(format!("{target}.{} = [{}];", tag.local, parts.join(", ")));
            }
        }
        Ok(())
    }
}

impl Codegen<'_> {
    /// Split attributes into properties, events, and styles (mirroring
    /// the descriptor section order), collecting bindings and deferring
    /// state filters. Called from `fn_body`; lives here (not in
    /// `validate.rs`) to keep the validation file under the line cap.
    pub(crate) fn split_attributes<'b>(
        &mut self,
        member: Option<&str>,
        attributes: &'b [Attribute],
        lines: &mut Vec<String>,
        props: &mut Vec<&'b Attribute>,
        events: &mut Vec<&'b Attribute>,
        styles: &mut Vec<&'b Attribute>,
    ) {
        for attr in attributes {
            if attr.name == "id" || attr.name == "implements" {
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
            if super::manifest::EVENT_ATTRS.contains(&attr.name.as_str()) {
                events.push(attr);
            } else if super::names::is_style_attr(&attr.name) {
                styles.push(attr);
            } else {
                props.push(attr);
            }
        }
    }
}
