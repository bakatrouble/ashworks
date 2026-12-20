//! Slot-null member stores (`kError_UndefinedProperty` 1119 /
//! inaccessible 1178): static traits through instances and
//! instance traits through the class form find no slot under
//! static semantics (`ConstantEvaluator.java:1006-1016`), as do
//! absent names on known receivers. Loads of general receivers
//! are not recorded uses in this pass and stay silent (probed
//! against the reference; see `watchers-deferred2.md` watch38/
//! watch39) — these tests pin the store side only.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};
use ash_asc_semantics::typed::SharedTables;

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

const CONST: &str = "Illegal assignment to a variable specified as constant.";

fn undefined(name: &str, ty: &str) -> String {
    format!(
        "Access of possibly undefined property {name} through a reference with static type {ty}."
    )
}

fn inaccessible(name: &str, ty: &str) -> String {
    format!(
        "Attempted access of inaccessible property {name} through a reference with static type {ty}."
    )
}

#[test]
fn static_via_instance_and_instance_via_class_stores_undefined() {
    let resolution = resolve_one(
        r"
            package {
                public class Holder {
                    public var field:int;
                    public const K:int = 1;
                    public function get ro():String { return 'r'; }
                    public static var SV:int;
                    public static const SK:int = 2;
                    public static function get SRO():String { return 'r'; }
                }
                public class T {
                    public function run(h:Holder):void {
                        h.SK = 5;
                        h.SV = 5;
                        h.SRO = 'x';
                        Holder.field = 5;
                        Holder.ro = 'x';
                        Holder.K = 5;
                        Holder.SV = 5;
                        h.field = 5;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (13, undefined("SK", "Holder")),
            (14, undefined("SV", "Holder")),
            (15, undefined("SRO", "Holder")),
            (16, undefined("field", "Class")),
            (17, undefined("ro", "Class")),
            (18, undefined("K", "Class")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn subclass_statics_via_subclass_class_are_undefined() {
    // Class-form lookup sees only the named class's own statics:
    // inherited statics named through the subclass class object
    // are possibly-undefined (reference-probed), while the
    // subclass's own static const still reports const.
    let resolution = resolve_one(
        r"
            package {
                public class Base {
                    public static var SV:int;
                    public static const SK:int = 2;
                }
                public class Sub extends Base {
                    public static const SSK:int = 9;
                }
                public class T {
                    public function run():void {
                        Sub.SK = 5;
                        Sub.SV = 5;
                        Sub.SSK = 5;
                        Base.SSK = 5;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (12, undefined("SK", "Class")),
            (13, undefined("SV", "Class")),
            (14, CONST.to_string()),
            (15, undefined("SSK", "Class")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn private_and_protected_stores_inaccessible_subclass_protected_clean() {
    let resolution = resolve_one(
        r"
            package {
                public class Base {
                    private var priv:int;
                    protected var prot:int;
                }
                public class Sub extends Base {
                    public function ok():void { this.prot = 5; }
                    public function bad():void { this.priv = 5; }
                }
                public class T {
                    public function run(b:Base):void {
                        b.priv = 5;
                        b.prot = 5;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (9, inaccessible("priv", "Sub")),
            (13, inaccessible("priv", "Base")),
            (14, inaccessible("prot", "Base")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn wildcard_imported_type_wins_over_same_short_name_catalog_class() {
    // `import flash.text.*` + bare `TextFormat`: the lexical
    // wildcard package must win over a same-short-name catalog
    // class (`com.adobe.tvsdk.mediacore:TextFormat`, no `bold`)
    // that the any-package fallback would otherwise pick
    // alphabetically. Regression: basic-loader NO-OUTPUT at
    // f3343a91c (wrong resolution turned into a hard error).
    let stub_srcs = [
        r"
            package flash.text {
                public class TextFormat {
                    public var bold:Boolean;
                }
            }
        ",
        r"
            package com.adobe.tvsdk.mediacore {
                public class TextFormat {
                    public var size:int;
                }
            }
        ",
    ];
    let mut shared = SharedTables::new();
    for src in stub_srcs {
        let mut resolver = Resolver::new();
        resolver.add_source("sib.as", &parse(src).unwrap());
        shared.insert_resolution(&resolver.finish());
    }
    let bold_errors = |src: &str| -> Vec<String> {
        let mut rt = Resolver::new();
        rt.add_source("T.as", &parse(src).unwrap());
        let joined = rt.finish_with_catalog(Some(&shared), Some(&shared));
        joined
            .errors()
            .map(|d| d.message.clone())
            .filter(|m| m.contains("bold"))
            .collect()
    };
    let with_wildcard = r"
        package {
            import flash.text.*;
            public class T {
                public function run():void {
                    var tf:TextFormat;
                    tf.bold = true;
                }
            }
        }
    ";
    assert_eq!(
        bold_errors(with_wildcard),
        Vec::<String>::new(),
        "wildcard-imported flash.text.TextFormat carries bold"
    );
    let with_explicit = r"
        package {
            import flash.text.TextFormat;
            public class T {
                public function run():void {
                    var tf:TextFormat;
                    tf.bold = true;
                }
            }
        }
    ";
    assert_eq!(
        bold_errors(with_explicit),
        Vec::<String>::new(),
        "explicitly imported flash.text.TextFormat carries bold"
    );
    let bare = r"
        package {
            public class T {
                public function run():void {
                    var tf:TextFormat;
                    tf.bold = true;
                }
            }
        }
    ";
    assert_eq!(
        bold_errors(bare),
        vec![undefined("bold", "com.adobe.tvsdk.mediacore:TextFormat")],
        "no import: legacy any-package fallback picks the tvsdk class"
    );
}

#[test]
fn dotted_class_name_folds_despite_same_named_member() {
    // Generated MXML factories spell `new spark.components.Panel()`
    // inside a document class that itself declares a member named
    // `spark`. Java folds the compound name at parse time
    // (`NodeFactory.java:1328-1384`): the dotted prefix is a known
    // package (seeded by the file's own imports), so it is not a
    // member chain on the `spark` member. Regression:
    // spark-radiobutton NO-OUTPUT after 3dcfd9454 mapped the
    // factory `var temp` lines (previously unmapped, dropped).
    let stub_srcs = [
        r"
            package spark.components {
                public class Panel {}
                public class RadioButtonGroup {}
            }
        ",
        r"
            package spark.layouts {
                public class VerticalLayout {}
            }
        ",
    ];
    let mut shared = SharedTables::new();
    for src in stub_srcs {
        let mut resolver = Resolver::new();
        resolver.add_source("sib.as", &parse(src).unwrap());
        shared.insert_resolution(&resolver.finish());
    }
    let chain_errors = |src: &str| -> Vec<String> {
        let mut rt = Resolver::new();
        rt.add_source("T.as", &parse(src).unwrap());
        let joined = rt.finish_with_catalog(Some(&shared), Some(&shared));
        joined
            .errors()
            .map(|d| d.message.clone())
            .filter(|m| m.contains("property components") || m.contains("property layouts"))
            .collect()
    };
    let with_imports = r"
        package {
            import spark.components.Panel;
            import spark.components.RadioButtonGroup;
            import spark.layouts.VerticalLayout;
            public class RadioButtonTests extends Panel {
                public var spark:RadioButtonGroup;
                public function make():void {
                    var temp:spark.components.RadioButtonGroup =
                        new spark.components.RadioButtonGroup();
                    var lay:spark.layouts.VerticalLayout =
                        new spark.layouts.VerticalLayout();
                }
            }
        }
    ";
    assert_eq!(
        chain_errors(with_imports),
        Vec::<String>::new(),
        "known-package dotted names fold; no member-chain diagnosis"
    );
    let without_imports = r"
        package {
            public class RadioButtonTests {
                public var spark:spark.components.RadioButtonGroup;
                public function make():void {
                    var temp:spark.components.RadioButtonGroup =
                        new spark.components.RadioButtonGroup();
                }
            }
        }
    ";
    assert!(
        !chain_errors(without_imports).is_empty(),
        "no seeded package: the chain reads as member access on `spark` and diagnoses"
    );
}

#[test]
fn transitive_static_via_instance_undefined_cross_unit() {
    // `Inner` is reached only through `Holder`'s member type;
    // the merged snapshot carries both units (watch37 seeding
    // in the driver; here via `SharedTables`).
    let src_inner = r"
            package p {
                public class Inner {
                    public static const SK:int = 4;
                    var intv:int;
                }
            }
    ";
    let src_holder = r"
            package q {
                import p.Inner;
                public class Holder {
                    public var inner:Inner;
                }
            }
    ";
    let src_t = r"
            package r {
                import q.Holder;
                public class T {
                    public function run(h:Holder):void {
                        h.inner.SK = 5;
                        h.inner.intv = 5;
                    }
                }
            }
    ";
    let mut shared = SharedTables::new();
    for src in [src_inner, src_holder] {
        let mut resolver = Resolver::new();
        resolver.add_source("sib.as", &parse(src).unwrap());
        shared.insert_resolution(&resolver.finish());
    }
    let mut rt = Resolver::new();
    rt.add_source("T.as", &parse(src_t).unwrap());
    let joined = rt.finish_with_catalog(Some(&shared), Some(&shared));
    let relevant: Vec<(u32, String)> = joined
        .errors()
        .map(|d| (d.span.line, d.message.clone()))
        .collect();
    assert_eq!(
        relevant,
        vec![
            (6, undefined("SK", "p:Inner")),
            (7, inaccessible("intv", "p:Inner")),
        ],
        "errors: {:?}",
        joined.errors().collect::<Vec<_>>()
    );
}
