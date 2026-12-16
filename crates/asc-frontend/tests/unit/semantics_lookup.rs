//! `Resolver::symbol_at` tests: declaration sites, uses, and
//! cross-file package resolution through the public API only.

use asc_frontend::parser::parse;
use asc_frontend::semantics::{BindingKind, Resolver, SymbolHit};

fn resolver(files: &[(&str, &str)]) -> Resolver {
    let mut resolver = Resolver::new();
    for (path, src) in files {
        let program = parse(src).expect("fixture parses");
        resolver.add_source(path, &program);
    }
    resolver
}

/// Byte offset of the `nth` occurrence of `needle` in `src`.
fn nth_offset(src: &str, needle: &str, nth: usize) -> usize {
    src.match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("needle occurrence exists")
}

fn hit_at(resolver: &Resolver, path: &str, offset: usize) -> SymbolHit {
    resolver.symbol_at(path, offset).expect("symbol resolves")
}

#[test]
fn local_var_use_resolves_to_declaration() {
    let src = "function f():void {\n    var count: int = 0;\n    trace(count);\n}\n";
    let resolver = resolver(&[("test.as", src)]);
    let decl = nth_offset(src, "count", 0);
    let hit = hit_at(&resolver, "test.as", nth_offset(src, "count", 1));
    assert_eq!(hit.kind, BindingKind::Var);
    assert_eq!(hit.span.offset, decl);
    assert_eq!(hit.span.len, "count".len());
    assert_eq!(hit.declared_type.as_deref(), Some("int"));
    assert_eq!(hit.file, "test.as");
    // The declaration site itself resolves to the same hit.
    let at_decl = hit_at(&resolver, "test.as", decl);
    assert_eq!(at_decl, hit);
}

#[test]
fn param_use_resolves_to_parameter_name() {
    let src = "function f(name: String):void {\n    trace(name);\n}\n";
    let resolver = resolver(&[("test.as", src)]);
    let hit = hit_at(&resolver, "test.as", nth_offset(src, "name", 1));
    assert_eq!(hit.kind, BindingKind::Param);
    assert_eq!(hit.span.offset, nth_offset(src, "name", 0));
    assert_eq!(hit.span.len, "name".len());
    assert_eq!(hit.declared_type.as_deref(), Some("String"));
}

#[test]
fn function_declaration_site_resolves() {
    let src = "function greet():void {}\ngreet();\n";
    let resolver = resolver(&[("test.as", src)]);
    let decl = nth_offset(src, "greet", 0);
    let at_decl = hit_at(&resolver, "test.as", decl);
    assert_eq!(at_decl.kind, BindingKind::Function);
    assert_eq!(at_decl.span.offset, decl);
    let at_use = hit_at(&resolver, "test.as", nth_offset(src, "greet", 1));
    assert_eq!(at_use, at_decl);
}

#[test]
fn this_member_resolves_to_field() {
    let src = concat!(
        "package p {\n",
        "    public class C {\n",
        "        private var count: int = 0;\n",
        "        public function m():void { trace(this.count); }\n",
        "    }\n",
        "}\n",
    );
    let resolver = resolver(&[("C.as", src)]);
    let hit = hit_at(&resolver, "C.as", nth_offset(src, "count", 1));
    assert_eq!(hit.kind, BindingKind::Var);
    assert_eq!(hit.span.offset, nth_offset(src, "count", 0));
    assert_eq!(hit.declared_type.as_deref(), Some("int"));
}

const UTIL_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Util {\n",
    "        public function run():void {}\n",
    "    }\n",
    "}\n",
);

const MAIN_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        public function m():void {\n",
    "            var u: Util = new Util();\n",
    "            u.run();\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn imported_class_use_resolves_cross_file() {
    let resolver = resolver(&[("Main.as", MAIN_SRC), ("Util.as", UTIL_SRC)]);
    let hit = hit_at(&resolver, "Main.as", nth_offset(MAIN_SRC, "Util", 2));
    assert_eq!(hit.kind, BindingKind::Class);
    assert_eq!(hit.file, "Util.as");
    assert_eq!(
        hit.span.offset,
        nth_offset(UTIL_SRC, "Util", 0),
        "class name token in Util.as"
    );
}

#[test]
fn typed_receiver_method_call_resolves_cross_file() {
    let resolver = resolver(&[("Main.as", MAIN_SRC), ("Util.as", UTIL_SRC)]);
    let hit = hit_at(&resolver, "Main.as", nth_offset(MAIN_SRC, "run", 0));
    assert_eq!(hit.kind, BindingKind::Function);
    assert_eq!(hit.file, "Util.as");
    assert_eq!(hit.span.offset, nth_offset(UTIL_SRC, "run", 0));
    assert_eq!(hit.span.len, "run".len());
}

#[test]
fn same_package_top_level_function_resolves_cross_file() {
    let helper_src = "package p {\n    public function helper():void {}\n}\n";
    let user_src = concat!(
        "package p {\n",
        "    public class A {\n",
        "        public function m():void { helper(); }\n",
        "    }\n",
        "}\n",
    );
    let resolver = resolver(&[("A.as", user_src), ("B.as", helper_src)]);
    let hit = hit_at(&resolver, "A.as", nth_offset(user_src, "helper", 0));
    assert_eq!(hit.kind, BindingKind::Function);
    assert_eq!(hit.file, "B.as");
    assert_eq!(hit.span.offset, nth_offset(helper_src, "helper", 0));
}

#[test]
fn builtin_resolves_to_builtin_kind() {
    let src = "function f():void { trace(1); }\n";
    let resolver = resolver(&[("test.as", src)]);
    let hit = hit_at(&resolver, "test.as", nth_offset(src, "trace", 0));
    assert_eq!(hit.kind, BindingKind::Builtin);
    assert_eq!(hit.span.len, 0, "builtins have no source span");
}

#[test]
fn unknown_positions_return_none() {
    let src = "function f():void {\n    trace(missing);\n}\n";
    let resolver = resolver(&[("test.as", src)]);
    assert!(
        resolver
            .symbol_at("test.as", nth_offset(src, "missing", 0))
            .is_none(),
        "unbound name has no hit"
    );
    assert!(
        resolver
            .symbol_at("test.as", nth_offset(src, "{", 0))
            .is_none(),
        "punctuation has no hit"
    );
    assert!(
        resolver.symbol_at("never-added.as", 0).is_none(),
        "unknown path has no hit"
    );
}
