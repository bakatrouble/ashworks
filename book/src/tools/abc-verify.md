# abc-verify — ABC verifier

Cargo binary: `abc-verify`. Verifies the ABC (ActionScript bytecode)
units inside SWF files.

```text
Usage: abc-verify <file.swf>...
```

## Verified behaviour

There is no `--help`: `abc-verify --help` treats `--help` as a file
name and fails with
`--help: swf: I/O error: No such file or directory (os error 2)`
(exit 2, verified). With no files it prints
`usage: abc-verify <file.swf>...` to stderr and exits 2 (verified).

On a clean file (verified):

```console
$ abc-verify Hello.swf
findings: 0
```

Exit 0, with one `findings: <n>` summary line. Exit codes: 0 = no
findings, 1 = findings present, 2 = error (for example an unreadable
input). Each finding is printed as
`<file>: unit <unit> tag <tag>: <check> — <detail>` before the
summary line.

**Planned / unverified:** a findings-producing input (exit 1) was
not exercised for this book; the exit-code contract is taken from
the binary's source (`bin/abc-verify/src/main.rs`).
