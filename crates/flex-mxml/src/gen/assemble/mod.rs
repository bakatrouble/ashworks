//! Assembly: `ClassDef.vm` package-to-scripts emission.

use super::document::{is_flex_module_root, is_visual_root};
use super::header;
use super::names::implicit_imports;
use super::scaffold::{emit_binding_vars, emit_initialize};
use super::script_scan::{wants_initialize, wants_module_factory};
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
        // `MxmlDocument.getIsFlexApplication` (`MxmlDocument.java:743-748`):
        // container, or (v>=4) simple-style component; without a harvested
        // view the main-document approximation stands.
        let flex_application = match &root_info {
            Some(info) => {
                let has = |name: &str| info.ancestors.contains(name) || self.root_class == name;
                let is_container = has("mx.core.IContainer") || has("mx.core.Repeater");
                let is_simple_style = has("mx.styles.ISimpleStyleClient");
                self.opts.main_document && (is_container || (!self.is_2006 && is_simple_style))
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
        // `flash.filters.*` instead of `mx.filters.*`. AIR compiles
        // add the AIR-only seeds (`InterfaceCompiler.java:742,760`,
        // same DocumentInfo seed feeding both generated classes).
        for seed in implicit_imports(self.is_2006, self.opts.compiling_for_air) {
            self.import(seed);
        }
        if module {
            self.import("mx.core.IFlexModuleFactory");
        }
        // Declaration calls land sorted by id at the end of the ctor
        // `// properties` section (`MxmlDocument.declarations`
        // TreeMap); emitted in `emit_constructor` so each call line
        // maps to its declaring element's line.

        let mut e = Emitter::new();
        header::emit_header(
            &mut e,
            &self.opts.package,
            &class_name,
            &self.opts.source_path,
        );
        self.emit_package_head(&mut e, &class_name);
        self.emit_descriptor(&mut e);
        self.emit_constructor(&mut e, &class_name, visual);
        if module && wants_module_factory(&self.scripts) {
            self.emit_module_factory(&mut e, &class_name, styles_init);
        }
        if visual && wants_initialize(&self.scripts) {
            emit_initialize(&mut e, self.halo && !self.opts.renderer);
        }
        self.emit_scripts(&mut e);
        self.emit_support_defs(&mut e);
        self.emit_attr_embeds(&mut e);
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
        e.push_tokens(super::genco_render::close_brace(""));
        e.push_blank();
        e.push_tokens(super::genco_render::close_brace(""));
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
            .any(|b| b.dest_text().rsplit('.').next().unwrap_or_default() == "dataProvider")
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
        // `IStateClient2`; MXML 2006 does not. (`AddItems` is
        // imported by `finish_states` only when an override is
        // emitted, matching the referenced-classes-only template.)
        if !self.is_2006 {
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
            {
                let mut tokens = genco::quote!(package);
                tokens.append(" ");
                e.push_tokens(tokens);
            }
        } else {
            let package = &self.opts.package;
            e.push_tokens(genco::quote!(package $package));
        }
        e.push_tokens(super::genco_render::open_brace(""));
        e.push_blank();
        for import in &self.imports {
            // Compile-error-only mapping, like ClassDef.vm's import loop.
            e.embed_tokens_compile_only(genco_as3::ImportDirectiveItem::tokens(import), 0);
        }
        if !self.imports.is_empty() {
            // `[ResourceBundle]` occupies the leading metadata blank.
            e.push_blank();
            if !self.metadata.first().is_some_and(|md| {
                super::genco_render::render_line(md).starts_with("[ResourceBundle(")
            }) {
                e.push_blank();
            }
        }
        for md in self.swf_metadata_line().iter().chain(&self.metadata) {
            let text = super::genco_render::render_line(md);
            for line in text.split('\n') {
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    continue;
                }
                e.embed_tokens(super::genco_render::raw(trimmed), 0);
            }
            // Fragment rhythm pinned from `mxmlc -keep` output: `[Frame]`
            // fragments carry a trailing blank line, `[SWF]` does not.
            if !text.starts_with("[SWF(") {
                e.push_blank();
            }
        }
        e.push_blank();
        let super_class = self.super_class.clone().unwrap_or_default();
        // `ClassDef.vm` keyword lines always break (4-space continuations).
        let (class_ref, super_ref) = (class_name, &super_class);
        e.embed_tokens(genco::quote!(public class $class_ref), 0);
        e.embed_tokens(
            super::genco_render::indented("    ", genco::quote!(extends $super_ref)),
            0,
        );
        if !self.interfaces.is_empty() {
            let implements = self.interfaces.join(", ");
            e.embed_tokens(
                super::genco_render::indented("    ", genco::quote!(implements $implements)),
                0,
            );
        }
        e.push_tokens(super::genco_render::open_brace(""));
        e.push_blank();
        self::trailing::emit_members(
            e,
            &self.members,
            self.opts.component_model.as_ref(),
            &super_class,
        );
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
            e.push_tokens(line.clone());
        }
        e.push_blank();
    }

    /// `_<Class>_bindingsSetup` plus the watcher-setup static.
    fn emit_binding_support(&mut self, e: &mut Emitter, class_name: &str) {
        e.push_blank();
        e.push_blank();
        e.push_tokens(super::genco_render::indented(
            "    ",
            genco_as3::CommentItem::tokens(" binding mgmt"),
        ));
        self.emit_bindings_setup(e);
        e.push_blank();
        e.push_blank();
        if self.has_binding_tags || self.has_attr_two_way() {
            self.emit_binding_exprs(e);
        }
        e.push_tokens(super::genco_render::doc_block(&[
            "    /**",
            "     * @private",
            "     **/",
        ]));
        e.push_signature_tokens(super::genco_render::indented(
            "    ",
            genco::quote!(public static function set watcherSetupUtil(watcherSetupUtil:IWatcherSetupUtil2):void),
        ));
        e.push_tokens(super::genco_render::open_brace("    "));
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(($class_name)._watcherSetupUtil = watcherSetupUtil;),
        ));
        e.push_tokens(super::genco_render::close_brace("    "));
        e.push_blank();
        e.push_tokens(super::genco_render::indented(
            "    ",
            genco::quote!(private static var _watcherSetupUtil:IWatcherSetupUtil2;),
        ));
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
        e.push_tokens(super::genco_render::indented(
            "    ",
            genco_as3::CommentItem::tokens(
                " supporting function definitions for properties, events, styles, effects",
            ),
        ));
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
                    // Genco-as3 signature surface (FLEX-30 follow-up
                    // 2, FLEX-284 fallback removal). Every line
                    // maps to the built element's line: in the
                    // reference AST mode (default) the factory AST
                    // nodes all carry the element position, so the
                    // entry flush, each statement flush (including
                    // `var temp`, the `temp.document` wiring and
                    // `return`), and the temp slot all land there
                    // (bin-SDK ABC probe). Model assignments carry
                    // per-line overrides (`body_lines`).
                    let lines = super::genco_render::support_def_lines(def);
                    let aligned = lines.len() == def.body.len() + 3;
                    for (idx, line) in lines.iter().enumerate() {
                        let override_line = if aligned && (2..lines.len() - 1).contains(&idx) {
                            def.body_lines.get(idx - 2).copied().unwrap_or(0)
                        } else {
                            0
                        };
                        let mapped_line = if override_line > 0 {
                            override_line
                        } else {
                            def.line
                        };
                        let mxml_line = usize::try_from(mapped_line).unwrap_or(0);
                        e.embed_text(line, mxml_line);
                    }
                }
                super::SupportEntry::Method(method) => {
                    super::scaffold::emit_event_method(e, method);
                }
            }
        }
    }
}
