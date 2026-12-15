//! Descriptor default-content text-run checks (split from
//! `children.rs` for the 400-line cap).

use crate::dom::Node;

use super::super::Codegen;

impl Codegen<'_> {
    /// Default-content text runs against the default property
    /// (`processPropertyNodes` on the CDATA/text children,
    /// AbstractBuilder.java:917-970): each non-whitespace run is an
    /// initializer. Two or more runs are multiple initializers for
    /// the (non-serializable) default type; one run against a
    /// concrete `Array[element]` default logs the `parseArray` pair.
    /// Descriptor children never reach the factory `validate_element`
    /// walk, so the check lives here (model-free fallback:
    /// `mxmlContent`/`text` defaults keep the same wording with the
    /// harvest supplying the element type when present).
    pub(super) fn check_descriptor_text_runs(&mut self, class: &str, children: &[Node], line: u32) {
        let runs: Vec<String> = children
            .iter()
            .filter_map(|child| match child {
                Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
                _ => None,
            })
            .collect();
        if runs.is_empty() {
            return;
        }
        let info = self.component_info_for(class);
        let default = info
            .as_ref()
            .and_then(|i| i.default_property.clone())
            .or_else(|| {
                super::super::explicit_states::framework_default_property(class).map(str::to_string)
            });
        // `mxmlContent` is the implicit default of every
        // `GroupBase` descendant (Spark components without an
        // explicit `[DefaultProperty]` fall back to it in
        // `DescriptorGenerator`); the check only fires when the
        // event model proves a default exists, except the
        // framework-known `Label.text` shape below.
        let (name, ty, elem) = match (&default, &info) {
            (Some(d), Some(i)) => {
                let prop = i.properties.get(d);
                (
                    d.clone(),
                    prop.and_then(|p| p.type_name.clone())
                        .unwrap_or_else(|| "String".to_string()),
                    prop.and_then(|p| p.array_element_type.clone()),
                )
            }
            (Some(d), None) => (d.clone(), "String".to_string(), None),
            (None, _) => {
                // No harvested default: the text-bearing framework
                // classes (`spark.components.Label` etc.) carry
                // `text` as their default in the reference type
                // table; stay silent for everything else.
                if !matches!(
                    class,
                    "spark.components.Label"
                        | "spark.components.TextArea"
                        | "spark.components.TextInput"
                        | "mx.controls.Label"
                        | "mx.controls.Text"
                        | "mx.controls.TextArea"
                        | "mx.controls.TextInput"
                ) {
                    return;
                }
                ("text".to_string(), "String".to_string(), None)
            }
        };
        let errs = super::super::text_runs::text_run_errors_for(
            &name,
            &ty,
            elem.as_deref(),
            true,
            &runs,
            line,
        );
        self.validation_errors.extend(errs);
    }
}
