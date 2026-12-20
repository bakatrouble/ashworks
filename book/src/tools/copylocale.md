# copylocale — copy a locale's resource bundles

Cargo binary: `ashworks-compat` (multicall; invoked as `copylocale` via its link or the explicit `ashworks-compat copylocale` form). Copies one locale's `.properties`
resource-bundle trees to a destination locale across the Flex SDK
projects, then compiles each project's resource-bundle SWC.

```text
Usage: copylocale src_locale dst_locale
```

## Semantics (important)

The arguments are **locale names**, not paths. The tool works in
place under `{application.home}/frameworks/projects/<project>/bundles/`
(`$FLEX_HOME` supplies `application.home` when no launcher property
is set): for each project it copies
`bundles/<src_locale>/` to `bundles/<dst_locale>/` and rebuilds the
resource SWCs. There is no `--help` or `-version`: any argument
count other than exactly two prints the usage line and exits 0
(verified).

## Verified behaviour

```console
$ copylocale locale_src locale_dst
```

With a source locale that does not exist in the SDK, this prints
one `Error: Directory "…/frameworks/projects/<project>/bundles/locale_src" does not exist`
line per project to stderr and still exits 0 (verified against a
bin SDK). Nothing is copied in that case.

Because a real run writes into the SDK tree, point `FLEX_HOME` at a
copy of the SDK you intend to modify.

**Planned / unverified:** a successful end-to-end copy
(`copylocale en_US <new_locale>`) against a writable SDK copy was
not executed for this book; the usage line, the missing-locale
errors, and the exit-0 contract above are verified.
