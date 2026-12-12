//! Assembly: `ClassDef.vm` package-to-scripts emission.

use super::document::{is_flex_module_root, is_visual_root};
use super::header;
use super::names::implicit_imports;
use super::scaffold::{emit_binding_vars, emit_initialize, emit_module_factory};
use super::values::{StyleRule, parse_style_rules, style_namespaces};
use super::{Codegen, Emitter, GenError, Generated};

mod trailing;

/// `ClassDef.vm` constructor indent (8 spaces).
const INDENT: &str = "        ";

impl Codegen<'_> {
    pub(crate) fn assemble(mut self) -> Result<Generated, GenError> {
        let visual = is_visual_root(&self.root_class);
        let module = visual && is_flex_module_root(&self.root_class);
        let class_name = self.opts.class_name.clone();

        let style_rules = self.prepare_styles()?;
        self.prepare_bindings(&class_name);
        self.prepare_state_interfaces();
        // Unconditional `ClassDef` import seed (`StandardDefs` +
        // `getStandardMxmlImports`): MXML 2006 documents seed
        // `flash.filters.*` instead of `mx.filters.*`.
        for seed in implicit_imports(self.is_2006) {
            self.import(seed);
        }
        if module {
            self.import("mx.core.IFlexModuleFactory");
        }
        // Declaration calls land in the `// properties` section, sorted
        // by id (`MxmlDocument.declarations` is a `TreeMap`).
        for call in self.decl_calls.values().cloned().collect::<Vec<_>>() {
            self.body.push(call);
        }

        let mut e = Emitter::new();
        let timestamp = self.opts.resolved_timestamp();
        header::emit_header(
            &mut e,
            &self.opts.package,
            &class_name,
            &self.opts.source_path,
            &timestamp,
        );
        self.emit_package_head(&mut e, &class_name);
        self.emit_descriptor(&mut e);
        self.emit_constructor(&mut e, &class_name, visual);
        if module {
            emit_module_factory(&mut e, &class_name, &self.root_style_inits);
        }
        if visual {
            emit_initialize(&mut e, self.halo);
        }
        self.emit_scripts(&mut e);
        self.emit_support_defs(&mut e);
        if !self.bindings.is_empty() {
            self.emit_binding_support(&mut e, &class_name);
        }
        let after_bindings = !self.bindings.is_empty();
        if visual {
            // `@font-face` carriers declare beside `_StylesInit`.
            for embed in &self.font_embeds {
                let params = embed
                    .attrs
                    .iter()
                    .map(|(k, v)| format!("{k}=\"{v}\""))
                    .collect::<Vec<_>>()
                    .join(", ");
                e.push_line(&format!("    [Embed({params})]"));
                e.push_line(&format!("    private static var {}:Class;", embed.prop));
            }
            self.emit_styles_init(&mut e, &class_name, &style_rules, after_bindings);
        }
        if !self.bindings.is_empty() {
            emit_binding_vars(&mut e);
        }
        e.push_line("}");
        e.push_blank();
        e.push_line("}");
        let (code, line_map) = e.finish();
        Ok(Generated { code, line_map })
    }

    /// CSS `@namespace` prefixes are authoritative; returns the parsed
    /// inline style rules (also collecting `@font-face` embeds).
    fn prepare_styles(&mut self) -> Result<Vec<StyleRule>, GenError> {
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
            let (rules, embeds) = parse_style_rules(&style.text, &self.prefix_ns)?;
            style_rules.extend(rules);
            for embed in embeds {
                if !self.font_embeds.iter().any(|e| e.prop == embed.prop) {
                    self.font_embeds.push(embed);
                }
            }
        }
        if !self.font_embeds.is_empty() {
            self.import("flash.text.Font");
        }
        Ok(style_rules)
    }

    /// Data bindings: attribute `{…}` spans become destinations; only
    /// the interface import is recorded here (`IBindingClient`).
    fn prepare_bindings(&mut self, _class_name: &str) {
        if self.bindings.is_empty() {
            return;
        }
        self.import("mx.binding.IBindingClient");
        if !self
            .interfaces
            .iter()
            .any(|i| i == "mx.binding.IBindingClient")
        {
            self.interfaces
                .push("mx.binding.IBindingClient".to_string());
        }
        // `dataProvider` bindings name the `IList` element type (the
        // reference imports the property type; the destination property
        // name is the stand-in until the builder type table exists).
        if self
            .bindings
            .iter()
            .any(|b| b.dest.rsplit('.').next().unwrap_or_default() == "dataProvider")
        {
            self.import("mx.collections.IList");
        }
    }

    /// State imports, the `IStateClient2` interface, and the `[States]`
    /// metadata (the `states` array itself is emitted by
    /// [`Codegen::finish_states`]).
    fn prepare_state_interfaces(&mut self) {
        if self.state_names.is_empty() {
            return;
        }
        self.import("mx.states.State");
        self.import("mx.states.AddItems");
        self.import("mx.core.DeferredInstanceFromFunction");
        self.import("mx.core.IStateClient2");
        if !self.interfaces.iter().any(|i| i == "mx.core.IStateClient2") {
            self.interfaces.push("mx.core.IStateClient2".to_string());
        }
        self.metadata.push(format!(
            "[States({})]",
            self.state_names
                .iter()
                .map(|s| format!("\"{s}\""))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    /// Package block, imports, metadata, class declaration, and members
    /// (`ClassDef.vm` header shape). The trailing-space `package ` (empty
    /// package) and the blank-line rhythm around metadata match the
    /// template's literal whitespace.
    fn emit_package_head(&self, e: &mut Emitter, class_name: &str) {
        if self.opts.package.is_empty() {
            e.push_line("package ");
        } else {
            e.push_line(&format!("package {}", self.opts.package));
        }
        e.push_line("{");
        e.push_blank();
        for import in &self.imports {
            // Compile-error-only mapping, like ClassDef.vm's import loop.
            e.embed_text_compile_only(&format!("import {import};"), 0);
        }
        if !self.imports.is_empty() {
            e.push_blank();
            e.push_blank();
        }
        for md in &self.metadata {
            for line in md.split('\n') {
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    continue;
                }
                e.embed_text(trimmed, 0);
            }
            // Fragment rhythm pinned from `mxmlc -keep` output: `[Frame]`
            // fragments carry a trailing blank line, `[SWF]` does not.
            if !md.starts_with("[SWF(") {
                e.push_blank();
            }
        }
        e.push_blank();
        let super_class = self.super_class.clone().unwrap_or_default();
        // `ClassDef.vm` (`#embedText("public class …")` /
        // `"    extends …"` / `"    implements …"`): the keyword lines
        // always break, with four-space continuations.
        e.embed_text(&format!("public class {class_name}"), 0);
        e.embed_text(&format!("    extends {super_class}"), 0);
        if !self.interfaces.is_empty() {
            e.embed_text(&format!("    implements {}", self.interfaces.join(", ")), 0);
        }
        e.push_line("{");
        e.push_blank();
        for (name, info) in &self.members {
            if info.inspectable {
                e.push_line("    [Inspectable]");
            }
            if info.auto {
                e.push_line("/**");
                e.push_line(" * @private");
                e.push_line(" **/");
            } else {
                e.push_line("    [Bindable]");
                e.push_line("\t/**");
                e.push_line(" * @private");
                e.push_line(" **/");
            }
            e.embed_text_compile_only(&format!("    public var {name} : {};", info.ty), 0);
            e.push_blank();
        }
    }

    /// `_documentDescriptor_` for Halo roots (after members, before the
    /// constructor): 4 blanks after the last member (or after `{`
    /// with no members), then 1 blank before the constructor.
    fn emit_descriptor(&self, e: &mut Emitter) {
        if !self.halo {
            for _ in 0..4 {
                e.push_blank();
            }
            return;
        }
        for _ in 0..3 {
            e.push_blank();
        }
        for line in &self.descriptor_lines {
            e.push_line(line);
        }
        e.push_blank();
    }

    /// Constructor: `super()`, `_document` wiring, binding setup call,
    /// the `// properties` section (root props, content, declaration
    /// calls, states), the `// events` section, and the initial
    /// `Binding.execute()` loop.
    fn emit_constructor(&mut self, e: &mut Emitter, class_name: &str, visual: bool) {
        e.push_line("    /**");
        e.push_line("     * @private");
        e.push_line("     **/");
        e.push_line(&format!("    public function {class_name}()"));
        e.push_line("    {");
        e.push_line("        super();");
        e.push_blank();
        if visual {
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
        e.push_blank();
        e.push_line("       ");
        e.push_line("        // properties");
        for line in &self.body {
            e.push_line(&format!("{INDENT}{line}"));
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
        } else if self.root_class == "mx.core.Application" {
            // Unexplained reference quirk: the lone `mx.core.Application`
            // root closes with 4 blanks where every other root (Spark or
            // Halo, with or without events) uses 12. Pinned from
            // `mxmlc -keep` output, not from the templates.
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

    /// `_<Class>_bindingsSetup` plus the watcher-setup static.
    fn emit_binding_support(&mut self, e: &mut Emitter, class_name: &str) {
        e.push_blank();
        e.push_blank();
        e.push_line("    //  binding mgmt");
        self.emit_bindings_setup(e);
        e.push_blank();
        e.push_blank();
        if self.has_binding_tags {
            self.emit_binding_exprs(e);
        }
        e.push_line("    /**");
        e.push_line("     * @private");
        e.push_line("     **/");
        e.push_line(
            "    public static function set watcherSetupUtil(watcherSetupUtil:IWatcherSetupUtil2):void",
        );
        e.push_line("    {");
        e.push_line(&format!(
            "        ({class_name})._watcherSetupUtil = watcherSetupUtil;"
        ));
        e.push_line("    }");
        e.push_blank();
        e.push_line("    private static var _watcherSetupUtil:IWatcherSetupUtil2;");
        e.push_blank();
        e.push_blank();
    }

    /// Supporting definitions in emission order; the comment is always
    /// emitted for visual roots (like `emitInitializerSupportDefs`).
    fn emit_support_defs(&mut self, e: &mut Emitter) {
        use super::document::is_visual_root;
        if self.support.is_empty() && self.decl_defs.is_empty() && !is_visual_root(&self.root_class)
        {
            return;
        }
        if self.scripts.is_empty() {
            e.push_blank();
        }
        e.push_blank();
        e.push_blank();
        e.push_blank();
        e.push_line(
            "    //  supporting function definitions for properties, events, styles, effects",
        );
        let mut entries: Vec<super::SupportEntry> = Vec::new();
        for defs_in in self.decl_defs.values() {
            entries.extend(defs_in.iter().cloned());
        }
        entries.extend(self.support.iter().cloned());
        if entries.is_empty() {
            // Bare comment (no definitions): three blanks, and the
            // `_StylesInit` leading blanks are skipped below.
            e.push_blank();
            e.push_blank();
            e.push_blank();
            return;
        }
        for (i, entry) in entries.iter().enumerate() {
            if i > 0 {
                e.push_blank();
            }
            match entry {
                super::SupportEntry::Def(def) => {
                    e.push_line(&format!("private function {}() : {}", def.name, def.ret));
                    e.push_line("{");
                    for line in &def.body {
                        e.push_line(&format!("\t{line}"));
                    }
                    e.push_line("}");
                }
                super::SupportEntry::Method(method) => {
                    super::scaffold::emit_event_method(e, method);
                }
            }
        }
    }
}
