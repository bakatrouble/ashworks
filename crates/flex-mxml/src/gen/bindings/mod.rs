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

use style_dest::{binding_dest_is_style, emit_binding_dest};

/// Change events (and result type) resolved for one chain segment.
type SegEvents = (Vec<(String, bool)>, Option<String>);

mod member_call;
mod sim;
mod style_dest;
mod watchers;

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
        // Attribute two-way reverses are appended after every forward
        // entry (reference order), then linked as primaries.
        let mut attr_pending: Vec<(usize, String, String)> = Vec::new();
        for b in &self.bindings.clone() {
            let two_way = b.two_way == super::TwoWayDest::FxRootOnly;
            let fwd = idx;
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
            if Self::binding_is_simple(&b.source) {
                e.push_line("            null,");
                emit_binding_dest(e, style_dest.as_ref(), &dest_ty);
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
                emit_binding_dest(e, style_dest.as_ref(), &dest_ty);
                e.push_line(&format!("            \"{}\"", b.dest));
                e.push_line("            );");
            }
            e.push_blank();
            if b.two_way == super::TwoWayDest::AttrPath {
                attr_pending.push((fwd, b.source.clone(), b.dest.clone()));
            }
            idx += 1;
        }
        let mut attr_pairs: Vec<(usize, usize)> = Vec::new();
        for (fwd, source, dest) in &attr_pending {
            Self::emit_attr_reverse_entry(e, idx, source, dest);
            attr_pairs.push((*fwd, idx));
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
    fn emit_attr_reverse_entry(e: &mut Emitter, idx: usize, source: &str, dest: &str) {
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
        e.push_line(&format!(
            "                {source} = _sourceFunctionReturnValue;"
        ));
        e.push_line("            },");
        e.push_line(&format!("            \"{source}\""));
        e.push_line("            );");
        e.push_blank();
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

    /// `[Bindable]` events declared on a script `var <name>`: the
    /// `event=` attribute, else a sole positional quoted parameter
    /// other than `Bindable` itself, else the `propertyChange`
    /// default (Java `getEventName`/`addBindables`). The statement
    /// scan mirrors `script_has_bindable_var`.
    pub(super) fn script_bindable_events(&self, name: &str) -> Option<Vec<(String, bool)>> {
        for script in &self.scripts {
            for stmt in script.split(';') {
                let Some(at) = stmt.find("[Bindable") else {
                    continue;
                };
                let declares = stmt
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .windows(2)
                    .any(|w| w[0] == "var" && w[1].split(':').next() == Some(name));
                if !declares {
                    continue;
                }
                let inner = stmt[at + "[Bindable".len()..]
                    .split(']')
                    .next()
                    .unwrap_or_default();
                let event = quoted_attr_value(inner, "event")
                    .or_else(|| sole_positional(inner))
                    .unwrap_or_else(|| "propertyChange".to_string());
                return Some(vec![(event, true)]);
            }
        }
        None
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
        e.push_line(&format!(
            "    private function _{class_name}_bindingExprs():void"
        ));
        e.push_line("    {");
        // `generateBindingExprsFunction` seeds the body with an
        // untyped `var destination;` (`ImplementationGenerator.java:
        // 778-785`); ASC materializes it as the prologue local even
        // though no statement assigns it.
        e.push_line("        var destination;");
        for b in &self.bindings {
            if b.explicit_setter {
                e.push_line(&format!("        {} = {};", b.dest, b.source));
                if b.two_way == super::TwoWayDest::FxRootOnly {
                    e.push_line(&format!("        {} = {};", b.source, b.dest));
                }
            }
            if b.two_way == super::TwoWayDest::AttrPath {
                e.push_line(&format!("        {} = {};", b.source, b.dest));
            }
        }
        e.push_line("    }");
    }

    /// Collect one attribute binding (shared by component paths).
    pub(crate) fn push_attr_binding(&mut self, source: String, dest: String, two_way: bool) {
        self.bindings.push(super::PendingBinding {
            source,
            dest,
            explicit_setter: false,
            two_way: if two_way {
                super::TwoWayDest::AttrPath
            } else {
                super::TwoWayDest::None
            },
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

/// Quoted value of a metadata `key="value"` / `key='value'` item.
fn quoted_attr_value(inner: &str, key: &str) -> Option<String> {
    let at = inner.find(key)?;
    let rest = inner[at + key.len()..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = rest[1..].split(quote).next()?;
    (!value.is_empty()).then(|| value.to_string())
}

/// Sole positional metadata parameter (`[Bindable("ev")]`), other
/// than the metadata id itself (Java `getEventName`: a single
/// parameter equal to the id means no event was named).
fn sole_positional(inner: &str) -> Option<String> {
    let arg = inner.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    let quote = arg.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = arg.strip_prefix(quote)?.strip_suffix(quote)?;
    (!value.is_empty() && value != "Bindable" && !value.contains(quote)).then(|| value.to_string())
}
