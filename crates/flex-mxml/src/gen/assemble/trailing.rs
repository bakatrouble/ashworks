//! Trailing class-body sections: `_StylesInit` and raw `Script` text.

use super::super::values::{StyleRule, escape_as3_string, parse_style_rules, style_namespaces};
use super::super::{Codegen, Emitter};
use super::INDENT;

impl Codegen<'_> {
    /// `@font-face` embed carrier declarations beside `_StylesInit`:
    /// full-params embeds use the reference's single-quoted params
    /// and an instance var; legacy embeds keep the reduced form.
    pub(super) fn emit_font_embeds(&self, e: &mut Emitter) {
        for embed in &self.font_embeds {
            let params = if embed.full_params {
                embed
                    .attrs
                    .iter()
                    .map(|(k, v)| format!("{k}='{v}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                embed
                    .attrs
                    .iter()
                    .map(|(k, v)| format!("{k}=\"{v}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            e.push_line(&format!("    [Embed({params})]"));
            let (modifiers, fallback) = if embed.full_params {
                ("private", format!("private var {}:Class;", embed.prop))
            } else {
                (
                    "private static",
                    format!("private static var {}:Class;", embed.prop),
                )
            };
            let decl = super::super::genco_render::var_or(
                modifiers,
                &embed.prop,
                Some("Class"),
                None,
                fallback,
            );
            e.push_line(&format!("    {decl}"));
        }
    }

    /// MXML `@Embed(...)` attribute carriers (`ImplementationGenerator.
    /// generateEmbeds`, `:1585-1615`): one `[Embed(...)]` metadata line
    /// plus a `private var <name>:Class|String` carrier declaration.
    pub(super) fn emit_attr_embeds(&self, e: &mut Emitter) {
        for embed in &self.attr_embeds {
            let params = embed
                .attrs
                .iter()
                .map(|(k, v)| format!("{k}=\"{}\"", escape_as3_string(v)))
                .collect::<Vec<_>>()
                .join(", ");
            e.push_line(&format!("    [Embed({params})]"));
            let ty = if embed.str_type { "String" } else { "Class" };
            let decl = super::super::genco_render::var_or(
                "private",
                &embed.prop,
                Some(ty),
                None,
                format!("private var {}:{ty};", embed.prop),
            );
            e.push_line(&format!("    {decl}"));
        }
    }

    pub(super) fn emit_module_factory(&self, e: &mut Emitter, class_name: &str, styles_init: bool) {
        super::super::scaffold::emit_module(
            e,
            class_name,
            &self.root_style_inits,
            self.opts.renderer,
            styles_init,
        );
    }

    /// `_StylesInit` (`StyleDef.vm` shape): one `CSSSelector` +
    /// `CSSStyleDeclaration` + factory per type selector, then any
    /// `source=` style loads.
    pub(super) fn emit_styles_init(
        &mut self,
        e: &mut Emitter,
        class_name: &str,
        style_rules: &[StyleRule],
        after_bindings: bool,
        styles_init: bool,
    ) {
        if self.opts.renderer || !styles_init {
            return;
        }
        if after_bindings {
            // `emit_binding_support` already ends with the two blanks.
        } else if self.support.is_empty() && self.decl_defs.is_empty() {
            // Bare support comment already ends with three blanks.
        } else {
            e.push_blank();
            e.push_blank();
            e.push_blank();
            e.push_blank();
        }
        e.push_line(&format!(
            "    mx_internal var _{class_name}_StylesInit_done:Boolean = false;"
        ));
        e.push_blank();
        e.push_line(&format!(
            "    mx_internal function _{class_name}_StylesInit():void"
        ));
        e.push_line("    {");
        e.push_line("        //  only add our style defs to the style manager once");
        e.push_line(&format!(
            "        if (mx_internal::_{class_name}_StylesInit_done)"
        ));
        e.push_line("            return;");
        e.push_line("        else");
        e.push_line(&format!(
            "            mx_internal::_{class_name}_StylesInit_done = true;"
        ));
        e.push_line("            ");
        for (local_name, local_ty) in [("style", "CSSStyleDeclaration"), ("effects", "Array")] {
            let decl = super::super::genco_render::var_or(
                "",
                local_name,
                Some(local_ty),
                None,
                format!("var {local_name}:{local_ty};"),
            );
            e.push_line(&format!("        {decl}"));
        }
        e.push_line("                    ");
        e.push_blank();
        for (local_name, local_ty) in [
            ("conditions", "Array"),
            ("condition", "CSSCondition"),
            ("selector", "CSSSelector"),
        ] {
            let decl = super::super::genco_render::var_or(
                "",
                local_name,
                Some(local_ty),
                None,
                format!("var {local_name}:{local_ty};"),
            );
            e.push_line(&format!("        {decl}"));
        }
        e.push_blank();
        super::super::scaffold::emit_style_rules(e, style_rules);
        // No document-level `Font.registerFont`: the reference
        // registers embedded fonts through the loader's
        // `info()["fonts"]` + `EmbeddedFontRegistry`.
        for style in &self.styles {
            if let Some(source) = &style.source {
                e.push_line(&format!(
                    "        styleManager.loadStyleDeclarations(\"{}\");",
                    escape_as3_string(source)
                ));
            }
        }
        e.push_line("        styleManager.initProtoChainRoots();");
        e.push_line("    }");
        let trailing = if after_bindings { 3 } else { 4 };
        for _ in 0..trailing {
            e.push_blank();
        }
    }

    /// Raw `Script` text after `initialize()` (the reference interleaves
    /// scripts in class-body order; with one hoisted block this is the
    /// same position relative to support definitions). The two template
    /// blanks precede the script's own leading lines.
    pub(super) fn emit_scripts(&self, e: &mut Emitter) {
        if self.scripts.is_empty() {
            return;
        }
        e.push_blank();
        e.push_blank();
        for script in &self.scripts {
            for line in script.split('\n') {
                e.embed_text(line, 0);
            }
        }
    }
}

/// `ClassDefLib.vm:587`: `_StylesInit` is emitted only when the document
/// has style defs or is a Flex application (`MxmlDocument.java:743`);
/// main Applications carry `[Frame(extraClass=…)]`.
pub(super) fn needs_styles_init(
    has_style_rules: bool,
    is_flex_application: bool,
    _metadata: &[String],
) -> bool {
    // `MxmlDocument.getIsFlexApplication()` (:743): main document and a
    // container/simple-style component. Every visual main document takes
    // that branch; the caller has already gated on visual roots.
    has_style_rules || is_flex_application
}

/// Class member declarations with `ClassDef.vm:87-92` metadata:
/// `[Inspectable]` for auto declarations, `[Bindable]` unless the id is
/// autogenerated without ensured bindability. Names that are already
/// properties of the root type are suppressed
/// (`MxmlDocument.java:343-359`): their assignments ride the inherited
/// property (`MXTreeItemRenderer.as:104,112` setter shape).
pub(super) fn emit_members(
    e: &mut Emitter,
    members: &std::collections::BTreeMap<String, super::super::scope::MemberInfo>,
    model: Option<&std::sync::Arc<dyn super::super::model::ComponentModel>>,
    super_class: &str,
) {
    let root_props = model
        .and_then(|m| m.component_info(super_class))
        .map_or_default(|info| info.properties);
    for (name, info) in members {
        if root_props.contains_key(name) {
            continue;
        }
        if info.inspectable || info.bindable {
            e.push_line("    [Inspectable]");
        }
        if !info.auto || info.bindable {
            e.push_line("    [Bindable]");
        }
        if info.auto {
            e.push_line("/**");
            e.push_line(" * @private");
            e.push_line(" **/");
        } else {
            e.push_line("\t/**");
            e.push_line(" * @private");
            e.push_line(" **/");
        }
        // Inside a repeater the Java declaration type is `Array`
        // (`InitializedPropertyDeclaration.java:57`); `ty` stays the
        // model class for lookups.
        let decl_ty = if info.repeater_array {
            "Array"
        } else {
            info.ty.as_str()
        };
        // Genco-as3 signature surface with manual fallback
        // (FLEX-30 follow-up 2).
        let decl = super::super::genco_render::render_member_var(name, decl_ty)
            .unwrap_or_else(|| format!("public var {name} : {decl_ty};"));
        e.embed_text_compile_only(&format!("    {decl}"), 0);
        e.push_blank();
    }
}

impl super::super::Codegen<'_> {
    /// Java `Model.ensureBindable` (`ComponentBuilder.java:405`): an
    /// autogenerated member targeted by a state override carries `[Bindable]`.
    pub(crate) fn ensure_auto_bindable(&mut self, name: &str) {
        if let Some(info) = self.members.get_mut(name)
            && info.auto
        {
            info.bindable = true;
        }
    }
}

impl Codegen<'_> {
    /// CSS `@namespace` prefixes are authoritative; returns the parsed
    /// inline style rules (also collecting `@font-face` embeds).
    pub(super) fn prepare_styles(&mut self) -> Vec<StyleRule> {
        for style in &self.styles {
            for (p, u) in style_namespaces(&style.text) {
                if let Some(slot) = self.prefix_ns.iter_mut().find(|(q, _)| q == &p) {
                    slot.1 = u;
                } else {
                    self.prefix_ns.push((p, u));
                }
            }
        }
        let mut style_rules = Vec::new();
        for style in &self.styles {
            if style.text.trim().is_empty() {
                continue;
            }
            let (rules, embeds) = parse_style_rules(
                &style.text,
                &self.prefix_ns,
                style.line,
                self.opts.embed_base.as_deref(),
            );
            style_rules.extend(rules);
            for embed in embeds {
                if !self.font_embeds.iter().any(|e| e.prop == embed.prop) {
                    self.font_embeds.push(embed);
                }
            }
        }
        style_rules
    }
}

impl Codegen<'_> {
    /// Constructor: `super()`, `_document` wiring, binding setup call,
    /// the `// properties` section (root props, content, declaration
    /// calls, states), the `// events` section, and the initial
    /// `Binding.execute()` loop.
    pub(super) fn emit_constructor(&mut self, e: &mut Emitter, class_name: &str, visual: bool) {
        e.push_line("    /**");
        e.push_line("     * @private");
        e.push_line("     **/");
        let ctor = super::super::genco_render::signature_or(
            "public",
            class_name,
            &[],
            None,
            format!("public function {class_name}()"),
        );
        e.push_line(&format!("    {ctor}"));
        e.push_line("    {");
        e.push_line("        super();");
        e.push_blank();
        if visual && !self.opts.renderer {
            // `ClassDef.vm`: the document must be set before `initialize()`
            // because children can access their parent's document in
            // `executeBindings()`.
            e.push_line("        mx_internal::_document = this;");
            e.push_blank();
            e.push_blank();
        }
        if !self.bindings.is_empty() {
            self.emit_binding_initializers(e);
        } else if visual {
            e.push_blank();
            e.push_blank();
        }
        e.push_line("        // layer initializers");
        for (line, mxml_line) in &self.layers.init_lines {
            // Layer initializer calls flush the DesignLayer
            // element's line (bin-SDK ABC probe, ctor first flush).
            let mxml_line = usize::try_from(*mxml_line).unwrap_or(0);
            e.embed_text(&format!("        {line}"), mxml_line);
        }
        e.push_blank();
        e.push_line("       ");
        e.push_line("        // properties");
        for line in &self.body {
            e.push_line(&format!("{INDENT}{line}"));
        }
        // Declaration calls (`MxmlDocument.declarations` TreeMap
        // order): each maps to its declaring element's line
        // (ctor DebugLine for `fx:Array items` is the Array line).
        for (id, call) in &self.decl_calls {
            let mxml_line = self
                .members
                .get(id)
                .map_or(0, |member| usize::try_from(member.line).unwrap_or(0));
            e.embed_text(&format!("{INDENT}{call}"), mxml_line);
        }
        e.push_blank();
        e.push_blank();
        e.push_line("        // events");
        for line in &self.root_events {
            e.push_line(&format!("{INDENT}{line}"));
        }
        for line in &self.states_lines {
            e.push_line(&format!("{INDENT}{line}"));
        }
        if !self.bindings.is_empty() {
            for _ in 0..10 {
                e.push_blank();
            }
            e.push_line("        for (var i:uint = 0; i < bindings.length; i++)");
            e.push_line("        {");
            e.push_line("            Binding(bindings[i]).execute();");
            e.push_line("        }");
            e.push_blank();
            e.push_blank();
        } else if self.is_2006 {
            // Version-gated states declaration: `MxmlDocument.
            // getStatesDeclaration` (`MxmlDocument.java:1023-1027`)
            // returns an empty fragment list below version 4, so a
            // 2006 document's constructor closes with only the
            // `emitInitialBindingExecutions` macro blanks (4). At
            // version >= 4, `StatesGenerator.
            // getStatesInitializerFragments` (`StatesGenerator.java:
            // 75-90`) additionally emits four `"\n"` separator
            // fragments (8 blank lines through the `ClassDef.vm`
            // foreach), for 12 total. Verified against `mxmlc -keep`
            // output for `mx:Application`/`mx:VBox` (2006, 4 blanks)
            // vs `s:Application`/`s:Group` (2009, 12 blanks).
            for _ in 0..4 {
                e.push_blank();
            }
        } else {
            for _ in 0..12 {
                e.push_blank();
            }
        }
        e.push_line("    }");
    }
}
