//! Member loads and method calls under static semantics
//! (`ConstantEvaluator.java:800-820` GET-branch slot check and
//! `:525-575` call check): same trait-walk witnesses as the store
//! side, with declared-type-only receiver typing, namespace
//! accessibility, dynamic/partial suppression, `super.` loads, and
//! cast/member-chain receivers.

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

fn undefined(name: &str, ty: &str) -> String {
    format!(
        "Access of possibly undefined property {name} through a reference with static type {ty}."
    )
}

fn undefined_method(name: &str, ty: &str) -> String {
    format!("Call to a possibly undefined method {name} through a reference with static type {ty}.")
}

fn inaccessible(name: &str, ty: &str) -> String {
    format!(
        "Attempted access of inaccessible property {name} through a reference with static type {ty}."
    )
}

fn inaccessible_method(name: &str, ty: &str) -> String {
    format!(
        "Attempted access of inaccessible method {name} through a reference with static type {ty}."
    )
}

#[test]
fn static_members_via_instance_load_and_call_undefined() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Holder {
                    public var field:int;
                    public const K:int = 1;
                    public function get ro():String { return 'r'; }
                    public function meth():void {}
                    private var priv:int;
                    public static var SV:int;
                    public static const SK:int = 2;
                    public static function get SRO():String { return 'r'; }
                    public static function SM():void {}
                }
                public class T {
                    public function run(h:Holder):void {
                        var a:int = h.SK;
                        var b:int = h.SV;
                        var c:String = h.SRO;
                        var d:Object = h.SM;
                        h.SM();
                        h.priv;
                        h.field();
                        var ok:int = h.field;
                        var okc:int = h.K;
                        var okr:String = h.ro;
                        h.meth();
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (16, undefined("SK", "helpers:Holder")),
            (17, undefined("SV", "helpers:Holder")),
            (18, undefined("SRO", "helpers:Holder")),
            (19, undefined("SM", "helpers:Holder")),
            (20, undefined_method("SM", "helpers:Holder")),
            (21, inaccessible("priv", "helpers:Holder")),
            (22, inaccessible_method("field", "helpers:Holder")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn instance_members_via_class_load_and_call_undefined() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Holder {
                    public var field:int;
                    public const K:int = 1;
                    public function get ro():String { return 'r'; }
                    public function meth():void {}
                    public static var SV:int;
                    public static const SK:int = 2;
                    public static function SM():void {}
                }
                public class T {
                    public function run():void {
                        var a:int = Holder.field;
                        var b:int = Holder.ro;
                        var c:int = Holder.K;
                        var d:Object = Holder.meth;
                        Holder.meth();
                        var ok:int = Holder.SV;
                        var okc:int = Holder.SK;
                        Holder.SM();
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (14, undefined("field", "Class")),
            (15, undefined("ro", "Class")),
            (16, undefined("K", "Class")),
            (17, undefined("meth", "Class")),
            (18, undefined_method("meth", "Class")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn subclass_statics_super_and_visibility_loads() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Base {
                    public static const SK:int = 2;
                    public var field:int;
                    protected var prot:int;
                    private var priv:int;
                    public function selfAccess():int { return this.priv + this.prot; }
                }
                public class Sub extends Base {
                    public function okSuper():int { return super.field + this.prot; }
                    public function badSuper():int { return super.SK; }
                    public function badSuperPriv():int { return super.priv; }
                    public function badSubPriv():int { return this.priv; }
                }
                public class T {
                    public function run(s:Sub, b:Base):void {
                        var a:int = Sub.SK;
                        var c:int = s.SK;
                        var d:int = Base.SK;
                        var e:int = b.priv;
                        var f:int = b.prot;
                        var g:int = s.field;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (12, undefined("SK", "helpers:Base")),
            (13, inaccessible("priv", "helpers:Base")),
            (14, inaccessible("priv", "helpers:Sub")),
            (18, undefined("SK", "Class")),
            (19, undefined("SK", "helpers:Sub")),
            (21, inaccessible("priv", "helpers:Base")),
            (22, inaccessible("prot", "helpers:Base")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn member_chain_cast_and_qualified_class_loads() {
    let resolution = resolve_one(
        r"
            package helpers {
                public class Inner {
                    public var field:int;
                    public static const SK:int = 4;
                    public static function SM():void {}
                }
                public class Holder {
                    public var inner:Inner;
                }
                public class T {
                    public function run(h:Holder):void {
                        var a:int = h.inner.SK;
                        (h.inner as Inner).SM();
                        var ok:int = h.inner.field;
                    }
                }
            }
        ",
    );
    assert_eq!(
        errors(&resolution),
        vec![
            (13, undefined("SK", "helpers:Inner")),
            (14, undefined_method("SM", "helpers:Inner")),
        ],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn dynamic_object_and_untyped_receiver_loads_stay_silent() {
    let resolution = resolve_one(
        r"
            package helpers {
                public dynamic class Dyn {
                    public var field:int;
                    public static const SK:int = 4;
                }
                public class Holder {
                    public var field:int;
                    public static const SK:int = 2;
                }
                public class T {
                    public function run(h:Holder, d:Dyn, o:Object):void {
                        var a:int = d.SK;
                        var b:int = d.field;
                        var c:int = o.SK;
                        var u = h;
                        var v:int = u.SK;
                        var w:int = u.field;
                        u.missing();
                        var ok:int = h.field;
                        o.anything();
                    }
                }
            }
        ",
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
}

#[test]
fn unresolved_imported_parent_interface_silences_member_call() {
    // `IA` extends an interface known only through its own
    // file's import; the catalog does not carry it. A call on
    // an `IA` receiver from another file may reach that parent,
    // so it must not be diagnosed as undefined.
    let defs = parse(
        r"
            package p {
                import ext.IParent;
                public interface IA extends IParent {
                    function foo():void;
                }
            }
        ",
    )
    .expect("defs parse");
    let user = parse(
        r"
            package q {
                import p.IA;
                public class User {
                    public function run(c:IA):void {
                        c.foo();
                        c.fromParent();
                    }
                }
            }
        ",
    )
    .expect("user parses");
    let mut resolver = Resolver::new();
    resolver.add_source("IA.as", &defs);
    resolver.add_source("User.as", &user);
    let resolution = resolver.finish();
    // The import itself is unresolved here (no catalog); only
    // the member diagnostics are under test.
    let member_errors: Vec<_> = resolution
        .errors()
        .filter(|d| d.message.contains("possibly undefined"))
        .collect();
    assert!(member_errors.is_empty(), "errors: {member_errors:?}");
}

#[test]
fn catalog_interface_with_unresolvable_parent_silences_member_call() {
    // The catalog knows `p.IA` but not its parent `ext.IParent`
    // (playerglobal-style parents absent from this table): a call
    // on an `IA` receiver may reach the parent, so it must not
    // be diagnosed as undefined.
    let user = parse(
        r"
            package q {
                import p.IA;
                public class User {
                    public function run(c:IA):void {
                        c.fromParent();
                    }
                }
            }
        ",
    )
    .expect("user parses");
    let mut classes = std::collections::HashMap::new();
    classes.insert(
        "p.IA".to_string(),
        ash_asc_semantics::typed::ClassView {
            qname: "p.IA".to_string(),
            base: None,
            interfaces: vec!["ext.IParent".to_string()],
            members: vec![],
            member_details: vec![],
            is_interface: true,
            is_final: false,
            is_dynamic: false,
            partial_traits: false,
        },
    );
    let mut resolver = Resolver::new();
    resolver.add_source("User.as", &user);
    let resolution = resolver.finish_with_catalog(None, Some(&classes));
    let member_errors: Vec<_> = resolution
        .errors()
        .filter(|d| d.message.contains("possibly undefined"))
        .collect();
    assert!(member_errors.is_empty(), "errors: {member_errors:?}");
}
