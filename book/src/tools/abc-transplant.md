# abc-transplant — transplant recompiled ABC into an app SWF

Cargo binary: `abc-transplant` (LGPL-3.0-or-later). For fast
iteration: recompile changed classes, transplant their fresh ABC
into the existing application SWF, and leave everything outside the
touched `DoABC2` tags unchanged.

```text
Usage: abc-transplant --app <APP.SWF> --main <NAME> -o <OUT.SWF> --replace <SWF[:CLASS]>
```

- `--app <APP.SWF>`: SWF to transplant into.
- `--main <NAME>`: `DoABC2` tag new classes land in (typically
  `frame2` for MXML apps, `frame1` for plain AS3 apps).
- `--replace <SWF[:CLASS]>` (repeatable): recompiled SWF plus the
  class it defines. Without `:CLASS`, the last ABC in that file is
  used. A replacement is routed to the tag that already defines its
  class; a class defined nowhere is added to `--main`.
- `-o <OUT.SWF>`: patched output.

## Verified example

```sh
mxmlc --flexlib "$FLEX_HOME/frameworks" -output fresh.swf Greeter.as
abc-transplant --app Hello.swf --main frame1 \
               --replace fresh.swf:Greeter -o patched.swf
```

(`Hello.swf`/`Greeter.as` from the [Quickstart](../quickstart.md).)
Executed: exit 0, stdout
`OK removed 0/0/0 added 1/1/4/4 out=patched.swf`, with per-file and
phase timing lines on stderr. Verify the result with
[`swf-inspect diff`](swf-inspect.md).

## Exit codes and the valve contract

0 = output written; 2 = usage/I/O/parse/structural error;
**3 = valve**: the transplant cannot be done safely, so nothing is
written to `-o` (the run is atomic) — fall back to another method
for that build. The repository document
`docs/workflow/abc-transplant.md` lists the valve cases (dangling
references, ABC version mismatch, newly broken method bodies, …).

Development loop details and the crate README in
`crates/abc-transplant/README.md` go beyond this page.
