//! Segment parsing/formatting helpers for WatcherSetupUtil watchers.
//!
//! Construction lines are AST statements; segment
//! decoding (ids, events, class names) is unchanged parsing.

use ash_ast::as3::ast::{Expr, ExprKind, FunctionDef, FunctionSig, ObjectKey, Stmt, TypeRef};

use super::super::emit::{assign, ident, index_expr, new_call, quoted, ret};
use crate::codegen::emit::snippet_expr;

/// Explicit watcher id annotated on a segment (`name@ev:7`,
/// `[expr]:3`); `None` for legacy unannotated segments.
pub(super) fn seg_explicit_id(seg: &str) -> Option<usize> {
    let suffix = seg.rsplit_once(':')?.1;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse().ok()
}

/// Segment with any explicit `:id` suffix stripped.
pub(super) fn seg_base(seg: &str) -> &str {
    if seg_explicit_id(seg).is_some() {
        seg.rsplit_once(':').map_or(seg, |(base, _)| base)
    } else {
        seg
    }
}

/// Array-element index expression as the reference evaluation
/// closure writes it: document-rooted identifiers read through
/// the setup `target` (`target.count % 3`, `target.aStr.length`
/// for a dotted index); literals (`true`/`false`/`null`, numbers)
/// and string contents stay bare, and a segment after `.` is
/// already rooted through its base.
pub(super) fn ae_expr(expr: &str) -> String {
    let unescaped = seg_unescape(expr);
    let chars: Vec<char> = unescaped.chars().collect();
    let mut out = String::with_capacity(expr.len() + 8);
    let mut i = 0;
    let mut in_str: Option<char> = None;
    let mut prev: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if matches!(c, '"' | '\'') {
            in_str = Some(c);
            out.push(c);
            prev = Some(c);
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if prev != Some('.') && !matches!(ident.as_str(), "true" | "false" | "null") {
                out.push_str("target.");
            }
            prev = ident.chars().last();
            out.push_str(&ident);
        } else {
            out.push(c);
            if !c.is_whitespace() {
                prev = Some(c);
            }
            i += 1;
        }
    }
    out
}

/// Decode segment-transport escapes (U+0001..U+0004 for `. ; | #`,
/// written by flex-mxml's FR/static encodings so the
/// `mxml.watcher_chains` context joins stay unambiguous).
pub(super) fn seg_unescape(s: &str) -> String {
    s.replace('\u{1}', ".")
        .replace('\u{2}', ";")
        .replace('\u{3}', "|")
        .replace('\u{4}', "#")
}

/// Whether the (id-stripped) segment is a suppressed watcher
/// (`~suppressed~{name}`): consumes its id, writes nothing.
pub(super) fn seg_is_suppressed(base: &str) -> bool {
    base.starts_with("~suppressed~")
}

/// Whether the segment is a written FunctionReturnWatcher
/// (`~{fn}~{events}~{style}~{eval}`).
pub(super) fn seg_is_fr(base: &str) -> bool {
    base.starts_with('~')
        && !seg_is_suppressed(base)
        && !seg_is_repitem(base)
        && !seg_is_repcomp(base)
}

/// Whether the segment is a `RepeaterComponentWatcher` root
/// (`~repComp~{name}@{events}`; `watchRootProperty` destination
/// repeater level > 1, `DataBindingFirstPassEvaluator.java:1549-1555`).
pub(super) fn seg_is_repcomp(base: &str) -> bool {
    base.starts_with("~repComp~")
}

/// Decoded repeater-component segment: `(property name, events
/// object, class name)` for the template's
/// `writeRepeaterComponentWatcher` macro
/// (`WatcherSetupUtil.vm:145-148`). The optional trailing
/// `~{class}` field (dots escaped as U+0001) carries the
/// `watchRootProperty` class name for static/class-rooted
/// creations (`:1558-1561`); its bottom is the class
/// `updateParent` (`WatcherSetupUtil.vm:93-99`).
pub(super) fn seg_repcomp(base: &str) -> Option<(String, Expr, Option<String>)> {
    let rest = base.strip_prefix("~repComp~")?;
    let (name_events, class) = match rest.rsplit_once('~') {
        Some((left, class)) if !class.is_empty() && !left.contains('~') => {
            (left, Some(seg_unescape(class)))
        }
        _ => (rest, None),
    };
    let (name, events) = seg_events(name_events);
    Some((name, events, class))
}

/// `[bindings[a], bindings[b]]` listener array expression.
pub(super) fn bindings_array(bids: &[usize]) -> Expr {
    Expr::spanless(ExprKind::Array(
        bids.iter()
            .map(|&bid| index_expr(ident("bindings"), Expr::number(bid.to_string())))
            .collect(),
    ))
}

/// `writeRepeaterComponentWatcher` construction line
/// (`WatcherSetupUtil.vm:145-148`): always `propertyGetter`.
pub(super) fn repcomp_node_line(id: usize, seg: &str, bids: &[usize]) -> Option<Stmt> {
    let (name, events, _class) = seg_repcomp(seg)?;
    let listeners = bindings_array(bids);
    Some(assign(
        index_expr(ident("watchers"), Expr::number(id.to_string())),
        new_call(
            Expr::dotted("mx.binding.RepeaterComponentWatcher"),
            vec![quoted(&name), events, listeners, ident("propertyGetter")],
        ),
    ))
}

/// Whether the segment is a `RepeaterItemWatcher` (`~repItem~`,
/// `WatcherSetupUtil.vm:150-152`): constructed from its parent
/// (the repeater's `dataProvider` watcher).
pub(super) fn seg_is_repitem(base: &str) -> bool {
    base == "~repItem~"
}

/// Whether the segment is a static-property watcher
/// (`${class}~{name}@{events}`; empty class = document class).
pub(super) fn seg_is_static(base: &str) -> bool {
    base.starts_with('$')
}

/// Decoded FR segment: `(function name, events object or None,
/// style flag, evaluation part, class name)`. Events `-` decodes
/// to `None` (the template's `null`, `WatcherSetupUtil.vm:108-123`);
/// the optional fifth field is the FR class name (dots escaped as
/// U+0001 in transport).
pub(super) type SegFr = (String, Option<Expr>, bool, String, Option<String>);

pub(super) fn seg_fr(base: &str) -> Option<SegFr> {
    let rest = base.strip_prefix('~')?;
    let mut parts = rest.splitn(5, '~');
    let func = parts.next()?;
    let events = parts.next()?;
    let style = parts.next()?;
    let eval = parts.next().unwrap_or_default();
    let class = parts.next().filter(|c| !c.is_empty()).map(seg_unescape);
    if func.is_empty() {
        return None;
    }
    let events_obj = if events == "-" {
        None
    } else {
        Some(seg_events(&format!("x@{events}")).1)
    };
    Some((
        func.to_string(),
        events_obj,
        style == "s",
        seg_unescape(eval),
        class,
    ))
}

/// Whether the segment is a class-rooted property watcher
/// (`%{class}~{name}@{events}`).
pub(super) fn seg_is_classpw(base: &str) -> bool {
    base.starts_with('%')
}

/// Decoded class-rooted segment: `(class name, property name,
/// events object)`.
pub(super) fn seg_classpw(base: &str) -> Option<(String, String, Expr)> {
    let rest = base.strip_prefix('%')?;
    let (class, name_events) = rest.split_once('~')?;
    let (name, obj) = seg_events(name_events);
    Some((seg_unescape(class), name, obj))
}

/// Class name carried by a root segment (static leaf, classed FR,
/// or class-rooted PW), for the template's `import <Class>` +
/// `updateParent(<Class>)` bottom (`WatcherSetupUtil.vm:93-95`).
pub(super) fn seg_root_class(base: &str) -> Option<String> {
    if seg_is_static(base) {
        return seg_static(base).and_then(|(class, _, _)| class);
    }
    if seg_is_classpw(base) {
        return seg_classpw(base).map(|(class, _, _)| class);
    }
    if seg_is_fr(base) {
        return seg_fr(base).and_then(|(_, _, _, _, class)| class);
    }
    if seg_is_repcomp(base) {
        return seg_repcomp(base).and_then(|(_, _, class)| class);
    }
    None
}

/// `writeFunctionReturnWatcher` construction line
/// (`WatcherSetupUtil.vm:108-123`): `propertyGetter` only with no
/// parent and no class name, `, true` suffix for style watchers.
pub(super) fn fr_node_line(id: usize, seg: &str, bid: usize, has_parent: bool) -> Option<Stmt> {
    let (func, events, style, eval, class) = seg_fr(seg)?;
    let events = events.unwrap_or_else(Expr::null);
    let getter = if has_parent || class.is_some() {
        Expr::null()
    } else {
        ident("propertyGetter")
    };
    let anon = Expr::spanless(ExprKind::Function(Box::new(
        FunctionDef::new(
            None,
            FunctionSig::new(Vec::new(), Some(TypeRef::simple_spanless("Array"))),
        )
        .with_statements(vec![ret(Some(Expr::spanless(ExprKind::Array(vec![
            snippet_expr(&eval),
        ]))))]),
    )));
    let listeners = bindings_array(&[bid]);
    let mut args = vec![
        quoted(&func),
        ident("target"),
        anon,
        events,
        listeners,
        getter,
    ];
    if style {
        args.push(Expr::boolean(true));
    }
    Some(assign(
        index_expr(ident("watchers"), Expr::number(id.to_string())),
        new_call(Expr::dotted("mx.binding.FunctionReturnWatcher"), args),
    ))
}

/// Class-rooted `PropertyWatcher` construction line
/// (`WatcherSetupUtil.vm:125-142`): the property getter is passed
/// only with no parent and the document class as class name.
pub(super) fn classpw_node_line(
    id: usize,
    seg: &str,
    bids: &[usize],
    has_parent: bool,
    main_class: &str,
) -> Option<Stmt> {
    let (class, name, events) = seg_classpw(seg)?;
    let getter = if has_parent || class != main_class {
        Expr::null()
    } else {
        ident("propertyGetter")
    };
    let listeners = bindings_array(bids);
    Some(assign(
        index_expr(ident("watchers"), Expr::number(id.to_string())),
        new_call(
            Expr::dotted("mx.binding.PropertyWatcher"),
            vec![quoted(&name), events, listeners, getter],
        ),
    ))
}

/// Decoded static segment: `(class name or None, property name,
/// events object)`.
pub(super) fn seg_static(base: &str) -> Option<(Option<String>, String, Expr)> {
    let rest = base.strip_prefix('$')?;
    let (class, name_events) = rest.split_once('~')?;
    let (name, obj) = seg_events(name_events);
    let class = if class.is_empty() {
        None
    } else {
        Some(seg_unescape(class))
    };
    Some((class, name, obj))
}

/// One name segment decoded: bare name plus its change-events object
/// literal (`{change: true, textChanged: true}`), in source (segment)
/// order. Segments without `@` keep the `propertyChange` default.
/// Event order in the object literal is not behavioral (watchers
/// register by event name), so source order is the deterministic
/// choice; it replaces the reference `HashSet<ChangeEvent>` walk.
pub(super) fn seg_events(seg: &str) -> (String, Expr) {
    let (name, rest) = seg.split_once('@').unwrap_or((seg, ""));
    // `@-` encodes the template's `null` change-events object
    // (`WatcherSetupUtil.vm:18-32`: an empty event set writes `null`).
    if rest == "-" {
        return (name.to_string(), Expr::null());
    }
    let mut events: Vec<(String, bool)> = Vec::new();
    if rest.is_empty() {
        events.push(("propertyChange".to_string(), true));
    } else {
        for e in rest.split(',') {
            match e.strip_prefix('!') {
                Some(bare) => events.push((bare.to_string(), false)),
                None => events.push((e.to_string(), true)),
            }
        }
    }
    let fields: Vec<(ObjectKey, Expr)> = events
        .iter()
        .map(|(event_name, committing)| {
            (
                ObjectKey::Ident(ash_ids::Symbol::intern(event_name)),
                Expr::boolean(*committing),
            )
        })
        .collect();
    (name.to_string(), Expr::spanless(ExprKind::Object(fields)))
}
