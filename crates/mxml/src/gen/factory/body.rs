//! One factory-function body (`fn_body`): property/event/style
//! attribute emission plus named/default content for one component
//! value. Split from `factory/mod.rs` for the layout cap; the
//! walk mirrors the reference ordering documented there.

use crate::dom::{Attribute, Node};

use super::super::names::event_type;
use super::super::render::quoted;
use super::super::values::{
    is_binding_value, prop_assignment, resource_assignment, style_value_expr,
};
use super::super::{Codegen, GenError, LayerInfo};

impl Codegen<'_> {
    /// One factory-function body (indent added at assembly).
    #[expect(
        clippy::too_many_arguments,
        clippy::type_complexity,
        reason = "factory bodies thread the full (class, tag-number, line, attrs, children, member) context; the named-span triple is the body-lines carrier"
    )]
    #[expect(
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
        element_ns: &str,
        attributes: &[Attribute],
        children: &[Node],
        member: Option<&str>,
        chain: &[LayerInfo],
    ) -> Result<
        (
            Vec<super::super::Frag>,
            Vec<(usize, usize, u32)>,
            Vec<super::super::EventMethod>,
        ),
        GenError,
    > {
        self.validate_element(class, line, element_ns, attributes, children);
        let info = self.component_info_for(class);
        let info = info.as_ref();
        let mut lines = vec![format!("var temp : {class} = new {class}();")];
        let mut methods = Vec::new();
        // Attribute order in the body is properties, then events, then
        // styles (mirroring the descriptor section order), regardless of
        // MXML order: the builder separates initializers by kind.
        // Bindings are collected in MXML order either way.
        let mut props: Vec<(String, &Attribute)> = Vec::new();
        let mut events: Vec<(String, &Attribute)> = Vec::new();
        let mut styles: Vec<(String, &Attribute)> = Vec::new();
        // `ComponentBuilder.java:389-410` routes `name.state` attributes to
        // state overrides instead of base-instance assignments.
        self.collect_state_overrides(
            Some(member.unwrap_or("temp")),
            attributes,
            info,
            &mut methods,
            line,
        );
        self.split_attributes(
            class,
            member,
            attributes,
            element_ns,
            line,
            &mut lines,
            &mut props,
            &mut events,
            &mut styles,
            info,
        );
        // DesignLayer splicing is pure; the flattened view feeds both
        // the property-phase RPC `operations` assignment below and
        // the named/default split further down.
        let flat = super::super::flatten(children);
        for (name, attr) in props {
            if let Some(prop) = self.embed_property_value(&name, &attr.value, info) {
                lines.push(format!("temp.{name} = {prop};"));
                continue;
            }
            if name == "itemRenderer"
                && !is_binding_value(&attr.value)
                && let Some(expr) = super::super::renderers::named_factory(self, &attr.value, line)?
            {
                let expr = super::super::genco_render::render_line(&expr);
                lines.push(format!("temp.itemRenderer = {expr};"));
                continue;
            }
            if let Some((line, import, metadata)) = resource_assignment(&name, &attr.value) {
                let metadata = super::super::genco_render::raw(&metadata);
                self.import(&import);
                if !self.metadata.contains(&metadata) {
                    // Java emits resource-bundle metadata ahead of the
                    // Frame companion entries in ClassDef.vm.
                    self.metadata.insert(0, metadata);
                }
                lines.push(line);
            } else {
                let (prop, expr) = prop_assignment(&name, &attr.value, info, self.is_fxg);
                lines.push(format!("temp.{prop} = {expr};"));
            }
        }
        // RPC service `operations` is a registered property, not
        // default content: it emits with the properties, before
        // event wiring (`RemoteObjectBuilder.java:71-74`,
        // `WebServiceBuilder.java:69-70`).
        self.emit_rpc_operations(&mut lines, "temp", class, &flat)?;
        for (name, attr) in events {
            // Empty handlers warn (checked in flex-compiler-core) and are
            // not wired, matching ASC's behavior.
            if attr.value.trim().is_empty() {
                continue;
            }
            let method = match member {
                Some(id) => format!("__{id}_{name}"),
                None => {
                    format!("___{}_{short}{n}_{name}", self.opts.class_name.clone())
                }
            };
            let ty = event_type(&name, info);
            self.import(&super::super::names::event_import(&name, info));
            methods.push(super::super::EventMethod {
                name: method.clone(),
                event_ty: ty.clone(),
                body: attr.value.trim().to_string(),
                line,
            });
            lines.push(format!(
                "temp.addEventListener({}, {method});",
                quoted(&name)
            ));
        }
        let mut effect_names: Vec<String> = Vec::new();
        for (name, attr) in styles {
            if info.is_some_and(|info| info.effects.contains(&name)) {
                effect_names.push(name.clone());
            }
            // `TextParser.java:447-451` + `AbstractBuilder.java:265-278`:
            // a class-ref-typed style (e.g. `skinClass`) takes its value as
            // a bare class name, and the builder imports that name so the
            // referenced class becomes a link dependency.
            let ty = info
                .and_then(|info| info.styles.get(&name))
                .and_then(|ty| ty.as_deref());
            if let Some(prop) = self.embed_style_value(&attr.value, ty) {
                lines.push(format!("temp.setStyle({}, {prop});", quoted(&name)));
                continue;
            }
            let expr = style_value_expr(&name, &attr.value, info, self.is_fxg);
            if super::super::values::accepts_class_ref(ty) && expr == attr.value.trim() {
                let expr_text = expr.clone();
                self.imports.insert(expr_text.clone());
                if !self.class_refs.contains(&expr_text) {
                    self.class_refs.push(expr_text);
                }
            }
            lines.push(format!("temp.setStyle({}, {expr});", quoted(&name)));
        }
        if !effect_names.is_empty() {
            // `ValueInitializer.java:503-512`: effect names register
            // after the effect assignments.
            let joined = effect_names
                .iter()
                .map(|name| format!("\"{name}\""))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!("temp.registerEffects([ {joined} ]);"));
        }
        // Named property values in MXML order first (the builder
        // buffers default content last), then default content: both
        // numbering and body order follow this split. DesignLayer
        // children splice into this list (`SyntaxAnalyzer.traverse`,
        // SyntaxAnalyzer.java:497-518) with their layer chain.
        let mut named_spans: Vec<(usize, usize, u32)> = Vec::new();
        for fc in &flat {
            if Self::is_named_property(fc.node) {
                // Named-property assignment lines flush the property
                // element's line (bin-SDK ABC probe, `_List1_i`
                // itemRenderer assignment at the `<s:itemRenderer>`
                // line, not the owning List line).
                let start = lines.len();
                self.emit_named_into(&mut lines, "temp", fc.node, class, member)?;
                let named_line = match fc.node {
                    Node::Component { tag, .. } => tag.line,
                    _ => line,
                };
                named_spans.push((start, lines.len(), named_line));
            }
        }
        let defaults: Vec<super::super::FlatChild<'_>> = flat
            .into_iter()
            .filter(|fc| !Self::is_named_property(fc.node))
            .collect();
        // Halo-container visual children take the descriptor assignment (`ValueInitializer.java:533-561`) instead of procedural creation; the descriptor walk below replaces `emit_default_content` for this value (bindings and declarations are collected there, once).
        let halo_descriptor = self.halo_container_descriptor_eligible(class, info, &defaults);
        let mut descriptor_lines: Vec<genco_lang_as3::Tokens> = Vec::new();
        if self.is_repeater(class) {
            // Procedural repeater value (`ValueInitializer.java:
            // 960-1013`): children ride as `childDescriptors`
            // descriptors instead of procedural creation.
            descriptor_lines =
                self.repeater_child_descriptor_lines(class, attributes, children, member, line)?;
        } else if halo_descriptor {
            descriptor_lines =
                self.halo_container_descriptor_lines(class, attributes, children, member, line)?;
        } else {
            self.emit_default_content(&mut lines, "temp", class, defaults, member, line)?;
        }
        self.emit_id_wiring(&mut lines, class, info, member, chain, &descriptor_lines)?;
        lines.push("return temp;".to_string());
        Ok((lines, named_spans, methods))
    }
}
