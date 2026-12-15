//! Character-data (`textContent`) arms of the default-content
//! validation in `validate_text` (split for the 400-line cap):
//! `ChildNodeHandler.java:124-135` dispatch plus
//! `ComponentBuilder.java:647-661,768-782` and
//! `AbstractBuilder.java:754-759,1181-1196` outcomes.

use super::validate::ElementValidator;
use super::values::is_binding_value;

impl ElementValidator<'_> {
    /// Character-data children of a component: with a
    /// `[DefaultProperty]` a single text node is the property's
    /// text initializer (a deferred-instance lvalue rejects it
    /// outright, `TextParser.java:452-468`); multiple default nodes
    /// against a scalar property log `DefaultPropertyNotMultiple`
    /// once per node (`AbstractBuilder.java:1181-1196,1242-1255`).
    /// Without a default property the `textContent()` arm applies:
    /// mixed siblings, attribute initializers, or the text parsed
    /// as the component type itself (not serializable for component
    /// types). Array-typed defaults keep the element-type gap: the
    /// harvest carries no `[ArrayElementType]`, so text elements
    /// are not diagnosed here.
    pub(crate) fn check_text_content(&mut self, total: usize, texts: &[&String]) {
        let line = self.line;
        let Some(prop) = self.info.default_property.clone() else {
            if total > 1 {
                self.err(line, "Mixed content not allowed here.".to_string());
            } else if !(self.props.is_empty() && self.styles.is_empty() && self.effects.is_empty())
            {
                self.err(
                    line,
                    "Component may not have both a text initializer and attributes.".to_string(),
                );
            } else {
                self.err(
                    line,
                    format!(
                        "Initializer for '{}': values of type {} cannot be represented in text.",
                        self.class, self.class
                    ),
                );
            }
            return;
        };
        let prop_info = self.info.properties.get(&prop).cloned();
        let ty = prop_info.as_ref().and_then(|p| p.type_name.as_deref());
        let deferred = matches!(
            ty,
            Some("mx.core.IDeferredInstance" | "mx.core.ITransientDeferredInstance")
        );
        if total == 1 {
            if deferred {
                // `ErrInvalidTextForType` (`TextParser.java:459-468`):
                // the deferred-instance type itself is not text-parsable.
                self.err(
                    line,
                    format!(
                        "Initializer for '{prop}': cannot parse value of type {} from text '{}'.",
                        ty.unwrap_or_default(),
                        texts[0].trim()
                    ),
                );
            } else if let Some(p) = &prop_info {
                let text = texts[0].as_str();
                self.check_prop_value(&prop, p, text.trim(), line, false, is_binding_value(text));
            }
            return;
        }
        // Multiple default nodes: scalar lvalues reject every node
        // (`ErrLTypeNotMultiple`, AbstractBuilder.java:1185-1194).
        if !deferred && ty.is_some_and(|t| t != "Array") {
            for _ in 0..total {
                self.err(
                    line,
                    format!(
                        "Multiple initializer values for default property, '{prop}', of type '{}'.",
                        ty.unwrap_or_default()
                    ),
                );
            }
        }
    }
}
