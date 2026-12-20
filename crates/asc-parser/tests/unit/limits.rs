//! Untrusted-input limits: adversarial nesting/lengths must produce a
//! clean error, never a stack overflow or unbounded allocation.

use ash_asc_parser::lexer::tokenize;
use ash_asc_parser::parser::parse;

fn unit(body: &str) -> String {
    format!("package {{ public class C {{ public function f():void {{ {body} }} }} }}")
}

fn deep_error(src: &str) -> String {
    parse(src)
        .expect_err("adversarial input must be rejected")
        .message
}

#[test]
fn deep_parens_and_blocks_rejected() {
    for (label, body) in [
        (
            "parens",
            format!("var x:int = {}1{};", "(".repeat(10_000), ")".repeat(10_000)),
        ),
        (
            "blocks",
            format!("{}{}", "{".repeat(10_000), "}".repeat(10_000)),
        ),
    ] {
        let src = unit(&body);
        assert!(
            deep_error(&src).contains("too deeply"),
            "{label} got {src:.60}"
        );
    }
}

#[test]
fn deep_unary_chain_rejected() {
    let src = unit(&format!("var x:int = {}1;", "!".repeat(10_000)));
    assert!(deep_error(&src).contains("too deeply"));
}

#[test]
fn deep_assign_chain_rejected() {
    let src = unit(&format!("var x:int; x={}1;", "x=".repeat(10_000)));
    assert!(deep_error(&src).contains("too deeply"));
}

#[test]
fn long_postfix_chain_rejected() {
    let src = unit(&format!("var x = y{};", ".a".repeat(100_000)));
    assert!(deep_error(&src).contains("too deeply"));
}

#[test]
fn long_binary_chain_rejected() {
    let src = unit(&format!("var x:int = {};", vec!["1"; 100_000].join("+")));
    assert!(deep_error(&src).contains("too deeply"));
}

#[test]
fn deep_xml_literal_rejected() {
    let xml = format!("{}t{}", "<a>".repeat(10_000), "</a>".repeat(10_000));
    let src = unit(&format!("var x:XML = {xml};"));
    assert!(deep_error(&src).contains("nesting too deep"));
}

#[test]
fn deep_type_nesting_rejected() {
    let ty = format!("{}int{}", "Vector.<".repeat(10_000), ">".repeat(10_000));
    let src = unit(&format!("var x:{ty};"));
    assert!(deep_error(&src).contains("too deeply"));
}

#[test]
fn huge_identifier_rejected() {
    let src = format!("package {{ public class {} {{}} }}", "A".repeat(100_000));
    let err = tokenize(&src).expect_err("oversized identifier must be rejected");
    assert!(err.message.contains("too long"), "got {}", err.message);
}

#[test]
fn huge_string_literal_rejected() {
    let src = unit(&format!(
        "var s:String = \"{}\";",
        "a".repeat(17 * 1024 * 1024)
    ));
    let err = tokenize(&src).expect_err("oversized string literal must be rejected");
    assert!(err.message.contains("too long"), "got {}", err.message);
}

/// One generated halo descriptor level:
/// `new X({type: X, propertiesFactory: function():Object { return {
/// childDescriptors: [<inner>] }; }})`.
fn descriptor_level(depth: usize) -> String {
    if depth == 0 {
        return "new X({type: X})".to_string();
    }
    format!(
        "new X({{type: X, propertiesFactory: function():Object {{ return \
         {{childDescriptors: [{}]}}; }}}})",
        descriptor_level(depth - 1)
    )
}

#[test]
fn deep_descriptor_literal_parses() {
    // Six nested `UIComponentDescriptor` literals (the generated
    // shape of repeaters nested under halo containers): each
    // level costs several `parse_expr` depth units (call arg,
    // factory function body, array element), so this needs a
    // materially higher live-recursion cap than plain nesting.
    let src = unit(&format!("var d = {};", descriptor_level(5)));
    assert!(parse(&src).is_ok(), "descriptor literal must parse");
}

#[test]
fn deep_nesting_clean_on_default_stack_thread() {
    // Run deep adversarial nesting and a deep accepted program on a
    // real thread with the platform default stack: no stack overflow
    // in parsing (chumsky 64 MiB worker), AST checks, or drops here.
    let handle = std::thread::Builder::new()
        .name("deep-parse-default-stack".to_string())
        .spawn(|| {
            use std::fmt::Write as _;
            let parens = unit(&format!(
                "var x:int = {}1{};",
                "(".repeat(1100),
                ")".repeat(1100)
            ));
            let err = parse(&parens).expect_err("past-cap parens rejected");
            assert!(err.message.contains("too deeply"), "got {}", err.message);
            let blocks = unit(&format!("{}{}", "{".repeat(1100), "}".repeat(1100)));
            let err = parse(&blocks).expect_err("past-cap blocks rejected");
            assert!(err.message.contains("too deeply"), "got {}", err.message);
            // 100 nested ifs stay under the AST depth cap and parse.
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
        })
        .expect("spawn default-stack thread");
    handle
        .join()
        .expect("default-stack thread completes cleanly");
}

#[test]
fn moderate_nesting_still_parses() {
    // Below every cap (16 parens, 100 postfix steps, 100 binary terms,
    // 32 nested blocks/elements): valid-input behavior is unchanged.
    let parens = unit(&format!(
        "var x:int = {}1{};",
        "(".repeat(16),
        ")".repeat(16)
    ));
    assert!(parse(&parens).is_ok());
    let postfix = unit(&format!("var x = y{};", ".a".repeat(100)));
    assert!(parse(&postfix).is_ok());
    let binary = unit(&format!("var x:int = {};", vec!["1"; 100].join("+")));
    assert!(parse(&binary).is_ok());
    let xml = format!("{}t{}", "<a>".repeat(32), "</a>".repeat(32));
    assert!(parse(&unit(&format!("var x:XML = {xml};"))).is_ok());
}
