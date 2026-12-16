//! Data bindings: setup prologue plus `emitBindingsSetup`.
//!
//! Two shapes (`ClassDefLib.vm`): 5-argument for bare document
//! sources, function form otherwise. Watcher trees live in the
//! companion `_WatcherSetupUtil` file (not yet emitted).

use super::names::binding_dest_type;
use super::{Codegen, Emitter};

use style_dest::{binding_dest_is_style, emit_binding_dest};

mod cast_chains;
mod cast_sim;
mod cast_sim_chain;
mod casts;
mod class_roots;
mod eval_part;
mod fx_entry;
mod member_call;
mod repeatable;
mod repeater;
mod script_vars;
mod seg_info;
mod sim;
mod sim_member_call;
mod source_fn;
mod style_dest;
mod watchers;
mod watchers_extra;
mod xml_path;
mod xml_pred;

impl Codegen<'_> {
    /// `emitBindingInitializers` (`ClassDefLib.vm`): constructor prologue
    /// wiring the `Binding` array through the generated watcher setup
    /// utility. The `getDefinitionByName` string uses the reference
    /// companion name (`_<Package_>ClassWatcherSetupUtil`, dots become
    /// underscores; default package: `_ClassWatcherSetupUtil` — as
    /// `MxmlDocument.getWatcherSetupUtilClassName` computes it,
    /// `MxmlDocument.java:987-1003`, and `ClassDef.vm` /
    /// `ImplementationGenerator.java:3095-3105` emit it).
    pub(crate) fn emit_binding_initializers(&mut self, e: &mut Emitter) {
        let setup_fn = format!("_{}_bindingsSetup", self.opts.class_name);
        let watcher_name = if self.opts.package.is_empty() {
            format!("_{}WatcherSetupUtil", self.opts.class_name)
        } else {
            format!(
                "_{}_{}WatcherSetupUtil",
                self.opts.package.replace('.', "_"),
                self.opts.class_name
            )
        };
        let bindings_decl = super::genco_render::var_or(
            "",
            "bindings",
            Some("Array"),
            Some(&format!("{setup_fn}()")),
            format!("var bindings:Array = {setup_fn}();"),
        );
        e.push_line(&format!("        {bindings_decl}"));
        let watchers_decl = super::genco_render::var_or(
            "",
            "watchers",
            Some("Array"),
            Some("[]"),
            "var watchers:Array = [];".to_string(),
        );
        e.push_line(&format!("        {watchers_decl}"));
        e.push_blank();
        let target_decl = super::genco_render::var_or(
            "",
            "target",
            Some("Object"),
            Some("this"),
            "var target:Object = this;".to_string(),
        );
        e.push_line(&format!("        {target_decl}"));
        e.push_blank();
        e.push_line("        if (_watcherSetupUtil == null)");
        e.push_line("        {");
        let util_decl = super::genco_render::var_or(
            "",
            "watcherSetupUtilClass",
            Some("Object"),
            Some(&format!("getDefinitionByName(\"{watcher_name}\")")),
            format!("var watcherSetupUtilClass:Object = getDefinitionByName(\"{watcher_name}\");"),
        );
        e.push_line(&format!("            {util_decl}"));
        e.push_line("            watcherSetupUtilClass[\"init\"](null);");
        e.push_line("        }");
        e.push_blank();
        e.push_line("        _watcherSetupUtil.setup(this,");
        e.push_line(
            "                    function(propertyName:String):* { return target[propertyName]; },",
        );
        e.push_line(&format!(
            "                    function(propertyName:String):* {{ return {}[propertyName]; }},",
            self.opts.class_name
        ));
        e.push_line("                    bindings,");
        e.push_line("                    watchers);");
        e.push_blank();
        e.push_line("        mx_internal::_bindings = mx_internal::_bindings.concat(bindings);");
        e.push_line("        mx_internal::_watchers = mx_internal::_watchers.concat(watchers);");
        e.push_blank();
        e.push_blank();
    }

    /// `_<Class>_bindingsSetup` (`emitBindingsSetup`): one
    /// `mx.binding.Binding` per collected binding (two-way `fx:Binding`s
    /// add a reverse entry, linked via `twoWayCounterpart`). Bare
    /// document sources take the 5-argument form; attribute bindings
    /// take the function form with the destination-type-directed source;
    /// `fx:Binding` elements take the untyped source function plus an
    /// explicit destination-setter closure (two-way forwards pass
    /// `null` source function plus the source name instead).
    pub(crate) fn emit_bindings_setup(&mut self, e: &mut Emitter) {
        let class_name = self.opts.class_name.clone();
        let setup_sig = super::genco_render::signature_or(
            "private",
            &format!("_{class_name}_bindingsSetup"),
            &[],
            Some("Array"),
            format!("private function _{class_name}_bindingsSetup():Array"),
        );
        e.push_line(&format!("    {setup_sig}"));
        e.push_line("    {");
        let result_decl = super::genco_render::var_or(
            "",
            "result",
            Some("Array"),
            Some("[]"),
            "var result:Array = [];".to_string(),
        );
        e.push_line(&format!("        {result_decl}"));
        e.push_blank();
        let mut idx = 0usize;
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        // Attribute two-way reverses are appended after every forward
        // entry (reference order), then linked as primaries.
        let mut attr_pending: Vec<(usize, String, String, u32)> = Vec::new();
        for b in &self.bindings.clone() {
            let two_way = b.two_way == super::TwoWayDest::FxRootOnly;
            let fwd = idx;
            // Destination inside a repeater: `RepeatableBinding`
            // (`BindingExpression.java:761-763`; the vm/AST paths
            // test it before the binding-node setter shape). Two-way
            // reverses keep the plain shapes below (documented gap).
            if let Some(parents) = self.repeatable_parents(&b.dest) {
                self.emit_repeatable_entry(e, idx, b, &parents);
                idx += 1;
                if two_way {
                    self.emit_fx_binding_entry(e, idx, &b.dest, &b.source, b.line);
                    pairs.push((idx - 1, idx));
                    idx += 1;
                }
                if b.two_way == super::TwoWayDest::AttrPath {
                    attr_pending.push((fwd, b.source.clone(), b.dest.clone(), b.line));
                }
                continue;
            }
            if b.explicit_setter {
                self.emit_fx_binding_entry(e, idx, &b.source, &b.dest, b.line);
                idx += 1;
                if two_way {
                    self.emit_fx_binding_entry(e, idx, &b.dest, &b.source, b.line);
                    pairs.push((idx - 1, idx));
                    idx += 1;
                }
                continue;
            }
            e.push_line(&format!(
                "        result[{idx}] = new mx.binding.Binding(this,"
            ));
            let dest_prop = b.dest.rsplit('.').next().unwrap_or(&b.dest).to_string();
            let dest_info = self.binding_dest_info(&b.dest);
            let dest_ty = binding_dest_type(&dest_prop, dest_info.as_ref());
            // Style destinations never take the simple-chain `null`
            // destination (`BindingExpression.isStyle` excludes them
            // from `isSimpleChain`,
            // `flex2/compiler/mxml/rep/BindingExpression.java:686-699`);
            // `generateDestinationFunction` emits
            // `root.setStyle(style, _sourceFunctionReturnValue)`
            // instead (`ImplementationGenerator.java:1513-1519`).
            let style_dest = binding_dest_is_style(&dest_prop, dest_info.as_ref())
                .then(|| {
                    b.dest
                        .rsplit_once('.')
                        .map(|(root, name)| (root.to_owned(), name.to_owned()))
                })
                .flatten();
            // Java passes `null` for the source function only for a
            // public document property whose destination is not
            // `Array` (`ImplementationGenerator.java:588-598` reads
            // `isSourcePublicProperty`, `BindingExpression.java:
            // 202-232`): the instance trait table. A bare *static*
            // therefore takes the function form; unresolved bare
            // names keep the legacy simple shape.
            if Self::binding_is_simple(&b.source)
                && dest_ty != "Array"
                && !self.is_static_doc_source(&b.source)
            {
                e.push_line("            null,");
                emit_binding_dest(e, style_dest.as_ref(), &dest_ty);
                e.push_line(&format!("            \"{}\"", b.dest));
                e.push_line(&format!("            , \"{}\");", b.source));
            } else {
                Self::emit_binding_source_fn(e, &dest_ty, &b.source, b.line);
                e.push_line("            },");
                emit_binding_dest(e, style_dest.as_ref(), &dest_ty);
                e.push_line(&format!("            \"{}\"", b.dest));
                Self::emit_binding_close(e, self.is_public_source(&b.source), &b.source);
            }
            e.push_blank();
            if b.two_way == super::TwoWayDest::AttrPath {
                attr_pending.push((fwd, b.source.clone(), b.dest.clone(), b.line));
            }
            idx += 1;
        }
        Self::emit_setup_tail(e, idx, &pairs, &attr_pending);
    }

    /// Tail of `emit_bindings_setup`: attribute two-way reverse
    /// entries, then counterpart/primary linking, then close.
    fn emit_setup_tail(
        e: &mut Emitter,
        mut idx: usize,
        pairs: &[(usize, usize)],
        attr_pending: &[(usize, String, String, u32)],
    ) {
        let mut attr_pairs: Vec<(usize, usize)> = Vec::new();
        for (fwd, source, dest, line) in attr_pending {
            Self::emit_attr_reverse_entry(e, idx, source, dest, *line);
            attr_pairs.push((*fwd, idx));
            idx += 1;
        }
        for (fwd, rev) in pairs {
            e.push_line(&format!(
                "        result[{rev}].twoWayCounterpart = result[{fwd}];"
            ));
            e.push_line(&format!(
                "        result[{fwd}].twoWayCounterpart = result[{rev}];"
            ));
        }
        for (fwd, rev) in &attr_pairs {
            e.push_line(&format!(
                "        result[{rev}].twoWayCounterpart = result[{fwd}];"
            ));
            e.push_blank();
            e.push_line(&format!("        result[{fwd}].isTwoWayPrimary = true;"));
            e.push_line(&format!(
                "        result[{fwd}].twoWayCounterpart = result[{rev}];"
            ));
        }
        e.push_blank();
        e.push_line("        return result;");
        e.push_line("    }");
    }

    /// One attribute two-way reverse entry (appended after every
    /// forward entry): untyped source function over the destination,
    /// destination setter closure assigning the original source.
    fn emit_attr_reverse_entry(e: &mut Emitter, idx: usize, source: &str, dest: &str, line: u32) {
        e.push_line(&format!(
            "        result[{idx}] = new mx.binding.Binding(this,"
        ));
        e.push_line("            function():*");
        e.push_line("            {");
        e.push_blank();
        e.push_line(&format!("                return {dest};"));
        e.push_line("            },");
        e.push_line("            function(_sourceFunctionReturnValue:*):void");
        e.push_line("            {");
        e.push_blank();
        // Compile-only line map (`DualModeLineNumberMap`): the
        // reference anchors this generated store at the owning
        // element's MXML line (`AbstractSyntaxTreeLogAdapter.java:
        // 88-119`), which is where ASC reports a read-only source.
        e.embed_text_compile_only(
            &format!("                {source} = _sourceFunctionReturnValue;"),
            usize::try_from(line).unwrap_or(0),
        );
        e.push_line("            },");
        e.push_line(&format!("            \"{source}\""));
        e.push_line("            );");
        e.push_blank();
    }
}

impl Codegen<'_> {
    /// Whether a `<fx:Script>` body declares `[Bindable] var <name>`.
    fn script_has_bindable_var(&self, name: &str) -> bool {
        self.scripts.iter().any(|script| {
            script.split(';').any(|stmt| {
                stmt.contains("[Bindable")
                    && stmt
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .windows(2)
                        .any(|w| w[0] == "var" && w[1].split(':').next() == Some(name))
            })
        })
    }

    /// `<Class>_bindingExprs`: direct destination assignments, mirroring
    /// the reference's initial-execution function
    /// (`ImplementationGenerator.generateBindingExprsFunction`,
    /// ImplementationGenerator.java:779-828). The body opens with
    /// `var destination;` (:784-787) and then emits
    /// `destinationProperty = sourceExpression` for exactly the
    /// binding expressions whose destination model is null
    /// (:799-813): `fx:Binding` tags (`DocumentBuilder.java:337-339`
    /// never sets a destination model; their two-way reverses are
    /// likewise model-less, :362-367) contribute forward (and
    /// reverse) lines, attribute bindings set a destination model
    /// (`AbstractBuilder.java:561-563`) and contribute nothing, and
    /// attribute two-way counterparts are model-less
    /// (`MxmlDocument.java:897-902`) so only their reverse line
    /// appears. The function itself is generated only when such a
    /// binding exists (`MxmlDocument.hasBindingTags`,
    /// MxmlDocument.java:928-942).
    pub(crate) fn emit_binding_exprs(&mut self, e: &mut Emitter) {
        let class_name = self.opts.class_name.clone();
        e.push_blank();
        let exprs_sig = super::genco_render::signature_or(
            "private",
            &format!("_{class_name}_bindingExprs"),
            &[],
            Some("void"),
            format!("private function _{class_name}_bindingExprs():void"),
        );
        e.push_line(&format!("    {exprs_sig}"));
        e.push_line("    {");
        // `generateBindingExprsFunction` seeds the body with an
        // untyped `var destination;` (`ImplementationGenerator.java:
        // 778-785`); ASC materializes it as the prologue local even
        // though no statement assigns it.
        let destination_decl = super::genco_render::var_or(
            "",
            "destination",
            None,
            None,
            "var destination;".to_string(),
        );
        e.push_line(&format!("        {destination_decl}"));
        for b in &self.bindings {
            if b.explicit_setter {
                e.embed_text_compile_only(
                    &format!("        {} = {};", b.dest, b.source),
                    usize::try_from(b.line).unwrap_or(0),
                );
                if b.two_way == super::TwoWayDest::FxRootOnly {
                    e.embed_text_compile_only(
                        &format!("        {} = {};", b.source, b.dest),
                        usize::try_from(b.line).unwrap_or(0),
                    );
                }
            }
            if b.two_way == super::TwoWayDest::AttrPath {
                e.embed_text_compile_only(
                    &format!("        {} = {};", b.source, b.dest),
                    usize::try_from(b.line).unwrap_or(0),
                );
            }
        }
        e.push_line("    }");
    }

    /// Collect one attribute binding (shared by component paths).
    pub(crate) fn push_attr_binding(
        &mut self,
        source: String,
        dest: String,
        two_way: bool,
        line: u32,
    ) {
        self.bindings.push(super::PendingBinding {
            source,
            dest,
            explicit_setter: false,
            two_way: if two_way {
                super::TwoWayDest::AttrPath
            } else {
                super::TwoWayDest::None
            },
            line,
        });
    }

    /// Whether any attribute two-way binding exists (its reverse
    /// initializes through `_bindingExprs` like an fx tag's).
    pub(crate) fn has_attr_two_way(&self) -> bool {
        self.bindings
            .iter()
            .any(|b| b.two_way == super::TwoWayDest::AttrPath)
    }
}
