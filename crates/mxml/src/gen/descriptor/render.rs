//! Halo descriptor `propertiesFactory` render, split from `mod.rs` for the
//! repo's 400-line cap. Java: `DescriptorGenerator.addDescriptorInitializerFragments`.

use crate::dom::Attribute;

use super::super::Codegen;
use super::super::manifest::EVENT_ATTRS;
use super::super::model::ComponentInfo;
use super::super::names::is_style_attr;
use super::super::values::{is_binding_value, prop_assignment};

/// Scalar properties the top-level descriptor keeps (`height, width`
/// in `DescriptorGenerator`: the framework requires them encoded even
/// though procedural code sets all top-level properties).
fn is_top_prop(name: &str) -> bool {
    matches!(name, "width" | "height")
}

impl Codegen<'_> {
    /// `propertiesFactory` render (scalar properties plus
    /// `childDescriptors`); all definitions are already built.
    pub(super) fn render_properties_factory(
        &mut self,
        attributes: &[Attribute],
        named: &[(String, super::super::Frag)],
        child_descs: &[Vec<super::super::Frag>],
        indent: &str,
        top: bool,
        info: Option<&ComponentInfo>,
    ) -> Vec<super::super::Frag> {
        let fxg = self.is_fxg;
        let mut props: Vec<(String, super::super::Frag)> = Vec::new();
        for attr in attributes {
            if self.is_id_attr(attr)
                || attr.name == "implements"
                // State-specific attributes render as state
                // overrides, never as descriptor properties
                // (`Model.setProperty`, Model.java:328).
                || self.is_state_specific_attr(&attr.name)
                || is_binding_value(&attr.value)
                || EVENT_ATTRS.contains(&attr.name.as_str())
                || is_style_attr(&attr.name, info)
                || super::super::manifest::is_state_filter(&attr.name)
                || super::super::manifest::is_state_companion(&attr.name)
            {
                continue;
            }
            if top && !is_top_prop(&attr.name) {
                continue;
            }
            if attr.value.trim().starts_with("@Embed(") {
                let ty = super::super::values::resolved_value_type(&attr.name, info);
                if let Some(prop) = self.attr_embed_expr(&attr.value, ty.as_deref()) {
                    props.push((attr.name.clone(), prop));
                    continue;
                }
            }
            let (prop, expr) = prop_assignment(&attr.name, &attr.value, info, fxg);
            props.push((prop, expr));
        }
        props.extend(named.iter().cloned());
        if props.is_empty() && child_descs.is_empty() {
            return Vec::new();
        }
        let inner = format!("{indent}  ");
        let mut lines = vec![super::super::render::indented(indent, ",")];
        lines.push(super::super::render::indented(
            indent,
            "propertiesFactory: function():Object { return {",
        ));
        for (i, (key, value)) in props.iter().enumerate() {
            let mut line = super::super::render::indented(&inner, format!("{key}: {value}"));
            if i + 1 < props.len() || !child_descs.is_empty() {
                line.push(',');
            }
            lines.push(line);
        }
        if !child_descs.is_empty() {
            lines.push(super::super::render::indented(
                &inner,
                "childDescriptors: [",
            ));
            for (i, desc) in child_descs.iter().enumerate() {
                if i > 0 {
                    lines.push(super::super::render::indented(&inner, ","));
                }
                lines.extend(desc.iter().cloned());
            }
            lines.push(super::super::render::indented(&inner, "]"));
        }
        lines.push(super::super::render::indented(indent, "}}"));
        lines
    }
}
