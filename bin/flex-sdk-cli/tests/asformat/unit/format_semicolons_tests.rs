//! FU16: formatter `semicolons` modes (Royale `Semicolons`
//! enum: INSERT default, IGNORE, REMOVE). INSERT/REMOVE act
//! at the FU8 grammar sites via the recording sinks; lines
//! are never joined or split beyond brace-driven layout.

use flex_sdk_cli::asformat::{FormatOptions, Semicolons, format_source};

fn fmt(src: &str, mode: Semicolons) -> String {
    format_source(
        src,
        &FormatOptions {
            semicolons: mode,
            ..FormatOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn insert_gains_at_var_and_eof_sites_without_touching_explicit() {
    // Royale `TestSemicolons.testInsert` site shape: var
    // terminators and the EOF tail gain `;`; authored `;`
    // is emitted exactly once (no doubling).
    assert_eq!(
        fmt("var x = 5\nvar y = 6", Semicolons::Insert),
        "var x = 5;\nvar y = 6;\n"
    );
    assert_eq!(
        fmt("var x = 5;\nvar y = 6;\n", Semicolons::Insert),
        "var x = 5;\nvar y = 6;\n"
    );
}

#[test]
fn insert_gains_at_restricted_return_break_throw_sites() {
    // FU8 restricted splits: `return<nl>5` is a bare return
    // plus expression statement; INSERT terminates both
    // without joining the lines.
    assert_eq!(
        fmt("function f():int {\nreturn\n5;\n}\n", Semicolons::Insert),
        "function f(): int {\n\treturn;\n\t5;\n}\n"
    );
    assert_eq!(
        fmt(
            "function f():void {\nwhile (x) {\nbreak\nfoo;\n}\n}\n",
            Semicolons::Insert
        ),
        "function f(): void {\n\twhile (x) {\n\t\tbreak;\n\t\tfoo;\n\t}\n}\n"
    );
    assert_eq!(
        fmt("function f():void {\nthrow\ne;\n}\n", Semicolons::Insert),
        "function f(): void {\n\tthrow;\n\te;\n}\n"
    );
}

#[test]
fn insert_gains_at_do_while_import_and_block_final_sites() {
    assert_eq!(
        fmt(
            "function f():void {\ndo {\nfoo();\n} while (x)\nbar();\n}\n",
            Semicolons::Insert
        ),
        "function f(): void {\n\tdo {\n\t\tfoo();\n\t} while (x);\n\tbar();\n}\n"
    );
    assert_eq!(
        fmt(
            "package p {\nimport flash.display.Sprite\npublic class C {}\n}\n",
            Semicolons::Insert
        ),
        "package p {\n\timport flash.display.Sprite;\n\tpublic class C { }\n}\n"
    );
    // Block-final statement before `}` reuses the same site.
    assert_eq!(
        fmt("function f():void { foo() }\n", Semicolons::Insert),
        "function f(): void { foo(); }\n"
    );
}

#[test]
fn ignore_preserves_byte_for_byte() {
    // IGNORE is the pre-FU16 behavior: missing terminators
    // stay missing, explicit ones stay.
    assert_eq!(
        fmt("var x = 5\nvar y = 6", Semicolons::Ignore),
        "var x = 5\nvar y = 6\n"
    );
    assert_eq!(fmt("var x:int;;\n", Semicolons::Ignore), "var x: int;;\n");
}

#[test]
fn remove_strips_statement_end_sites_only() {
    // Royale `testRemove` shape at grammar sites.
    assert_eq!(
        fmt("var x = 5;\nvar y = 6;\n", Semicolons::Remove),
        "var x = 5\nvar y = 6\n"
    );
    // FU16 adaptation (documented): for-header separators
    // are retained — stripping them would emit invalid
    // for-loops (Royale's literal token-text strip does
    // emit them; the port keeps loops parseable).
    assert_eq!(
        fmt(
            "function f():void {\nfor (var i:int = 0; i < 3; i++) {\nfoo();\n}\n}\n",
            Semicolons::Remove
        ),
        "function f(): void {\n\tfor (var i: int = 0; i < 3; i++) {\n\t\tfoo()\n\t}\n}\n"
    );
    // The second (empty-statement) semicolon is not a
    // grammar-site terminator and is retained.
    assert_eq!(
        fmt("var x:int;;\nvar y:int;\n", Semicolons::Remove),
        "var x: int;\nvar y: int\n"
    );
}

#[test]
fn insert_and_remove_are_idempotent() {
    // INSERT output re-formatted under INSERT is stable;
    // REMOVE output under REMOVE likewise.
    let inserted = fmt("var x = 5\n", Semicolons::Insert);
    assert_eq!(fmt(&inserted, Semicolons::Insert), inserted);
    let removed = fmt("var x = 5;\n", Semicolons::Remove);
    assert_eq!(fmt(&removed, Semicolons::Remove), removed);
}
