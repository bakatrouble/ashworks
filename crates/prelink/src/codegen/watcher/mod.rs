//! The `_<Main>WatcherSetupUtil` class (`WatcherSetupUtil.vm` port),
//! built as ASTs.

use ash_ast::as3::ast::{BinOp, Expr, Import, ImportPath, Param, Stmt, StmtKind, TypeRef};
use ash_ids::Symbol;

mod chains;
mod nodes;
mod segments;

use super::emit::{
    assign, bin_op, class_stmt, expr_stmt, fn_stmt, ident, if_stmt, member, metadata, new_call,
    package_program, quoted, render_program, ret, super_call, var_stmt,
};
use chains::property_chains;

/// Inputs to [`emit_watcher_setup_util`].
#[derive(Debug, Clone)]
pub struct WatcherData {
    pub class_name: String,
    pub main_class: String,
    /// Simple property-chain specs for `setup()`: `(binding id,
    /// segments)` pairs in emission order (two-way `fx:Binding`s add a
    /// destination-root chain under their own id); segments encode as
    /// `name@ev1,ev2` (`!` = non-committing) or `[index]`. `None`
    /// emits the skeleton body.
    pub chains: Option<Vec<(usize, Vec<String>)>>,
}

/// The `_<Main>WatcherSetupUtil` class (structural port of
/// `WatcherSetupUtil.vm` output: static `init` binding the util onto the
/// document class, plus `IWatcherSetupUtil2.setup`. With
/// [`WatcherData::chains`] the setup body is the template's
/// `writePropertyWatcher`/`writeWatcherBottom` shape for plain dotted
/// property chains; without them it stays the skeleton (the full
/// per-binding watcher graph is future work owned with the
/// databinding pass).
#[must_use]
pub fn emit_watcher_setup_util(data: &WatcherData) -> String {
    let imports = watcher_imports(data.chains.is_some());
    let main_class = data.main_class.as_str();
    let class_name = data.class_name.as_str();
    let members: Vec<Stmt> = vec![
        fn_stmt(
            class_name,
            Vec::new(),
            None,
            &["public"],
            Vec::new(),
            vec![super_call(Vec::new())],
        ),
        fn_stmt(
            "init",
            vec![
                Param::new(Symbol::intern("fbs"))
                    .with_type(Some(TypeRef::simple_spanless("IFlexModuleFactory"))),
            ],
            Some("void"),
            &["public", "static"],
            Vec::new(),
            vec![
                Stmt::new(StmtKind::Import(Import::new(ImportPath::parse(main_class)))),
                assign(
                    member(Expr::paren(Expr::dotted(main_class)), "watcherSetupUtil"),
                    new_call(ident(class_name), Vec::new()),
                ),
            ],
        ),
        fn_stmt(
            "setup",
            vec![
                Param::new(Symbol::intern("target"))
                    .with_type(Some(TypeRef::simple_spanless("Object"))),
                Param::new(Symbol::intern("propertyGetter"))
                    .with_type(Some(TypeRef::simple_spanless("Function"))),
                Param::new(Symbol::intern("staticPropertyGetter"))
                    .with_type(Some(TypeRef::simple_spanless("Function"))),
                Param::new(Symbol::intern("bindings"))
                    .with_type(Some(TypeRef::simple_spanless("Array"))),
                Param::new(Symbol::intern("watchers"))
                    .with_type(Some(TypeRef::simple_spanless("Array"))),
            ],
            Some("void"),
            &["public"],
            Vec::new(),
            watcher_setup_stmts(data, main_class),
        ),
    ];
    let class = class_stmt(
        class_name,
        None,
        &["mx.binding.IWatcherSetupUtil2"],
        &["public"],
        vec![metadata("ExcludeClass", Vec::new())],
        members,
    );
    render_program(&package_program(None, &imports, vec![class]))
}

/// `WatcherSetupUtil.vm` header imports, in template order (the
/// extended watcher imports appear only with chains).
fn watcher_imports(has_chains: bool) -> Vec<String> {
    let mut imports = vec!["mx.core.IFlexModuleFactory".to_string()];
    if has_chains {
        imports.push("mx.binding.ArrayElementWatcher".to_string());
        imports.push("mx.binding.FunctionReturnWatcher".to_string());
    }
    imports.push("mx.binding.IWatcherSetupUtil2".to_string());
    if has_chains {
        for name in [
            "mx.binding.PropertyWatcher",
            "mx.binding.RepeaterComponentWatcher",
            "mx.binding.RepeaterItemWatcher",
            "mx.binding.StaticPropertyWatcher",
            "mx.binding.XMLWatcher",
        ] {
            imports.push(name.to_string());
        }
    }
    imports.push("mx.binding.Watcher".to_string());
    imports
}

/// `setup()` body: template chain emission with chains, the
/// skeleton guard sequence without.
fn watcher_setup_stmts(data: &WatcherData, main_class: &str) -> Vec<Stmt> {
    if let Some(chains) = data.chains.as_deref() {
        return property_chains(chains, main_class);
    }
    vec![
        Stmt::new(StmtKind::Import(Import::new(ImportPath::parse(
            "mx.binding.PropertyWatcher",
        )))),
        if_stmt(
            bin_op(
                BinOp::Or,
                bin_op(BinOp::EqEq, ident("target"), Expr::null()),
                bin_op(BinOp::EqEq, ident("watchers"), Expr::null()),
            ),
            ret(None),
        ),
        var_stmt(
            "watcher",
            Some("PropertyWatcher"),
            Some(new_call(
                ident("PropertyWatcher"),
                vec![quoted(""), Expr::null()],
            )),
            &[],
            Vec::new(),
        ),
        expr_stmt(call_member_push()),
        if_stmt(
            bin_op(
                BinOp::Or,
                bin_op(BinOp::EqEq, ident("bindings"), Expr::null()),
                bin_op(BinOp::EqEq, ident("propertyGetter"), Expr::null()),
            ),
            ret(None),
        ),
    ]
}

fn call_member_push() -> Expr {
    Expr::call(member(ident("watchers"), "push"), vec![ident("watcher")])
}
