export const meta = {
  name: 'fix-swf-swc-spikes',
  description: 'Redo flex-swf and flex-swc spikes against the binary SDK (source tree has no SWF/SWC files)',
  phases: ['RedoSpikes'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const FLEX_HOME = '/home/user/Applications/apache-flex-sdk-4.16.1-bin';
const OUT = ROOT + '/docs/workflow';

// Both prior spikes scanned the source tree (0 .swf / 0 .swc there) and fell
// back to synthetic fixtures. Redo them against the binary SDK only.
// All other phases (Inventory, Harness, config, l10n) are done — untouched.
const [fixSwf, fixSwc] = await parallel([
  () =>
    agent(
    `Redo the flex-swf spike against real binaries. Prior attempt scanned the source tree (zero .swf files) — DO NOT scan it. Read prior notes ${OUT}/spike-swf.md (to correct, not repeat) and ${OUT}/inventory-swf-media.md. Real inputs in ${FLEX_HOME}: ~20 standalone .swf files (frameworks/rsls/*.swf, */assets/*.swf, javascript/FABridge/samples/*.swf) plus library.swf embedded in each of the ~430 .swc files under frameworks/libs/ and frameworks/libs/player/*/playerglobal.swc (extract entry bytes with zip, no need to write to disk). In ${ROOT}/crates/flex-swf (ruffle 'swf' 0.4 already a dependency or add it): decompress+parse the full set, re-encode, report byte-identical rate and per-tag failures (focus DoAbc2/DefineBits/Jpeg/Lossless/DefineSound/DefineFont gaps vs swfutils). Gate lossy cases behind a flag. Overwrite ${OUT}/spike-swf.md with real numbers and reply a 15-line summary (parsed/total, byte-identical %, gaps, next steps).`,
      { phase: 'RedoSpikes', label: 'fix-spike-swf', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
    `Redo the flex-swc spike against real binaries. Prior attempt scanned the source tree (zero .swc files) and used synthetic fixtures — DO NOT scan it. Read prior notes ${OUT}/spike-swc.md (to correct, not repeat) and ${OUT}/inventory-swf-media.md. Real inputs: ~430 .swc files under ${FLEX_HOME}/frameworks/ (libs/*.swc, libs/air/, libs/automation/, frameworks/libs/player/*/playerglobal.swc); each is a ZIP with catalog.xml + library.swf (+ optional css/assets). Ruffle has NO swc support so build on 'zip' + 'quick-xml'. In ${ROOT}/crates/flex-swc: open the real SWCs, parse catalog.xml (libraries/scripts defs+deps/mod dates, versions, files), expose SwcArchive/SwcCache/SwcGroup lookup, verify each library.swf parses via flex-swf. Report parsed/total over the real set. Overwrite ${OUT}/spike-swc.md with real numbers and reply a 15-line summary (parsed/total, catalog fields covered, open questions).`,
      { phase: 'RedoSpikes', label: 'fix-spike-swc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('RedoSpikes done: swf + swc spikes rerun against binary SDK.');

return { fixSwf, fixSwc };
