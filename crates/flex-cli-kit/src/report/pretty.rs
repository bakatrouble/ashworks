//! Pretty rendering via `annotate-snippets` (picked over
//! ariadne/miette in `docs/workflow/pretty-diagnostics-spike.md`):
//! byte-range spans, display-width carets, plain vs styled
//! renderer as the color switch. Labels whose span does not
//! fit their source (out of range, off a char boundary, or
//! missing source text) are dropped; when no label survives
//! the caller falls back to the short form.

use annotate_snippets::{
    AnnotationKind, Element, Level, Renderer, Snippet, Title, renderer::DecorStyle,
};

use super::{ByteSpan, Diagnostic, Severity, SpanLabel};

/// One usable label: source present, span inside it on char
/// boundaries (zero-width spans widened to the next char).
struct Usable<'a> {
    label: &'a SpanLabel,
    span: ByteSpan,
}

fn usable_span(label: &SpanLabel) -> Option<ByteSpan> {
    let source = label.source.as_deref()?;
    let ByteSpan { start, end } = label.span;
    if end > source.len() || !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return None;
    }
    if start == end {
        // Point span: widen to the following character so
        // the caret has width; at EOF there is nothing to
        // underline.
        let next = source[start..].chars().next()?;
        return Some(ByteSpan::new(start, start + next.len_utf8()));
    }
    Some(label.span)
}

fn title(diagnostic: &Diagnostic) -> Title<'_> {
    let level = match diagnostic.severity {
        Severity::Error => Level::ERROR,
        Severity::Warning => Level::WARNING,
    };
    let title = level.primary_title(diagnostic.message.clone());
    match &diagnostic.code {
        Some(code) if !code.is_empty() => title.id(code.clone()),
        _ => title,
    }
}

/// Render `diagnostic` as a rustc-style snippet report, or
/// `None` when it carries no usable labeled source (the
/// caller falls back to the short form). No trailing
/// newline.
#[must_use]
pub fn render_pretty(diagnostic: &Diagnostic, color: bool) -> Option<String> {
    let usable: Vec<Usable<'_>> = diagnostic
        .labels
        .iter()
        .filter_map(|label| {
            Some(Usable {
                label,
                span: usable_span(label)?,
            })
        })
        .collect();
    if usable.is_empty() {
        return None;
    }
    // Group labels by (file, source) in first-appearance
    // order: one Snippet per source text.
    let mut elements: Vec<Element<'_>> = Vec::new();
    let mut seen: Vec<(&Option<String>, &str)> = Vec::new();
    for item in &usable {
        let source = item.label.source.as_deref()?;
        let key = (&item.label.file, source);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let mut snippet =
            Snippet::source(source).line_start(usize::try_from(item.label.line_start).unwrap_or(1));
        if let Some(file) = &item.label.file {
            snippet = snippet.path(file.clone());
        }
        for peer in usable.iter().filter(|peer| {
            peer.label.file == item.label.file && peer.label.source.as_deref() == Some(source)
        }) {
            let kind = if peer.label.primary {
                AnnotationKind::Primary
            } else {
                AnnotationKind::Context
            };
            let annotation = kind.span(peer.span.start..peer.span.end);
            let annotation = if peer.label.message.is_empty() {
                annotation
            } else {
                annotation.label(peer.label.message.clone())
            };
            snippet = snippet.annotation(annotation);
        }
        elements.push(snippet.into());
    }
    for note in &diagnostic.notes {
        elements.push(Level::NOTE.message(note.clone()).into());
    }
    let group = title(diagnostic).elements(elements);
    let renderer = if color {
        Renderer::styled()
    } else {
        Renderer::plain()
    }
    .decor_style(DecorStyle::Unicode);
    let report = [group];
    Some(renderer.render(&report).trim_end_matches('\n').to_string())
}
