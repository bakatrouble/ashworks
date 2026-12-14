import flash.swf.*;
import flash.swf.tags.*;
import flash.swf.types.*;
import java.util.*;

/** Direct, deterministic exercise of the remaining font-encoding paths of TagEncoder. */
public class FontEncProbe {
  static TagEncoder enc;
  static flash.swf.Dictionary dict;

  static void v(Tag t) { t.visit(enc); }

  static Shape shape() {
    Shape s = new Shape();
    s.shapeRecords = new ArrayList();
    return s;
  }

  static DefineFont1 font1(String name) {
    DefineFont1 f = new DefineFont1();
    f.name = name;
    f.glyphShapeTable = new Shape[]{shape()};
    return f;
  }

  static class CodedFont2 extends DefineFont2 {
    CodedFont2(int code) { super(code); }
    public void visit(TagHandler h) { h.defineFont2(this); }
  }

  static DefineFont2 font2(int code, char[] codes, boolean layout, KerningRecord[] kern) {
    DefineFont2 f = new CodedFont2(code);
    f.fontName = "F2";
    f.langCode = 0;
    f.codeTable = codes;
    f.glyphShapeTable = new Shape[]{shape()};
    f.hasLayout = layout;
    f.ascent = 10; f.descent = -2; f.leading = 1;
    f.advanceTable = new short[]{5};
    f.boundsTable = new Rect[]{new Rect(0, 10, 0, 10)};
    f.kerningTable = kern;
    return f;
  }

  static KerningRecord kern(int c1, int c2) {
    KerningRecord k = new KerningRecord();
    k.code1 = c1;
    k.code2 = c2;
    k.adjustment = 1;
    return k;
  }

  public static void main(String[] args) throws Exception {
    Header h = new Header();
    h.version = 8; h.compressed = false; h.rate = 0x0C00; h.framecount = 1;
    h.size = new Rect(0, 320, 0, 240); h.length = 0;
    enc = new TagEncoder();
    enc.header(h);
    dict = enc.getDictionary();

    DefineFont1 f1 = font1("F1");
    dict.add(f1);

    // DefineFont1 with one glyph: exercises the offset-table write and
    // per-glyph encodeShape loop.
    v(f1);
    DefineFontInfo fi = new DefineFontInfo(Tag.stagDefineFontInfo);
    fi.font = f1;
    fi.name = "F1";
    fi.codeTable = new char[]{'A', 'B'};
    v(fi);

    // DefineFontInfo with a code > 255: sets wideCodes and takes the UI16
    // code-table branch. DefineFontInfo2 takes the language-code branch.
    DefineFontInfo fiWide = new DefineFontInfo(Tag.stagDefineFontInfo);
    fiWide.font = f1;
    fiWide.name = "FW";
    fiWide.codeTable = new char[]{'A', (char) 300};
    v(fiWide);
    DefineFontInfo fi2 = new DefineFontInfo(Tag.stagDefineFontInfo2);
    fi2.font = f1;
    fi2.name = "F2I";
    fi2.langCode = 3;
    fi2.codeTable = new char[]{'A'};
    v(fi2);

    // DefineFont2 with narrow codes but a kerning record above 255: the
    // wideCodes retry loop, the UI16 code table and wide kerning record.
    DefineFont2 f2 = font2(Tag.stagDefineFont2, new char[]{'A', 'B'}, true,
                           new KerningRecord[]{kern('A', (char) 300)});
    v(f2);

    // DefineFont2 whose code table itself contains a code above 255: takes
    // the early wideCodes detection inside defineFont2.
    DefineFont2 f2Wide = font2(Tag.stagDefineFont2, new char[]{'A', (char) 300}, false,
                               new KerningRecord[0]);
    v(f2Wide);

    // DefineFont3: forces wideCodes immediately via its code.
    DefineFont3 f3 = new DefineFont3();
    f3.fontName = "F3";
    f3.langCode = 0;
    f3.codeTable = new char[]{'A'};
    f3.glyphShapeTable = new Shape[]{shape()};
    f3.hasLayout = true;
    f3.ascent = 10; f3.descent = -2; f3.leading = 1;
    f3.advanceTable = new short[]{5};
    f3.boundsTable = new Rect[]{new Rect(0, 10, 0, 10)};
    f3.kerningTable = new KerningRecord[0];
    v(f3);

    // DefineFontName with both strings populated.
    DefineFontName fn = new DefineFontName();
    fn.font = f3;
    fn.fontName = "F3 name";
    fn.copyright = "copyright";
    v(fn);

    // DefineFontName with both strings absent: the empty-string branches.
    DefineFontName fnEmpty = new DefineFontName();
    fnEmpty.font = f3;
    v(fnEmpty);

    enc.setEncoderDictionary(dict);
    enc.finish();
    System.out.println("font encoded " + enc.toByteArray().length + " bytes");
  }
}
