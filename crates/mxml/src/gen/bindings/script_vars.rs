//! `<fx:Script>` declaration facts for the watcher walk: variable
//! types/`[Bindable]` events, getter declarations, and method return
//! types. Java reads these from the generated document class traits
//! (`DataBindingFirstPassEvaluator.findEvents` on the document class,
//! `:873-986`); the port's script text is the only view of them, so
//! the scans mirror the statement-split approximations the earlier
//! script helpers already use.

use super::super::Codegen;
use super::watchers_extra::{FrInfo, SegInfo};

/// One script `var`/`const` declaration fact set.
pub(super) struct ScriptVarDecl {
    pub(super) ty: Option<String>,
    pub(super) events: Vec<(String, bool)>,
    pub(super) is_static: bool,
    pub(super) is_const: bool,
}

/// `[Bindable]` entries in a declaration header window: `(seen, events,
/// style)` — `style="true"` sets the style flag and contributes no
/// event (`DataBindingFirstPassEvaluator.java:137-144`); `event=` or a
/// sole positional parameter names the event, bare defaults to
/// `propertyChange` (`getEventName`, `:178-198`).
pub(super) fn bindable_entries(header: &str) -> (bool, Vec<(String, bool)>, bool) {
    let mut seen = false;
    let mut style = false;
    let mut events: Vec<(String, bool)> = Vec::new();
    let mut search = 0usize;
    while let Some(at) = header[search..].find("[Bindable") {
        seen = true;
        let inner_start = search + at + "[Bindable".len();
        search = inner_start;
        let inner = header[inner_start..].split(']').next().unwrap_or_default();
        if quoted_item(inner, "style").as_deref() == Some("true") {
            style = true;
            continue;
        }
        let event = quoted_item(inner, "event")
            .or_else(|| sole_positional_item(inner))
            .unwrap_or_else(|| "propertyChange".to_string());
        let event = (event, true);
        if !events.contains(&event) {
            events.push(event);
        }
    }
    (seen, events, style)
}

fn quoted_item(inner: &str, key: &str) -> Option<String> {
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

fn sole_positional_item(inner: &str) -> Option<String> {
    let arg = inner.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    let quote = arg.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = arg.strip_prefix(quote)?.strip_suffix(quote)?;
    (!value.is_empty() && value != "Bindable" && !value.contains(quote)).then(|| value.to_string())
}

impl Codegen<'_> {
    /// Short type name as written in script, resolved to a qualified
    /// name when the document imports it (or the model knows it);
    /// dotted/`*` types pass through.
    pub(super) fn resolve_type_name(&self, raw: &str) -> String {
        let raw = raw.trim().replace("::", ".");
        let raw = raw.split('<').next().unwrap_or(&raw).trim();
        if raw == "*" || raw.contains('.') {
            return raw.to_string();
        }
        self.short_class_qname(raw)
            .unwrap_or_else(|| raw.to_string())
    }

    /// The script `var`/`const` declaration of `name`, when present.
    pub(super) fn script_var_decl(&self, name: &str) -> Option<ScriptVarDecl> {
        for script in &self.scripts {
            for stmt in script.split(';') {
                let tokens: Vec<&str> = stmt.split_whitespace().collect();
                for (i, tok) in tokens.iter().enumerate() {
                    if *tok != "var" && *tok != "const" {
                        continue;
                    }
                    let name_tok = tokens.get(i + 1)?;
                    let cand = name_tok.split(':').next().unwrap_or("");
                    if cand != name {
                        continue;
                    }
                    let is_const = *tok == "const";
                    // Type after the name: same-token `:Type`, a
                    // `:Type`/`: Type` token, or absent (untyped).
                    let mut ty: Option<String> = None;
                    if let Some((_, rest)) = name_tok.split_once(':') {
                        if !rest.is_empty() {
                            ty = Some(rest.to_string());
                        } else if let Some(next) = tokens.get(i + 2) {
                            ty = Some(next.trim_start_matches(':').to_string());
                        }
                    } else if let Some(next) = tokens.get(i + 2) {
                        if *next == ":" {
                            if let Some(t) = tokens.get(i + 3) {
                                ty = Some((*t).to_string());
                            }
                        } else if let Some(rest) = next.strip_prefix(':') {
                            ty = Some(if rest.is_empty() {
                                tokens
                                    .get(i + 3)
                                    .map_or_else(String::new, std::string::ToString::to_string)
                            } else {
                                rest.to_string()
                            });
                        }
                    }
                    let ty = ty
                        .map(|t| t.split('=').next().unwrap_or(&t).to_string())
                        .filter(|t| !t.is_empty())
                        .map(|t| self.resolve_type_name(&t));
                    let mods = &tokens[..i];
                    let header = stmt.find(name_tok).map_or(stmt, |at| &stmt[..at]);
                    let (_seen, events, _) = bindable_entries(header);
                    return Some(ScriptVarDecl {
                        ty,
                        events,
                        is_static: mods.contains(&"static"),
                        is_const,
                    });
                }
            }
        }
        None
    }

    /// Script `function get/set <name>` facts (root segments naming a
    /// script getter): bindable header events, declared return type,
    /// setter presence (getter+setter pairs are writable, so an
    /// eventless pair suppresses like a writable property;
    /// `DataBindingFirstPassEvaluator.java:945-985`).
    pub(super) fn script_getter_info(&self, name: &str) -> Option<SegInfo> {
        let decl = self.script_function_decl(name, 1)?;
        let has_setter = self.script_function_decl(name, 2).is_some();
        let suppressed = decl.events.is_empty() && has_setter;
        Some(SegInfo {
            events: decl.events,
            ty: decl.ty,
            suppressed: suppressed || decl.is_static,
            operation: false,
        })
    }

    /// Script method return type for a bare call `name(…):Ret`
    /// (pushSrcType of the call ref,
    /// `DataBindingFirstPassEvaluator.java:1058-1062`).
    pub(super) fn script_method_return(&self, name: &str) -> Option<String> {
        let decl = self.script_function_decl(name, 0)?;
        if decl.is_getter || decl.is_setter {
            return None;
        }
        decl.ty
    }

    /// One script `function [get|set] <name>(…)` declaration.
    fn script_function_decl(&self, name: &str, kind: u8) -> Option<FunctionDecl> {
        for script in &self.scripts {
            let bytes = script.as_bytes();
            let mut search = 0usize;
            while let Some(at) = script[search..].find("function") {
                let start = search + at + "function".len();
                search = start;
                let fstart = start - "function".len();
                if fstart > 0
                    && (bytes[fstart - 1].is_ascii_alphanumeric() || bytes[fstart - 1] == b'_')
                {
                    continue;
                }
                let rest = script[start..].trim_start();
                let (getter, setter, after) = if let Some(r) = rest.strip_prefix("get ") {
                    (true, false, r)
                } else if let Some(r) = rest.strip_prefix("set ") {
                    (false, true, r)
                } else {
                    (false, false, rest)
                };
                if (kind == 1 && !getter) || (kind == 2 && !setter) {
                    continue;
                }
                let after = after.trim_start();
                if !after.starts_with(name) {
                    continue;
                }
                let tail = &after[name.len()..];
                if tail.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                    continue;
                }
                let tail = tail.trim_start();
                if !tail.starts_with('(') {
                    continue;
                }
                let close = tail.find(')')?;
                let mut ty: Option<String> = None;
                let after_paren = tail[close + 1..].trim_start();
                if let Some(ret) = after_paren.strip_prefix(':') {
                    let ty_name = ret.trim_start();
                    let end = ty_name
                        .find(|c: char| c.is_whitespace() || c == '{' || c == ';')
                        .unwrap_or(ty_name.len());
                    if end > 0 {
                        ty = Some(self.resolve_type_name(&ty_name[..end]));
                    }
                }
                let head_start = script[..fstart].rfind([';', '}']).map_or(0, |i| i + 1);
                let header = &script[head_start..fstart];
                let (seen, events, style) = bindable_entries(header);
                return Some(FunctionDecl {
                    ty,
                    events,
                    seen_bindable: seen,
                    style,
                    is_getter: getter,
                    is_setter: setter,
                    is_static: header.split_whitespace().any(|w| w == "static"),
                });
            }
        }
        None
    }

    /// FR facts for a bare call `fn(…)` on the document (script
    /// `[Bindable]` method declaration; moved from `watchers_extra`).
    pub(super) fn script_method_fr_info(&self, fn_name: &str) -> Option<FrInfo> {
        let decl = self.script_function_decl(fn_name, 0)?;
        if decl.is_getter || decl.is_setter || !decl.seen_bindable {
            return None;
        }
        Some(FrInfo {
            events: decl.events,
            style: decl.style,
        })
    }

    /// Static script declaration (`static var`/`const`, or a static
    /// getter) for a bare document-class static root segment.
    pub(super) fn script_static_info(&self, name: &str) -> Option<SegInfo> {
        if let Some(decl) = self.script_var_decl(name) {
            if !decl.is_static {
                return None;
            }
            let suppressed = decl.is_const || decl.events.is_empty();
            return Some(SegInfo {
                events: decl.events,
                ty: decl.ty,
                suppressed,
                operation: false,
            });
        }
        let decl = self.script_function_decl(name, 1)?;
        if !decl.is_static {
            return None;
        }
        let has_setter = self.script_function_decl(name, 2).is_some();
        let suppressed = decl.events.is_empty() && has_setter;
        Some(SegInfo {
            events: decl.events,
            ty: decl.ty,
            suppressed,
            operation: false,
        })
    }
}

/// One parsed script function declaration.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per declaration-shape bit (get/set/static/bindable/style)"
)]
struct FunctionDecl {
    ty: Option<String>,
    events: Vec<(String, bool)>,
    seen_bindable: bool,
    style: bool,
    is_getter: bool,
    is_setter: bool,
    is_static: bool,
}
