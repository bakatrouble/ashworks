# swf-inspect / swc-inspect — SWF/SWC inspection

Cargo binaries: `swf-inspect` and `swc-inspect` (same crate;
`swc-inspect dump`/`diff` are the SWC forms). Read-only tools for
dumping and semantically diffing SWF/SWC files.
`swf-inspect --help` (verified) documents:

```text
swf-inspect dump <file.swf> [--tags] [--abc] [--abc-symbolic] [--json]
swf-inspect diff <a.swf> <b.swf> [--json]
swf-inspect linked <report.xml> [--root <def>]...
swf-inspect linked <before.xml> <after.xml> [--root <def>]...
swf-inspect swc dump <file.swc> [--json]
swf-inspect swc diff <a.swc> <b.swc> [--json]     (auto-detected)
```

## Verified examples

```console
$ swf-inspect dump Hello.swf
swf: Hello.swf
version: 38 compression: zlib file_length: 550 …
stage_size: (0,0)-(10000,7500) twips frame_rate: 24 num_frames: 1
tags: 10
[0] code=69 FileAttributes length=4 …
…
abc_units: 1
abc0 tag_name=frame1 … counts(methods=3 … bodies=3)
```

`--tags` prints only the tag section; `--abc` only the ABC summary;
`--abc-symbolic` prints an order-independent symbolic rendering
(pool indices resolved); `--json` prints the structured dump.
`dump` exits 0.

```console
$ swf-inspect diff Hello.swf Hello.swf
equal: true
…
first_divergence: none
abc_units: a=1 b=1 differing=0
```

Exit 0 = semantically equal, 1 = different, 2 = error. Volatile
fields are canonicalized before comparison (ProductInfo
build/date, Metadata `<dc:date>`, DebugId, EnableDebugger, file
length/compression), so identical-behavior files with different
stamps still compare equal; the report names the first tag
divergence and, for differing ABC, the first differing method body
with byte offsets.

```console
$ swf-inspect swc dump lib.swc
swc: lib.swc
entries:
  catalog.xml …
  library.swf …
catalog: ok
versions: swc=1.2 flex=4.16.1 build=20171115 …
```

`swc-inspect dump lib.swc` prints the same SWC dump (verified).
`linked` analyzes a saved `-link-report` XML: why-linked chains per
root and size rollups; with two reports it prints the size delta
(exit 0 = no delta, 1 = delta, 2 = error). Verified error shape:
`swf-inspect linked` with no files exits 2 and prints the usage
text above to stderr.
