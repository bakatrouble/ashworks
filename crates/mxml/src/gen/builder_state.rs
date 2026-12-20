//! State-attribute and rvalue dispatch (`AbstractBuilder.processStateAttributes`
//! AbstractBuilder.java:440-506, `MxmlDocument.validateStateFilters`
//! MxmlDocument.java:1102-1117, `processRValueNodes` compatibility
//! AbstractBuilder.java:917-970/:1203-1277, `DocumentBuilder`
//! `checkInvalidRootAttributes` DocumentBuilder.java:1354-1376,
//! `validateNestedDeclarationAttrs` :728-748, loader `[Frame]` names
//! `generateLoaderInfo` :1253-1273). Split from `builder_dispatch`
//! for the line cap; the rules are the same shared builder helpers.

use crate::dom::{Attribute, Node};

use super::Codegen;
use super::builder_dispatch::attr_value;
use super::model::{ComponentInfo, ValidationError};
use super::values::{is_binding_expression, parse_string_list};

/// `AbstractBuilder.processStateAttributes` (AbstractBuilder.java:
/// 440-506) plus `MxmlDocument.validateStateFilters`
/// (MxmlDocument.java:1102-1117): binding rejection on the filters,
/// ambiguous/resolution checks when `validate_filters` (the component
/// registration path), then item-policy value/usage errors, in
/// reference order.
#[must_use]
pub(crate) fn state_attr_errors(
    attributes: &[Attribute],
    line: u32,
    declared: &[String],
    groups: &[(String, Vec<String>)],
    validate_filters: bool,
) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    let mut push = |message: String| {
        errors.push(ValidationError { line, message });
    };
    let include = attr_value(attributes, "includeIn");
    let exclude = attr_value(attributes, "excludeFrom");
    let creation = attr_value(attributes, "itemCreationPolicy");
    let destruction = attr_value(attributes, "itemDestructionPolicy");
    for (name, value) in [("includeIn", include), ("excludeFrom", exclude)] {
        if value.is_some_and(is_binding_expression) {
            push(format!(
                "Initializer for '{name}': data binding expression not allowed here."
            ));
        }
    }
    if include.is_some() || exclude.is_some() {
        if validate_filters {
            let includes = parse_string_list(include);
            let excludes = parse_string_list(exclude);
            if !includes.is_empty() && !excludes.is_empty() {
                push(
                    "The includeIn and excludeFrom keywords may not be specified concurrently."
                        .to_string(),
                );
            } else {
                let unresolved = includes.iter().chain(excludes.iter()).find(|state| {
                    !declared.iter().any(|s| s == *state)
                        && !groups.iter().any(|(name, _)| name == *state)
                });
                if let Some(state) = unresolved {
                    push(format!(
                        "State '{state}' was referenced without being declared."
                    ));
                }
            }
        }
        if let Some(value) = creation
            && !matches!(value, "immediate" | "deferred")
        {
            push("Invalid value for itemCreationPolicy attribute. ".to_string());
        }
        if let Some(value) = destruction
            && !matches!(value, "auto" | "never")
        {
            push("Invalid value for itemDestructionPolicy attribute. ".to_string());
        }
        return errors;
    }
    if creation.is_some() {
        push(
            "itemCreationPolicy and itemDestructionPolicy attributes must accompany either the includeIn or excludeFrom attribute."
                .to_string(),
        );
    }
    if destruction.is_some() {
        push(
            "itemDestructionPolicy must accompany either the includeIn or excludeFrom attribute."
                .to_string(),
        );
    }
    errors
}

/// `DocumentBuilder.checkInvalidRootAttributes`
/// (DocumentBuilder.java:1354-1376): `id`, state filters, and item
/// policies on the root tag are each a single error, in that order.
#[must_use]
pub(crate) fn root_invalid_attr_errors(
    attributes: &[Attribute],
    line: u32,
) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    let mut push = |message: &str| {
        errors.push(ValidationError {
            line,
            message: message.to_string(),
        });
    };
    if attr_value(attributes, "id").is_some() {
        push("id attribute is not allowed on the root tag of a component.");
    }
    if attr_value(attributes, "includeIn").is_some()
        || attr_value(attributes, "excludeFrom").is_some()
    {
        push(
            "The includeIn and excludeFrom attributes are not allowed on the root tag of a component.",
        );
    }
    if attr_value(attributes, "itemCreationPolicy").is_some()
        || attr_value(attributes, "itemDestructionPolicy").is_some()
    {
        push(
            "The itemCreationPolicy and itemDestructionPolicy attributes are not allowed on the root tag of a component.",
        );
    }
    errors
}

/// `DocumentBuilder.DocumentChildNodeHandler.validateNestedDeclarationAttrs`
/// (DocumentBuilder.java:728-748): immediate `<Declarations>` children
/// may not carry state filters or item policies. Returns the single
/// reference error for filters first, then policies.
#[must_use]
pub(crate) fn declaration_state_attr_error(node: &Node) -> Option<ValidationError> {
    let (attributes, line) = match node {
        Node::Application {
            tag, attributes, ..
        }
        | Node::Component {
            tag, attributes, ..
        }
        | Node::Anonymous {
            tag, attributes, ..
        } => (attributes.as_slice(), tag.line),
        Node::Vector {
            attributes, line, ..
        }
        | Node::Xml {
            attributes, line, ..
        }
        | Node::HttpService {
            attributes, line, ..
        }
        | Node::RemoteObject {
            attributes, line, ..
        }
        | Node::WebService {
            attributes, line, ..
        } => (attributes.as_slice(), *line),
        _ => return None,
    };
    if line == 0 {
        return None;
    }
    let error = |message: &str| {
        Some(ValidationError {
            line,
            message: message.to_string(),
        })
    };
    if attr_value(attributes, "includeIn").is_some()
        || attr_value(attributes, "excludeFrom").is_some()
    {
        error(
            "The includeIn and excludeFrom attributes are not allowed on immediate children of the <Declarations> tag.",
        )
    } else if attr_value(attributes, "itemCreationPolicy").is_some()
        || attr_value(attributes, "itemDestructionPolicy").is_some()
    {
        error(
            "The itemCreationPolicy and itemDestructionPolicy attributes are not allowed on immediate children of the <Declarations> tag.",
        )
    } else {
        None
    }
}

/// One rvalue child for compatibility checks
/// (`AbstractBuilder.checkTypeCompatibility`, AbstractBuilder.java:
/// 1203-1277): resolved type name plus the child node's line.
pub(crate) struct RValueChild {
    pub type_name: String,
    pub line: u32,
}

/// `TypeCompatibility.check` outcomes that log
/// (TypeCompatibility.java:72-124; messages
/// `compiler_en.properties:248-253`). `OkCoerceToArray` for plain
/// `Array` lvalues is accepted by callers before this helper (the
/// element type is not harvested); `Object`/`*` lvalues accept every
/// singleton and coerce multiples without an element check.
pub(crate) fn rvalue_errors(
    lvalue: &str,
    expected: &str,
    is_default_property: bool,
    children: &[RValueChild],
    assignable: &dyn Fn(&str, &str) -> bool,
) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    let singleton = children.len() == 1;
    let push = |errors: &mut Vec<ValidationError>, child: &RValueChild, message: String| {
        errors.push(ValidationError {
            line: child.line,
            message,
        });
    };
    if let Some(elem) = expected
        .strip_prefix("Vector.<")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        for child in children {
            if assignable(&child.type_name, expected) || assignable(&child.type_name, elem) {
                continue;
            }
            let message = if singleton {
                format!(
                    "In initializer for '{lvalue}', type {} is not assignable to target type {expected} or target element type {elem}.",
                    child.type_name
                )
            } else {
                format!(
                    "In initializer for '{lvalue}', type {} is not assignable to target {expected} element type {elem}.",
                    child.type_name
                )
            };
            push(&mut errors, child, message);
        }
        return errors;
    }
    if matches!(expected, "Object" | "*") {
        return errors;
    }
    for child in children {
        if assignable(&child.type_name, expected) {
            continue;
        }
        let message = if singleton {
            if is_default_property {
                format!(
                    "'{}' is not assignable to the default property, '{lvalue}', of type '{expected}'.",
                    child.type_name
                )
            } else {
                format!(
                    "In initializer for '{lvalue}', type {} is not assignable to target type '{expected}'.",
                    child.type_name
                )
            }
        } else if is_default_property {
            format!(
                "Multiple initializer values for default property, '{lvalue}', of type '{expected}'."
            )
        } else {
            format!(
                "In initializer for '{lvalue}', multiple initializer values for target type {expected}."
            )
        };
        push(&mut errors, child, message);
    }
    errors
}

/// `[Frame]` metadata lines from `rootPostProcess` /
/// `generateLoaderInfo` (DocumentBuilder.java:1242-1273): user
/// `[Frame]` metadata falls back to `FlexInit`; otherwise the
/// harvested loader class names both companions, sanitized whole.
#[must_use]
pub(crate) fn frame_metadata_lines(
    has_frame_metadata: bool,
    factory: Option<&str>,
    class: &str,
) -> Vec<genco_lang_as3::Tokens> {
    let sanitize = |raw: String| {
        raw.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>()
    };
    if has_frame_metadata {
        return vec![super::genco_render::raw("[Frame(extraClass=\"FlexInit\")]")];
    }
    let Some(factory) = factory else {
        return Vec::new();
    };
    let init_name = sanitize(format!("_{class}_FlexInit"));
    let loader_name = sanitize(format!("_{class}_{}", factory.replace(':', ".")));
    vec![
        genco::quote!([Frame(extraClass=$(super::genco_render::quoted(&init_name)))]),
        genco::quote!([Frame(factoryClass=$(super::genco_render::quoted(&loader_name)))]),
    ]
}

impl Codegen<'_> {
    /// `validateNestedDeclarationAttrs` (DocumentBuilder.java:728-748)
    /// as a validation push for one declaration child.
    pub(crate) fn check_declaration_state_attrs(&mut self, node: &Node) {
        if let Some(error) = declaration_state_attr_error(node) {
            self.validation_errors.push(error);
        }
    }

    /// Root scoped-name validation (`ComponentAttributeHandler.invoke`,
    /// ComponentBuilder.java:385-422) over the root class view: valid
    /// scopes against unknown bases log `unknownAttributeError`;
    /// malformed/undeclared/language scopes log their diagnostics.
    /// Root override emission stays with the states-generator phase.
    pub(crate) fn check_root_scoped_attr(
        &mut self,
        attr: &Attribute,
        line: u32,
        info: Option<&ComponentInfo>,
    ) {
        use super::builder_dispatch::ScopedCheck;
        let push = |this: &mut Self, message: String| {
            this.validation_errors
                .push(ValidationError { line, message });
        };
        match super::builder_dispatch::check_scoped_name(
            &attr.name,
            line,
            self.is_2006,
            &self.state_names,
            &self.state_groups,
        ) {
            ScopedCheck::Unscoped => {}
            ScopedCheck::Valid(base, _state) => {
                if info.is_some_and(|info| {
                    !info.accepts(&base)
                        && !info.events.contains(&base)
                        && !super::manifest::EVENT_ATTRS.contains(&base.as_str())
                }) {
                    let message = super::model::unknown_attribute_message(
                        &base,
                        &self.prefix_ns,
                        &self.root_class.clone(),
                    );
                    push(self, message);
                }
            }
            ScopedCheck::Malformed => {
                let message = super::model::unknown_attribute_message(
                    &attr.name,
                    &self.prefix_ns,
                    &self.root_class.clone(),
                );
                push(self, message);
            }
            ScopedCheck::Error(error) => {
                self.validation_errors.push(error);
            }
        }
    }
}
