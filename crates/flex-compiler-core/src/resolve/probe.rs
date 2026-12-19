//! Per-parse source-path probe recording (slice 9): while a
//! session is active on this thread, every
//! `SourcePath::find_file` outcome is appended to the session
//! stack. The MXML adapter wraps `parse1` in a session; the
//! records ride the parsed-entry delta and warm restores re-probe
//! exactly them instead of framing the whole probe tree.
//!
//! The `thread_local!` stack is deliberate and must stay
//! (FLEX-1 audit): sessions are per-thread stacks, and a
//! parallel parse unit runs its whole `parse1` (session
//! start/finish included) on one rayon worker. A process-wide
//! stack would interleave concurrent units' records into one
//! sequence — completion-order-dependent, breaking the
//! deterministic-output rule. [`ProbeSession`] therefore
//! records its owning thread and debug-asserts `finish`/drop
//! run on it.

use flex_ids::{PackageName, QName};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::PathBuf;

use super::sourcepath::MoreThanOneComponent;

/// Net outcome of one source-path probe: a `find_file(qname)`
/// result, or a `has_definition`/`has_package` boolean (the
/// catalog channels `generate`/`analyze` consult, slice 10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    Miss,
    Duplicate,
    Hit(PathBuf),
    HasDef(bool),
    HasPkg(bool),
    /// Existence probe of a literal path (inline-source cwd
    /// corner, slice 10): the recorded path and whether it
    /// existed when consulted.
    PathExists(PathBuf, bool),
}

/// What a recorded probe asked about: a qualified name, a
/// package, or a literal path (the three channels the catalog
/// and source-path probes consult).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProbeTarget {
    QName(QName),
    Package(PackageName),
    Path(PathBuf),
}

/// One recorded source-path probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRecord {
    pub target: ProbeTarget,
    pub outcome: ProbeOutcome,
}

thread_local! {
    static RECORDING: RefCell<Vec<Vec<ProbeRecord>>> = const { RefCell::new(Vec::new()) };
}

/// Active recording session on this thread: `finish` pops and
/// returns the records; dropping without `finish` pops and
/// discards. Nested sessions stack. The session must be
/// finished/dropped on the thread that started it (it pops
/// that thread's stack); debug builds assert this.
#[derive(Debug)]
pub struct ProbeSession {
    active: bool,
    thread: std::thread::ThreadId,
}

impl ProbeSession {
    #[must_use]
    pub fn start() -> Self {
        RECORDING.with(|stack| stack.borrow_mut().push(Vec::new()));
        Self {
            active: true,
            thread: std::thread::current().id(),
        }
    }

    #[must_use]
    pub fn finish(mut self) -> Vec<ProbeRecord> {
        debug_assert_eq!(
            self.thread,
            std::thread::current().id(),
            "ProbeSession finished on a different thread than it started on"
        );
        self.active = false;
        RECORDING.with(|stack| stack.borrow_mut().pop().unwrap_or_default())
    }
}

impl Drop for ProbeSession {
    fn drop(&mut self) {
        if self.active {
            debug_assert_eq!(
                self.thread,
                std::thread::current().id(),
                "ProbeSession dropped on a different thread than it started on"
            );
            RECORDING.with(|stack| {
                stack.borrow_mut().pop();
            });
        }
    }
}

/// Whether a recording session is active on this thread.
pub(crate) fn is_recording() -> bool {
    RECORDING.with(|stack| !stack.borrow().is_empty())
}

fn push_record(record: ProbeRecord) {
    RECORDING.with(|stack| {
        if let Some(top) = stack.borrow_mut().last_mut() {
            top.push(record);
        }
    });
}

/// Append one `has_definition` outcome to the innermost session.
pub(crate) fn record_has_definition(qname: &str, found: bool) {
    push_record(ProbeRecord {
        target: ProbeTarget::QName(QName::parse_any(qname)),
        outcome: ProbeOutcome::HasDef(found),
    });
}

/// Append one `has_package` outcome to the innermost session.
pub(crate) fn record_has_package(package: &str, found: bool) {
    push_record(ProbeRecord {
        target: ProbeTarget::Package(PackageName::intern(package)),
        outcome: ProbeOutcome::HasPkg(found),
    });
}

/// Append one literal-path existence outcome (inline-source
/// absolute-path fallback) to the innermost session.
pub(crate) fn record_path_exists(path: &std::path::Path, exists: bool) {
    push_record(ProbeRecord {
        target: ProbeTarget::Path(path.to_path_buf()),
        outcome: ProbeOutcome::PathExists(path.to_path_buf(), exists),
    });
}

/// Append one `find_file` outcome to the innermost session, if
/// any is active on this thread.
pub(crate) fn record_probe(qname: &str, result: &Result<Option<PathBuf>, MoreThanOneComponent>) {
    let outcome = match result {
        Ok(Some(path)) => ProbeOutcome::Hit(path.clone()),
        Ok(None) => ProbeOutcome::Miss,
        Err(_) => ProbeOutcome::Duplicate,
    };
    push_record(ProbeRecord {
        target: ProbeTarget::QName(QName::parse_any(qname)),
        outcome,
    });
}
