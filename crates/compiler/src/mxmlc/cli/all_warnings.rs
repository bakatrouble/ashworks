//! Merged AS3 warning collection for the stage probe: resolver lint,
//! validator lint, text-scanned deprecations/bindable/alias warnings,
//! merged in source order.

use ash_asc_parser::diag::AscCode;
use ash_asc_semantics::semantics::validate::check_sources_both;
use ash_resolve::{ReportedRecord, ReportedSeverity};

type WarningRow = (String, u32, u32, String, Option<ReportedRecord>);

fn text_rows(entries: Vec<super::text_warnings::WarningEntry>) -> Vec<WarningRow> {
    entries
        .into_iter()
        .map(|(path, line, col, text)| (path, line, col, text, None))
        .collect()
}

pub(crate) fn as3_all_warnings(
    target: &str,
    text: &str,
    lint: bool,
    binding: bool,
    includes: &[String],
    records: Option<&super::driver_typed::DiagnosticCollector>,
) -> Vec<String> {
    let files = sibling_sources(target, text);
    let mut entries: Vec<WarningRow> = Vec::new();
    if lint {
        // One combined resolver over the sibling sources: cross-file
        // signatures (constructors, inherited methods) must resolve
        // for the argument/null Lint warnings, exactly like the
        // driver pass. Per-file resolution stays silent there.
        let mut resolver = ash_asc_semantics::semantics::Resolver::new();
        for (path, body) in &files {
            if let Ok(program) = ash_asc_parser::parser::parse(body) {
                resolver.add_source(path, &program);
            }
        }
        let resolution = resolver.finish();
        for diag in resolution.warnings() {
            // The `LintEvaluator` family is identified by the ASC
            // code stamped at emission (`WarningConstants.java:559`,
            // `:475`, `:85`, `:487`), never by the rendered text.
            if !diag.code.is_lint() {
                continue;
            }
            let excerpt = files
                .iter()
                .find(|(p, _)| *p == diag.path)
                .map_or("", |(_, body)| {
                    body.lines()
                        .nth(diag.span.line.saturating_sub(1) as usize)
                        .unwrap_or("")
                });
            let record = ReportedRecord {
                file: Some(diag.path.clone()),
                line: (diag.span.line > 0).then_some(diag.span.line),
                column: (diag.span.column > 0).then_some(diag.span.column),
                severity: ReportedSeverity::Warning,
                message: diag.message.clone(),
                code: (diag.code != AscCode::Uncoded).then(|| diag.code.as_str().to_string()),
                found: None,
                label: None,
                byte_span: (diag.span.line > 0).then_some((
                    diag.span.offset,
                    diag.span.offset.saturating_add(diag.span.len),
                )),
            };
            entries.push((
                diag.path.clone(),
                diag.span.line,
                diag.span.column,
                ash_prelink::report::warn_col(
                    &diag.path,
                    diag.span.line,
                    diag.span.column,
                    &diag.message,
                    excerpt,
                ),
                Some(record),
            ));
        }
        for (path, body) in &files {
            entries.extend(text_rows(super::text_warnings::deprecation_warnings(
                path, body,
            )));
        }
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        for diag in check_sources_both(&refs, true).1 {
            let mut rendered = diag.to_reference_line();
            if !rendered.ends_with('\n') {
                rendered.push('\n');
            }
            entries.push((diag.path.clone(), diag.line, diag.col, rendered, None));
        }
    }
    if binding {
        for (path, body) in &files {
            entries.extend(text_rows(super::text_warnings::bindable_warnings(
                path, body,
            )));
        }
    }
    // Remote-class alias collisions scan the whole target tree.
    let root = std::path::Path::new(target)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(
            || std::path::PathBuf::from("."),
            std::path::Path::to_path_buf,
        );
    let display_root = super::asc_blocks::display_path(&root.to_string_lossy());
    entries.extend(text_rows(
        super::text_warnings::remote_class_alias_warnings(&root, &display_root, includes),
    ));
    entries.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
    let mut texts = Vec::with_capacity(entries.len());
    let mut typed = Vec::new();
    for (_, _, _, text, record) in entries {
        texts.push(text);
        if let Some(record) = record {
            typed.push(record);
        }
    }
    if let Some(collector) = records {
        collector.extend(typed);
    }
    texts
}

/// The target plus every `.as` file next to it, in stable order.
pub(crate) fn sibling_sources(target: &str, text: &str) -> Vec<(String, String)> {
    let target_path = std::path::Path::new(target);
    let absolute_target = absolutize(target);
    let mut files: Vec<(String, String)> = vec![(absolute_target, text.to_string())];
    if let Some(parent) = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .or(Some(std::path::Path::new(".")))
        && let Ok(entries) = std::fs::read_dir(parent)
    {
        let mut siblings: Vec<std::path::PathBuf> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("as"))
                && path.is_file()
                && !files
                    .iter()
                    .any(|(p, _)| std::path::Path::new(p).file_name() == path.file_name())
            {
                siblings.push(path);
            }
        }
        siblings.sort();
        for path in siblings {
            if let Ok(content) = std::fs::read_to_string(&path) {
                // Display paths stay free of `./` segments so the
                // harness `<WORKDIR>` mask applies cleanly.
                let absolute = match path.file_name().and_then(|n| n.to_str()) {
                    Some(name) => sibling_abs(target, parent, name),
                    None => path.to_string_lossy().into_owned(),
                };
                files.push((absolute, content));
            }
        }
    }
    files
}

/// Absolute display form of `target` (the reference logs per-source
/// diagnostics against the absolute unit source).
pub(crate) fn absolutize(target: &str) -> String {
    let path = std::path::Path::new(target);
    if path.is_absolute() {
        return target.to_string();
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join(path).to_string_lossy().into_owned();
    }
    target.to_string()
}

/// Absolute display path for a sibling `name` living next to `target`.
pub(crate) fn sibling_abs(target: &str, parent: &std::path::Path, name: &str) -> String {
    if std::path::Path::new(target).is_absolute() {
        return parent.join(name).to_string_lossy().into_owned();
    }
    let Ok(cwd) = std::env::current_dir() else {
        return name.to_string();
    };
    let rel = parent.to_string_lossy();
    if rel.is_empty() || rel == "." {
        return cwd.join(name).to_string_lossy().into_owned();
    }
    cwd.join(parent).join(name).to_string_lossy().into_owned()
}
