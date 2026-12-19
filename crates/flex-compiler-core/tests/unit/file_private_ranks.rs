//! File-private namespace ranks through the real driver (public
//! API only): the driver assigns each unit its index in the sorted
//! source-name order of the compilation's units at `generate`
//! (FLEX-283; see `docs/workflow/file-private-namespaces.md`), and
//! the emitted ABC pool names carry `<basename>$<rank>`. Hermetic:
//! an empty SWC libpath still compiles the application graph plus
//! the PreLink-generated companion chain (watcher setup util,
//! FlexInit, Styles, loader subclass).

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, DependencyPreLink, Driver, GeneratedKind, MxmlAdapter,
    NullBenchmark, Source, SourcePath, SubCompiler, SwcAdapter, SwcLibpath, SymbolTable, mime,
};

fn compile(roots: Vec<Source>, pre_link: &mut DependencyPreLink) -> flex_compiler_core::LinkInput {
    let leaked: &'static (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) = Box::leak(Box::new((
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    )));
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![
            &leaked.0 as &dyn SubCompiler,
            &leaked.1,
            &leaked.3,
            &leaked.2,
        ],
        &mut bench,
    );
    let mut symbols = stub_symbols();
    driver
        .compile(roots, &mut symbols, pre_link)
        .expect("compile")
}

/// Framework presence stubs (mirrors `tests/generated_units.rs`).
fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function create(...params):Object{return null;}public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends mx.core.FlexModuleFactory{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-rank-stubs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut symbols = SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            std::fs::write(&path, text).unwrap();
            symbols.define_str(qname, &path.to_string_lossy());
        }
    }
    for qname in "spark.components.Label spark.components.Button".split_whitespace() {
        symbols.define_str(qname, "framework.swc");
    }
    symbols
}

fn rank_of(input: &flex_compiler_core::LinkInput, name: &str) -> Option<u32> {
    input
        .units
        .iter()
        .find(|unit| unit.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name}"))
        .file_private_rank
}

fn abc_carries_rank(input: &flex_compiler_core::LinkInput, name: &str) {
    let unit = input
        .units
        .iter()
        .find(|unit| unit.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name}"));
    let rank = unit.file_private_rank.expect("unit rank assigned");
    let needle = format!("{name}${rank}");
    let bytes = unit.generated.bytes().expect("unit has ABC bytes");
    let text = String::from_utf8_lossy(bytes);
    assert!(text.contains(&needle), "{name} ABC carries {needle}");
}

/// Sorted distinct non-stamp source names of the final unit list:
/// the snapshot the ranks were assigned from (the stamp is excluded
/// by kind, exactly as at assignment time).
fn sorted_names(input: &flex_compiler_core::LinkInput) -> Vec<String> {
    let mut names: Vec<String> = input
        .units
        .iter()
        .filter(|unit| unit.generated.kind() != GeneratedKind::FrameworkVersion)
        .map(|unit| unit.source_name.clone())
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

const BINDING_APP: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <fx:Script><![CDATA[
    [Bindable] public var titleText:String = "x";
  ]]></fx:Script>
  <s:Label text="{titleText}"/>
</s:Application>"#;

/// Host + generated companions: every non-stamp unit carries the
/// rank of its source name in sorted order, ranks are unique, and
/// the emitted ABC pool names carry `<basename>$<rank>`.
#[test]
fn generated_companion_chain_ranks() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let input = compile(
        vec![Source::inline("Main.mxml", mime::MXML, BINDING_APP)],
        &mut pre,
    );
    let names = sorted_names(&input);
    let mut ranks: Vec<u32> = Vec::new();
    for unit in &input.units {
        if unit.generated.kind() == GeneratedKind::FrameworkVersion {
            assert_eq!(unit.file_private_rank, None, "stamp never ranks");
            continue;
        }
        let expected = u32::try_from(
            names
                .iter()
                .position(|n| n == &unit.source_name)
                .expect("unit in sorted names"),
        )
        .expect("rank fits u32");
        assert_eq!(
            unit.file_private_rank,
            Some(expected),
            "rank of {}",
            unit.source_name
        );
        ranks.push(expected);
    }
    // Units whose emission builds a file-private scope-set entry
    // carry `<basename>$<rank>` in their ABC pool; Styles/FlexInit
    // bodies may never reference the file-private namespace.
    for name in [
        "Main.mxml",
        "_MainWatcherSetupUtil.as",
        "_Main_mx_managers_SystemManager.as",
    ] {
        abc_carries_rank(&input, name);
    }
    ranks.sort_unstable();
    ranks.dedup();
    assert_eq!(
        ranks.len(),
        names.len(),
        "ranks unique over the non-stamp units: {names:?}"
    );
    for companion in [
        "Main.mxml",
        "_MainWatcherSetupUtil.as",
        "_Main_Styles.as",
        "_Main_FlexInit-generated.as",
        "_Main_mx_managers_SystemManager.as",
    ] {
        assert!(rank_of(&input, companion).is_some(), "{companion} ranked");
    }
}

/// Replace the trailing `$<digits>` of a `<prefix>$<digits>` pool
/// string with `$R` (the file-private namespace naming slot).
fn normalize_private_name(text: &str) -> String {
    match text.rsplit_once('$') {
        Some((prefix, suffix))
            if !prefix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) =>
        {
            format!("{prefix}$R")
        }
        _ => text.to_string(),
    }
}

/// Decoded constant-pool strings (normalized) + structural counts
/// via the Ruffle AVM2 reader.
fn decoded_shape(bytes: &[u8]) -> (Vec<String>, usize, usize, usize) {
    let file = swf::avm2::read::Reader::new(bytes)
        .read()
        .expect("Ruffle AVM2 reader must accept emitted ABC");
    let strings = file
        .constant_pool
        .strings
        .iter()
        .map(|s| normalize_private_name(&String::from_utf8_lossy(s)))
        .collect();
    let traits: usize = file.instances.iter().map(|i| i.traits.len()).sum::<usize>()
        + file.classes.iter().map(|c| c.traits.len()).sum::<usize>()
        + file.scripts.iter().map(|s| s.traits.len()).sum::<usize>();
    (strings, file.methods.len(), file.instances.len(), traits)
}

fn unit_bytes<'a>(input: &'a flex_compiler_core::LinkInput, name: &str) -> &'a [u8] {
    input
        .units
        .iter()
        .find(|unit| unit.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name}"))
        .generated
        .bytes()
        .expect("unit has ABC bytes")
}

/// Semantic equivalence across rank assignments (FLEX-283 proof):
/// the same self-contained unit compiled alone (rank 0) and beside
/// an unrelated root (rank 1) decodes to the identical structure
/// once private-namespace names are normalized, and the raw ABC
/// bytes differ only in that one pool string.
#[test]
fn rank_change_is_name_only_difference() {
    let main_text = "package { public class Main { public function Main() {} \
                     public function f(o:Object):Object { return o.x; } } }";
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let alone = compile(
        vec![Source::inline("Main.as", mime::AS, main_text)],
        &mut pre,
    );
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let paired = compile(
        vec![
            Source::inline("Main.as", mime::AS, main_text),
            Source::inline(
                "Helper.as",
                mime::AS,
                "package { public class Helper { public function Helper() {} } }",
            ),
        ],
        &mut pre,
    );
    assert_eq!(rank_of(&alone, "Main.as"), Some(0));
    assert_eq!(rank_of(&paired, "Main.as"), Some(1));
    let alone_bytes = unit_bytes(&alone, "Main.as");
    let paired_bytes = unit_bytes(&paired, "Main.as");
    assert_eq!(
        decoded_shape(alone_bytes),
        decoded_shape(paired_bytes),
        "decoded structure identical after private-name normalization"
    );
    // Raw bytes: single same-length pool-string substitution.
    let needle = b"Main.as$0";
    let positions: Vec<usize> = alone_bytes
        .windows(needle.len())
        .enumerate()
        .filter_map(|(pos, w)| (w == needle).then_some(pos))
        .collect();
    assert_eq!(positions.len(), 1, "exactly one file-private pool string");
    let mut patched = alone_bytes.to_vec();
    patched[positions[0] + needle.len() - 1] = b'1';
    assert_eq!(
        patched, paired_bytes,
        "ABC bytes differ only in the file-private namespace name"
    );
}

/// Two plain AS roots: ranks follow sorted source-name order
/// (Helper before Main), independent of root input order — the
/// determinism property that replaced the Java ticket simulation.
#[test]
fn as_chain_ranks_follow_sorted_names() {
    let main = || {
        Source::inline(
            "Main.as",
            mime::AS,
            "package { public class Main extends Helper { public function Main() {} public function f(o:Object):Object { return o.x; } } }",
        )
    };
    let helper = || {
        Source::inline(
            "Helper.as",
            mime::AS,
            "package { public class Helper { public function Helper() {} public function f(o:Object):Object { return o.x; } } }",
        )
    };
    for roots in [vec![main(), helper()], vec![helper(), main()]] {
        let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
        let input = compile(roots, &mut pre);
        assert_eq!(rank_of(&input, "Helper.as"), Some(0), "base class rank");
        assert_eq!(rank_of(&input, "Main.as"), Some(1), "subclass rank");
        abc_carries_rank(&input, "Main.as");
        abc_carries_rank(&input, "Helper.as");
    }
}
