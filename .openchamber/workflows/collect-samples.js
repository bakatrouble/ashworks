export const meta = {
  name: 'collect-samples',
  description: 'Collect AS3, SWF and SWC sample suites from GitHub into ~/tmp',
  phases: ['Collect'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const OUT = ROOT + '/docs/workflow';
const DEST = '~/tmp/flex-samples';

// Collect real-world samples for the golden corpus. Clone shallow (--depth 1)
// into ~/tmp (NOT /tmp — wiped on reboot), curate the useful files under
// DEST/{as3,swf,swc}, record repo + commit + license for each source.
// Do NOT vendor anything into the repo and do NOT modify crates.
const [as3, swf, swc] = await parallel([
  () =>
    agent(
      `Collect ActionScript 3 sample sources from GitHub for the mxmlc-rs golden corpus. Good hunting grounds: apache/flex-sdk (samples/, frameworks/tests/, mustella-adjacent .as/.mxml), ruffle-rs/ruffle tests (as3 sources if present), and 1-2 small reputable AS3 example repos (prefer Apache-licensed or public domain; avoid huge monorepos). Shallow-clone (--depth 1) into ~/tmp, then curate a compact set under ${DEST}/as3/: prefer small self-contained .as files covering classes, interfaces, functions, metadata, namespaces, E4X, regex, Vector, plus a few .mxml with <Script> blocks. Aim ~30-60 files, dedupe near-identical ones, skip files over ~200KB. Write ${OUT}/collect-as3.md (per-file: source repo+commit, license, what feature it covers, compile-only vs needs-player) and reply a 15-line summary (repos used, file count, total size, coverage highlights, skips).`,
      { phase: 'Collect', label: 'collect-as3', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Collect SWF sample binaries from GitHub for the flex-swf round-trip corpus. Best source: ruffle-rs/ruffle tests/swfs (+ core testdata if present) — the largest curated real-world SWF set, covering tags, compression (FWS/CWS/ZWS), AVM1/AVM2. Also grab the small FABridge/RSL .swfs already known in the binary SDK ONLY as a size reference, do not copy them (we have them). Shallow-clone (--depth 1) into ~/tmp, then curate under ${DEST}/swf/: prefer diversity (versions, compression, DoAbc/DefineBits/DefineSound/DefineFont/DefineSprite carriers), dedupe byte-identical files, skip files over ~5MB, cap total at ~200MB. Record license (Ruffle test files: MIT/Apache). Write ${OUT}/collect-swf.md (per-file: source repo+commit, size, version/compression, notable tags) and reply a 15-line summary (repos used, file count, total size, tag coverage highlights, skips).`,
      { phase: 'Collect', label: 'collect-swf', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Collect SWC sample libraries from GitHub for the flex-swc corpus. Hunting grounds: apache/flex-sdk (frameworks/libs prebuilts if the git repo vendors any), playerglobal/airglobal SWCs, and small open-source .swc component libs. Note: most GitHub SDK checkouts do NOT vendor built SWCs (our binary SDK already has 430) — if GitHub yields few, say so honestly and instead curate a *diverse subset list* referencing local binary-SDK paths plus whatever is found. Shallow-clone into ~/tmp, curate real files under ${DEST}/swc/ (cap ~200MB), dedupe identical ones. Write ${OUT}/collect-swc.md (per-file: source repo+commit or local path, license, catalog stats: scripts/defs) and reply a 15-line summary (what was found, file count, total size, honest assessment of GitHub SWC availability).`,
      { phase: 'Collect', label: 'collect-swc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Collect done: as3 + swf + swc sample suites in ~/tmp/flex-samples.');

return { as3, swf, swc };
