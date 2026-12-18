//! Shared reference-SDK location (FLEX-268): `$FLEX_HOME`, else
//! `$HOME/Applications/apache-flex-sdk-4.16.1-bin`, never
//! checkout-relative.

use std::ffi::OsStr;
use std::path::PathBuf;

use golden_harness::reference_sdk::{REFERENCE_SDK_DIRNAME, candidates_from};

#[test]
fn candidates_prefer_flex_home_then_home_applications() {
    let got = candidates_from(Some(OsStr::new("/sdk")), Some(OsStr::new("/home/u")));
    assert_eq!(
        got,
        vec![
            PathBuf::from("/sdk"),
            PathBuf::from("/home/u")
                .join("Applications")
                .join(REFERENCE_SDK_DIRNAME),
        ]
    );
}

#[test]
fn candidates_skip_empty_and_absent_sources() {
    assert!(candidates_from(None, None).is_empty());
    assert_eq!(
        candidates_from(Some(OsStr::new("")), Some(OsStr::new("/home/u"))),
        vec![
            PathBuf::from("/home/u")
                .join("Applications")
                .join(REFERENCE_SDK_DIRNAME)
        ]
    );
    assert_eq!(
        candidates_from(Some(OsStr::new("/sdk")), None),
        vec![PathBuf::from("/sdk")]
    );
}
