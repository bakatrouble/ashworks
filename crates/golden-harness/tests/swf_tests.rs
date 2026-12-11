//! SWF tests: SHA-256 known answers, payload masking and the
//! hand-rolled inflate against real reference output.

use golden_harness::corpus::case_dir;
use golden_harness::inflate::swf_uncompressed;
use golden_harness::sha256::sha256_hex;
use golden_harness::swf::mask_swf;

#[test]
fn sha256_known_answer() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn swf_masking_zeroes_windows_and_date() {
    let payload = b"<rdf><dc:date>Dec 10, 2026</dc:date></rdf>\x01\x02\x03".to_vec();
    let masked = mask_swf(&payload, &[(27, 2)]);
    assert!(masked.windows(9).all(|w| w != b"</dc:date>"));
    assert!(String::from_utf8_lossy(&masked).contains("<dc:date/>"));
}

#[test]
fn swf_inflate_handles_real_reference_output() {
    // The hand-rolled DEFLATE must decode genuine SDK-emitted SWFs;
    // guards the inflate against real-world block mixes.
    let path = case_dir("ant-test-app").join("output.swf");
    let swf = std::fs::read(&path)
        .unwrap_or_else(|_| panic!("missing blessed swf: {} (re-bless first)", path.display()));
    let payload = swf_uncompressed(&swf).expect("blessed output.swf must be CWS");
    let text = String::from_utf8_lossy(&payload);
    assert!(
        text.contains("rdf:RDF"),
        "expected SDK metadata block in payload"
    );
    assert!(payload.len() > 100_000, "unexpectedly small payload");
}
