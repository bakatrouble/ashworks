#![no_main]
//! Fuzz `ash_asc_parser::parser::parse` (strict) and `parse_all` (recovery)
//! on lossy text: deep nesting, long chains and huge literals must fail
//! with typed `ParseError`s under the parser/AST depth caps, never a
//! stack overflow or hang (timeouts are configured at run time).

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    let text = String::from_utf8_lossy(data);
    let _ = ash_asc_parser::parser::parse(&text);
    let _ = ash_asc_parser::parser::parse_all(&text);
});
