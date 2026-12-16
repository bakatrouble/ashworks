//! `@Embed(...)` attribute-value carriers on the Spark factory path.

use super::super::Codegen;
use super::super::model::ComponentInfo;
use super::super::values::resolved_value_type;

impl Codegen<'_> {
    /// Carrier expression for a named component property assigned
    /// `@Embed(...)` (`AbstractBuilder.embed`), or `None` for ordinary
    /// values. The registered carrier type follows the property's
    /// resolved type.
    pub(super) fn embed_property_value(
        &mut self,
        name: &str,
        value: &str,
        info: Option<&ComponentInfo>,
    ) -> Option<String> {
        if !value.trim().starts_with("@Embed(") {
            return None;
        }
        let ty = resolved_value_type(name, info);
        self.attr_embed_expr(value, ty.as_deref())
    }

    /// Carrier expression for a `setStyle` value assigned `@Embed(...)`,
    /// using the style's manifest type (`String` vs `Class`).
    pub(super) fn embed_style_value(&mut self, value: &str, ty: Option<&str>) -> Option<String> {
        if !value.trim().starts_with("@Embed(") {
            return None;
        }
        self.attr_embed_expr(value, ty)
    }
}
