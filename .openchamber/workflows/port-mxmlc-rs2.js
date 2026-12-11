export const meta = {
  name: 'port-mxmlc-rs2',
  description: 'Parallel spike-and-scaffold port of Apache Flex mxmlc to Rust crates',
  phases: ['Inventory', 'Harness', 'Foundations', 'Frontends', 'LinkAndParity'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const PLAN = ROOT + '/docs/plan-mxmlc-rs.md';
const OUT = ROOT + '/docs/workflow';

// ---------- Phase 1: Inventory (4 parallel, read-only + markdown notes) ----------
const [invCompiler, invAsc, invSwf, invCorpus] = await parallel([
  () =>
    agent(
      `Inventory the mxmlc compiler core for a Rust port. Read ${PLAN} section 1 first, then survey these paths in ${SRC}: modules/compiler/src/java/flex2/tools/Mxmlc.java, modules/compiler/src/java/flex2/compiler/CompilerAPI.java, modules/compiler/src/java/flex2/compiler/config/, modules/compiler/src/java/flex2/compiler/common/, modules/compiler/src/java/flex2/compiler/mxml/ (including Grammar.jj), modules/compiler/src/java/flex2/compiler/as3/, modules/compiler/src/java/flex2/compiler/css/, modules/compiler/src/java/flex2/compiler/swc/, modules/compiler/src/java/flex2/linker/. Count files per subpackage (wc -l for the 3 largest files is enough). List: entry points, config knobs that change output, sub-compiler dispatch order, Velocity .vm templates used. Do NOT write code. Write notes to ${OUT}/inventory-compiler.md (create dir if needed) and reply with a 15-line summary plus open questions.`,
      { phase: 'Inventory', label: 'inventory-compiler', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Inventory the ActionScript compiler for a Rust port. Read ${PLAN} section 1 first, then survey ${SRC}/modules/asc/src: macromedia/asc/parser/ (node types + Scanner + Parser), macromedia/asc/semantics/ (evaluators), macromedia/asc/embedding/avmplus/ (builders + ActionBlockEmitter), macromedia/asc/embedding/ScriptCompiler.java, macromedia/abc/ (encoder/decoder/constant pool), adobe/abc/ (GlobalOptimizer). Report: parser entry points, AST node count, which semantic passes are mandatory for a minimal compile, ABC file layout, what GlobalOptimizer does at a high level. Do NOT write code. Write notes to ${OUT}/inventory-asc.md and reply with a 15-line summary plus open questions.`,
      { phase: 'Inventory', label: 'inventory-asc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Inventory SWF/SWC/linker/media for a Rust port. Read ${PLAN} sections 1-2 first, then survey in ${SRC}: modules/swfutils/src (flash.swf Movie/Tag encode-decode, fonts, images), modules/fxgutils/src (FXG DOM + FXG2SWFTranscoder), modules/compiler/src/java/flex2/compiler/media/, modules/compiler/src/java/flex2/compiler/fxg/, modules/compiler/src/java/flex2/linker/, modules/compiler/src/java/flex2/compiler/swc/. Also read the Rust candidate notes in ${PLAN} section 1.2 for the ruffle 'swf' crate (SWF-only, no SWC), 'zip', 'usvg', 'image', 'nanomp3/symphonia', 'ttf-parser/ab_glyph'. Report: SWF tag coverage needed, SWC layout (catalog.xml + library.swf), linker inputs/outputs, transcoder list, and gaps in the Rust crates. Do NOT write code. Write notes to ${OUT}/inventory-swf-media.md and reply with a 15-line summary plus open questions.`,
      { phase: 'Inventory', label: 'inventory-swf', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Inventory test corpus for a Rust port. Survey in ${SRC}: mustella/ (harness only), frameworks/tests/basicTests/ + frameworks/tests/unitTests/, frameworks/projects/*/tests/ (count files), modules/antTasks/tests/, samples/themes/, modules/asc/build/run-tamarin-tests.sh. Confirm there are no JUnit tests in modules/compiler and modules/asc (grep for junit/@Test). Propose a ~50-file golden corpus: minimal MXML/AS/CSS fixtures first, then BasicTests/FXG/graphics entries, noting which need a Flash player at runtime vs compile-only. Do NOT write code. Write notes to ${OUT}/inventory-corpus.md and reply with a 15-line summary plus the corpus list.`,
      { phase: 'Inventory', label: 'inventory-corpus', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Inventory done: compiler, asc, swf/media, corpus surveyed.');

// ---------- Phase 2: Harness (needs inventory text; 2 parallel, disjoint files) ----------
const [harnessRef, scaffold] = await parallel([
  () =>
    agent(
      `Build the reference harness inputs. A prebuilt binary SDK exists at /home/user/Applications/apache-flex-sdk-4.16.1-bin/ — DO NOT run any ant build. Context: compiler inventory: ${invCompiler} | corpus inventory: ${invCorpus}. Verify the binary SDK: 'java -jar /home/user/Applications/apache-flex-sdk-4.16.1-bin/lib/mxmlc.jar -version' (expect Version 4.16.1 build 20171115), list lib/*.jar, confirm frameworks/flex-config.xml and frameworks/libs/player/*/playerglobal.swc exist. Record SDK version/build stamps and set FLEX_HOME=/home/user/Applications/apache-flex-sdk-4.16.1-bin as the blessed golden-reference for all later phases. Compile one minimal MXML fixture with its bin/mxmlc as a smoke test. Update ${OUT}/reference-build.md (keep prior sections, amend status) and reply with a 15-line summary (versions, smoke-test result, remaining gaps). Do NOT start the Rust port.`,
      { phase: 'Harness', label: 'reference-build', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Scaffold the Rust workspace skeleton (no logic). Context: compiler inventory: ${invCompiler} | swf/media inventory: ${invSwf} | plan crate map in ${PLAN} section 2. In ${ROOT}: create Cargo workspace 'flex-sdk-rs' with stub libs (flex-config, flex-localization, flex-compiler-core, flex-mxml, flex-as3, asc-frontend, abc, flex-css, flex-swc, flex-swf, flex-media, flex-linker, flex-oem) and binary mxmlc-cli supporting --version/--help (prints build stamp placeholder). Add tests/golden.rs skeleton comparing exit code/stdout/output bytes vs blessed dir (empty for now). Keep every crate compiling with a unit test placeholder. Write what was created to ${OUT}/scaffold.md and reply with a 15-line summary (crates, commands run, cargo test status). Stop after the skeleton compiles.`,
      { phase: 'Harness', label: 'workspace-scaffold', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Harness done: reference build path + workspace skeleton.');

// ---------- Phase 3: Foundations (4 parallel, disjoint crates) ----------
const [foundConfig, foundSwf, foundSwc, foundL10n] = await parallel([
  () =>
    agent(
      `Spike flex-config + mxmlc-cli (no full port). Context: ${harnessRef} | ${scaffold}. Read ${SRC}/modules/compiler/src/java/flex2/tools/Mxmlc.java, flex2/tools/CommandLineConfiguration.java, flex2/compiler/common/CompilerConfiguration.java, ${SRC}/frameworks/flex-config.xml, and English usage ${SRC}/modules/compiler/src/java/flex2/tools/Mxmlc_en.properties. In ${ROOT}/crates/flex-config + crates/mxmlc-cli: model config resolution order (defaults < flex-config.xml < CLI, +flexlib) with clap + quick-xml/serde, implement --help/--version/bad-flag errors + config-dump for a minimal fixture. Golden-test config resolution only. Write design + deviations to ${OUT}/spike-config.md, reply 15-line summary.`,
      { phase: 'Foundations', label: 'spike-config', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike flex-swf read/write round-trip against the BINARY SDK (source tree has zero .swf files — do NOT scan it). Context: ${scaffold} | swf inventory: ${invSwf}. Real SWFs live in /home/user/Applications/apache-flex-sdk-4.16.1-bin/: ~20 standalone files (frameworks/rsls/*.swf, */assets/*.swf, javascript/FABridge/samples/*.swf) PLUS library.swf embedded in each of the ~430 .swc files under frameworks/libs/ and frameworks/libs/player/*/playerglobal.swc (extract the entry bytes with zip, parse without writing to disk where easy). Add ruffle 'swf' 0.4 as dependency of ${ROOT}/crates/flex-swf (parse/write only, no player). Implement: decompress+parse the full set, re-encode, report byte-identical rate; document DoAbc2/DefineBits/Jpeg/Lossless/DefineSound/DefineFont tag gaps vs swfutils needs. Gate anything lossy behind a flag. Write results to ${OUT}/spike-swf.md, reply 15-line summary (coverage %, gaps, next steps).`,
      { phase: 'Foundations', label: 'spike-swf', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike flex-swc read path against the BINARY SDK (source tree has zero .swc files — do NOT scan it). Context: ${scaffold} | swf inventory: ${invSwf}. Real SWCs live in /home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks/ (~430 files: libs/*.swc, libs/air/, libs/automation/, plus frameworks/libs/player/*/playerglobal.swc). Ruffle has NO swc support (SWF-tags only) so build on 'zip' 0.9 + 'quick-xml'. In ${ROOT}/crates/flex-swc: open real SWCs as ZIPs, parse catalog.xml (libraries/scripts defs+deps/mod dates, versions, files), expose SwcArchive/SwcCache/SwcGroup lookup skeleton, verify library.swf parses via flex-swf. Report parsed/total over the real set. Write schema + gaps to ${OUT}/spike-swc.md, reply 15-line summary (parsed/total swc, catalog fields covered, open questions).`,
      { phase: 'Foundations', label: 'spike-swc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike flex-localization catalog generation. Context: ${scaffold}. Collect *.properties under ${SRC}/modules/compiler/src (compiler_*, linker_*, tools_*, Mxmlc_*, SwcException_*, ConfigurationException_*) across all locales (English first). In ${ROOT}/crates/flex-localization: build script generating checked-in Rust catalogs (never hand-edit), ThreadLocalToolkit-equivalent lookup stub, one golden test on an English error message. Write catalog inventory + format decision to ${OUT}/spike-l10n.md, reply 15-line summary.`,
      { phase: 'Foundations', label: 'spike-l10n', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Foundations done: config, swf, swc, l10n spikes.');

// ---------- Phase 4: Frontends (4 parallel, disjoint crates) ----------
const [frontAsc, frontAbc, frontMxml, frontCss] = await parallel([
  () =>
    agent(
      `Spike asc-frontend lexer/parser. Context: asc inventory: ${invAsc} | ${scaffold}. Survey ${SRC}/modules/asc/src/java/macromedia/asc/parser/ (all node types), Scanner/Parser entry, semantics evaluators needed for a minimal compile (skip LintEvaluator). In ${ROOT}/crates/asc-frontend: implement tokenizer + AST node types + a parser covering the smallest compilable AS subset with unit tests on 5 fixtures; document semantic-pass order for later. Write grammar coverage to ${OUT}/spike-asc.md, reply 15-line summary (nodes covered/total, fixtures passing, blockers). This is the hardest crate; prefer small compiling steps over breadth.`,
      { phase: 'Frontends', label: 'spike-asc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike abc encode/decode. Context: asc inventory: ${invAsc} | ${scaffold} | swf spike: ${foundSwf}. Read ${SRC}/modules/asc/src/java/macromedia/abc/ (ConstantPool, Encoder/Decoder, BytecodeBuffer) and adobe/abc/GlobalOptimizer at high level only. In ${ROOT}/crates/abc: implement constant-pool + encode/decode round-trip against bytes extracted from flex-swf DoAbc2 tags; DO NOT port GlobalOptimizer (design doc + flag only). Write format notes + optimizer plan to ${OUT}/spike-abc.md, reply 15-line summary (round-trip %, optimizer risks).`,
      { phase: 'Frontends', label: 'spike-abc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike flex-mxml grammar. Context: compiler inventory: ${invCompiler} | ${scaffold}. Read ${SRC}/modules/compiler/src/java/flex2/compiler/mxml/Grammar.jj as the spec plus dom/builder/analyzer layout and gen/ emitters. In ${ROOT}/crates/flex-mxml: implement Grammar.jj subset parser (pest/lalrpop/nom, your pick with reason) producing DOM for 5 minimal MXML fixtures; no codegen yet (text-dump AST golden tests only). Write grammar coverage + crate choice to ${OUT}/spike-mxml.md, reply 15-line summary.`,
      { phase: 'Frontends', label: 'spike-mxml', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike flex-css on cssparser. Context: compiler inventory: ${invCompiler} | ${scaffold}. Read ${SRC}/modules/compiler/src/java/flash/css/StyleParser.java + flex2/compiler/css/ + flex2/compiler/mxml/lang or StyleEvaluator touchpoints. In ${ROOT}/crates/flex-css: implement tokenizer-to-rules layer on 'cssparser' 0.38 + 'parcel_selectors' for selector matching (no lightningcss transformer), covering the Flex CSS subset used by basicTests CSS fixtures with unit tests. Write subset + deviations to ${OUT}/spike-css.md, reply 15-line summary.`,
      { phase: 'Frontends', label: 'spike-css', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Frontends done: asc, abc, mxml, css spikes.');

// ---------- Phase 5: Link and parity (3 parallel, disjoint) ----------
const [linkerMedia, optimizerLocales, integration] = await parallel([
  () =>
    agent(
      `Spike flex-linker + flex-media wiring. Context: ${foundSwf} | ${foundSwc} | swf inventory: ${invSwf}. Read ${SRC}/modules/compiler/src/java/flex2/linker/ (LinkerAPI, ConsoleApplication, FlexMovie), flex2/tools/PreLink + PostLink, compiler/media/*Transcoder + fxg/FlexFXG2SWFTranscoder. In ${ROOT}/crates/flex-linker + crates/flex-media: wire stub link (SWF from flex-swf + SWC lookup from flex-swc + placeholder ABC) producing a loadable SWF for one minimal fixture; document transcoder order (fonts/images/MP3/SVG/FXG via ttf-parser/image/nanomp3/usvg per ${PLAN} 1.2) without full parity. Write link order + gaps to ${OUT}/spike-linker.md, reply 15-line summary.`,
      { phase: 'LinkAndParity', label: 'spike-linker', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Plan optimizer + locales + compat flags (design only, minimal code). Context: ${frontAbc} | ${foundL10n}. Read ${SRC}/modules/asc/src/java/adobe/abc/GlobalOptimizer.java headers + flex2/compiler/common/FontsConfiguration + NamespacesConfiguration + RSL/FRM options. Write ${OUT}/plan-optimizer-locales.md: GlobalOptimizer fidelity risks + off-by-default flag plan, remaining locales rollout order, fontswf/digest/swcdepends helpers needed for parity, -locale/-namespace/RSL/+flexlib edge cases. Implement at most the -optimize flag wiring. Reply 15-line summary.`,
      { phase: 'LinkAndParity', label: 'plan-optimizer', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Own golden-parity integration. Blessed reference is the binary SDK at /home/user/Applications/apache-flex-sdk-4.16.1-bin (FLEX_HOME; bin/mxmlc verified working) — never an ant build. Context: corpus: ${invCorpus} | ${harnessRef} | ${scaffold} | config: ${foundConfig}. Expand ${ROOT}/tests/golden.rs: curated ~50-file corpus (compile-only first), blessed outputs from the binary SDK's bin/mxmlc (exit code/stdout normalized/output bytes/link-report), doc/allow-listed diffs, cargo fuzz seeds for MXML + ASC scanner. Do NOT reimplement crates; test harness + corpus + CI sketch only. Write coverage matrix to ${OUT}/integration-matrix.md, reply 15-line summary (corpus size, harness commands, gaps).`,
      { phase: 'LinkAndParity', label: 'integration', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('LinkAndParity done: linker spike, optimizer plan, integration harness.');

return {
  inventory: [invCompiler, invAsc, invSwf, invCorpus],
  harness: [harnessRef, scaffold],
  foundations: [foundConfig, foundSwf, foundSwc, foundL10n],
  frontends: [frontAsc, frontAbc, frontMxml, frontCss],
  linkAndParity: [linkerMedia, optimizerLocales, integration],
};
