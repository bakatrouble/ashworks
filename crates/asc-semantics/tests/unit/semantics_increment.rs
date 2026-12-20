//! Increment/decrement operands (`ConstantEvaluator.java:
//! 1453-1500`): a GET slot that is no variable slot (getter-only
//! or method) with no SET slot reports invalid operand (1107/
//! 1108); data slots (var/const) stay silent. Setter-only names
//! have no GET slot, so reads/calls/increments report the
//! possibly-undefined load-side errors instead.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

fn errors(resolution: &Resolution) -> Vec<(u32, String)> {
    let mut out: Vec<(u32, String)> = resolution
        .errors()
        .map(|d| (d.span.line, d.message.clone()))
        .collect();
    out.sort();
    out
}

const INC: &str = "Increment operand is invalid.";
const DEC: &str = "Decrement operand is invalid.";

#[test]
fn member_increment_on_getter_and_method_only_errors() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Holder {
                    public var field:int;
                    public const K:int = 1;
                    public function get ro():int { return 1; }
                    public function set rw(v:int):void {}
                    public function get rw2():int { return 1; }
                    public function set rw2(v:int):void {}
                    public function meth():void {}
                    public static function get sro():int { return 1; }
                }
                public class T {
                    public function run(h:Holder):void {
                        h.ro++;
                        ++h.ro;
                        h.ro--;
                        h.meth++;
                        h.field++;
                        h.K++;
                        h.rw2++;
                        Holder.sro++;
                        var ok:int = h.rw;
                        h.rw();
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (15, INC.to_string()),
            (16, INC.to_string()),
            (17, DEC.to_string()),
            (18, INC.to_string()),
            (22, INC.to_string()),
            (
                23,
                "Access of possibly undefined property rw through a reference with static type helpers:Holder."
                    .to_string()
            ),
            (
                24,
                "Call to a possibly undefined method rw through a reference with static type helpers:Holder."
                    .to_string()
            ),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn bare_and_this_increment_on_getter_and_method_errors() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Holder {
                    public var field:int;
                    public const K:int = 1;
                    public function get ro():int { return 1; }
                    public function meth():void {}
                    public function bump():void {
                        ro++;
                        this.ro++;
                        meth++;
                        field++;
                        K++;
                        var x:int = 0;
                        x++;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (9, INC.to_string()),
            (10, INC.to_string()),
            (11, INC.to_string()),
        ],
        "{:?}",
        resolution.diagnostics
    );
}
