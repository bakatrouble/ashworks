// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-270 tests: the XFL progress sink sees
//! every conversion phase and one completion
//! per symbol-conversion work item.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::export::convert_swf_with_progress;
use ffdec_lib::flash::xfl::progress::{XflPhase, XflProgressSink};
use ffdec_lib::flash::xfl::{FlaVersion, XflExportSettings};

#[derive(Debug, Default)]
struct RecordingSink {
    phases: Mutex<Vec<XflPhase>>,
    total: AtomicUsize,
    completed: AtomicUsize,
}

impl XflProgressSink for RecordingSink {
    fn phase(&self, phase: XflPhase) {
        self.phases
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(phase);
    }

    fn symbols_total(&self, total: usize) {
        self.total.store(total, Ordering::Relaxed);
    }

    fn symbol_completed(&self) {
        self.completed.fetch_add(1, Ordering::Relaxed);
    }
}

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn minimal_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    body.extend(tag_header(9, 3));
    body.extend([0xFF, 0x00, 0x00]);
    let mut po: Vec<u8> = vec![0x06];
    po.extend(5_u16.to_le_bytes());
    po.extend(1_u16.to_le_bytes());
    po.extend([0x00, 0x01, 0x00]);
    body.extend(tag_header(26, po.len()));
    body.extend(po);
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn convert_swf_reports_phases_and_symbol_counts() {
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let sink = std::sync::Arc::new(RecordingSink::default());
    let export = convert_swf_with_progress(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
        Some(sink.clone()),
    )
    .expect("conversion succeeds");
    assert_eq!(export.document.timelines.len(), 1);
    let phases = sink.phases.lock().expect("phases lock").clone();
    assert_eq!(
        phases,
        vec![
            XflPhase::Fonts,
            XflPhase::Media,
            XflPhase::Symbols,
            XflPhase::Timelines,
            XflPhase::Scripts,
        ],
        "phase order: {phases:?}"
    );
    let total = sink.total.load(Ordering::Relaxed);
    assert_eq!(total, swf.character_ids().len(), "work items = characters");
    assert_eq!(
        sink.completed.load(Ordering::Relaxed),
        total,
        "every work item reported completed"
    );
}
