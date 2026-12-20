//! Unit tests for `flex_media::pbj` (public API only).
use flex_media::pbj::*;
#[test]
fn real_pbj_files_pass_through_verbatim() {
    let rel = "frameworks/projects/framework/src/mx/graphics/shaderClasses";
    let mut candidates = Vec::new();
    if let Some(home) = golden_harness::reference_sdk::reference_sdk_home() {
        candidates.push(home.join(rel));
    }
    candidates.push(golden_harness::corpus::sdk_src_dir().join(rel));
    let Some(dir) = candidates.into_iter().find(|p| p.is_dir()) else {
        golden_harness::reference_sdk::log_reference_skip("flex-media pbj: shader dir");
        return;
    };
    let mut count = 0;
    for entry in std::fs::read_dir(&dir).expect("read shader dir") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("pbj") {
            continue;
        }
        let raw = std::fs::read(&path).expect("read pbj");
        let back = transcode_pbj(&raw).expect("valid pbj");
        assert_eq!(back, raw.as_slice(), "verbatim: {}", path.display());
        count += 1;
    }
    assert!(count >= 9, "expected the 9 framework shaders, saw {count}");
}

#[test]
fn rejects_non_pbj() {
    assert_eq!(transcode_pbj(&[]), Err(PbjError::Empty));
    assert_eq!(transcode_pbj(&[0u8; 3]), Err(PbjError::Empty));
    assert_eq!(transcode_pbj(b"\x89PNG...."), Err(PbjError::NotPbj));
}
