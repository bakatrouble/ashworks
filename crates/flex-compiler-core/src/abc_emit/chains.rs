//! Compiled-library inheritance chains (`PlayerglobalChains`):
//! superclass links, namespace values, interface/member-return tables
//! harvested from playerglobal/framework SWCs for the emitter's
//! [`abc::emitter::ClassChainSource`].

use std::collections::HashMap;
use std::path::Path;

use super::candidates::{framework_lib_candidates, playerglobal_candidates};

/// Compiled-library inheritance map (`dotted class -> dotted super`) for
/// the emitter's [`abc::emitter::ClassChainSource`]: the reference
/// `pushStaticScopesHelper` walk continues past same-file sources into
/// `playerglobal` (and any other compiled library the driver links).
#[derive(Clone, Debug, Default)]
pub struct PlayerglobalChains {
    supers: HashMap<String, String>,
    /// Namespace definition values (`mx.core.mx_internal` → URI).
    namespaces: HashMap<String, String>,
    /// Compiled-library interfaces by dotted name (declared members +
    /// direct base interfaces), for interface-namespace resolution.
    interfaces: HashMap<String, flex_swc::LibraryInterface>,
    /// Per-type declared method/getter return base names (classes and
    /// interfaces), for call-result typing on library receivers.
    member_returns: HashMap<String, HashMap<String, String>>,
    /// Per-class declared members (instance + static) with their trait
    /// namespaces, for inherited bare-name stores and static member typing.
    member_info: flex_swc::MemberInfoMap,
    /// Implemented interfaces per library class (dotted names).
    implements: HashMap<String, Vec<String>>,
    /// Package-level function QNames declared by library script-init
    /// traits (dotted, e.g. `flash.utils.getTimer`).
    package_functions: std::collections::HashSet<String>,
    /// Dotted names of dynamic (unsealed) library classes, for
    /// scope-set multiname resolution on their receivers.
    dynamic: std::collections::HashSet<String>,
}

impl PlayerglobalChains {
    /// Build from an already-decoded map (tests, custom toolchains).
    #[must_use]
    pub fn new(supers: HashMap<String, String>) -> Self {
        Self {
            supers,
            namespaces: HashMap::new(),
            interfaces: HashMap::new(),
            member_returns: HashMap::new(),
            member_info: HashMap::new(),
            implements: HashMap::new(),
            package_functions: std::collections::HashSet::new(),
            dynamic: std::collections::HashSet::new(),
        }
    }

    /// Attach package-level function QNames (tests, custom toolchains).
    #[must_use]
    pub fn with_package_functions(mut self, functions: std::collections::HashSet<String>) -> Self {
        self.package_functions = functions;
        self
    }

    /// Attach namespace-definition values (tests, custom toolchains).
    #[must_use]
    pub fn with_namespaces(mut self, namespaces: HashMap<String, String>) -> Self {
        self.namespaces = namespaces;
        self
    }

    /// Attach compiled-library interfaces (tests, custom toolchains).
    #[must_use]
    pub fn with_interfaces(
        mut self,
        interfaces: HashMap<String, flex_swc::LibraryInterface>,
    ) -> Self {
        self.interfaces = interfaces;
        self
    }

    /// Declared return of `member` on library interface `dotted`,
    /// walking base interfaces (depth-first, first hit wins).
    fn interface_member_return(&self, dotted: &str, member: &str) -> Option<String> {
        let mut seen = std::collections::HashSet::new();
        let mut frontier = vec![dotted.to_string()];
        while let Some(cur) = frontier.pop() {
            if !seen.insert(cur.clone()) {
                continue;
            }
            let Some(info) = self.interfaces.get(&cur) else {
                continue;
            };
            if let Some(ret) = info.returns.get(member) {
                return Some(ret.clone());
            }
            frontier.extend(info.bases.iter().cloned());
        }
        None
    }

    /// Attach per-type member returns and implements edges (tests,
    /// custom toolchains).
    #[must_use]
    pub fn with_member_data(
        mut self,
        returns: HashMap<String, HashMap<String, String>>,
        implements: HashMap<String, Vec<String>>,
    ) -> Self {
        self.member_returns = returns;
        self.implements = implements;
        self
    }

    /// Attach per-class declared member info (tests, custom toolchains).
    #[must_use]
    pub fn with_member_info(mut self, info: flex_swc::MemberInfoMap) -> Self {
        self.member_info = info;
        self
    }

    /// Attach dynamic (unsealed) library class names (tests, custom
    /// toolchains).
    #[must_use]
    pub fn with_dynamic(mut self, dynamic: std::collections::HashSet<String>) -> Self {
        self.dynamic = dynamic;
        self
    }

    /// Empty map (same-file fallback only, like no chain source at all).
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Build from one `.swc` file path.
    pub fn from_swc(path: &Path) -> Result<Self, String> {
        let supers = flex_swc::superclass_map_from_swc(path).map_err(|err| err.to_string())?;
        let namespaces =
            flex_swc::namespace_value_map_from_swc(path).map_err(|err| err.to_string())?;
        let interfaces = flex_swc::interface_map_from_swc(path).map_err(|err| err.to_string())?;
        let (member_returns, implements) =
            flex_swc::member_data_from_swc(path).map_err(|err| err.to_string())?;
        let member_info = flex_swc::member_info_from_swc(path).map_err(|err| err.to_string())?;
        let dynamic = flex_swc::dynamic_classes_from_swc(path).map_err(|err| err.to_string())?;
        // Package-level functions (script-init traits) for wildcard
        // import resolution in the emitter.
        let mut package_functions = std::collections::HashSet::new();
        let library = flex_swc::SwcArchive::open(path).ok().and_then(|archive| {
            archive
                .library_bytes(flex_swc::LIBRARY_SWF)
                .map(<[u8]>::to_vec)
        });
        if let Some(bytes) = library
            && let Ok(index) = flex_swc::LibrarySwfIndex::parse(&bytes)
        {
            let payloads: Vec<&[u8]> = index
                .abc_by_script
                .values()
                .chain(index.unnamed_abcs.iter())
                .map(Vec::as_slice)
                .collect();
            let catalog = abc::catalog::ClassCatalog::from_payloads(&payloads);
            package_functions.clone_from(catalog.package_functions());
        }
        Ok(Self {
            supers,
            namespaces,
            interfaces,
            member_returns,
            member_info,
            implements,
            package_functions,
            dynamic,
        })
    }

    /// Number of recorded super links (diagnostics only).
    #[must_use]
    pub fn len(&self) -> usize {
        self.supers.len()
    }

    /// Whether the map carries no links.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.supers.is_empty()
    }
}

impl abc::emitter::ClassChainSource for PlayerglobalChains {
    fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
        None
    }

    fn chain_from_base(&self, dotted_base: &str) -> Option<Vec<String>> {
        flex_swc::ancestor_chain(&self.supers, dotted_base)
    }

    fn namespace_value(&self, dotted: &str) -> Option<String> {
        self.namespaces.get(dotted).cloned()
    }
    fn is_library_interface(&self, dotted: &str) -> bool {
        self.interfaces.contains_key(dotted)
    }
    fn library_interface_declares(&self, dotted: &str, member: &str) -> bool {
        self.interfaces
            .get(dotted)
            .is_some_and(|info| info.members.iter().any(|m| m == member))
    }
    fn library_interface_bases(&self, dotted: &str) -> Vec<String> {
        self.interfaces
            .get(dotted)
            .map_or_else(Vec::new, |info| info.bases.clone())
    }
    fn library_member_return(&self, dotted: &str, member: &str) -> Option<String> {
        // Interface receivers: declared returns, walking base interfaces.
        if let Some(ret) = self.interface_member_return(dotted, member) {
            return Some(ret);
        }
        if let Some(ret) = self.member_info.get(dotted).and_then(|m| m.get(member)) {
            return Some(ret.return_type.clone());
        }
        // Class receivers: declared returns on the class or an ancestor,
        // then implemented interfaces (each walked to its bases).
        let mut seen = std::collections::HashSet::new();
        let mut cur = dotted.to_string();
        loop {
            if !seen.insert(cur.clone()) {
                return None;
            }
            if let Some(ret) = self
                .member_returns
                .get(&cur)
                .and_then(|members| members.get(member))
            {
                return Some(ret.clone());
            }
            if let Some(ifaces) = self.implements.get(&cur) {
                for iface in ifaces {
                    if let Some(ret) = self.interface_member_return(iface, member) {
                        return Some(ret);
                    }
                }
            }
            cur = self.supers.get(&cur)?.clone();
        }
    }
    fn library_member_info(&self, dotted: &str, member: &str) -> Option<(String, String, u8)> {
        let mut seen = std::collections::HashSet::new();
        let mut cur = dotted.to_string();
        loop {
            if !seen.insert(cur.clone()) {
                return None;
            }
            if let Some(info) = self.member_info.get(&cur).and_then(|m| m.get(member)) {
                return Some((
                    info.return_type.clone(),
                    info.namespace_uri.clone(),
                    info.namespace_kind,
                ));
            }
            cur = self.supers.get(&cur)?.clone();
        }
    }
    fn library_interface_candidates(&self, short: &str) -> Vec<String> {
        self.interfaces
            .keys()
            .filter(|d| d.rsplit('.').next() == Some(short))
            .cloned()
            .collect()
    }
    fn library_type_candidates(&self, short: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .supers
            .keys()
            .chain(self.interfaces.keys())
            .filter(|d| d.rsplit('.').next() == Some(short))
            .cloned()
            .collect();
        out.sort();
        out.dedup();
        out
    }
    fn is_library_dynamic(&self, dotted: &str) -> bool {
        self.dynamic.contains(dotted)
    }
    fn library_package_function_candidates(&self, short: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .package_functions
            .iter()
            .filter(|d| d.rsplit('.').next() == Some(short))
            .cloned()
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// Process-wide playerglobal chains: every `playerglobal.swc` found under
/// `PLAYERGLOBAL_HOME` (else `FLEX_HOME/frameworks/libs/player`) is
/// decoded once and merged (first entry wins). `None` when the SDK is not
/// configured (`FLEX_NO_CHAINS=1` also disables) — emission then keeps the
/// same-file fallback exactly as before.
pub fn playerglobal_chains() -> Option<&'static PlayerglobalChains> {
    static CHAINS: std::sync::OnceLock<Option<PlayerglobalChains>> = std::sync::OnceLock::new();
    CHAINS.get_or_init(load_playerglobal_chains).as_ref()
}

/// Record the CLI-resolved flexlib (`frameworks` dir) as an additional
/// chain-harvest root, consulted after the `FLEX_HOME` /
/// `PLAYERGLOBAL_HOME` env roots (see `candidates::note_flexlib`).
/// Call before the first emit; later calls are ignored.
pub fn note_flexlib(frameworks_dir: &Path) {
    super::candidates::note_flexlib(frameworks_dir);
}

/// Record the configured target player version; its `playerglobal.swc`
/// is the first chain source (see `candidates::note_target_player`).
pub fn note_target_player(version: &str) {
    super::candidates::note_target_player(version);
}

/// Superclass chain of a playerglobal class (dotted, most-ancestral first,
/// the class included); empty when the SDK chains are unavailable or the
/// class is unknown. The link report uses it to tell base-class ancestors
/// (spliced into the pool, never per-use edges) from real references.
#[must_use]
pub fn playerglobal_ancestors(dotted_class: &str) -> Vec<String> {
    use abc::emitter::ClassChainSource;
    playerglobal_chains()
        .and_then(|chains| chains.chain_from_base(dotted_class))
        .unwrap_or_default()
}

fn load_playerglobal_chains() -> Option<PlayerglobalChains> {
    let mut merged: HashMap<String, String> = HashMap::new();
    let mut namespaces: HashMap<String, String> = HashMap::new();
    let mut interfaces: HashMap<String, flex_swc::LibraryInterface> = HashMap::new();
    let mut member_returns: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut member_info: flex_swc::MemberInfoMap = HashMap::new();
    let mut implements: HashMap<String, Vec<String>> = HashMap::new();
    let mut package_functions: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut dynamic: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut candidates = playerglobal_candidates();
    // Framework libraries carry the Flex superclass chains the reference
    // script-init dances walk (`mx.managers.SystemManager` ancestry is
    // not in playerglobal); merged after playerglobal (first wins).
    candidates.extend(framework_lib_candidates());
    for candidate in candidates {
        if let Ok(chains) = PlayerglobalChains::from_swc(&candidate) {
            flex_swc::merge_superclass_maps(&mut merged, chains.supers);
            flex_swc::merge_namespace_value_maps(&mut namespaces, chains.namespaces);
            flex_swc::merge_interface_maps(&mut interfaces, chains.interfaces);
            flex_swc::merge_member_return_maps(&mut member_returns, chains.member_returns);
            flex_swc::merge_member_info_maps(&mut member_info, chains.member_info);
            flex_swc::merge_implements_maps(&mut implements, chains.implements);
            package_functions.extend(chains.package_functions);
            dynamic.extend(chains.dynamic);
        }
    }
    if merged.is_empty() && interfaces.is_empty() {
        None
    } else {
        Some(
            PlayerglobalChains::new(merged)
                .with_namespaces(namespaces)
                .with_interfaces(interfaces)
                .with_member_data(member_returns, implements)
                .with_member_info(member_info)
                .with_package_functions(package_functions)
                .with_dynamic(dynamic),
        )
    }
}
