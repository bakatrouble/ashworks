//! Per-parse source-path probe recording (slice 9): while a
//! session is active on this thread, every
//! `SourcePath::find_file` outcome is appended to the session
//! stack. The MXML adapter wraps `parse1` in a session; the
//! records ride the FLXPARSE delta and warm restores re-probe
//! exactly them instead of framing the whole probe tree.

use std::cell::RefCell;
use std::path::PathBuf;

use super::sourcepath::MoreThanOneComponent;

/// Net outcome of one `find_file(qname)` probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    Miss,
    Duplicate,
    Hit(PathBuf),
}

/// One recorded source-path probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRecord {
    pub qname: String,
    pub outcome: ProbeOutcome,
}

thread_local! {
    static RECORDING: RefCell<Vec<Vec<ProbeRecord>>> = const { RefCell::new(Vec::new()) };
}

/// Active recording session on this thread: `finish` pops and
/// returns the records; dropping without `finish` pops and
/// discards. Nested sessions stack.
pub struct ProbeSession {
    active: bool,
}

impl ProbeSession {
    #[must_use]
    pub fn start() -> Self {
        RECORDING.with(|stack| stack.borrow_mut().push(Vec::new()));
        Self { active: true }
    }

    #[must_use]
    pub fn finish(mut self) -> Vec<ProbeRecord> {
        self.active = false;
        RECORDING.with(|stack| stack.borrow_mut().pop().unwrap_or_default())
    }
}

impl Drop for ProbeSession {
    fn drop(&mut self) {
        if self.active {
            RECORDING.with(|stack| {
                stack.borrow_mut().pop();
            });
        }
    }
}

/// Append one `find_file` outcome to the innermost session, if
/// any is active on this thread.
pub(crate) fn record_probe(qname: &str, result: &Result<Option<PathBuf>, MoreThanOneComponent>) {
    let outcome = match result {
        Ok(Some(path)) => ProbeOutcome::Hit(path.clone()),
        Ok(None) => ProbeOutcome::Miss,
        Err(_) => ProbeOutcome::Duplicate,
    };
    RECORDING.with(|stack| {
        if let Some(top) = stack.borrow_mut().last_mut() {
            top.push(ProbeRecord {
                qname: qname.to_string(),
                outcome,
            });
        }
    });
}
