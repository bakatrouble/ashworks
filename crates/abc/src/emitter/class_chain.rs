//! External base-chain/interface source for the emitter (trait
//! boundary: this crate never reads SWC or driver tables).

/// Full base-chain source for playerglobal/framework bases (trait boundary:
/// this crate never reads SWC or driver tables). The driver implements this
/// over its symbol table; [`super::emit_program_with`] snapshots the answers so
/// emission itself stays dependency-free.
pub trait ClassChainSource {
    /// Most-ancestral-first chain including the direct base. Defaults to `None`.
    fn chain_for(&self, package: &str, class: &str) -> Option<Vec<String>>;
    /// Ancestor chain ending at an external `dotted_base`. Defaults to `None`.
    fn chain_from_base(&self, _dotted_base: &str) -> Option<Vec<String>> {
        None
    }
    /// URI value of an external namespace definition. Defaults to `None`.
    fn namespace_value(&self, _dotted: &str) -> Option<String> {
        None
    }
    /// Whether `dotted` names a compiled-library interface. Defaults to
    /// `false`.
    fn is_library_interface(&self, _dotted: &str) -> bool {
        false
    }
    /// Whether the compiled-library interface `dotted` declares member
    /// `member` itself (not via a base interface). Defaults to `false`.
    fn library_interface_declares(&self, _dotted: &str, _member: &str) -> bool {
        false
    }
    /// Direct base interfaces of the compiled-library interface
    /// `dotted` (dotted names, declaration order). Defaults to empty.
    fn library_interface_bases(&self, _dotted: &str) -> Vec<String> {
        Vec::new()
    }
    /// Compiled-library interfaces whose short name is `short` (dotted
    /// names). Defaults to empty.
    fn library_interface_candidates(&self, _short: &str) -> Vec<String> {
        Vec::new()
    }
    /// Compiled-library types (classes and interfaces) whose short name
    /// is `short` (dotted names). Defaults to empty.
    fn library_type_candidates(&self, _short: &str) -> Vec<String> {
        Vec::new()
    }
    /// Compiled-library package-level functions whose short name is
    /// `short` (dotted names, e.g. `flash.utils.getTimer` — script-init
    /// traits in the library ABCs). Defaults to empty. The emitter
    /// resolves bare calls through wildcard imports against this
    /// census (Java `FlowAnalyzer.processImports` evaluates the
    /// imported package's definitions into the import frame,
    /// `FlowAnalyzer.java:2547-2575`; `evaluate(ImportNode)` inherits
    /// their slots, `:5569-5580`).
    fn library_package_function_candidates(&self, _short: &str) -> Vec<String> {
        Vec::new()
    }
    /// Declared return-type base name of library interface member
    /// `member` on `dotted` (walking base interfaces), when harvested.
    /// Defaults to `None`.
    fn library_member_return(&self, _dotted: &str, _member: &str) -> Option<String> {
        None
    }
    /// Declared member of a compiled-library class: `(return/slot type,
    /// namespace URI, AVM2 namespace kind)`. Instance and static traits are
    /// both covered. Walking ancestors is the caller's job. Defaults to
    /// `None` when no library member data is attached.
    fn library_member_info(&self, _dotted: &str, _member: &str) -> Option<(String, String, u8)> {
        None
    }
    /// Whether `dotted` names a compiled-library class declared
    /// `dynamic` (its ABC instance carries no sealed flag:
    /// `ActionBlockEmitter.java:738-739`). Member accesses for
    /// undeclared names on such receivers resolve over the scope
    /// namespace set. Defaults to `false`.
    fn is_library_dynamic(&self, _dotted: &str) -> bool {
        false
    }
}
