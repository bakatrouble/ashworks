//! Java compression-level selection (`flex_swf::write`): a movie
//! carrying a `DebugID` tag deflates at BestSpeed (zlib `78 01`),
//! any other zlib movie at BestCompression (`78 da`) —
//! `TagEncoder.java:168-176`, `SwfEncoder.java:124-130`.

use flex_swf::roundtrip::test_header;
use flex_swf::write::{compress_swf_java, write_swf_java};
use swf::{Compression, DoAbc2, DoAbc2Flag, SwfStr, Tag};

/// Compressible synthetic ABC payload: counted runs of every byte.
fn payload() -> Vec<u8> {
    let mut data = Vec::new();
    for byte in 0..=255_u8 {
        data.extend_from_slice(&[byte; 32]);
        data.extend_from_slice(format!("{byte:08b}").as_bytes());
        data.extend_from_slice(b"the quick brown fox jumps over the lazy dog;");
    }
    data
}

fn movie_tags(debug: bool, abc: &[u8]) -> Vec<Tag<'_>> {
    let mut tags = Vec::new();
    if debug {
        tags.push(Tag::DebugId([7_u8; 16]));
    }
    tags.push(Tag::DoAbc2(DoAbc2 {
        flags: DoAbc2Flag::LAZY_INITIALIZE,
        name: SwfStr::from_utf8_str("a/B"),
        data: abc,
    }));
    tags.push(Tag::ShowFrame);
    tags
}

#[test]
fn debug_movie_deflates_best_speed() {
    let abc = payload();
    let tags = movie_tags(true, &abc);
    let mut out = Vec::new();
    write_swf_java(&test_header(Compression::Zlib), &tags, &mut out).expect("write debug SWF");
    assert_eq!(out.get(..3), Some(&b"CWS"[..]));
    assert_eq!(out.get(8..10), Some(&[0x78, 0x01][..]));
    let buf = flex_swf::limits::decompress_swf_checked(&out).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let datas: Vec<&[u8]> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            Tag::DoAbc2(body) => Some(body.data),
            _ => None,
        })
        .collect();
    assert_eq!(datas, [abc.as_slice()]);
}

#[test]
fn plain_movie_deflates_best_and_smaller() {
    let abc = payload();
    let header = test_header(Compression::Zlib);
    let mut best = Vec::new();
    write_swf_java(&header, &movie_tags(false, &abc), &mut best).expect("write plain SWF");
    assert_eq!(best.get(8..10), Some(&[0x78, 0xda][..]));
    let mut speed = Vec::new();
    write_swf_java(&header, &movie_tags(true, &abc), &mut speed).expect("write debug SWF");
    assert!(
        speed.len() > best.len(),
        "BestSpeed {} must exceed BestCompression {}",
        speed.len(),
        best.len()
    );
}

#[test]
fn uncompressed_movies_pass_through() {
    let abc = payload();
    let header = test_header(Compression::None);
    let tags = movie_tags(true, &abc);
    let mut out = Vec::new();
    write_swf_java(&header, &tags, &mut out).expect("write FWS");
    assert_eq!(out.get(..3), Some(&b"FWS"[..]));
    let mut direct = Vec::new();
    swf::write_swf(&header, &tags, &mut direct).expect("fork writer");
    assert_eq!(out, direct);
    let mut again = Vec::new();
    compress_swf_java(&header, true, &direct, &mut again).expect("passthrough");
    assert_eq!(again, direct);
}
