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

/// One name segment decoded: bare name plus its change-events object
/// literal (`{change: true, textChanged: true}`), in source (segment)
/// order. Segments without `@` keep the `propertyChange` default.
/// Event order in the object literal is not behavioral (watchers
/// register by event name), so source order is the deterministic
/// choice; it replaces the reference `HashSet<ChangeEvent>` walk.
pub(super) fn seg_events(seg: &str) -> (String, String) {
    let (name, rest) = seg.split_once('@').unwrap_or((seg, ""));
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
