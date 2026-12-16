//! `abc-verify` binary argument parsing (files are positionals; there
//! are no options, so hyphen-leading tokens stay file names).

use std::path::PathBuf;

use abc_verify::Args;
use clap::Parser as _;

#[test]
fn parse_collects_files_including_hyphen_leading() {
    let parsed = Args::try_parse_from(["abc-verify", "--weird.swf", "a.swf"]).expect("parse");
    assert_eq!(
        parsed.files,
        [PathBuf::from("--weird.swf"), PathBuf::from("a.swf")]
    );
}

#[test]
fn parse_empty_is_error() {
    assert!(Args::try_parse_from(["abc-verify"]).is_err());
}
