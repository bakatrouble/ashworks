//! Comparison tool (not production code): parses each case with the
//! hand-written production parser (`parse` / `parse_all`) and with
//! the feature-gated chumsky spike, then reports AST-shape equality
//! (spans stripped) and first-diagnostic equality
//! (message + line + column).
//!
//! Run: `cargo run -p asc-frontend --features chumsky-spike \
//!   --example chumsky_compare`

use asc_frontend::parser::{
    ParseError, parse_all_handwritten as parse_all, parse_handwritten as parse,
};

/// Debug shape with every `Span { ... }` removed.
fn shape<T: std::fmt::Debug>(value: &T) -> String {
    let raw = format!("{value:?}");
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw.as_str();
    while let Some(idx) = rest.find("Span {") {
        out.push_str(&rest[..idx]);
        out.push_str("Span");
        let Some(end) = rest[idx..].find('}') else {
            break;
        };
        rest = &rest[idx + end + 1..];
    }
    out.push_str(rest);
    out
}

fn first_diag(errors: &[ParseError]) -> Option<(u32, u32, &str)> {
    errors
        .first()
        .map(|e| (e.line, e.column, e.message.as_str()))
}

/// One comparison case.
struct Case {
    name: &'static str,
    src: &'static str,
}

const VALID: &[Case] = &[
    Case {
        name: "v01-precedence",
        src: "var x:int = 1 + 2 * 3 - 4 / 2;",
    },
    Case {
        name: "v02-call-member",
        src: "trace(a.b.c(1, 2)[3].d);",
    },
    Case {
        name: "v03-literals",
        src: "var xs:Array = [1, , 3]; var o:Object = {k: 1, \"s\": 2};",
    },
    Case {
        name: "v04-control",
        src: "if (a > 0) { f(); } else if (b) g(); else h(); while (c) { c--; }",
    },
    Case {
        name: "v05-loops",
        src: "for (var i:int = 0; i < 3; i++) f(i); for (var k:String in obj) trace(k); for each (var v in xs) g(v);",
    },
    Case {
        name: "v06-try-switch",
        src: "try { f(); } catch (e:Error) { g(); } finally { h(); } switch (n) { case 1: f(); break; default: g(); }",
    },
    Case {
        name: "v07-functions",
        src: "function add(x:int, y:int = 2, ...rest):int { var t:int = x + y; return t; }",
    },
    Case {
        name: "v08-new-vector",
        src: "var v:Object = new Foo(1, \"a\"); var w:Vector.<int> = new <int>[1, 2];",
    },
    Case {
        name: "v09-casts",
        src: "var b:Boolean = (o is Foo) && (o as Foo != null); var c:Object = x is int ? x : y;",
    },
    Case {
        name: "v10-xml-regex",
        src: "var x:XML = <a href={url}>hi {name}!</a>; var re:RegExp = /ab+c/gi; var q:Number = 10 / 2;",
    },
    Case {
        name: "v11-unary",
        src: "delete o.temp; void 0; var t2:String = typeof y; ++counter; counter--;",
    },
    Case {
        name: "v12-class-plain",
        src: "class C extends B implements I { var x:int; function m():void {} }",
    },
    Case {
        name: "v13-class-attrs",
        src: "class Widget extends Sprite { private var _w:Number = 0; public function get width():Number { return _w; } }",
    },
    Case {
        name: "v14-use-import",
        src: "import flash.display.Sprite; use namespace NS; label: f();",
    },
    Case {
        name: "v15-namespaces",
        src: "namespace NS = \"uri\"; default xml namespace = NS;",
    },
    Case {
        name: "v16-assign",
        src: "a = b ? c : d; x += 1; y <<= 2;",
    },
    Case {
        name: "v17-return-asi",
        src: "function f():void { return\n42; }",
    },
    Case {
        name: "v18-cond-assign",
        src: "var x:int = a ? b : c = 1;",
    },
    Case {
        name: "v19-void-bare",
        src: "void;",
    },
    Case {
        name: "v20-deep-parens",
        src: "var x:Object = ((((((((((1))))))))));",
    },
];

const MUTATED: &[Case] = &[
    Case {
        name: "m01-missing-semi",
        src: "var x:int = 1 var y:int = 2;",
    },
    Case {
        name: "m02-missing-rparen",
        src: "f(1, 2;",
    },
    Case {
        name: "m03-missing-operand",
        src: "var x:int = 1 + ; var y:int = 2;",
    },
    Case {
        name: "m04-junk-token",
        src: "var x@ = 1; var y:int = 2;",
    },
    Case {
        name: "m05-missing-brace-eof",
        src: "function f():void { trace(1);",
    },
    Case {
        name: "m06-missing-comma",
        src: "f(1 2);",
    },
    Case {
        name: "m07-ternary-colon",
        src: "var x:int = a ? b c;",
    },
    Case {
        name: "m08-dot-noname",
        src: "a.;",
    },
    Case {
        name: "m09-paren-semi",
        src: "var x:int = (1 + 2;",
    },
    Case {
        name: "m10-nested-vector",
        src: "var v:Vector.<Vector.<int>>;",
    },
    Case {
        name: "m11-catch-noparen",
        src: "try { f(); } catch { g(); }",
    },
    Case {
        name: "m12-postfix-newline",
        src: "x\n++;",
    },
    Case {
        name: "m13-for-in-expr",
        src: "for (x in obj) f(x);",
    },
    Case {
        name: "m14-for-init-in",
        src: "for (var i:int = x in obj; i < 3; i++) {}",
    },
    Case {
        name: "m15-object-colon",
        src: "var o:Object = {k 1};",
    },
    Case {
        name: "m16-string-lex",
        src: "var s:String = \"abc;\ntrace(s);",
    },
    Case {
        name: "m17-extra-brace",
        src: "f(); }",
    },
    Case {
        name: "m18-func-no-brace",
        src: "function f():void trace(1);",
    },
    Case {
        name: "m19-while-noparen",
        src: "while x) {}",
    },
    Case {
        name: "m20-case-colon",
        src: "switch (n) { case 1 f(); }",
    },
    Case {
        name: "m21-else-stmt",
        src: "else f();",
    },
    Case {
        name: "m22-bare-void-expr",
        src: "var x:int = void;",
    },
    Case {
        name: "m23-object-getter",
        src: "var o:Object = {get x() { return 1; }};",
    },
];

fn run_case(case: &Case) -> &'static str {
    let prod_ok = parse(case.src);
    let prod_all = parse_all(case.src);
    let (spike_stmts, spike_errors) = asc_frontend::parser::chumsky_spike::parse_program(case.src);
    match (&prod_ok, &prod_all) {
        (Ok(prog), _) => {
            if !spike_errors.is_empty() {
                println!(
                    "SPIKE_REJECTS_VALID {} spike_first={:?} spike_errors={}",
                    case.name,
                    first_diag(&spike_errors),
                    spike_errors.len()
                );
                "spike_rejects_valid"
            } else if let Some(stmts) = &spike_stmts {
                if shape(stmts) == shape(&prog.statements) && prog.packages.is_empty() {
                    println!("PASS_SHAPE {}", case.name);
                    "pass_shape"
                } else {
                    println!(
                        "SHAPE_DIFF {} packages={} prod={} spike={}",
                        case.name,
                        prog.packages.len(),
                        shape(&prog.statements),
                        shape(stmts)
                    );
                    "shape_diff"
                }
            } else {
                println!("SPIKE_NO_OUTPUT_VALID {}", case.name);
                "spike_no_output_valid"
            }
        }
        (Err(single), Err(all)) => {
            if spike_errors.is_empty() {
                println!(
                    "SPIKE_ACCEPTS_BROKEN {} spike_output={} prod_first={:?}",
                    case.name,
                    spike_stmts.as_ref().map_or(0, Vec::len),
                    first_diag(all)
                );
                "spike_accepts_broken"
            } else if first_diag(&spike_errors) == first_diag(all) {
                println!(
                    "DIAG_MATCH {} spike_errors={} prod_errors={}",
                    case.name,
                    spike_errors.len(),
                    all.len()
                );
                "diag_match"
            } else if first_diag(&spike_errors) == first_diag(std::slice::from_ref(single)) {
                println!(
                    "DIAG_MATCH_SINGLE {} spike_first={:?} all_first={:?}",
                    case.name,
                    first_diag(&spike_errors),
                    first_diag(all)
                );
                "diag_match_single"
            } else {
                println!(
                    "DIAG_DIFF {} spike_first={:?} (n={}) prod_all={:?} (n={}) prod_single={:?}",
                    case.name,
                    first_diag(&spike_errors),
                    spike_errors.len(),
                    first_diag(all),
                    all.len(),
                    (single.line, single.column, single.message.as_str())
                );
                "diag_diff"
            }
        }
        (Err(single), Ok(prog)) => {
            // parse() failed but parse_all recovered a program: the
            // production recovery path accepts this input.
            if spike_errors.is_empty() {
                if let Some(stmts) = &spike_stmts {
                    if shape(stmts) == shape(&prog.statements) {
                        println!("PASS_SHAPE_RECOVERED {}", case.name);
                        return "pass_shape";
                    }
                }
                println!("SHAPE_DIFF_RECOVERED {}", case.name);
                "shape_diff"
            } else {
                println!(
                    "SPIKE_REJECTS_RECOVERED {} spike_first={:?} single={:?}",
                    case.name,
                    first_diag(&spike_errors),
                    (single.line, single.column, single.message.as_str())
                );
                "spike_rejects_valid"
            }
        }
    }
}

fn main() {
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    let bump = |counts: &mut Vec<(&'static str, usize)>, key: &'static str| {
        if let Some(entry) = counts.iter_mut().find(|(k, _)| *k == key) {
            entry.1 += 1;
        } else {
            counts.push((key, 1));
        }
    };
    println!("== valid cases ({}) ==", VALID.len());
    for case in VALID {
        bump(&mut counts, run_case(case));
    }
    println!("== mutated cases ({}) ==", MUTATED.len());
    for case in MUTATED {
        bump(&mut counts, run_case(case));
    }
    println!("== summary ==");
    for (key, n) in &counts {
        println!("{key}: {n}");
    }
    let total: usize = counts.iter().map(|(_, n)| *n).sum();
    println!("total: {total}");
}
