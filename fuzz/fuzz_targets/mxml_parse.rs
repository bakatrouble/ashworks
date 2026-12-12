#![no_main]
//! Fuzz the MXML parser (`flex_mxml::parser::parse` + `parse_all`) on
//! lossy text: malformed documents must fail with typed `ParseError`s.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    let text = String::from_utf8_lossy(data);
    let _ = flex_mxml::parser::parse(&text);
    let _ = flex_mxml::parser::parse_all(&text);
});
