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
        named: &[(String, genco_lang_as3::Tokens)],
        child_descs: &[Vec<genco_lang_as3::Tokens>],
        indent: &str,
        top: bool,
        info: Option<&ComponentInfo>,
    ) -> Vec<genco_lang_as3::Tokens> {
        let fxg = self.is_fxg;
        let mut props: Vec<(String, genco_lang_as3::Tokens)> = Vec::new();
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
                    props.push((attr.name.clone(), super::super::genco_render::raw(&prop)));
                    continue;
                }
            }
            let (prop, expr) = prop_assignment(&attr.name, &attr.value, info, fxg);
            props.push((prop, super::super::genco_render::raw(&expr)));
        }
        props.extend(named.iter().cloned());
        if props.is_empty() && child_descs.is_empty() {
            return Vec::new();
        }
        let inner = format!("{indent}  ");
        let mut lines = vec![super::super::genco_render::indented(
            indent,
            super::super::genco_render::raw(","),
        )];
        lines.push(super::super::genco_render::indented(
            indent,
            super::super::genco_render::raw("propertiesFactory: function():Object { return {"),
        ));
        for (i, (key, value)) in props.iter().enumerate() {
            let mut line =
                super::super::genco_render::indented(&inner, genco::quote!($key: $value));
            if i + 1 < props.len() || !child_descs.is_empty() {
                line.append(",");
            }
            lines.push(line);
        }
        if !child_descs.is_empty() {
            lines.push(super::super::genco_render::indented(
                &inner,
                super::super::genco_render::raw("childDescriptors: ["),
            ));
            for (i, desc) in child_descs.iter().enumerate() {
                if i > 0 {
                    lines.push(super::super::genco_render::indented(
                        &inner,
                        super::super::genco_render::raw(","),
                    ));
                }
                lines.extend(desc.iter().cloned());
            }
            lines.push(super::super::genco_render::indented(
                &inner,
                super::super::genco_render::raw("]"),
            ));
        }
        lines.push(super::super::genco_render::indented(
            indent,
            super::super::genco_render::raw("}}"),
        ));
        lines
    }
}
