//! AS3 AST → ABC emitter (`asc-frontend` AST in, ABC bytes out).
//!
//! Mirrors the Java backend chain at small scale:
//! `macromedia.asc.embedding.avmplus.{PackageBuilder,ClassBuilder,
//! InstanceBuilder,FunctionBuilder,ActivationBuilder,CatchBuilder,WithBuilder}`
//! driving `ActionBlockEmitter`, which lowers to `ByteCodeFactory`
//! (`MethodInfo`/`TraitInfo`/`InstanceInfo`/`ClassInfo`/`ScriptInfo`) and
//! finally `macromedia.abc.Encoder`.
//!
//! Entry: [`emit_program`] (or [`Emitter`] for reuse). Output is a complete
//! ABC image (`minor 16 / major 46`) that must satisfy two readers at once:
//! [`crate::AbcFile::decode`] (boundary walk) and Ruffle's
//! `swf::avm2::read::Reader` (full decode incl. every opcode operand).
//!
//! ## Coverage
//!
//! Classes (incl. `extends`/`implements`, ctors, static/instance split,
//! accessors, nested classes), interfaces (native methods, no bodies),
//! functions (defaults, `...rest`, closures via `newfunction`), script-level
//! statements, all control flow (`if/while/do/for/for-in/for-each/switch/
//! try-catch-finally/return/break/continue/throw/labels/with`), method traits
//! (slot/const/method/getter/setter/class/function), constant pools
//! (int/uint/double/string/namespace/nsset/multiname incl. `TypeName`),
//! exceptions (typed + finally via catch-all rethrow), namespaces
//! (`package/private/protected/internal/public`, `Namespace`/`QName` runtime
//! construction, `default xml namespace` via `dxnslate`), E4X ops
//! (`getdescendants`, `esc_xelem`, `checkfilter`, `XML`/`XMLList`
//! construction) and regex ops (literal → `RegExp` construction).
//!
//! ## Deliberate approximations (each documented at its site)
//!
//! * Slot defaults in traits are best-effort; runtime initializers are
//!   authoritative.
//! * `max_stack` is a tracked estimate (clamped to ≥ 8), not the
//!   `stk_sched2` recalc — enough for the reader, not a verifier promise.
//! * `switch` uses chained `strictequals` branches, not `lookupswitch`.
//! * E4X filter `o.(cond)` keeps `o` and discards the predicate value.
//! * Static user-namespace qualifiers (`ruffle::x`) fall back to the package
//!   namespace; runtime `(e)::x` uses `RTQName`.
//! * `include` is not expanded; `use namespace` / `use pragma` are runtime
//!   no-ops; `BinaryDef` (ABC-imported symbols) emits nothing.
//! * Interface `Init` blocks are accepted but never emitted (they never run).
//! * Nested classes/functions inside bodies use the public namespace for
//!   their names (the enclosing package namespace is not threaded through
//!   body codegen).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "ABC u30 pool indices, register slots and opcode operands are bounded by the AVM2 encoding"
)]

mod assigns;
mod calls;
mod class_build;
mod class_members;
mod class_traits;
mod classes;
mod cond;
mod control;
mod decls;
mod e4x;
mod expressions;
mod frame;
mod functions;
mod index;
mod interfaces;
mod metadata;
mod namespaces;
mod nested;
mod operators;
mod pools;
mod program;
pub mod refs;
mod scan;
mod scripts;
mod statements;
mod stores;

use std::collections::HashMap;
use std::collections::HashSet;

use asc_frontend::ast as A;

use self::frame::Label;
use self::pools::PoolBuilder;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Emitter failure (an AST shape the emitter refuses, not a crash).
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[error("emit error: {0}")]
pub struct EmitError(pub String);

type Result<T> = std::result::Result<T, EmitError>;

fn err(msg: impl Into<String>) -> EmitError {
    EmitError(msg.into())
}

// ---------------------------------------------------------------------------
// Method/class/script records (encode order mirrors the `AbcFile` walks)
// ---------------------------------------------------------------------------

const METHOD_NEED_ARGUMENTS: u8 = 0x01;
/// Namespace kind for interface member traits (`Namespace(name)`; the
/// reference scopes interface members under the interface name).
const NS_KIND_NAMESPACE: u8 = 0x08;

const METHOD_NEED_ACTIVATION: u8 = 0x02;
const METHOD_NEED_REST: u8 = 0x04;
const METHOD_HAS_OPTIONAL: u8 = 0x08;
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
    /// Metadata-table indices (0-based) in trait order; `Some` mirrors
    /// the reference non-null `IntList` (the `ATTR_Metadata` flag is
    /// set even when Flex `Embed` filtering empties the list).
    metadata: Option<Vec<u32>>,
}

/// One metadata-table entry: name plus parallel key/value string
/// indices (key 0 = keyless), mirroring `ByteCodeFactory.MetadataInfo`.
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
    /// Activation object traits (named nested functions), in declaration order.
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

// ---------------------------------------------------------------------------
// Per-body frame: registers, scopes, loop/label targets, pending exceptions
// ---------------------------------------------------------------------------

struct PendingExc {
    from: Label,
    to: Label,
    target: Label,
    type_idx: u32,
    var_idx: u32,
}

// ---------------------------------------------------------------------------
// Emitter
// ---------------------------------------------------------------------------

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

#[allow(
    clippy::struct_excessive_bools,
    reason = "static context, debug names, trace omission and Embed stripping are four orthogonal mode toggles, not a state machine"
)]
pub struct Emitter<'a> {
    pool: PoolBuilder,
    methods: Vec<MethodRec>,
    /// Metadata table in first-reference order (trait emission order).
    metadata: Vec<MetaRec>,
    /// Dedup key (id + concatenated key/value text, mirroring
    /// `ActionBlockEmitter.addMetadataInfo`) → metadata index.
    metadata_map: HashMap<String, u32>,
    /// Drop `Embed` entries at trait attach (mirrors Flex
    /// `BytecodeEmitter.addMetadata` with `keepEmbedMetadata()` off —
    /// the flex-compiler-core boundary turns this on; the pure-ASC
    /// default keeps every annotation).
    strip_embed: bool,
    bodies: Vec<Option<BodyRec>>,
    classes: Vec<ClassRec>,
    scripts: Vec<ScriptRec>,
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
    /// Import scope of the script under emission.
    imports: ImportScope,
    /// Own members of the class under emission (name resolution).
    cur_members: Vec<MemberDecl>,
    /// Class under emission (`None` at script level / in interfaces).
    cur_class: Option<CurClass>,
    /// Static context (cinit or static method): bare names resolve via
    /// scope search, never via `this`.
    cur_static: bool,
    /// Script-level class/interface slots (name → script trait slot) for
    /// `is` checks via `getglobalscope; getslot`.
    script_slots: HashMap<String, u32>,
    /// Keep `MethodInfo` debug names and parameter names (`true` mirrors
    /// `-optimize=false` reference output). `false` (default) mirrors the
    /// default release compile: names stay `0` and `HAS_PARAM_NAMES` stays
    /// clear (same convention as `merge::MergeOptions::debug`).
    debug: bool,
    /// Drop bare `trace(...)` statement calls (mirrors the reference
    /// parser's `omit-trace-statements` handling, flex-config default
    /// `true`).
    omit_trace: bool,
    /// Package-level `namespace X;` names from every indexed unit (a member
    /// with attribute `X` is qualified by that namespace constant).
    user_namespaces: HashSet<String>,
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
}

/// Import + same-file scope for qualifying otherwise-public names.
///
/// The emitter resolves what it can prove locally: explicit imports,
/// dotted annotations, same-file classes, and the implicit `__AS3__.vec`
/// `Vector`. Anything else (wildcard-only playerglobal names) stays in the
/// public namespace — the honest fallback when the type is unresolvable
/// here (a real compile would already have failed in the resolver).
#[derive(Clone, Default, Debug)]
struct ImportScope {
    package: String,
    explicit: HashMap<String, String>,
}

/// A class/interface member for name resolution (own or same-file).
/// `ty` carries the declared type of slot/const members (for typed
/// increments); methods and classes leave it `None`.
#[derive(Clone, Debug)]
struct MemberDecl {
    name: String,
    attrs: Vec<String>,
    is_static: bool,
    kind: u8,
    ty: Option<A::TypeExpression>,
}

/// Object-first store shapes: instance bare stores initialize;
/// explicit-`this` and scope stores set. `This*` shapes carry the name
/// and intern their multiname at store emission (after the value's
/// entries, matching reference pool order); scope shapes pre-intern
/// (their `findproperty` precedes the value).
#[derive(Clone, Debug)]
enum StoreShape {
    ThisInit(String),
    ThisSet(String),
    /// Inherited instance member by bare name: `findproperty` then
    /// `initproperty` (the reference initializes inherited bare stores too).
    ScopeInit(u32),
    ScopeSet(u32),
}

/// Class under emission, for member resolution and debug regions.
#[derive(Clone, Debug)]
struct CurClass {
    /// Short name (`Class`).
    short: String,
    pkg_uri: String,
    private_ns: u32,
    /// Base chain, most-ancestral first, direct base included, self excluded
    /// (from [`Emitter::class_chain`]).
    chain: Vec<String>,
}

/// Split a dotted qualified name into `(package_uri, short)`.
fn split_dotted(dotted: &str) -> (&str, &str) {
    match dotted.rfind('.') {
        Some(i) => (&dotted[..i], &dotted[i + 1..]),
        None => ("", dotted),
    }
}

/// Full base-chain source for playerglobal/framework bases (trait boundary:
/// this crate never reads SWC or driver tables). The driver implements this
/// over its symbol table; [`emit_program_with`] snapshots the answers so
/// emission itself stays dependency-free.
pub trait ClassChainSource {
    /// Most-ancestral-first chain including the direct base, as dotted
    /// QNames (`["Object", "flash.display.Sprite"]`), or `None` when
    /// unknown (the emitter falls back to its same-file walk, then to the
    /// direct-base-only chain).
    fn chain_for(&self, package: &str, class: &str) -> Option<Vec<String>>;
    /// Ancestor chain ending at an external `dotted_base`
    /// (`flash.display.Sprite`): most-ancestral-first, the base included.
    /// The emitter splices this ahead of its same-file tail; `None` keeps
    /// the same-file fallback. Defaults to `None` (unknown).
    fn chain_from_base(&self, _dotted_base: &str) -> Option<Vec<String>> {
        None
    }
}

impl Default for Emitter<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// One-shot: emit + encode.
pub fn emit_program(prog: &A::Program) -> Result<(Vec<u8>, EmitStats)> {
    emit_program_with(prog, None)
}

/// One-shot with an external base-chain source (see [`ClassChainSource`]).
pub fn emit_program_with(
    prog: &A::Program,
    chains: Option<&dyn ClassChainSource>,
) -> Result<(Vec<u8>, EmitStats)> {
    let mut em = Emitter::new();
    let mut stats = em.emit_program_with(prog, chains)?;
    let bytes = em.finish();
    stats.bytes = bytes.len();
    Ok((bytes, stats))
}

/// One-shot with external chains and the forward-reference placeholder set
/// ([`Emitter::set_placeholders`]): classes defined in this unit that an
/// earlier unit type-references get script slot `0` and the runtime
/// self-lookup dance, mirroring the reference's joint compilation.
pub fn emit_program_with_placeholders<S: std::hash::BuildHasher>(
    prog: &A::Program,
    chains: Option<&dyn ClassChainSource>,
    placeholders: HashSet<String, S>,
) -> Result<(Vec<u8>, EmitStats)> {
    let mut em = Emitter::new();
    em.set_placeholders(placeholders);
    let mut stats = em.emit_program_with(prog, chains)?;
    let bytes = em.finish();
    stats.bytes = bytes.len();
    Ok((bytes, stats))
}
