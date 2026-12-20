//! `Resolver::symbol_at` tests: declaration sites, uses, and
//! cross-file package resolution through the public API only.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{BindingKind, Resolver, ScopeContext, SymbolHit};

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
fn assign_target_resolves_to_declaration() {
    // Resolved bare stores are recorded lookup-only (the finish
    // check needs no use for them), but `symbol_at` must still
    // resolve the name at the store site — plain and compound.
    let src = "function f():void {\n    var count: int = 0;\n    count = count + 1;\n    count += 2;\n}\n";
    let resolver = resolver(&[("test.as", src)]);
    let decl = nth_offset(src, "count", 0);
    let hit = hit_at(&resolver, "test.as", decl);
    assert_eq!(
        hit_at(&resolver, "test.as", nth_offset(src, "count", 1)),
        hit
    );
    assert_eq!(
        hit_at(&resolver, "test.as", nth_offset(src, "count", 2)),
        hit
    );
    assert_eq!(
        hit_at(&resolver, "test.as", nth_offset(src, "count", 3)),
        hit
    );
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

/// Names visible at `offset`, in enumeration order.
fn names_at(resolver: &Resolver, path: &str, offset: usize) -> Vec<String> {
    resolver
        .symbols_in_scope_at(path, offset)
        .expect("position has a scope seed")
        .symbols
        .iter()
        .map(|hit| hit.name.clone())
        .collect()
}

#[test]
fn scope_symbols_inside_function_include_params_locals_members_and_package() {
    let src = concat!(
        "package p {\n",
        "    public class Sibling {}\n",
        "    public class C {\n",
        "        public var count: int = 0;\n",
        "        public function run(total: int):void {\n",
        "            var local: String;\n",
        "            trace(local);\n",
        "        }\n",
        "        public function other():void {}\n",
        "    }\n",
        "}\n",
    );
    let resolver = resolver(&[("C.as", src)]);
    let scope = resolver
        .symbols_in_scope_at("C.as", nth_offset(src, "local", 1))
        .expect("use seed");
    assert_eq!(scope.context, ScopeContext::Value);
    let names: Vec<&str> = scope.symbols.iter().map(|hit| hit.name.as_str()).collect();
    for expected in ["local", "total", "count", "run", "other", "C", "Sibling"] {
        assert!(names.contains(&expected), "{expected} visible in {names:?}");
    }
    assert!(
        !names.contains(&"trace"),
        "builtins are excluded: {names:?}"
    );
    // Innermost scope first: the local precedes class members,
    // which precede same-package entries.
    let at = |name: &str| names.iter().position(|n| *n == name).expect("present");
    assert!(
        at("local") < at("count"),
        "function scope before class scope"
    );
    assert!(
        at("count") < at("Sibling"),
        "class scope before package table"
    );
    let local = scope
        .symbols
        .iter()
        .find(|hit| hit.name == "local")
        .expect("local offered");
    assert_eq!(local.kind, BindingKind::Var);
    assert_eq!(local.declared_type.as_deref(), Some("String"));
    let total = scope
        .symbols
        .iter()
        .find(|hit| hit.name == "total")
        .expect("param offered");
    assert_eq!(total.kind, BindingKind::Param);
}

#[test]
fn scope_symbols_shadow_class_member_with_local() {
    let src = concat!(
        "package p {\n",
        "    public class C {\n",
        "        public var count: int = 0;\n",
        "        public function m():void {\n",
        "            var count: String;\n",
        "            trace(count);\n",
        "        }\n",
        "    }\n",
        "}\n",
    );
    let resolver = resolver(&[("C.as", src)]);
    let scope = resolver
        .symbols_in_scope_at("C.as", nth_offset(src, "count", 2))
        .expect("use seed");
    let offered: Vec<&SymbolHit> = scope
        .symbols
        .iter()
        .filter(|hit| hit.name == "count")
        .collect();
    assert_eq!(offered.len(), 1, "shadowed member offered once");
    assert_eq!(
        offered[0].span.offset,
        nth_offset(src, "count", 1),
        "the local declaration wins over the member"
    );
    assert_eq!(offered[0].declared_type.as_deref(), Some("String"));
}

#[test]
fn scope_symbols_type_context_and_import_resolution() {
    let resolver = resolver(&[("Main.as", MAIN_SRC), ("Util.as", UTIL_SRC)]);
    // The type name in `var u: Util` (third `Util` occurrence).
    let scope = resolver
        .symbols_in_scope_at("Main.as", nth_offset(MAIN_SRC, "Util", 2))
        .expect("type seed");
    assert_eq!(scope.context, ScopeContext::Type);
    let util = scope
        .symbols
        .iter()
        .find(|hit| hit.name == "Util")
        .expect("imported type offered");
    assert_eq!(util.kind, BindingKind::Class);
    assert_eq!(util.file, "Util.as", "import resolves to its declaration");
}

#[test]
fn scope_symbols_declaration_and_member_contexts() {
    let src = concat!(
        "package p {\n",
        "    public class C {\n",
        "        private var count: int = 0;\n",
        "        public function m():void { trace(this.count); }\n",
        "    }\n",
        "}\n",
    );
    let resolver = resolver(&[("C.as", src)]);
    let decl = resolver
        .symbols_in_scope_at("C.as", nth_offset(src, "count", 0))
        .expect("declaration seed");
    assert_eq!(decl.context, ScopeContext::Declaration);
    assert!(
        decl.symbols.iter().any(|hit| hit.name == "count"),
        "declaration position still enumerates its scope"
    );
    let member = resolver
        .symbols_in_scope_at("C.as", nth_offset(src, "count", 1))
        .expect("member seed");
    assert_eq!(member.context, ScopeContext::Member);
}

#[test]
fn scope_symbols_include_wildcard_and_same_package_top_level() {
    let user_src = concat!(
        "package p {\n",
        "    import helpers.*;\n",
        "    public class A {\n",
        "        public function m():void { helper(); }\n",
        "    }\n",
        "}\n",
    );
    let helper_src = "package p {\n    public function helper():void {}\n}\n";
    let resolver = resolver(&[
        ("A.as", user_src),
        ("B.as", helper_src),
        ("Util.as", UTIL_SRC),
    ]);
    let names = names_at(&resolver, "A.as", nth_offset(user_src, "helper()", 0));
    assert!(
        names.contains(&"helper".to_string()),
        "same-package fn: {names:?}"
    );
    assert!(
        names.contains(&"Util".to_string()),
        "wildcard import: {names:?}"
    );
}

#[test]
fn scope_symbols_unknown_positions_return_none() {
    let src = "function f():void {\n    trace(1);\n}\n";
    let resolver = resolver(&[("test.as", src)]);
    assert!(
        resolver
            .symbols_in_scope_at("test.as", nth_offset(src, "{", 0))
            .is_none(),
        "punctuation has no seed"
    );
    assert!(
        resolver.symbols_in_scope_at("never-added.as", 0).is_none(),
        "unknown path has no seed"
    );
}
