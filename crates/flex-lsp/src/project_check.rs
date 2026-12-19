//! Opt-in full-compile project check (FLEX-304, overlays
//! FLEX-316 slice 3).
//!
//! The parse-only path stays authoritative as-you-type unless
//! the client opts in via `initializationOptions`
//! (`projectCheck: true` plus `flexlib`): then `didChange` and
//! `didSave` additionally run the real pipeline in check-only
//! mode through `flex_compiler::compile_typed` and publish its
//! diagnostics for the changed/saved document, replacing the
//! parse-only set for that file. Every open document's buffer
//! rides along as a source overlay, so the check compiles the
//! unsaved texts (target and dependencies) instead of whatever
//! happens to be on disk.
//!
//! Records naming other files are dropped (each file publishes
//! on its own save); when no record names the saved file at all
//! (early config/load failures), every record attaches to the
//! saved document rather than clearing its diagnostics.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind};
use crate::positions::{self, PositionEncoding};

/// `initializationOptions` for the save-time project check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCheckConfig {
    /// Frameworks directory (`initializationOptions.flexlib`).
    flexlib: PathBuf,
    /// Config files (`initializationOptions.loadConfig`, optional).
    load_config: Vec<PathBuf>,
    /// Source-path roots (`initializationOptions.sourcePaths`,
    /// same resolution as the on-disk project loader).
    source_paths: Vec<PathBuf>,
}

impl ProjectCheckConfig {
    /// Load from `initialize` params; `None` unless
    /// `initializationOptions.projectCheck` is `true` and a
    /// `flexlib` string is present (relative values resolve
    /// against the workspace root, like `sourcePaths`).
    #[must_use]
    pub fn load(params: &Value) -> Option<Self> {
        let opts = params.get("initializationOptions")?;
        if opts.get("projectCheck").and_then(Value::as_bool) != Some(true) {
            return None;
        }
        let base = crate::swc::root_base(params);
        let resolve = |raw: &str| crate::swc::resolve_path(raw, base.as_deref());
        let flexlib = opts.get("flexlib").and_then(Value::as_str).map(resolve)?;
        let load_config = opts
            .get("loadConfig")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |entries| {
                entries
                    .iter()
                    .filter_map(Value::as_str)
                    .map(resolve)
                    .collect()
            });
        let source_paths = match opts.get("sourcePaths") {
            Some(Value::Array(entries)) => entries
                .iter()
                .filter_map(Value::as_str)
                .map(resolve)
                .collect(),
            Some(_) => base.clone().into_iter().collect(),
            None => base.into_iter().collect(),
        };
        Some(Self {
            flexlib,
            load_config,
            source_paths,
        })
    }
}

/// Whether `doc` is a compilable source document for the check.
fn checkable(doc: &Document) -> bool {
    matches!(doc.kind(), DocumentKind::ActionScript | DocumentKind::Mxml) && !doc.path.is_empty()
}

/// Run the typed check-only compile for `doc` and convert its
/// diagnostics to `publishDiagnostics` JSON values (empty when
/// the document kind is not compilable). `overlays` are the open
/// buffers' `(path, text)` pairs (unsaved-buffer overlay seam,
/// FLEX-316 slice 3).
#[must_use]
pub fn check_document(
    doc: &Document,
    config: &ProjectCheckConfig,
    encoding: PositionEncoding,
    overlays: &[(PathBuf, String)],
) -> Vec<Value> {
    if !checkable(doc) {
        return Vec::new();
    }
    let main = PathBuf::from(&doc.path);
    let mut args = flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs::default();
    args.tokens.flexlib = Some(config.flexlib.to_string_lossy().into_owned());
    args.invocation.load_config = config
        .load_config
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    args.paths.source_path = config
        .source_paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    args.output.output = Some(main.with_extension("swf").to_string_lossy().into_owned());
    args.diagnostics_extras.check = Some(true);
    args.file_specs = vec![doc.path.clone()];
    let mut req = flex_compiler::CompileRequest::application(args);
    req.source_overlays = overlays.to_vec();
    let records = match flex_compiler::compile_typed(&req) {
        Ok(result) => result.diagnostics,
        Err(diagnostics) => diagnostics.records().to_vec(),
    };
    let named: Vec<&flex_compiler::Diagnostic> = records
        .iter()
        .filter(|record| {
            record
                .file
                .as_deref()
                .is_some_and(|file| Path::new(file) == main)
        })
        .collect();
    let selected: Vec<&flex_compiler::Diagnostic> = if named.is_empty() {
        records.iter().collect()
    } else {
        named
    };
    let mut out: Vec<Value> = selected
        .iter()
        .map(|record| to_json(&doc.text, record, encoding))
        .collect();
    out.sort_by(|a, b| {
        let key = |v: &Value| {
            (
                v["range"]["start"]["line"].as_u64().unwrap_or(0),
                v["range"]["start"]["character"].as_u64().unwrap_or(0),
                v["severity"].as_u64().unwrap_or(0),
                v["message"].as_str().unwrap_or_default().to_string(),
            )
        };
        key(a).cmp(&key(b))
    });
    out.dedup();
    out
}

/// One compile diagnostic as an LSP diagnostic JSON value
/// (positions re-resolved against the saved text, the same
/// char-column rule the parse-only path uses).
fn to_json(text: &str, record: &flex_compiler::Diagnostic, encoding: PositionEncoding) -> Value {
    let offset = record.line.map_or(0, |line| {
        positions::line_col_to_offset(text, line, record.column.unwrap_or(1))
    });
    let (start, end) = positions::range_at_offset(text, offset.min(text.len()), encoding);
    let severity = match record.severity {
        flex_compiler::Severity::Error => 1,
        _ => 2,
    };
    let mut diagnostic = json!({
        "range": {
            "start": {"line": start.line, "character": start.character},
            "end": {"line": end.line, "character": end.character},
        },
        "severity": severity,
        "message": record.message,
    });
    if let Some(code) = &record.code {
        diagnostic["code"] = json!(code);
    }
    diagnostic
}
