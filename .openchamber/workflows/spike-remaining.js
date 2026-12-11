export const meta = {
  name: 'spike-remaining',
  description: 'Spike the unspiked core: compiler driver, templates, codegen, media transcoders',
  phases: ['DriverAndTemplates', 'Codegen', 'Media'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const FLEX_HOME = '/home/user/Applications/apache-flex-sdk-4.16.1-bin';
const OUT = ROOT + '/docs/workflow';

// Closes the audited gaps: flex-compiler-core (23-line stub), flex-as3
// (22-line stub), template-engine decision (no deps anywhere), flex-mxml gen
// layer, flex-media real transcoders. Reads disk state, extends in place.
const [coreDriver, templateEng] = await parallel([
  () =>
    agent(
      `Spike the flex-compiler-core driver (currently a 23-line stub). Read ${OUT}/inventory-compiler.md, ${OUT}/scaffold.md, ${OUT}/spike-config.md first, then the Java sources ${SRC}/modules/compiler/src/java/flex2/compiler/CompilerAPI.java (driver: batch1/batch2), CompilationUnit.java, Source.java, SourceList.java, SourcePath.java, SymbolTable.java, CompilerContext.java, PersistenceStore.java, PreLink.java, flex2/tools/PreLink.java + PostLink.java. In ${ROOT}/crates/flex-compiler-core: implement the compile pipeline skeleton — Source→CompilationUnit→sub-compiler dispatch order→link-input handoff — with unit tests on a fake sub-compiler; document where asc/mxml/css/swc/linker plug in, incremental (PersistenceStore) strategy, and Benchmark hooks. Do NOT implement sub-compilers. Write ${OUT}/spike-core-driver.md (pipeline, dispatch order, plug-in points, gaps) and reply a 15-line summary.`,
      { phase: 'DriverAndTemplates', label: 'spike-core-driver', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Decide the codegen template engine for the 12 Velocity .vm files (ClassDef, ClassDefLib, InterfaceDef, StyleDef, StyleModule, StyleLibrary, EmbedClass, BindableProperty, WatcherSetupUtil, ManagedProperty, SkinClass, FontFaceRules under ${SRC}/modules/compiler/src/java/flex2/compiler/{mxml/gen,css,as3/binding,as3/managed,media}/). Read ${OUT}/inventory-compiler.md for the template inventory. Compare: Askama (compile-time, typed) vs Tera (runtime) vs plain format!/hand-rolled emitters — judge on Flex output fidelity (whitespace-exact AS3), snapshot-testability against mxmlc.jar output, and build-time cost. Build ONE throwaway prototype (example or scratch crate, NOT in src/) rendering 2 representative templates (one mxml ClassDef-style, one binding WatcherSetupUtil-style) with the winner. Do NOT wire codegen into crates. Write ${OUT}/spike-templates.md (verdict with reasons, prototype results, per-template migration notes) and reply a 15-line summary. This decision unblocks the Codegen phase — be decisive.`,
      { phase: 'DriverAndTemplates', label: 'spike-templates', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('DriverAndTemplates done: core driver spike + template verdict.');

const [mxmlGen, as3Ext] = await parallel([
  () =>
    agent(
      `Spike the flex-mxml gen layer (parser+DOM exist, codegen missing). Read ${OUT}/spike-mxml.md, ${OUT}/spike-templates.md (the locked template verdict — follow it), ${OUT}/spike-asc.md, and current code in ${ROOT}/crates/flex-mxml/src/{dom,parser}.rs FIRST and extend, do NOT restart. Then read ${SRC}/modules/compiler/src/java/flex2/compiler/mxml/ImplementationCompiler.java + InterfaceCompiler.java + AbstractGenerator.java. Implement DOM→AS3 emitters for the core subset (component instantiation, properties, Script blocks, states) behind the chosen template engine, with MXML→AS3 text-diff golden tests reusing the blessed MXML cases in tests/corpus.tsv + tests/blessed/cases (50 blessed cases per docs/workflow/integration-matrix.md; run cargo test -p golden-harness for the reference contract; the 22 blessed-rejection cases double as negative fixtures). Write coverage + deviations to ${OUT}/spike-mxml-gen.md and reply a 15-line summary.`,
      { phase: 'Codegen', label: 'spike-mxml-gen', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike the flex-as3 extensions (currently a 22-line stub). Read ${OUT}/spike-asc.md, ${OUT}/spike-templates.md, ${OUT}/inventory-compiler.md first. Then survey ${SRC}/modules/compiler/src/java/flex2/compiler/as3/{binding,managed,genext}/ + StyleEvaluator + EmbedExtension + SignatureExtension + HostComponentExtension: what AST rewrites each performs and in what pass order over the ASC tree. In ${ROOT}/crates/flex-as3: implement the extension-pass framework + the binding passes first (BindableFirstPass/SecondPass + DataBinding evaluators — the biggest code-shape changer), with unit tests showing before/after AST on 5 fixtures; stub the rest with documented pass-order slots. Write ${OUT}/spike-as3-ext.md (pass framework, binding coverage, remaining passes in order) and reply a 15-line summary.`,
      { phase: 'Codegen', label: 'spike-as3-ext', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Codegen done: mxml gen + as3 extensions spikes.');

const [mediaFont, mediaImage, mediaMp3, mediaSvg] = await parallel([
  () =>
    agent(
      `Spike font embedding for flex-media (registry+stubs exist, real transcoders missing). Read ${OUT}/spike-linker.md (transcoder order) and ${OUT}/inventory-swf-media.md first. Survey ${SRC}/modules/swfutils/src/java/flash/fonts/ (JREFontManager, BatikFontManager, DefineFont3Face) + compiler/media/FontTranscoder.java: what a font embed needs (glyph outlines/advances, DefineFont2/3/4 + CsmTextSettings emission). In ${ROOT}/crates/flex-media: prototype TTF→DefineFont2 glyph extraction with 'ttf-parser' + 'ab_glyph' on 2 real fonts from the binary SDK or system fonts; report coverage vs DefineFont4/CFF needs. Write results to ${OUT}/spike-media-font.md and reply a 15-line summary (glyph path working? CFF gap? next steps). Transcoder only — no linker changes.`,
      { phase: 'Media', label: 'spike-media-font', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike image transcoding for flex-media. Read ${OUT}/spike-linker.md and ${OUT}/inventory-swf-media.md first. Survey ${SRC}/modules/compiler/src/java/flex2/compiler/media/{JPEGTranscoder,LosslessImageTranscoder,ImageTranscoder,DataTranscoder}.java: JPEG vs lossless paths and which SWF tags they emit (DefineBits*/JpegTables vs DefineBitsLossless). In ${ROOT}/crates/flex-media: prototype JPEG→DefineBitsJpeg2 and PNG→DefineBitsLossless with the 'image' crate on real SDK assets (frameworks/projects/*/assets/, SWC-embedded pngs); round-trip through flex-swf and report byte/tag fidelity. Write results to ${OUT}/spike-media-image.md and reply a 15-line summary. Transcoder only — no linker changes.`,
      { phase: 'Media', label: 'spike-media-image', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Decide + spike MP3 handling for flex-media (SoundTranscoder needs it; nanomp3 vs symphonia open since planning). Read ${OUT}/spike-linker.md and ${OUT}/inventory-swf-media.md first. Survey ${SRC}/modules/compiler/src/java/flex2/compiler/media/SoundTranscoder.java: what it needs (frame boundaries, duration/sample-count for DefineSound, tag stripping). Compare 'nanomp3' 0.2 (pure Rust, gapless+seek, minimp3-exact) vs 'symphonia' 0.6 + bundle-mp3 (demux+decode, MPL-2.0) on real MP3s (SDK samples or system files): decode first-frame + duration + tag-skip. Recommend ONE, prototype it in ${ROOT}/crates/flex-media, write verdict + numbers to ${OUT}/spike-media-mp3.md, reply a 15-line summary. Be decisive — this closes the oldest open decision.`,
      { phase: 'Media', label: 'spike-media-mp3', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike SVG transcoding for flex-media (SpriteTranscoder/SVGTranscoder replace Batik). Read ${OUT}/spike-linker.md and ${OUT}/inventory-swf-media.md first. Survey ${SRC}/modules/compiler/src/java/flex2/compiler/media/SVGTranscoder.java + SpriteTranscoder usage: what SVG features Flex actually exercises. In ${ROOT}/crates/flex-media: prototype SVG→SWF-shape conversion with 'usvg' 0.51 (parse layer only, no resvg raster unless needed) on real SDK SVGs; report which Flex SVG constructs map cleanly and which need gating. Write results to ${OUT}/spike-media-svg.md and reply a 15-line summary. Transcoder only — no linker changes.`,
      { phase: 'Media', label: 'spike-media-svg', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Media done: font, image, mp3, svg transcoder spikes.');

return {
  driverAndTemplates: [coreDriver, templateEng],
  codegen: [mxmlGen, as3Ext],
  media: [mediaFont, mediaImage, mediaMp3, mediaSvg],
};
