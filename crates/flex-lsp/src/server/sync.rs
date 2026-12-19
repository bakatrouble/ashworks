//! Document-sync handlers (`didOpen`/`didChange`/`didClose`/
//! `didSave`/`didChangeWatchedFiles`) and diagnostics
//! publishing, as a second `impl Server` block (see `super`).

use std::io::Write;

use serde_json::{Value, json};

use crate::diagnostics;
use crate::documents::{Document, apply_content_changes};
use crate::framing;

use super::Server;
use super::wire::send_notification;

impl Server {
    pub(super) fn did_open(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(document) = params.get("textDocument") else {
            return Ok(());
        };
        let Some(uri) = document.get("uri").and_then(Value::as_str) else {
            return Ok(());
        };
        let Some(text) = document.get("text").and_then(Value::as_str) else {
            return Ok(());
        };
        let language_id = document
            .get("languageId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let version = document.get("version").and_then(Value::as_i64);
        let document = Document::new(uri.to_string(), language_id, version, text.to_string());
        self.documents.insert(document.uri.clone(), document);
        self.project.mark_opened(uri);
        self.project.mark_dirty();
        self.publish_affected(writer, uri)
    }

    pub(super) fn did_change(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Ok(());
        };
        let Some(changes) = params.get("contentChanges").and_then(Value::as_array) else {
            return Ok(());
        };
        if let Some(document) = self.documents.get_mut(&uri) {
            document.text = apply_content_changes(&document.text, changes, self.position_encoding);
            document.version = params
                .get("textDocument")
                .and_then(|doc| doc.get("version"))
                .and_then(Value::as_i64)
                .or(document.version);
        }
        self.project.mark_dirty();
        self.publish_affected(writer, &uri)?;
        // Opt-in project check sees the unsaved buffer (slice 3):
        // run it on change too, not only on save.
        self.run_project_check(writer, &uri)
    }

    pub(super) fn did_close(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Ok(());
        };
        self.documents.remove(&uri);
        self.project.forget_loaded(&uri);
        self.project.mark_dirty();
        send_notification(
            writer,
            "textDocument/publishDiagnostics",
            &json!({"uri": uri, "diagnostics": []}),
        )?;
        // Removing a sibling can clear its diagnostics (e.g. a
        // cross-file duplicate): republish what remains.
        self.publish_affected(writer, "")
    }

    /// `textDocument/didSave`: for a client-opened document the
    /// synced text is already current; for a loader-owned disk
    /// copy the save may carry an external edit, so drop it and
    /// let the next ensure re-read, then republish the affected
    /// set. Either way, an opted-in project check then runs the
    /// full compile for the saved file (see
    /// [`Self::run_project_check`]).
    pub(super) fn did_save(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Ok(());
        };
        if self.project.invalidate_loaded(&mut self.documents, &uri) {
            self.project.mark_dirty();
            self.publish_affected(writer, &uri)?;
        }
        self.run_project_check(writer, &uri)
    }

    /// Opt-in full compile (FLEX-304; unsaved-buffer overlays
    /// FLEX-316 slice 3): when `initializationOptions.projectCheck`
    /// and `flexlib` are set, run the typed check-only compile for
    /// the changed/saved document with every open buffer as a
    /// source overlay, and publish its diagnostics (the
    /// parse-only set for the file is replaced). Unset: no-op —
    /// as-you-type stays parse-only.
    fn run_project_check(
        &self,
        writer: &mut dyn Write,
        uri: &str,
    ) -> Result<(), framing::TransportError> {
        let Some(config) = &self.project_check else {
            return Ok(());
        };
        let Some(document) = self.documents.get(uri).cloned() else {
            return Ok(());
        };
        let overlays: Vec<(std::path::PathBuf, String)> = self
            .documents
            .values()
            .filter(|doc| !doc.path.is_empty())
            .map(|doc| (std::path::PathBuf::from(&doc.path), doc.text.clone()))
            .collect();
        let diagnostics = crate::project_check::check_document(
            &document,
            config,
            self.position_encoding,
            &overlays,
        );
        let mut params = json!({"uri": uri, "diagnostics": diagnostics});
        if let Some(version) = document.version {
            params["version"] = json!(version);
        }
        send_notification(writer, "textDocument/publishDiagnostics", &params)
    }

    /// `workspace/didChangeWatchedFiles`: loader-owned copies of
    /// changed/created/deleted files are invalidated (created
    /// files then load on the next ensure when referenced;
    /// deleted ones stay absent), their diagnostics cleared,
    /// and the affected set republished. Client-opened
    /// documents are never invalidated here.
    pub(super) fn did_change_watched_files(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(changes) = params.get("changes").and_then(Value::as_array) else {
            return Ok(());
        };
        if changes.is_empty() {
            return Ok(());
        }
        let mut invalidated: Vec<String> = Vec::new();
        for change in changes {
            let Some(uri) = change.get("uri").and_then(Value::as_str) else {
                continue;
            };
            if self.project.invalidate_loaded(&mut self.documents, uri) {
                invalidated.push(uri.to_string());
            }
        }
        self.project.mark_dirty();
        for uri in &invalidated {
            send_notification(
                writer,
                "textDocument/publishDiagnostics",
                &json!({"uri": uri, "diagnostics": []}),
            )?;
        }
        self.publish_affected(writer, "")
    }

    /// Publish diagnostics for `changed` (when it is open) plus
    /// every open ActionScript document, in URI order: a
    /// sibling's diagnostics can depend on this document
    /// (the semantic check runs over the whole open set), so
    /// open/change/close refreshes them all. An unknown
    /// `changed` URI publishes only its own empty array.
    pub(super) fn publish_affected(
        &mut self,
        writer: &mut dyn Write,
        changed: &str,
    ) -> Result<(), framing::TransportError> {
        // Diagnostics see disk-loaded siblings too.
        self.project.ensure(&mut self.documents);
        if !changed.is_empty() && !self.documents.contains_key(changed) {
            return self.publish(writer, changed);
        }
        let mut uris: Vec<String> = self
            .documents
            .values()
            .filter(|doc| doc.kind() == crate::documents::DocumentKind::ActionScript)
            .map(|doc| doc.uri.clone())
            .collect();
        if !changed.is_empty() && !uris.iter().any(|uri| uri == changed) {
            uris.push(changed.to_string());
        }
        uris.sort();
        for uri in uris {
            self.publish(writer, &uri)?;
        }
        Ok(())
    }

    /// Publish one document's diagnostics (empty when not open).
    pub(super) fn publish(
        &mut self,
        writer: &mut dyn Write,
        uri: &str,
    ) -> Result<(), framing::TransportError> {
        let Some(document) = self.documents.get(uri).cloned() else {
            return send_notification(
                writer,
                "textDocument/publishDiagnostics",
                &json!({"uri": uri, "diagnostics": []}),
            );
        };
        let diagnostics =
            diagnostics::to_json_array(&document, &self.documents, self.position_encoding);
        let mut params = json!({"uri": uri, "diagnostics": diagnostics});
        if let Some(version) = document.version {
            params["version"] = json!(version);
        }
        send_notification(writer, "textDocument/publishDiagnostics", &params)
    }
}
