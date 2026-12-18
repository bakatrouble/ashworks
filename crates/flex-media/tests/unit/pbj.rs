//! Unit tests for `flex_media::pbj` (public API only).
use flex_media::pbj::*;
#[test]
fn real_pbj_files_pass_through_verbatim() {
    let Some(dir) = ["frameworks/projects/framework/src/mx/graphics/shaderClasses"]
        .iter()
        .find_map(|d| {
            let a = format!("/home/user/Applications/apache-flex-sdk-4.16.1-bin/{d}");
            let b = format!(
                "{}/../../apache-flex-sdk-4.16.1-src/{d}",
                crate::manifest_dir().display()
            );
            [a, b]
                .into_iter()
                .find(|p| std::path::Path::new(p).is_dir())
        })
    else {
        eprintln!("skip: no SDK shader dir found");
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
