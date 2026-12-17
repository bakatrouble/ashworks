//! Default-content rvalue validation for `ElementValidator`
//! (`gen::validate`): the `processRValueNodes` dispatch for
//! default-property children (`AbstractBuilder.java:917-970,
//! 1203-1278` + `TypeCompatibility.java:61-113`). Split from
//! `validate_text` for the layout cap; same ledger, same rules.

use super::builder_state::{RValueChild, rvalue_errors};
use super::text_runs::{lvalue_type, text_run_errors};
use super::validate::ElementValidator;
use crate::dom::Node;

impl ElementValidator<'_> {
    /// Default-content rvalues with their resolved types (see
    /// `default_content`); `None` when a component child does not
    /// resolve (the existing lenient bail).
    fn default_rvalues(&self, children: &[&Node]) -> Option<Vec<(RValueChild, bool)>> {
        // Rvalues: component children resolve through the model
        // (unresolved keeps the existing lenient bail); value-node
        // children carry their language type (`NodeTypeResolver`
        // shapes: Model/Object → `Object`, primitives → their type).
        // Other kinds (Reparent, Binding, State, …) are not
        // default-property rvalues here.
        let mut rvalues: Vec<(RValueChild, bool)> = Vec::new();
        for child in children {
            match child {
                Node::Component { tag, .. } => {
                    if super::manifest::is_object_literal(tag) {
                        rvalues.push((
                            RValueChild {
                                type_name: "Object".to_string(),
                                line: tag.line,
                            },
                            true,
                        ));
                    } else {
                        let child_class = self.model_child_class(tag)?;
                        rvalues.push((
                            RValueChild {
                                type_name: child_class,
                                line: tag.line,
                            },
                            false,
                        ));
                    }
                }
                Node::Model { line, .. } => rvalues.push((
                    RValueChild {
                        type_name: "Object".to_string(),
                        line: *line,
                    },
                    true,
                )),
                Node::Xml { line, .. } => rvalues.push((
                    RValueChild {
                        type_name: "XML".to_string(),
                        line: *line,
                    },
                    true,
                )),
                Node::XmlList { line, .. } => rvalues.push((
                    RValueChild {
                        type_name: "XMLList".to_string(),
                        line: *line,
                    },
                    true,
                )),
                Node::Vector {
                    attributes, line, ..
                } => {
                    let elem = super::exprs::attr_value(attributes, "type")
                        .unwrap_or_else(|| "Object".to_string());
                    rvalues.push((
                        RValueChild {
                            type_name: format!("__AS3__.vec.Vector.<{elem}>"),
                            line: *line,
                        },
                        true,
                    ));
                }
                Node::Primitive { kind, line, .. } => rvalues.push((
                    RValueChild {
                        type_name: super::exprs::primitive_type(*kind).to_string(),
                        line: *line,
                    },
                    true,
                )),
                Node::Array { .. } => rvalues.push((
                    RValueChild {
                        type_name: "Array".to_string(),
                        // No source line in the port DOM for `Array` nodes.
                        line: 0,
                    },
                    true,
                )),
                Node::Anonymous { tag, .. } => rvalues.push((
                    RValueChild {
                        type_name: "Object".to_string(),
                        line: tag.line,
                    },
                    true,
                )),
                _ => {}
            }
        }
        Some(rvalues)
    }

    /// Strict assignability for the known language value types:
    /// identity, `*`/`Object`, raw `Vector`, or a harvested ancestor
    /// — never the lenient unknown-info pass.
    fn language_value_assignable(&self, ty: &str, target: &str) -> bool {
        target == "*"
            || target == "Object"
            || ty == target
            || (ty.contains(".Vector.<") && target.contains(".Vector.<"))
            || self
                .model
                .component_info(ty)
                .is_some_and(|info| info.ancestors.contains(target))
    }

    /// `Array`-typed default: value-node rvalues must be assignable
    /// to the target `Array` or its element type (singleton) / the
    /// element type (multiple), `AbstractBuilder` wording.
    fn check_array_values(&mut self, default: &str, elem: &str, rvalues: &[(RValueChild, bool)]) {
        let singleton = rvalues.len() == 1;
        for (child, is_value) in rvalues {
            if !is_value {
                continue;
            }
            let ty = child.type_name.as_str();
            let ok = if singleton {
                self.language_value_assignable(ty, "Array")
                    || self.language_value_assignable(ty, elem)
            } else {
                self.language_value_assignable(ty, elem)
            };
            if ok {
                continue;
            }
            let message = if singleton {
                format!(
                    "In initializer for '{default}', type {ty} is not assignable to target type Array or target element type {elem}."
                )
            } else {
                format!(
                    "In initializer for '{default}', type {ty} is not assignable to target Array element type {elem}."
                )
            };
            self.err(child.line, message);
        }
    }

    /// Validate default-content children: the default property takes
    /// the same `processRValueNodes` dispatch with
    /// `isDefaultProperty` messages (`AbstractBuilder.java:917-970,
    /// 1203-1278` + `TypeCompatibility.java:61-113`). Component
    /// children of `Array`-typed defaults keep the existing lenient
    /// rule (their element assignability rides the harvested model
    /// elsewhere); value-node children (`fx:Model`/`XML`/`Vector`,
    /// primitives, `fx:Object`/`Array`) carry known language types
    /// and are checked against the target/element types here.
    pub fn default_content(&mut self, parent_line: u32, children: &[&Node]) {
        let _ = parent_line;
        let texts: Vec<&String> = children
            .iter()
            .filter_map(|child| match child {
                Node::Text(text) if !text.trim().is_empty() => Some(text),
                _ => None,
            })
            .collect();
        if !texts.is_empty() {
            // Array[element] defaults with a harvested non-Object
            // element type diagnose text runs as element initializers
            // (`text_run_errors`); other text arms ride
            // `check_text_content` (validate_text_content.rs).
            if let Some(default) = self.info.default_property.clone()
                && let Some(prop) = self.info.properties.get(&default)
            {
                let ty = lvalue_type(prop).unwrap_or_default();
                if ty == "Array"
                    && prop
                        .array_element_type
                        .as_deref()
                        .is_some_and(|e| !matches!(e, "Object" | "*"))
                {
                    let runs: Vec<String> = texts.iter().map(|t| t.trim().to_string()).collect();
                    let errs = text_run_errors(
                        &default,
                        &ty,
                        prop.array_element_type.as_deref(),
                        true,
                        &runs,
                        self.line,
                    );
                    self.errors.extend(errs);
                    return;
                }
            }
            self.check_text_content(children.len(), &texts);
            return;
        }
        let Some(rvalues) = self.default_rvalues(children) else {
            return;
        };
        if rvalues.is_empty() {
            return;
        }
        let Some(default) = self.info.default_property.clone() else {
            return;
        };
        let Some(prop) = self.info.properties.get(&default).cloned() else {
            return;
        };
        let Some(expected) = lvalue_type(&prop) else {
            return;
        };
        if expected == "Array" {
            if let Some(elem) = prop.array_element_type.as_deref()
                && !matches!(elem, "Object" | "*")
            {
                self.check_array_values(&default, elem, &rvalues);
            }
            return;
        }
        if super::names::uses_content_factory(Some(&self.info)) {
            return;
        }
        let flat: Vec<RValueChild> = rvalues.into_iter().map(|(c, _)| c).collect();
        let errors = rvalue_errors(&default, &expected, true, &flat, &|child, target| {
            // Known language value types are never lenient-accepted:
            // a missing harvested view cannot make `Object`/`XML`
            // assignable to a scalar target.
            if matches!(
                child,
                "Object"
                    | "XML"
                    | "XMLList"
                    | "Array"
                    | "String"
                    | "Number"
                    | "int"
                    | "uint"
                    | "Boolean"
                    | "Class"
                    | "Function"
            ) || child.contains(".Vector.<")
            {
                self.language_value_assignable(child, target)
            } else {
                self.assignable(child, target)
            }
        });
        self.errors.extend(errors);
    }
}
