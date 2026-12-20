//! Deep-nesting stack safety on the compile worker pool: the AS3
//! adapter parses on the resolve pool (`jobs=1` pool of one worker,
//! default worker stack), so deep-but-admissible nesting and past-cap
//! adversarial input must both complete cleanly there.

use ash_asc_parser::parser::parse;

fn unit(body: &str) -> String {
    format!("package {{ public class C {{ public function f():void {{ {body} }} }} }}")
}

#[test]
fn deep_nesting_clean_on_compile_worker() {
    let pool = ash_resolve::pool::resolve_pool(1, 1);
    pool.install(|| {
        use std::fmt::Write as _;
        // Past the 1024 parse-depth cap: clean typed error, no crash.
        let parens = unit(&format!(
            "var x:int = {}1{};",
            "(".repeat(1100),
            ")".repeat(1100)
        ));
        let err = parse(&parens).expect_err("past-cap parens rejected");
        assert!(err.message.contains("too deeply"), "got {}", err.message);
        // Deep accepted program (nested ifs under the AST cap).
        let mut body = String::new();
        for i in 0..100 {
            let _ = write!(body, "if (a == {i}) {{ ");
        }
        body.push_str("trace(a);");
        for _ in 0..100 {
            body.push('}');
        }
        let accepted = parse(&unit(&body)).expect("nested ifs accepted");
        drop(accepted);
    });
}
