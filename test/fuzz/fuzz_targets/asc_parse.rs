#![no_main]
//! Fuzz `asc_frontend::parser::parse` (strict) and `parse_all` (recovery)
//! on lossy text: deep nesting, long chains and huge literals must fail
//! with typed `ParseError`s under the parser/AST depth caps, never a
//! stack overflow or hang (timeouts are configured at run time).

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    let text = String::from_utf8_lossy(data);
    let _ = asc_frontend::parser::parse(&text);
    let _ = asc_frontend::parser::parse_all(&text);
});
