//! AS3 AST → ABC emitter (`asc-frontend` AST in, ABC bytes out), mirroring the Java backend chain at small scale: `macromedia.asc.embedding.avmplus.{PackageBuilder,ClassBuilder,
//! InstanceBuilder,FunctionBuilder,ActivationBuilder,CatchBuilder,WithBuilder}`
//! driving `ActionBlockEmitter`, which lowers to `ByteCodeFactory`
//! (`MethodInfo`/`TraitInfo`/`InstanceInfo`/`ClassInfo`/`ScriptInfo`) and finally `macromedia.abc.Encoder`.
//! Entry: [`emit_program`] (or [`Emitter`] for reuse). Output is a complete
//! ABC image (`minor 16`, or 17 with a decimal pool / major 46) satisfying [`ash_abc_core::UnifiedAbc::decode`] and Ruffle's reader.
//! ## Coverage
//! Classes (incl. `extends`/`implements`, ctors, static/instance split,
//! accessors, nested classes), interfaces (native methods, no bodies), functions (defaults, `...rest`, closures via `newfunction`), script-level
//! statements, all control flow (`if/while/do/for/for-in/for-each/switch/
//! try-catch-finally/return/break/continue/throw/labels/with`), method traits
//! (slot/const/method/getter/setter/class/function), constant pools
//! (int/uint/double/string/namespace/nsset/multiname incl. `TypeName`),
//! exceptions (typed + finally via catch-all rethrow), namespaces
//! (`package/private/protected/internal/public`, `Namespace`/`QName` runtime
//! construction, `default xml namespace` via `dxnslate`), E4X ops
//! (`getdescendants`, `esc_xelem`, `checkfilter`, `XML`/`XMLList`
//! construction) and regex ops (literal → `RegExp` construction).
//! ## Deliberate approximations (each documented at its site)
//! * Slot defaults in traits are best-effort; runtime initializers are authoritative.
//! * `max_stack` is a tracked estimate, not the `stk_sched2` recalc.
//! * `switch` uses chained `strictequals` branches, not `lookupswitch`.
//! * E4X filter `o.(cond)` lowers to the reference `[[CheckFilterOperand]]` loop.
//! * Static user-namespace qualifiers (`ruffle::x`) fall back to the package namespace; runtime `(e)::x` uses `RTQName`.
//! * `include` is not expanded; `use namespace` / `use pragma` are runtime no-ops; `BinaryDef` emits nothing.
//! * Interface `Init` blocks are accepted but never emitted (they never run).
//! * Nested classes/functions inside bodies use the public namespace for their names.

#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "ABC u30 pool indices, register slots and opcode operands are bounded by the AVM2 encoding"
)]
mod act_defaults_scan;
mod error;
mod scope_types;

pub use error::EmitError;
pub(super) use scope_types::{CurClass, ImportScope, MemberDecl, StoreShape};
pub mod act_slots;
mod activation;
mod assigns;
mod calls;
pub mod capture;
mod class_build;
mod class_chain;
mod class_members;
mod class_traits;
mod classes;
mod computed_calls;
mod cond;
mod const_defaults;
mod control;
mod cross_refs;
mod debug_file_name;
mod debug_info;
pub(crate) mod decimal128;
mod decls;
mod dotted_names;
mod e4x;
mod e4x_scope;
mod expressions;
mod flow;
mod frame;
mod functions;
mod iinit_build;
mod import_facts;
mod imports_scan;
mod index;
mod interfaces;
mod literal_ns;
mod member_load;
mod member_ns;
mod metadata;
mod namespaces;
mod nested;
mod new_ident;
mod ns_calls;
mod oneshot;
mod operators;
mod pools;
mod private_ns;
mod program;
mod receiver;
pub use self::class_chain::ClassChainSource;
pub use self::cross_refs::{
    ClassCensus, ExternalClasses, class_census_from_facts, defined_classes_from_facts,
};
pub use self::oneshot::{emit_program, emit_program_with, emit_program_with_placeholders};
pub use self::receiver::{RecvKind, RecvLookup};
mod scan;
mod scripts;
mod statements;
mod sticky_arguments;
mod stores;
mod stores_bare;
mod type_names;

use std::collections::HashMap;
use std::collections::HashSet;

use ash_asc_parser::ast as A;

use self::frame::Label;
use self::pools::PoolBuilder;

type Result<T> = std::result::Result<T, EmitError>;

const METHOD_NEED_ARGUMENTS: u8 = 0x01;
/// Namespace kind for interface member traits (`Namespace(name)`).
const NS_KIND_NAMESPACE: u8 = 0x08;

const METHOD_NEED_ACTIVATION: u8 = 0x02;
const METHOD_NEED_REST: u8 = 0x04;
const METHOD_HAS_OPTIONAL: u8 = 0x08;
const METHOD_SET_DXNS: u8 = 0x40;
const METHOD_HAS_PARAM_NAMES: u8 = 0x80;
const METHOD_NATIVE: u8 = 0x20;

const CLASS_SEALED: u8 = 0x01;
const CLASS_FINAL: u8 = 0x02;
const CLASS_INTERFACE: u8 = 0x04;
const CLASS_PROTECTED: u8 = 0x08;

const TRAIT_SLOT: u8 = 0x00;
const TRAIT_METHOD: u8 = 0x01;
const TRAIT_GETTER: u8 = 0x02;
const TRAIT_SETTER: u8 = 0x03;
const TRAIT_CLASS: u8 = 0x04;
const TRAIT_FUNCTION: u8 = 0x05;
const TRAIT_CONST: u8 = 0x06;

struct MethodRec {
    param_types: Vec<u32>,
    return_type: u32,
    name_idx: u32,
    flags: u8,
    optional: Vec<(u32, u8)>,
    param_names: Vec<u32>,
}

struct TraitRec {
    name_idx: u32,
    kind: u8,
    /// `final`/`override` bits for method kinds (go in the tag high nibble).
    method_flags: u8,
    data1: u32,
    data2: u32,
    /// Slot/const default: value index (0 = absent) + kind byte.
    vindex: u32,
    vkind: u8,
    /// Metadata indices (0-based) in trait order; `Some` mirrors the non-null `IntList`.
    metadata: Option<Vec<u32>>,
}

/// One metadata-table entry: name plus key/value indices (key 0 = keyless).
struct MetaRec {
    name_idx: u32,
    keys: Vec<u32>,
    values: Vec<u32>,
}

struct ExcRec {
    from: u32,
    to: u32,
    target: u32,
    type_idx: u32,
    var_idx: u32,
}

struct BodyRec {
    method_idx: u32,
    code: Vec<u8>,
    exceptions: Vec<ExcRec>,
    max_stack: u32,
    num_locals: u32,
    init_scope: u32,
    max_scope: u32,
    /// Activation traits (named nested functions), in declaration order.
    traits: Vec<TraitRec>,
}

struct ClassRec {
    name_idx: u32,
    super_idx: u32,
    flags: u8,
    protected_ns: u32,
    interfaces: Vec<u32>,
    iinit: u32,
    itraits: Vec<TraitRec>,
    cinit: u32,
    ctraits: Vec<TraitRec>,
}

struct ScriptRec {
    init: u32,
    traits: Vec<TraitRec>,
}

struct PendingExc {
    from: Label,
    to: Label,
    target: Label,
    type_idx: u32,
    var_idx: u32,
}

/// Structure census of the last [`Emitter::emit_program`] run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EmitStats {
    pub methods: usize,
    pub metadata: usize,
    pub classes: usize,
    pub scripts: usize,
    pub bodies: usize,
    pub pool_entries: usize,
    pub bytes: usize,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "static context, debug names, go-to-definition position/file flags, trace omission and Embed stripping are orthogonal mode toggles, not a state machine"
)]
pub struct Emitter<'a> {
    pool: PoolBuilder,
    methods: Vec<MethodRec>,
    /// Metadata table in first-reference order (trait emission order).
    metadata: Vec<MetaRec>,
    /// Dedup key (id + key/value text) → metadata index.
    metadata_map: HashMap<String, u32>,
    /// Drop `Embed` entries at trait attach (Flex `keepEmbedMetadata`
    /// off; the pure-ASC default keeps every annotation).
    strip_embed: bool,
    bodies: Vec<Option<BodyRec>>,
    /// Method indices in body-finish order (reference `FinishMethod` sequence).
    body_order: Vec<u32>,
    classes: Vec<ClassRec>,
    scripts: Vec<ScriptRec>,
    /// Script-trait metadata jobs flushed at `$init` finish (see
    /// [`metadata::PendingScriptMetadata`]).
    pending_script_metadata: Vec<metadata::PendingScriptMetadata>,
    /// Driver-supplied base-chain source (see [`ClassChainSource`]).
    chain_src: Option<&'a dyn ClassChainSource>,
    /// Same-file classes/interfaces: short name → list of package uris.
    same_file: HashMap<String, Vec<String>>,
    /// Same-file inheritance: dotted qname → printed direct base (or `None`
    /// for an implicit-`Object` base).
    same_file_bases: HashMap<String, Option<String>>,
    /// Same-file members: dotted qname → member declarations (for
    /// inherited-name resolution across files of one program).
    same_file_members: HashMap<String, Vec<MemberDecl>>,
    /// Dotted qnames of same-file interfaces (member accesses on
    /// interface-typed receivers resolve in the declaring interface's
    /// namespace, unlike class receivers).
    same_file_interfaces: HashSet<String>,
    /// Same-file interface bases: dotted qname → printed direct bases
    /// (raw text, resolved against the same-file index at query time).
    same_file_iface_bases: HashMap<String, Vec<String>>,
    /// Import scope of the script under emission.
    imports: ImportScope,
    /// Own members of the class under emission (name resolution).
    cur_members: Vec<MemberDecl>,
    /// Class under emission (`None` at script level / in interfaces).
    cur_class: Option<CurClass>,
    /// Static context (cinit or static method): bare names resolve via
    /// scope search, never via `this`.
    cur_static: bool,
    /// `use namespace` names of the function body under emission (nested excluded).
    cur_fn_user_ns: Vec<String>,
    /// Script-level class/interface slots (name → script trait slot) for
    /// `is` checks via `getglobalscope; getslot`.
    script_slots: HashMap<ash_asc_parser::Symbol, u32>,
    /// Keep `MethodInfo` debug names/parameter names (`-optimize=false`).
    debug: bool,
    /// Emit DebugFile/Line/Local ops (`-compiler.debug` gate).
    debug_ops: bool,
    /// Go-to-definition entries record position 0 (AST-generated
    /// units; see [`Emitter::set_go_to_pos_zero`]).
    go_to_pos_zero: bool,
    /// Synthesized go-to-definition entries carry a leading `file=`
    /// item (`addGoToDefinitionHelpFile`, `MetaDataEvaluator.java:35,859-864`).
    go_to_file: bool,
    /// Carried mapped debug line (`debug_linenum` in the reference:
    /// updates only on real positions, persists across bodies;
    /// synthetic pos-0 slots take it as their extra).
    dbg_carried_line: Option<u32>,
    /// `DebugFile` verbatim bare name (generated TextFile sources).
    debug_file_verbatim: bool,
    /// Source-relative directory (`com/dir`) for the
    /// `<dir>;<rel>;<base>` DebugFile reconstruction; `""` for flat
    /// files, `None` keeps the flat reconstruction.
    debug_relative_path: Option<String>,
    // Driver-marked first interface dependency (see `set_interface_first_dep`).
    interface_first_dep: bool,
    /// Driver-supplied ordinal of this unit's interface in a multi-`implements`
    /// declaration (`0` = first/only entry, `1+` = second/subsequent). The
    /// reference publishes subsequent entries via the class-style script path
    /// (allocated slot + `getscopeobject 0`); ordinary interfaces keep the
    /// slot-0 `findpropstrict Multiname` path. See
    /// [`Emitter::set_implements_entry_ordinal`].
    implements_entry_ordinal: usize,
    /// Drop bare `trace(...)` statement calls (mirrors the reference
    /// parser's `omit-trace-statements` handling).
    omit_trace: bool,
    /// Strict member resolution (`-compiler.strict`, default on): with
    /// strict off the reference leaves references unresolved, so
    /// member accesses, bare identifiers (`new`, late `is`/`as` types)
    /// and the script-init doubled base resolution take scope-set
    /// `Multiname` operands over `used_namespaces` (identifiers adding
    /// their explicit import's package, `FlowAnalyzer.java:193-221`)
    /// instead of `QName`s (see [`Emitter::set_strict`]).
    strict: bool,
    /// Package-level `namespace X;` names from every indexed unit (a member
    /// with attribute `X` is qualified by that namespace constant).
    user_namespaces: HashSet<String>,
    /// Same-file `namespace X = "uri";` definitions: short name → URI
    /// value (members qualified by `X` land in `Namespace(uri)` traits).
    namespace_values: HashMap<String, String>,
    /// Class-body namespace definitions by dotted class name: short
    /// name → (pool kind, URI) of the definition's namespace value
    /// (see `ns_def_default`). Inside the defining class, trait
    /// namespaces and `NS::name` references resolve statically to
    /// that value.
    class_ns_defs: HashMap<String, HashMap<String, (u8, String)>>,
    /// Namespace-variable loads (`ns::name` prefixes) use a
    /// `Namespace(pkg)`-kind QName instead of `Package(pkg)`: the
    /// reference MXML document-class compile records imported namespace
    /// definitions that way (pure-AS3/prelink units keep `Package`).
    ns_var_kind_namespace: bool,
    /// Debug-name region stack (`QName`, then `QName/method`, …); joined
    /// with `/` for debug paths (`Owner/outer/inner`).
    regions: Vec<String>,
    /// Depth inside function bodies (for the nested-closure prologue rule).
    fn_depth: u32,
    /// Forward-referenced classes (dotted `pkg.Class`): the reference
    /// compilation created their package-scope slots as placeholders
    /// (`var_index -1`), so their script traits carry slot `0` and their
    /// script-init dance locates the publish scope with a runtime
    /// self-`Multiname` lookup instead of `getscopeobject 0`. The driver
    /// registers every class first type-referenced by an earlier unit.
    placeholders: HashSet<String>,
    /// Generated CSS embed asset carrier (driver-set; see
    /// [`Emitter::set_embed_css_asset`]).
    embed_css_asset: bool,
    /// The script contains slot-allocated traits beside its
    /// interfaces (per `emit_script`): an ordinary interface then
    /// takes the class-style allocated-slot path — a lone slot-`0`
    /// trait collides with explicit ids in the script vtable.
    script_iface_alloc: bool,
    /// The script holds an allocated Slot/Const/Class trait (per
    /// `emit_script`): placeholder class traits then allocate too
    /// instead of colliding at auto-assigned vtable index 0.
    script_allocates: bool,
    /// Declared names (with types) of enclosing function frames, outermost
    /// first, for captured-variable resolution in nested closures.
    cap_scopes: Vec<Vec<(ash_asc_parser::Symbol, Option<A::TypeRef>, bool)>>,
    /// Dotted names of same-file `dynamic` classes.
    dynamic_classes: HashSet<String>,
    /// Reporting name of the source file under emission (driver-supplied
    /// via [`Emitter::set_source_name`]); the reference file-internal
    /// namespace is named `<basename>$<ticket>` after it.
    source_name: Option<String>,
    /// Generated-line → original-line map for `DebugLine`/`DebugLocal`
    /// extras (MXML units; `None` = identity, pure-AS3 units). Shared
    /// with each body frame so frame-level flushes can map lines.
    line_map: Option<std::sync::Arc<Vec<Option<u32>>>>,
    /// Cached reconstructed `DebugFile` name (built lazily at first flush).
    debug_file: Option<String>,
    /// 1-based line past the last source line (implicit-`iinit` position).
    source_eof_line: Option<u32>,
    /// Anonymous-function ordinal counter (`anonymous$<n>` slot names).
    anon_counter: u32,
    /// Cached file-internal private namespace pool index (created lazily
    /// on the first scope-set build).
    file_private_ns: Option<u32>,
    /// Driver-supplied file-private namespace rank for this unit
    /// (see [`Emitter::set_file_private_rank`]); `None` keeps the
    /// `0` naming.
    file_private_rank: Option<u32>,
    /// Same-compilation classes from other units (driver-supplied via
    /// [`Emitter::set_external_classes`]): dynamic flags, member names
    /// and bases for dynamic-receiver resolution across files.
    ext_classes: std::sync::Arc<ExternalClasses>,
    /// AST-built MXML document generation (driver-set from the
    /// `mxml_document` emission knob): the shared-NodeFactory
    /// `arguments` stickiness applies (see `sticky_arguments`).
    programmatic_generation: bool,
    /// Per-function `NEED_ARGUMENTS` verdicts precomputed by the
    /// stickiness pre-pass, keyed by clone-stable span identity.
    sticky_arguments: HashMap<(usize, u32, u32, String, bool, bool), bool>,
    /// Semantics facts for the next emission; `active_facts` drives
    /// the emission in progress (`None` = AST scan).
    facts: Option<import_facts::EmitFacts>,
    active_facts: Option<import_facts::EmitFacts>,
    /// Test-only receiver-lookup trace (dual-run); off by default.
    trace_lookups: std::cell::Cell<bool>,
    lookup_log: std::cell::RefCell<Vec<RecvLookup>>,
}
