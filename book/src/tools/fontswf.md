# fontswf — convert a font to a SWF

Cargo binary: `ashworks` (subcommand `font`, alias `fontswf`;
formerly the standalone `fontswf` binary). An open replacement
for Adobe's Font SWF Conversion Utility: it embeds a font face
into a SWF that can be used via `@font-face { src: url("font.swf") }` or
`[Embed(source="font.swf", symbol="<alias>")]`. Legacy
single-dash spellings forward verbatim under the subcommand;
`ashworks font --help` prints the clap help.

## Usage (from `ashworks font -help`, verified)

```text
fontswf [options] <Font File>
  -a, -alias <name>              font alias (defaults to family name)
  -b, -bold                      treat as bold
  -i, -italic                    treat as italic
  -o, -output <file path>        SWF output path
  -u, -unicode-range <range>     character range (default '*' = all)
  -3                             DefineFont3 tag
  -4                             DefineFont4 tag (default)
  -aaa, -advanced-anti-aliasing [true|false]  (DefineFont3 only, default true)
```

Running `ashworks font -help` prints the banner
(`fontswf (open replacement for the Adobe Font SWF Conversion Utility)`)
and the usage above, and exits 0. Running `ashworks font` with
no font file is a clap usage error (exit 2).

## Verified examples

TrueType-outlined font as DefineFont3 (verified, exit 0):

```console
$ ashworks font -3 -o font3.swf /path/to/SomeFont.ttf
fontswf (open replacement for the Adobe Font SWF Conversion Utility)

Reading font from file:/path/to/SomeFont.ttf
Generated SWF at font3.swf in 618ms
```

The same TrueType font with the default `-4` fails (verified,
exit 1, nothing written):

```text
Error: DefineFont4 (CFF) requires a CFF-outlined face; '<family>' has TrueType outlines (gate: fontswf-cff-synthesis); re-run with -3 to embed as DefineFont3
```

So: use `-3` for TrueType-outlined fonts; `-4` is for CFF-outlined
faces. The alias defaults to the font family name; pass `-a` when
your CSS/`[Embed(symbol=…)]` needs a specific name, and `-b`/`-i`
when the face should register as bold/italic.
