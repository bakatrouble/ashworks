//! Assembly: `ClassDef.vm` package-to-scripts emission.

use super::document::{is_flex_module_root, is_visual_root};
use super::header;
use super::names::implicit_imports;
use super::scaffold::{emit_binding_vars, emit_initialize};
// (style-rule preparation lives in trailing.rs)
use super::{Codegen, Emitter, Generated};

mod trailing;

/// `ClassDef.vm` constructor indent (8 spaces).
const INDENT: &str = "        ";

impl Codegen<'_> {
    pub(crate) fn assemble(mut self) -> Generated {
        let root_info = self.component_info_for(&self.root_class);
        let visual = is_visual_root(&self.root_class, root_info.as_ref());
        let module = visual && is_flex_module_root(&self.root_class, root_info.as_ref());
        let class_name = self.opts.class_name.clone();

        let style_rules = self.prepare_styles();
        // `MxmlDocument.getIsFlexApplication` (MxmlDocument.java:
        // 743-748): main document that is a container
        // (`StandardDefs.isContainer`, StandardDefs.java:762-766) or
        // — only at version >= 4 — a simple-style component
        // (`isSimpleStyleComponent`, :825-829). Without a harvested
        // component view the container/simple-style facts are
        // unknown and the main-document approximation stands.
        let flex_application = match &root_info {
            Some(info) => {
                let has = |name: &str| {
                    info.ancestors.contains(name) || self.root_class == name
                };
                let is_container =
                    has("mx.core.IContainer") || has("mx.core.Repeater");
                let is_simple_style = has("mx.styles.ISimpleStyleClient");
                self.opts.main_document
                    && (is_container || (!self.is_2006 && is_simple_style))
            }
            None => self.opts.main_document,
        };
        let styles_init = self::trailing::needs_styles_init(
            !style_rules.is_empty(),
            flex_application,
            &self.metadata,
        );
        self.prepare_bindings(&class_name);
        self.prepare_state_interfaces();
        // Unconditional `ClassDef` import seed; MXML 2006 seeds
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
            self.emit_module_factory(&mut e, &class_name, styles_init);
        }
        if visual {
            emit_initialize(&mut e, self.halo && !self.opts.renderer);
        }
        self.emit_scripts(&mut e);
        self.emit_support_defs(&mut e);
        if !self.bindings.is_empty() {
            self.emit_binding_support(&mut e, &class_name);
        }
        let after_bindings = !self.bindings.is_empty();
        if visual {
            self.emit_styles_init(
                &mut e,
                &class_name,
                &style_rules,
                after_bindings,
                styles_init,
            );
            // `@font-face` carriers declare after `_StylesInit`.
            self.emit_font_embeds(&mut e);
        }
        if !self.bindings.is_empty() {
            emit_binding_vars(&mut e);
        }
        e.push_line("}");
        e.push_blank();
        e.push_line("}");
        let (code, line_map) = e.finish();
        let watcher_chains = self.simple_watcher_chains();
        Generated {
            code,
            line_map,
            watcher_chains,
            has_bindings: !self.bindings.is_empty(),
            fonts: self.collected_fonts(),
            extra_units: std::mem::take(&mut self.renderer_units),
            class_refs: std::mem::take(&mut self.class_refs),
        }
    }

    /// Data bindings: only the `IBindingClient` interface import here.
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

    /// State imports, `IStateClient2`, and `[States]` metadata.
    fn prepare_state_interfaces(&mut self) {
        if self.state_names.is_empty() {
            return;
        }
        self.import("mx.states.State");
        // `StatesModel.java:109-113`: MXML 2009+ implements
        // `IStateClient2` and uses `AddItems`; MXML 2006 does neither.
        if !self.is_2006 {
            self.import("mx.states.AddItems");
            self.import("mx.core.IStateClient2");
            if !self.interfaces.iter().any(|i| i == "mx.core.IStateClient2") {
                self.interfaces.push("mx.core.IStateClient2".to_string());
            }
        }
        self.metadata
            .push(super::explicit_states::states_metadata(&self.state_names));
    }

    /// Package block, imports, metadata, class and members (`ClassDef.vm`).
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
            // `[ResourceBundle]` occupies the leading metadata blank.
            e.push_blank();
            if !self
                .metadata
                .first()
                .is_some_and(|md| md.starts_with("[ResourceBundle("))
            {
                e.push_blank();
            }
        }
        for md in self.swf_metadata_line().iter().chain(&self.metadata) {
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
        self::trailing::emit_members(e, &self.members);
    }

    /// `_documentDescriptor_` for Halo roots: 3 blanks, then the
    /// descriptor lines, then 1 blank before the constructor.
    fn emit_descriptor(&self, e: &mut Emitter) {
        if !self.halo || self.opts.renderer {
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
        for line in &self.layers.init_lines {
            e.push_line(&format!("        {line}"));
        }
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

    /// `_<Class>_bindingsSetup` plus the watcher-setup static.
    fn emit_binding_support(&mut self, e: &mut Emitter, class_name: &str) {
        e.push_blank();
        e.push_blank();
        e.push_line("    //  binding mgmt");
        self.emit_bindings_setup(e);
        e.push_blank();
        e.push_blank();
        if self.has_binding_tags || self.has_attr_two_way() {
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
        let root_info = self.component_info_for(&self.root_class);
        if self.support.is_empty()
            && self.decl_defs.is_empty()
            && self.layers.defs.is_empty()
            && !is_visual_root(&self.root_class, root_info.as_ref())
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
        // DesignLayer creators lead the support stream (their
        // declarations register ahead of ordinary sub-definitions;
        // `generateDesignLayerInitializers`,
        // ImplementationGenerator.java:2176-2188).
        entries.extend(self.layers.defs.iter().cloned());
        for defs_in in self.decl_defs.values() {
            entries.extend(defs_in.iter().cloned());
        }
        entries.extend(self.support.iter().cloned());
        if entries.is_empty() {
            // Bare comment (no definitions): three blanks.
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
