//! Shared adapter-local helpers: failure construction, the
//! in-compile parse memo, and class-name derivation utilities.
//! (Extracted from the driver adapters module in so
//! the adapters hosted in `flex-as3` and the ones remaining in
//! `flex-driver` (FXG/i18n/SWC) share one definition.)

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::cache_hash::Hash64;
use crate::config::subcompiler_failure_record;
use crate::sanitize_ident;
use crate::{
    CompileError, ReportedCode, ReportedRecord, ReportedSeverity, Source, Stage,
    SubCompilerFailureKind,
};

#[must_use]
pub fn fail(source: &Source, stage: Stage, message: String) -> CompileError {
    fail_kind(source, stage, message, SubCompilerFailureKind::Other)
}

#[must_use]
pub fn fail_kind(
    source: &Source,
    stage: Stage,
    message: String,
    kind: SubCompilerFailureKind,
) -> CompileError {
    let records = if kind == SubCompilerFailureKind::Other {
        vec![subcompiler_failure_record(stage, &source.name, &message)]
    } else {
        // `PrologRejected` carries the reference shape's record: the
        // renderer emits the offending first line + caret alongside it.
        vec![ReportedRecord {
            file: Some(source.name.clone()),
            line: Some(1),
            column: Some(1),
            severity: ReportedSeverity::Error,
            message: "Content is not allowed in prolog.".to_string(),
            code: Some(ReportedCode::MxmlParse.as_str().to_string()),
            found: None,
            label: None,
            byte_span: None,
        }]
    };
    CompileError::SubCompilerFailed {
        stage,
        source: source.name.clone(),
        message,
        kind,
        records,
    }
}

/// In-compile parse memo: adapter-owned, keyed by
/// content hashes of the exact texts+options parsed, so a hit
/// is the identical tree a fresh parse would produce. Bounded
/// FIFO; sits below the cross-run cache gates.
pub struct ParseMemo<V> {
    inner: Mutex<ParseMemoState<V>>,
}

struct ParseMemoState<V> {
    map: HashMap<u64, Arc<V>>,
    order: VecDeque<u64>,
    hits: u64,
    misses: u64,
}

const PARSE_MEMO_CAP: usize = 128;

impl<V> ParseMemo<V> {
    #[must_use]
    pub fn new() -> Self {
        ParseMemo {
            inner: Mutex::new(ParseMemoState {
                map: HashMap::new(),
                order: VecDeque::new(),
                hits: 0,
                misses: 0,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ParseMemoState<V>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn get(&self, key: u64) -> Option<Arc<V>> {
        let mut inner = self.lock();
        let hit = inner.map.get(&key).map(Arc::clone);
        match &hit {
            Some(_) => inner.hits += 1,
            None => inner.misses += 1,
        }
        hit
    }

    pub fn insert(&self, key: u64, value: Arc<V>) {
        let mut inner = self.lock();
        if !inner.map.contains_key(&key) {
            if inner.order.len() >= PARSE_MEMO_CAP
                && let Some(oldest) = inner.order.pop_front()
            {
                inner.map.remove(&oldest);
            }
            inner.order.push_back(key);
        }
        inner.map.insert(key, value);
    }

    /// `(hits, misses)` since construction (test/diagnostic seam).
    pub fn stats(&self) -> (u64, u64) {
        let inner = self.lock();
        (inner.hits, inner.misses)
    }
}

impl<V> std::fmt::Debug for ParseMemo<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.lock();
        f.debug_struct("ParseMemo")
            .field("entries", &inner.map.len())
            .field("hits", &inner.hits)
            .field("misses", &inner.misses)
            .finish()
    }
}

impl<V> Default for ParseMemo<V> {
    fn default() -> Self {
        ParseMemo::new()
    }
}

/// Content-keyed memo key over one text plus option bytes.
#[must_use]
pub fn memo_text_key(text: &str, extra: &[u8]) -> u64 {
    let mut hash = Hash64::new("flex-parse-memo-v1");
    hash.framed(text.as_bytes());
    hash.framed(extra);
    hash.finish()
}

/// Dotted QName for a class in a package (`""` package → bare name).
#[must_use]
pub fn dotted(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

#[must_use]
pub fn file_stem(source_name: &str) -> String {
    let normalized = source_name.replace('\\', "/");
    let file = normalized.rsplit('/').next().unwrap_or(&normalized);
    let stem = file.split('.').next().unwrap_or(file);
    sanitize_ident(stem)
}
