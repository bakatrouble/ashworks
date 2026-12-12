//! Data bindings: setup prologue plus `emitBindingsSetup`.
//!
//! Two shapes (`ClassDefLib.vm`): the 5-argument
//! `new Binding(this, null, null, "dest", "source")` for bare document
//! sources, and the function form (source- and destination-type-directed
//! like `getDestinationTypeName`) otherwise. Watcher trees live in the
//! companion `_WatcherSetupUtil` file the reference also emits; the main
//! file only wires `_watcherSetupUtil` (that companion is not emitted
//! yet — tracked in `spike-mxml-gen.md`).

use super::names::binding_dest_type;
use super::{Codegen, Emitter};

/// Change events (and result type) resolved for one chain segment.
type SegEvents = (Vec<(String, bool)>, Option<String>);

impl Codegen<'_> {
    /// `emitBindingInitializers` (`ClassDefLib.vm`): constructor prologue
    /// wiring the `Binding` array through the generated watcher setup
    /// utility. The `getDefinitionByName` string uses the reference
    /// companion name (`_ClassWatcherSetupUtil`, as `ClassDef.vm` emits
    /// and `mxmlc -keep` materializes).
    pub(crate) fn emit_binding_initializers(&mut self, e: &mut Emitter) {
        let setup_fn = format!("_{}_bindingsSetup", self.opts.class_name);
        e.push_line(&format!("        var bindings:Array = {setup_fn}();"));
        e.push_line("        var watchers:Array = [];");
        e.push_blank();
        e.push_line("        var target:Object = this;");
        e.push_blank();
        e.push_line("        if (_watcherSetupUtil == null)");
        e.push_line("        {");
        e.push_line(&format!(
            "            var watcherSetupUtilClass:Object = getDefinitionByName(\"_{}WatcherSetupUtil\");",
            self.opts.class_name
        ));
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
        e.push_line(&format!(
            "    private function _{class_name}_bindingsSetup():Array"
        ));
        e.push_line("    {");
        e.push_line("        var result:Array = [];");
        e.push_blank();
        let mut idx = 0usize;
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for b in &self.bindings.clone() {
            let two_way = b.two_way == super::TwoWayDest::FxRootOnly;
            if b.explicit_setter {
                self.emit_fx_binding_entry(e, idx, &b.source, &b.dest);
                idx += 1;
                if two_way {
                    self.emit_fx_binding_entry(e, idx, &b.dest, &b.source);
                    pairs.push((idx - 1, idx));
                    idx += 1;
                }
                continue;
            }
            e.push_line(&format!(
                "        result[{idx}] = new mx.binding.Binding(this,"
            ));
            let dest_prop = b.dest.rsplit('.').next().unwrap_or(&b.dest).to_string();
            let dest_ty = binding_dest_type(&dest_prop);
            if Self::binding_is_simple(&b.source) {
                e.push_line("            null,");
                e.push_line("            null,");
                e.push_line(&format!("            \"{}\"", b.dest));
                e.push_line(&format!("            , \"{}\");", b.source));
            } else {
                if dest_ty == "String" {
                    e.push_line(&format!("            function():{dest_ty}"));
                    e.push_line("            {");
                    e.push_line(&format!("                var result:* = ({});", b.source));
                    e.push_line(
                        "                return (result == undefined ? null : String(result));",
                    );
                } else {
                    e.push_line(&format!("            function():{dest_ty}"));
                    e.push_line("            {");
                    e.push_blank();
                    e.push_line(&format!("                return ({});", b.source));
                }
                e.push_line("            },");
                e.push_line("            null,");
                e.push_line(&format!("            \"{}\"", b.dest));
                e.push_line("            );");
            }
            e.push_blank();
            idx += 1;
        }
        for (fwd, rev) in &pairs {
            e.push_line(&format!(
                "        result[{rev}].twoWayCounterpart = result[{fwd}];"
            ));
            e.push_line(&format!(
                "        result[{fwd}].twoWayCounterpart = result[{rev}];"
            ));
        }
        e.push_blank();
        e.push_line("        return result;");
        e.push_line("    }");
    }

    /// One `fx:Binding` entry (`emitBindingsSetup`, `fromBindingNode`):
    /// bare public sources take the `null` source function plus the
    /// trailing source name; other sources take the untyped
    /// `function():*` form. The destination setter is always a closure
    /// (template `isSimpleChain` excludes binding-node expressions).
    fn emit_fx_binding_entry(&self, e: &mut Emitter, idx: usize, source: &str, dest: &str) {
        e.push_line(&format!(
            "        result[{idx}] = new mx.binding.Binding(this,"
        ));
        let public_src = self.is_public_source(source);
        if public_src {
            e.push_line("            null,");
        } else {
            e.push_line("            function():*");
            e.push_line("            {");
            e.push_line(&format!("                return ({source});"));
            e.push_line("            },");
        }
        e.push_line("            function(value:*):void");
        e.push_line("            {");
        e.push_line(&format!("                {dest} = value;"));
        e.push_line("            },");
        if public_src {
            e.push_line(&format!("            \"{dest}\","));
            e.push_line(&format!("            \"{source}\");"));
        } else {
            e.push_line(&format!("            \"{dest}\");"));
        }
        e.push_blank();
    }

    /// Whether `source` names a public document property (template
    /// `isSourcePublicProperty`): a bare identifier declared as a
    /// member or a script `public var`.
    fn is_public_source(&self, source: &str) -> bool {
        let name = source.trim().trim_start_matches('(').trim_end_matches(')');
        super::scope::is_valid_identifier(name)
            && (self.members.contains_key(name) || self.script_has_public_var(name))
    }

    /// Whether a `<fx:Script>` body declares `public var <name>`.
    fn script_has_public_var(&self, name: &str) -> bool {
        self.scripts.iter().any(|script| {
            script.split(';').any(|stmt| {
                stmt.split_whitespace()
                    .collect::<Vec<_>>()
                    .windows(3)
                    .any(|w| {
                        w[0] == "public" && w[1] == "var" && w[2].split(':').next() == Some(name)
                    })
            })
        })
    }
}

impl Codegen<'_> {
    /// Watcher specs for the companion `_WatcherSetupUtil` unit when
    /// every binding source is a plain dotted property path
    /// (`WatcherSetupUtil.vm` `writePropertyWatcher` shape), optionally
    /// with one trailing `[index]` segment (`writeArrayElementWatcher`;
    /// dot/bracket/paren-free index expressions only, matching the
    /// context encoding). The root segment always watches the document
    /// `[Bindable]` `propertyChange`; deeper segments resolve their
    /// change events through the component model (`Object`-typed stub
    /// roots — Model/Object declarations — stay `propertyChange`).
    /// XML roots and attribute two-way bindings stay out; bare script
    /// roots need a `[Bindable]` var. `fx:Binding` two-way bindings add
    /// a root-only destination chain. Anything else returns `None` and
    /// keeps the skeleton util. Segments encode as `name@ev1,ev2`
    /// (`!` prefix = non-committing); chains carry their binding id.
    pub(crate) fn simple_watcher_chains(&self) -> Option<Vec<(usize, Vec<String>)>> {
        if self.bindings.is_empty() {
            return None;
        }
        let mut chains: Vec<(usize, Vec<String>)> = Vec::with_capacity(self.bindings.len());
        // Binding-array ids: a two-way `fx:Binding` also emits a reverse
        // entry (its destination-root watcher references that entry).
        let mut bid = 0usize;
        for b in &self.bindings {
            if b.two_way == super::TwoWayDest::AttrPath {
                return None;
            }
            chains.push((bid, self.source_chain_segs(&b.source)?));
            bid += 1;
            if b.two_way == super::TwoWayDest::FxRootOnly {
                let root = b.dest.split('.').next()?;
                if !self.members.contains_key(root) && !self.script_has_bindable_var(root) {
                    return None;
                }
                chains.push((bid, vec![format!("{root}@propertyChange")]));
                bid += 1;
            }
        }
        Some(chains)
    }

    /// Encoded watcher segments for one binding source (see
    /// [`Self::simple_watcher_chains`]), or `None` when the source is
    /// outside the covered slice.
    fn source_chain_segs(&self, source: &str) -> Option<Vec<String>> {
        let (path, index) = match source.rsplit_once('[') {
            Some((path, rest)) => {
                let expr = rest.strip_suffix(']')?;
                let expr = expr.trim();
                if expr.is_empty()
                    || expr.bytes().any(|c| {
                        !(c.is_ascii_alphanumeric()
                            || matches!(c, b'_' | b'$' | b' ' | b'%' | b'+' | b'-' | b'*' | b'/'))
                    })
                {
                    return None;
                }
                (path, Some(expr.to_string()))
            }
            None => (source, None),
        };
        let segs: Vec<String> = path.split('.').map(str::to_string).collect();
        if segs.iter().any(|s| !super::scope::is_valid_identifier(s)) {
            return None;
        }
        let root = &segs[0];
        if self.xml_roots.contains(root) {
            return None;
        }
        let mut encoded: Vec<String> = Vec::with_capacity(segs.len());
        let mut cur_ty: Option<String> = None;
        for (i, seg) in segs.iter().enumerate() {
            if i == 0 {
                match self.members.get(seg) {
                    Some(m) => {
                        cur_ty = Some(m.ty.clone());
                    }
                    None => {
                        if segs.len() > 1 || !self.script_has_bindable_var(seg) {
                            return None;
                        }
                    }
                }
                encoded.push(format!("{seg}@propertyChange"));
                continue;
            }
            let ty = cur_ty.as_deref()?;
            let (events, next_ty) = self.seg_events(ty, seg)?;
            let ev = events
                .iter()
                .map(|(name, committing)| {
                    if *committing {
                        name.clone()
                    } else {
                        format!("!{name}")
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            encoded.push(format!("{seg}@{ev}"));
            cur_ty = next_ty;
        }
        if let Some(expr) = index {
            encoded.push(format!("[{expr}]"));
        }
        Some(encoded)
    }

    /// Change events (and result type) for one deeper segment on a
    /// `ty`-typed receiver, via the component model.
    fn seg_events(&self, ty: &str, seg: &str) -> Option<SegEvents> {
        if ty == "Object" {
            return Some((
                vec![("propertyChange".to_string(), true)],
                Some("Object".to_string()),
            ));
        }
        let model = self.opts.component_model.as_ref()?;
        let prop = model.component_info(ty)?.properties.get(seg)?.clone();
        if prop.bindable_events.is_empty() {
            return None;
        }
        Some((prop.bindable_events, prop.type_name))
    }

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
    /// the reference's initial-execution function. Only emitted when
    /// `fx:Binding` tags exist (`hasBindingTags`); the reference skips
    /// it for attribute-only bindings.
    pub(crate) fn emit_binding_exprs(&mut self, e: &mut Emitter) {
        let class_name = self.opts.class_name.clone();
        e.push_blank();
        e.push_line(&format!(
            "    private function {class_name}_bindingExprs():void"
        ));
        e.push_line("    {");
        for b in &self.bindings {
            e.push_line(&format!("        {} = {};", b.dest, b.source));
            if b.two_way == super::TwoWayDest::FxRootOnly {
                e.push_line(&format!("        {} = {};", b.source, b.dest));
            }
        }
        e.push_line("    }");
    }
}
