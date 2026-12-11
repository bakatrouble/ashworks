export const meta = {
  name: 'implement-pipeline',
  description: 'Implement the real mxmlc pipeline: codegen, passes, ASC->ABC, media wiring, driver adapters, end-to-end golden run',
  phases: ['Codegen', 'Backend', 'Integrate'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const OUT = ROOT + '/docs/workflow';
const MODEL = 'opencode-go/muse-spark-1.3-contributor';

const RULES = `Ground rules: work only in the crates named in your task (Cargo.toml edits: merge-only, never remove a sibling's dependency, re-read before editing since siblings work concurrently). Read the listed spike docs and ${ROOT}/docs/plan-mxmlc-rs.md first, extend existing code, do not restart. Hand-rolled emitters, no template engine (see spike-templates.md). No new XML crates (quick-xml 0.42 only), Ruffle swf crate for SWF. Reference is the binary SDK at /home/user/Applications/apache-flex-sdk-4.16.1-bin (never ant-build); Java sources at ${SRC}. Verify by execution: cargo test for your crates must pass with clippy clean; do not leave the workspace broken. Put scratch under /tmp/opencode. Do not git-commit. Finish by appending status, coverage and gaps to the doc named in your task and replying with a short factual summary (max 15 lines).`;

const [bindings, passes, cssgen, ascfe] = await parallel([
  () =>
    agent(
      `Extend flex-mxml codegen (crates/flex-mxml/src/gen.rs) past the spike: data bindings (consume flex-as3 binding output via its public API; do not edit flex-as3), fx:Style / fx:Declarations edge cases, includeIn/excludeFrom state attributes, addElement-style descriptors, _document wiring, module branch, skin-class emission (SkinClass.vm). Keep generated-AS3 snapshots under tests/snapshots/gen and grow the blessed MXML coverage; every previously deferred comment marker you resolve must have a snapshot. Docs: ${OUT}/spike-mxml.md, spike-mxml-gen.md, spike-templates.md, spike-as3-ext.md. Update ${OUT}/spike-mxml-gen.md. ${RULES}`,
      { phase: 'Codegen', label: 'mxml-gen-bindings', model: MODEL },
    ),
  () =>
    agent(
      `Complete the flex-as3 extension passes in crates/flex-as3 in Java registration order: HostComponent, SkinPart, Managed, Signature, Embed, Style evaluators (binding already done). Unit tests with before/after fixtures per pass. Docs: ${OUT}/spike-as3-ext.md, spike-asc.md; Java under ${SRC}/modules/compiler/src/java/flex2/compiler/as3/. Update ${OUT}/spike-as3-ext.md. ${RULES}`,
      { phase: 'Codegen', label: 'as3-passes', model: MODEL },
    ),
  () =>
    agent(
      `Implement CSS codegen in crates/flex-css (new gen.rs): StyleDef, StyleModule, StyleLibrary, FontFaceRules emitters ported from the .vm templates, for both Flex 3 and Flex 4 CSS paths, driven by the existing parse_stylesheet/group_by_subject output. Snapshot tests on spark/mx defaults.css and the cobalt theme. Docs: ${OUT}/spike-css.md, spike-templates.md. Write ${OUT}/spike-css-gen.md. ${RULES}`,
      { phase: 'Codegen', label: 'css-gen', model: MODEL },
    ),
  () =>
    agent(
      `Close the remaining asc-frontend gaps in crates/asc-frontend: TypeExpression/Qualified/Selector/Iterator nodes, member forms (.., .@, filter, Vector.<T>() call), entity decoding in E4X, full per-expr spans, then add a semantic pass (scopes, import resolution, class/interface/namespace symbol tables) with tests over the 42 AS3 samples in ~/tmp/flex-samples/as3 (all compile-only ones must parse and resolve). Docs: ${OUT}/spike-asc.md, spike-asc-libs.md, collect-as3.md. Update ${OUT}/spike-asc.md. ${RULES}`,
      { phase: 'Codegen', label: 'asc-frontend', model: MODEL },
    ),
]);
log('Codegen phase done.');

const [abcgen, mediawire, adapters, swcres] = await parallel([
  () =>
    agent(
      `Implement the AS3 AST -> ABC emitter in crates/abc consuming asc-frontend's AST (class/interface/function bodies, method traits, constant pools, exceptions, namespaces, E4X/regex ops). Validate by emitting ABC for the AS3 samples in ~/tmp/flex-samples/as3 and re-parsing with the Ruffle AVM2 reader; compare structure against abc extracted from binary-SDK compiled output where practical. Optimizer stays off. Docs: ${OUT}/spike-abc.md, spike-asc.md, plan-optimizer-locales.md. Update ${OUT}/spike-abc.md. ${RULES}`,
      { phase: 'Backend', label: 'abc-emitter', model: MODEL },
    ),
  () =>
    agent(
      `Wire the media transcoders into the linker asset path: crates/flex-media (font, image, mp3, svg modules exist) and crates/flex-linker emit real DefineFont2/3, DefineBitsJpeg2/Lossless, DefineSound, and SVG DefineSprite/DefineShape tags with Embed-driven symbol classes. Close the documented gaps that matter (JPEG3, scale-9 sprite, cubic flattening, font TTC/unicodeRange, svg text via fontdb). Round-trip every emitted SWF through flex-swf. Docs: ${OUT}/spike-media-*.md, spike-linker.md. Write ${OUT}/media-wiring.md. ${RULES}`,
      { phase: 'Backend', label: 'media-wiring', model: MODEL },
    ),
  () =>
    agent(
      `Wire flex-compiler-core to real sub-compilers via adapters: asc (asc-frontend + flex-as3 passes), mxml (flex-mxml gen), css (flex-css gen), swc (flex-swc) as CompilerSlot implementations, plus symbol-table / dependency discovery over SourcePath and SWC libpath, and the PreLink step. Tests on fake plus a real tiny AS3 and MXML source. If a sibling crate API you need is not yet public, add a thin trait boundary and note it. Docs: ${OUT}/spike-core-driver.md, spike-config.md. Update ${OUT}/spike-core-driver.md. ${RULES}`,
      { phase: 'Backend', label: 'core-adapters', model: MODEL },
    ),
  () =>
    agent(
      `Finish SWC-side compile inputs in crates/flex-swc: library.swf catalog lookup for ASC (definition -> ABC bytes for playerglobal/framework SWCs), -external-library-path vs -library-path semantics, RSL/digest metadata, and a fast lookup index; test against the 142 SWCs in ~/tmp/flex-samples/swc and the SDK frameworks/libs. Docs: ${OUT}/spike-swc.md, collect-swc.md. Update ${OUT}/spike-swc.md. ${RULES}`,
      { phase: 'Backend', label: 'swc-resolve', model: MODEL },
    ),
]);
log('Backend phase done.');

const e2e = await agent(
  `Integration: make mxmlc-cli drive the real pipeline end to end (config -> core driver -> asc/mxml/css/swc adapters -> abc -> linker -> SWF + link-report) for the simplest blessed golden cases first (see ${OUT}/integration-matrix.md, tests/corpus.tsv, tests/blessed/cases; run cargo test -p golden-harness). Fix cross-crate seams the earlier agents left (read their doc updates in ${OUT}). Report per case: compiles / SWF loads in Ruffle swf reader / tag-stream matches blessed / diagnostics match. Do not weaken golden assertions; mark unsupported cases explicitly. Write ${OUT}/e2e-status.md with a table of all 50 cases and the ranked blocker list for next iteration. ${RULES}`,
  { phase: 'Integrate', label: 'e2e', model: MODEL },
);

return { bindings, passes, cssgen, ascfe, abcgen, mediawire, adapters, swcres, e2e };
