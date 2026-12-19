//! Compound binding sources: binary/conditional resets walk each
//! operand with fresh roots (`BinaryExpressionNode` `:279-302`,
//! `ConditionalExpressionNode` `:395-428`); unary operands walk
//! through (`-count`, `!flag`, `typeof aStr`); parentheses are
//! transparent; `this.` contributes no watcher; class-name
//! operands (`instanceof Number`) create no watcher
//! (`watchIdentifier` `:1298-1353`).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::{GenOptions, generate, parse};

const SCRIPT: &str = "<fx:Script><![CDATA[\
    [Bindable] public var dummy:String = \"d\";\
    [Bindable] public var aStr:String = \"a\";\
    [Bindable] public var bStr:String = \"b\";\
    [Bindable] public var flag:Boolean = true;\
    [Bindable] public var count:int = 3;\
    [Bindable] public var other:int = 7;\
    public function getStr(s:String):String { return s; }\
    ]]></fx:Script>";

fn chains(expr: &str) -> Vec<(usize, Vec<String>)> {
    let text = format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">{SCRIPT}\
         <s:Label text=\"{{{expr}}}\"/><s:Label text=\"{{dummy}}\"/></s:Application>"
    );
    let doc = parse(&text).unwrap();
    generate(&doc, &GenOptions::new("", "WatcherCompound"))
        .unwrap()
        .watcher_chains
        .expect("eligible")
}

fn seg(s: &str) -> String {
    s.to_string()
}

#[test]
fn ternary_operands_walk_with_fresh_roots() {
    assert_eq!(
        chains("flag ? aStr : bStr"),
        vec![
            (0, vec![seg("flag@propertyChange:0")]),
            (0, vec![seg("aStr@propertyChange:1")]),
            (0, vec![seg("bStr@propertyChange:2")]),
            (1, vec![seg("dummy@propertyChange:3")]),
        ]
    );
    assert_eq!(
        chains("flag ? getStr(aStr) : bStr"),
        vec![
            (0, vec![seg("flag@propertyChange:0")]),
            (0, vec![seg("aStr@propertyChange:2")]),
            (0, vec![seg("bStr@propertyChange:3")]),
            (1, vec![seg("dummy@propertyChange:4")]),
        ],
        "unwritten FR consumes id 1"
    );
}

#[test]
fn binary_operands_other_than_plus_walk_with_fresh_roots() {
    for expr in [
        "count - other",
        "count * other",
        "count == other",
        "count > other",
    ] {
        assert_eq!(
            chains(expr),
            vec![
                (0, vec![seg("count@propertyChange:0")]),
                (0, vec![seg("other@propertyChange:1")]),
                (1, vec![seg("dummy@propertyChange:2")]),
            ],
            "{expr}"
        );
    }
}

#[test]
fn unary_operands_walk_through() {
    assert_eq!(
        chains("-count"),
        vec![
            (0, vec![seg("count@propertyChange:0")]),
            (1, vec![seg("dummy@propertyChange:1")]),
        ]
    );
    assert_eq!(
        chains("!flag"),
        vec![
            (0, vec![seg("flag@propertyChange:0")]),
            (1, vec![seg("dummy@propertyChange:1")]),
        ]
    );
    assert_eq!(
        chains("typeof aStr"),
        vec![
            (0, vec![seg("aStr@propertyChange:0")]),
            (1, vec![seg("dummy@propertyChange:1")]),
        ]
    );
}

#[test]
fn parenthesized_sources_are_transparent() {
    assert_eq!(
        chains("(aStr)"),
        vec![
            (0, vec![seg("aStr@propertyChange:0")]),
            (1, vec![seg("dummy@propertyChange:1")]),
        ]
    );
    assert_eq!(
        chains("(count + other)"),
        vec![
            (0, vec![seg("count@propertyChange:0")]),
            (0, vec![seg("other@propertyChange:1")]),
            (1, vec![seg("dummy@propertyChange:2")]),
        ]
    );
}

#[test]
fn this_prefix_contributes_no_watcher() {
    assert_eq!(
        chains("this.aStr"),
        vec![
            (0, vec![seg("aStr@propertyChange:0")]),
            (1, vec![seg("dummy@propertyChange:1")]),
        ]
    );
    assert_eq!(
        chains("this.getStr(aStr)"),
        vec![
            (0, vec![seg("aStr@propertyChange:1")]),
            (1, vec![seg("dummy@propertyChange:2")]),
        ],
        "unwritten FR consumes id 0"
    );
}

#[test]
fn call_arguments_walk_compound_expressions() {
    assert_eq!(
        chains("getStr(flag ? aStr : bStr)"),
        vec![
            (0, vec![seg("flag@propertyChange:1")]),
            (0, vec![seg("aStr@propertyChange:2")]),
            (0, vec![seg("bStr@propertyChange:3")]),
            (1, vec![seg("dummy@propertyChange:4")]),
        ],
        "unwritten FR consumes id 0"
    );
    assert_eq!(
        chains("getStr(-count)"),
        vec![
            (0, vec![seg("count@propertyChange:1")]),
            (1, vec![seg("dummy@propertyChange:2")]),
        ]
    );
}

#[test]
fn increment_operand_creates_no_watcher() {
    let chains_for = |expr: &str| {
        let text = format!(
            "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
             xmlns:s=\"library://ns.adobe.com/flex/spark\">{SCRIPT}\
             <s:Label text=\"{{{expr}}}\"/><s:Label text=\"{{dummy}}\"/></s:Application>"
        );
        let doc = parse(&text).unwrap();
        generate(&doc, &GenOptions::new("", "WatcherCompound"))
            .unwrap()
            .watcher_chains
            .unwrap_or_else(|| panic!("{expr} eligible"))
    };
    for expr in ["++count", "count++", "--count", "count--"] {
        assert_eq!(
            chains_for(expr),
            vec![(1, vec![seg("dummy@propertyChange:0")])],
            "{expr}: operand consumes no id"
        );
    }
    assert_eq!(
        chains_for("++count + other"),
        vec![
            (0, vec![seg("other@propertyChange:0")]),
            (1, vec![seg("dummy@propertyChange:1")]),
        ]
    );
}

#[test]
fn instanceof_class_operand_creates_no_watcher() {
    assert_eq!(
        chains("count instanceof Number"),
        vec![
            (0, vec![seg("count@propertyChange:0")]),
            (1, vec![seg("dummy@propertyChange:1")]),
        ]
    );
}

#[test]
fn xml_predicate_parenthesized_binary_side_walks_compound() {
    let text = format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">{SCRIPT}\
         <fx:Declarations><fx:XML id=\"xdata\"><root/></fx:XML></fx:Declarations>\
         <s:Label text=\"{{xdata.item.((count + other) == 10)}}\"/>\
         <s:Label text=\"{{dummy}}\"/></s:Application>"
    );
    let doc = parse(&text).unwrap();
    let got = generate(&doc, &GenOptions::new("", "WatcherCompound"))
        .unwrap()
        .watcher_chains
        .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec![seg("xdata@propertyChange:0"), seg("item@xml:1")]),
            (0, vec![seg("count@propertyChange:2")]),
            (0, vec![seg("other@propertyChange:3")]),
            (1, vec![seg("dummy@propertyChange:4")]),
        ],
        "{got:?}"
    );
}
