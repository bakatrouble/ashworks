//! Descriptor `events` / `stylesFactory` rendering.

use crate::dom::Attribute;

use super::super::Codegen;
use super::super::manifest::EVENT_ATTRS;
use super::super::model::ComponentInfo;
use super::super::names::{event_type, is_style_attr};
use super::super::values::style_value_expr;

impl Codegen<'_> {
    /// `events: { click: "__id_click" }` (render only; methods are
    /// built into the support stream by [`Codegen::build_event_methods`]).
    pub(super) fn render_descriptor_events(
        attributes: &[Attribute],
        id: Option<&str>,
        indent: &str,
    ) -> Vec<String> {
        let events: Vec<&Attribute> = attributes
            .iter()
            .filter(|a| EVENT_ATTRS.contains(&a.name.as_str()))
            .filter(|a| !a.value.trim().is_empty())
            .collect();
        if events.is_empty() {
            return Vec::new();
        }
        let id = id.unwrap_or_default();
        let mut lines = vec![format!("{indent},"), format!("{indent}events: {{")];
        let inner = format!("{indent}  ");
        for (i, attr) in events.iter().enumerate() {
            let method = format!("__{id}_{}", attr.name);
            let comma = if i + 1 < events.len() { "," } else { "" };
            lines.push(format!("{inner}{}: \"{method}\"{comma}", attr.name));
        }
        lines.push(format!("{indent}}}"));
        lines
    }

    /// `stylesFactory: function():void { this.x = v; }`.
    pub(super) fn descriptor_styles(
        &mut self,
        attributes: &[Attribute],
        indent: &str,
        info: Option<&ComponentInfo>,
        fxg: bool,
    ) -> Vec<String> {
        let styles: Vec<&Attribute> = attributes
            .iter()
            // State-specific styles render as `SetStyle` overrides
            // (`Model.setStyle`, Model.java:489), not here.
            .filter(|a| !self.is_state_specific_attr(&a.name) && is_style_attr(&a.name, info))
            .collect();
        if styles.is_empty() {
            return Vec::new();
        }
        let mut lines = vec![
            format!("{indent},"),
            format!("{indent}stylesFactory: function():void {{"),
        ];
        let inner = format!("{indent}  ");
        for attr in styles {
            let ty = info
                .and_then(|info| info.styles.get(&attr.name))
                .and_then(|ty| ty.as_deref());
            if attr.value.trim().starts_with("@Embed(")
                && let Some(prop) = self.attr_embed_expr(&attr.value, ty)
            {
                lines.push(format!("{inner}this.{} = {prop};", attr.name));
                continue;
            }
            lines.push(format!(
                "{inner}this.{} = {};",
                attr.name,
                style_value_expr(&attr.name, &attr.value, info, fxg)
            ));
        }
        lines.push(format!("{indent}}}"));
        lines
    }
}

impl Codegen<'_> {
    /// Event-handler methods into the support stream (after property
    /// and children definitions, like `getSubDefinitionsIterator`).
    pub(super) fn build_event_methods(
        &mut self,
        attributes: &[Attribute],
        id: Option<&str>,
        info: Option<&ComponentInfo>,
        line: u32,
    ) {
        let id = id.unwrap_or_default();
        for attr in attributes {
            if !EVENT_ATTRS.contains(&attr.name.as_str()) {
                continue;
            }
            // Empty handlers warn (checked in flex-compiler-core) and are
            // not wired, matching ASC's behavior.
            if attr.value.trim().is_empty() {
                continue;
            }
            let method = format!("__{id}_{}", attr.name);
            let ty = event_type(&attr.name, info);
            self.import(&super::super::names::event_import(&attr.name, info));
            self.support.push(super::super::SupportEntry::Method(
                super::super::EventMethod {
                    name: method,
                    event_ty: ty.clone(),
                    body: attr.value.trim().to_string(),
                    line,
                },
            ));
        }
    }
}
