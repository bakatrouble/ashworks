#![no_main]
//! Fuzz E4X XML-literal scanning: the fuzz bytes are spliced into an
//! `<a>…</a>`-typed context so the lexer takes the XML path (nested
//! elements, `{…}` embeddings, mismatched closes).

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 32768 {
        return;
    }
    let text = String::from_utf8_lossy(data);
    let src = format!(
        "package {{ public class C {{ public function f():void {{ var x:XML = <a>{text}</a>; }} }} }}"
    );
    let _ = ash_asc_parser::parser::parse(&src);
    let _ = ash_asc_parser::lexer::tokenize_all(&src);
});
