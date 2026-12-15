//! `<s:states>` initializer validation (`AbstractBuilder.
//! processPropertyNodes`/`processPropertyText`/`processRValueNodes`,
//! AbstractBuilder.java:754-787,917-968,1203-1278 +
//! `TypeCompatibility.check`, TypeCompatibility.java:61-113): the
//! `states` property is `Array` with element type `mx.states.State`,
//! so a text-only body goes through the text parser (element type
//! not serializable, then the Array parse fails) and element bodies
//! go through the Array-coercion compatibility dispatch (singleton
//! wording differs from the multiple-rvalue wording).

use crate::dom::Node;

use super::Codegen;
use super::exprs::primitive_type;
use super::model::ValidationError;
use super::validate::text_content;
use super::values::{TextFlags, is_binding_value, parse_value};

/// `UIComponent.states` element type (`[ArrayElementType]` on the
/// property; the compatibility messages name it in dotted form).
const STATE_ELEM: &str = "mx.states.State";

impl Codegen<'_> {
    /// Walk the document for `states` property elements anywhere a
    /// component child may appear (root or nested, DesignLayer
    /// included) and validate each initializer.
    pub(crate) fn check_states_elements(&mut self, node: &Node) {
        for child in super::builder_dispatch::children_of(node) {
            if let Node::Component {
                tag,
                children: kids,
                ..
            } = child
                && tag.local == "states"
                && Self::is_named_property(child)
            {
                self.check_states_value(tag.line, kids);
            }
            self.check_states_elements(child);
        }
    }

    fn check_states_value(&mut self, line: u32, children: &[Node]) {
        if children.is_empty() {
            return;
        }
        if let Some(text) = text_content(children) {
            if text.trim().is_empty() || is_binding_value(&text) {
                return;
            }
            // `processPropertyText` -> `TextParser.parseValue(text,
            // Array, State)`: the singleton coercion parses the text
            // as the element type first (not serializable), then the
            // Array parse itself fails.
            if let Err(diags) = parse_value(&text, "Array", STATE_ELEM, TextFlags::default()) {
                for diag in &diags {
                    self.validation_errors.push(ValidationError {
                        line,
                        message: diag.message("states"),
                    });
                }
            }
            return;
        }
        let mut rvalues: Vec<(String, u32)> = Vec::new();
        for child in children {
            match child {
                Node::Text(_) => rvalues.push(("Object".to_string(), line)),
                Node::State { line: l, .. } => rvalues.push((STATE_ELEM.to_string(), *l)),
                Node::Component { tag, .. } => {
                    let Some(class) =
                        super::manifest::resolve_tag_class(tag, self.opts.package_classes.as_ref())
                    else {
                        continue;
                    };
                    // Without a type-table view the port stays lenient
                    // (the `ElementValidator.assignable` rule).
                    if self.component_info_for(&class).is_none() {
                        continue;
                    }
                    rvalues.push((class, tag.line));
                }
                Node::Primitive { kind, line: l, .. } => {
                    rvalues.push((primitive_type(*kind).to_string(), *l));
                }
                _ => {}
            }
        }
        let singleton = rvalues.len() == 1;
        for (ty, l) in rvalues {
            let elem_ok = ty == STATE_ELEM
                || self
                    .component_info_for(&ty)
                    .is_some_and(|info| info.ancestors.contains(STATE_ELEM));
            if singleton {
                if elem_ok || ty == "Array" {
                    continue;
                }
                self.validation_errors.push(ValidationError {
                    line: l,
                    message: format!(
                        "In initializer for 'states', type {ty} is not assignable to target type Array or target element type {STATE_ELEM}."
                    ),
                });
            } else if !elem_ok {
                self.validation_errors.push(ValidationError {
                    line: l,
                    message: format!(
                        "In initializer for 'states', type {ty} is not assignable to target Array element type {STATE_ELEM}."
                    ),
                });
            }
        }
    }
}
