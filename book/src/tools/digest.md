# digest — update an SWC catalog digest

Cargo binary: `ashworks` (subcommand `digest`; formerly the
standalone `digest` binary). Recomputes the SHA-256 of a
runtime-shared library (RSL) file and rewrites `catalog.xml` inside
one SWC with the new digest for its `library.swf`. Legacy argv
forwards verbatim under the subcommand, and the modern GNU
spellings (`ashworks digest --help` for the list) parse as well.

## Help

Java-style interface (verified):

```sh
ashworks digest -help syntax   # usage; default variable is digest.rsl-file
ashworks digest -help list     # -digest.rsl-file, -digest.swc-path, -help, -version
ashworks digest -version       # Version 4.16.1 build 20171115
```

## Verified example

Using the `lib.swc` from the [Quickstart](../quickstart.md) (operate
on a copy — `ashworks digest` rewrites the SWC in place):

```sh
cp lib.swc lib-digest.swc
ashworks digest -digest.swc-path lib-digest.swc -digest.rsl-file Hello.swf
```

Executed against the built binary: exit 0, stdout
`Digest information was updated in <absolute path to lib-digest.swc>`.
Confirm with [`ashworks inspect swc dump`](ashworks.md): the catalog
still lists one `digest SHA-256 signed=false value=…` line, now
hashing `Hello.swf`.

## Notes

- `-digest.swc-path` accepts a single SWC file, an exploded SWC
  directory containing `catalog.xml`, or a directory scanned one
  level for `*.swc`; more than one resolved SWC is an error.
- `-digest.signed` (boolean, default false) marks the digest as
  signed. It is a hidden variable: it does not appear in
  `-help list` output, but `-help` text matching still applies to
  the visible variables.
- Classic flag spellings work as with the other Java tools:
  `-var value`, `--var=value`, `-var=` to clear, `--` terminator.
