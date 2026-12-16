//! Header compression/version selection (FLEX-64 follow-up
//! 32): FlexMovieConfig compress/lzma/swf_version reach the
//! SWF header bytes (FWS/CWS/ZWS signature + version byte).

use flex_linker::link::minimal_abc_bytes;
use flex_linker::movie::{FlexFrame, FlexMovieConfig, FlexMovieSpec, emit_movie};

fn emit_with(mutate: impl Fn(&mut FlexMovieConfig)) -> Vec<u8> {
    let mut config = FlexMovieConfig::default();
    mutate(&mut config);
    let spec = FlexMovieSpec {
        config,
        top_level_class: Some("basicLoader".to_string()),
        frames: vec![FlexFrame::app_frame(
            "basicLoader",
            "frame1",
            minimal_abc_bytes(),
            vec![],
        )],
    };
    emit_movie(spec).expect("emit")
}

#[test]
fn header_signature_and_version_follow_config() {
    // Defaults: zlib-compressed at the default version.
    let bytes = emit_with(|_| {});
    assert_eq!(&bytes[0..3], b"CWS");
    assert_eq!(bytes[3], FlexMovieConfig::default().swf_version);
    // Uncompressed.
    let bytes = emit_with(|c| c.compress = false);
    assert_eq!(&bytes[0..3], b"FWS");
    // LZMA when requested with compression on; the swf
    // reader round-trips it (default features include lzma).
    let bytes = emit_with(|c| c.lzma = true);
    assert_eq!(&bytes[0..3], b"ZWS");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress lzma");
    let movie = swf::parse_swf(&buf).expect("parse lzma");
    assert_eq!(movie.header.swf_header().num_frames, 1);
    // LZMA flag without compression stays uncompressed.
    let bytes = emit_with(|c| {
        c.compress = false;
        c.lzma = true;
    });
    assert_eq!(&bytes[0..3], b"FWS");
    // Exact version byte.
    let bytes = emit_with(|c| c.swf_version = 21);
    assert_eq!(bytes[3], 21);
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    assert_eq!(movie.header.swf_header().version, 21);
}
