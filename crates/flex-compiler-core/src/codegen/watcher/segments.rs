//! Segment parsing/formatting helpers for WatcherSetupUtil watchers.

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
/// closure writes it: bare identifiers are document-rooted, so
/// they read through the setup `target` (`target.count % 3`);
/// literals (`true`/`false`/`null`, numbers) stay bare.
pub(super) fn ae_expr(expr: &str) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if !matches!(ident.as_str(), "true" | "false" | "null") {
                out.push_str("target.");
            }
            out.push_str(&ident);
        } else {
            out.push(c);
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
    base.starts_with('~') && !seg_is_suppressed(base) && !seg_is_repitem(base)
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
/// style flag, evaluation part)`. Events `-` decodes to `None`
/// (the template's `null`, `WatcherSetupUtil.vm:108-123`).
pub(super) fn seg_fr(base: &str) -> Option<(String, Option<String>, bool, String)> {
    let rest = base.strip_prefix('~')?;
    let mut parts = rest.splitn(4, '~');
    let func = parts.next()?;
    let events = parts.next()?;
    let style = parts.next()?;
    let eval = parts.next().unwrap_or_default();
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
    ))
}

/// Decoded static segment: `(class name or None, property name,
/// events object)`.
pub(super) fn seg_static(base: &str) -> Option<(Option<String>, String, String)> {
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
pub(super) fn seg_events(seg: &str) -> (String, String) {
    let (name, rest) = seg.split_once('@').unwrap_or((seg, ""));
    // `@-` encodes the template's `null` change-events object
    // (`WatcherSetupUtil.vm:18-32`: an empty event set writes `null`).
    if rest == "-" {
        return (name.to_string(), "null".to_string());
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
    let obj = events
        .iter()
        .map(|(name, committing)| format!("{name}: {}", if *committing { "true" } else { "false" }))
        .collect::<Vec<_>>()
        .join(", ");
    (name.to_string(), format!("{{{obj}}}"))
}
