//! Property/style text checks and named/default rvalue validation
//! for `ElementValidator` (`gen::validate`): the `processPropertyText`
//! / `processStyleText` arms and the `processRValueNodes` dispatch
//! (AbstractBuilder.java:356-390, :636-688, :917-970). Split from
//! `validate.rs` for the line cap; same ledger, same rules.

use super::builder_dispatch::{is_at_clear, is_two_way_primary, multiple_property_message};
use super::builder_state::{RValueChild, rvalue_errors};
use super::text_runs::{lvalue_type, text_run_errors, text_runs};
use super::validate::{ElementValidator, text_content};
use super::values::{TextFlags, accepts_class_ref, is_binding_value, parse_typed_value};
use crate::dom::{Node, Tag};

impl ElementValidator<'_> {
    /// `processPropertyText` usage + parse checks
    /// (AbstractBuilder.java:356-390, :1305-1338): single-initializer is
    /// the caller's ledger, then read-only, then flag-driven parsing.
    #[allow(
        clippy::case_sensitive_file_extension_comparisons,
        reason = "Java checkImageType uses case-sensitive endsWith('.svg')"
    )]
    pub(crate) fn check_prop_value(
        &mut self,
        name: &str,
        prop: &super::model::PropertyInfo,
        value: &str,
        line: u32,
        state_specific: bool,
        binding: bool,
    ) {
        if !prop.writable {
            self.err(line, format!("Property '{name}' is read-only."));
            return;
        }
        if binding {
            return;
        }
        if is_at_clear(value) {
            // Post-parse AtClear arm (:376-381).
            if !state_specific {
                self.err(
                    line,
                    "@Clear may only be used with state-specific properties.".to_string(),
                );
            }
            return;
        }
        // `@Embed` needs a String-assignable or class-ref lvalue
        // (`TextParser.java:1007-1017`): `String` is assignable to
        // `Object`, so `Object`-typed properties (e.g.
        // `spark.primitives.BitmapImage.source`) accept embeds too.
        if value.starts_with("@Embed(") {
            if let Some(ty) = prop.type_name.as_deref()
                && ty != "String"
                && ty != "Object"
                && !accepts_class_ref(Some(ty))
            {
                self.err(
                    line,
                    format!("Initializer for '{name}': @Embed may not be used with type {ty}."),
                );
            }
            return;
        }
        if value.starts_with("@Resource(") {
            return;
        }
        // `checkImageType` (:1330-1338, :1419-1431): File-format SVG text.
        if prop.format.as_deref() == Some("File") && value.ends_with(".svg") {
            self.err(
                line,
                "The Flash player does not support loading SVG at runtime.  To embed SVG use the @Embed() compile time function.".to_string(),
            );
        }
        let Some(ty) = prop.type_name.as_deref() else {
            return;
        };
        // Flag computation (:367-372) over the shared `TextFlags`:
        // color conversion from `[Inspectable(format)]`, percentages
        // only with a reachable `[PercentProxy]` name.
        let flags = TextFlags {
            convert_color_names: prop.format.as_deref() == Some("Color"),
            allow_percentages: prop.percent_proxy && prop.percent_proxy_name.is_some(),
            ..Default::default()
        };
        if let Err(diags) = parse_typed_value(value, ty, flags) {
            for diag in &diags {
                self.err(line, diag.message(name));
            }
        }
    }

    /// `processStyleText` checks (AbstractBuilder.java:636-688):
    /// image type, two-way rejection, @Clear style arm, scalar parse.
    #[allow(
        clippy::case_sensitive_file_extension_comparisons,
        reason = "Java checkImageType uses case-sensitive endsWith('.svg')"
    )]
    pub(crate) fn check_style_value(
        &mut self,
        name: &str,
        value: &str,
        line: u32,
        state_specific: bool,
        binding: bool,
    ) {
        let format = self
            .info
            .style_formats
            .get(name)
            .and_then(Option::as_deref)
            .map(str::to_string);
        if format.as_deref() == Some("File") && value.ends_with(".svg") {
            self.err(
                line,
                "The Flash player does not support loading SVG at runtime.  To embed SVG use the @Embed() compile time function.".to_string(),
            );
        }
        if binding {
            if is_two_way_primary(value) {
                self.err(
                    line,
                    format!("Initializer for '{name}': two-way data binding expression not allowed here."),
                );
            }
            return;
        }
        if is_at_clear(value) {
            if !state_specific {
                self.err(
                    line,
                    "@Clear directive may only be used for state-specific style properties."
                        .to_string(),
                );
            }
            return;
        }
        let Some(ty) = self
            .info
            .styles
            .get(name)
            .and_then(Option::as_deref)
            .map(str::to_string)
        else {
            return;
        };
        if value.starts_with("@Embed(") {
            // Same assignability rule as the property arm above
            // (`TextParser.java:1007-1017`).
            if ty != "String" && ty != "Object" && !accepts_class_ref(Some(&ty)) {
                self.err(
                    line,
                    format!("Initializer for '{name}': @Embed may not be used with type {ty}."),
                );
            }
            return;
        }
        if value.starts_with("@Resource(") {
            return;
        }
        // `processStyleText` flags (:647-649): color conversion only,
        // percentages never allowed.
        let flags = TextFlags {
            convert_color_names: format.as_deref() == Some("Color"),
            ..Default::default()
        };
        if let Err(diags) = parse_typed_value(value, &ty, flags) {
            for diag in &diags {
                self.err(line, diag.message(name));
            }
        }
    }

    /// Validate one named-property child (`<s:label>…</s:label>`):
    /// `processPropertyNodes`/`processStyleNodes`/`processEffectNodes`
    /// (AbstractBuilder.java:756-905) — text values take the text arms,
    /// element values take the rvalue compatibility dispatch.
    pub fn named_child(&mut self, tag: &Tag, children: &[Node]) {
        let name = tag.local.clone();
        if let Some(prop) = self.info.properties.get(&name).cloned() {
            if !self.props.insert(name.clone()) {
                let message = multiple_property_message(
                    &name,
                    &self.class,
                    self.info.default_property.as_deref() == Some(&name),
                );
                self.err(tag.line, message);
                return;
            }
            if let Some(text) = text_content(children) {
                // Per-run text initializers (CDATA splits count):
                // two or more non-whitespace runs are multiple
                // initializers, and an `Array` lvalue with a concrete
                // element type rejects even one run.
                if is_binding_value(&text) {
                    self.check_prop_value(&name, &prop, text.trim(), tag.line, false, true);
                    return;
                }
                let runs = text_runs(children);
                let ty = lvalue_type(&prop).unwrap_or_default();
                let errs = text_run_errors(
                    &name,
                    &ty,
                    prop.array_element_type.as_deref(),
                    self.info.default_property.as_deref() == Some(name.as_str()),
                    &runs,
                    tag.line,
                );
                if !errs.is_empty() {
                    self.errors.extend(errs);
                    return;
                }
                self.check_prop_value(&name, &prop, text.trim(), tag.line, false, false);
                return;
            }
            if let Some(expected) = lvalue_type(&prop) {
                self.check_rvalues(&name, &expected, tag, children);
            }
            return;
        }
        if self.info.effects.contains(&name) {
            if !self.effects.insert(name.clone()) {
                self.err(
                    tag.line,
                    format!("Multiple initializers for effect '{name}'."),
                );
                return;
            }
            if let Some(text) = text_content(children)
                && is_two_way_primary(&text)
            {
                self.err(
                    tag.line,
                    format!("Initializer for '{name}': two-way data binding expression not allowed here."),
                );
            }
            return;
        }
        if self.info.styles.contains_key(&name) {
            if !self.styles.insert(name.clone()) {
                self.err(
                    tag.line,
                    format!("Multiple initializers for style '{name}'."),
                );
                return;
            }
            if let Some(text) = text_content(children) {
                self.check_style_value(
                    &name,
                    text.trim(),
                    tag.line,
                    false,
                    is_binding_value(&text),
                );
            } else if let Some(ty) = self
                .info
                .styles
                .get(&name)
                .and_then(Option::as_deref)
                .map(str::to_string)
            {
                self.check_rvalues(&name, &ty, tag, children);
            }
        }
        // Unknown named children keep their existing path.
    }

    /// Rvalue compatibility for a named property/style element
    /// (`processRValueNodes`, AbstractBuilder.java:917-970).
    pub(crate) fn check_rvalues(
        &mut self,
        name: &str,
        expected: &str,
        tag: &Tag,
        children: &[Node],
    ) {
        let elements: Vec<&Node> = children
            .iter()
            .filter(|child| !matches!(child, Node::Text(_)))
            .collect();
        if elements.is_empty() {
            // `checkNonEmpty`/`allowEmptyDefault` (:1586-1594): only
            // String/Array-typed named elements may be empty.
            if !matches!(expected, "String" | "Array") {
                self.err(
                    tag.line,
                    format!("Child tag initializer for type '{expected}' may not be empty."),
                );
            }
            return;
        }
        if expected == "Array" {
            return;
        }
        let mut rvalues = Vec::new();
        for child in &elements {
            let Node::Component { tag: child_tag, .. } = child else {
                return;
            };
            let Some(child_class) = self.model_child_class(child_tag) else {
                return;
            };
            rvalues.push(RValueChild {
                type_name: child_class,
                line: child_tag.line,
            });
        }
        let is_default = self.info.default_property.as_deref() == Some(name);
        let errors = rvalue_errors(name, expected, is_default, &rvalues, &|child, target| {
            self.assignable(child, target)
        });
        self.errors.extend(errors);
    }

    /// Validate default-content children: the default property takes
    /// the same `processRValueNodes` dispatch with
    /// `isDefaultProperty` messages. Array-typed defaults and content
    /// factories accept any children (existing rule).
    pub fn default_content(&mut self, parent_line: u32, children: &[&Node]) {
        let _ = parent_line;
        let components: Vec<&Tag> = children
            .iter()
            .filter_map(|child| match child {
                Node::Component { tag, .. } => Some(tag),
                _ => None,
            })
            .collect();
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
        if components.is_empty() {
            return;
        }
        // Non-component element children keep their existing path.
        if children
            .iter()
            .any(|child| !matches!(child, Node::Text(_) | Node::Component { .. }))
        {
            return;
        }
        let Some(default) = self.info.default_property.clone() else {
            return;
        };
        let Some(expected) = self.info.properties.get(&default).and_then(lvalue_type) else {
            return;
        };
        if expected == "Array" || super::names::uses_content_factory(Some(&self.info)) {
            return;
        }
        let mut rvalues = Vec::new();
        for child_tag in &components {
            let Some(child_class) = self.model_child_class(child_tag) else {
                return;
            };
            rvalues.push(RValueChild {
                type_name: child_class,
                line: child_tag.line,
            });
        }
        let errors = rvalue_errors(&default, &expected, true, &rvalues, &|child, target| {
            self.assignable(child, target)
        });
        self.errors.extend(errors);
    }
}
