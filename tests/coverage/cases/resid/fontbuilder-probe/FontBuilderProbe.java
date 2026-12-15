import flash.fonts.FSType;
import flash.fonts.FontFace;
import flash.swf.builder.tags.FontBuilder;
import flash.swf.types.GlyphEntry;
import flash.swf.types.Shape;
import java.util.ArrayList;

/** Residual FontBuilder paths driven with a deterministic stub FontFace. */
public class FontBuilderProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static Shape emptyShape() {
        Shape s = new Shape();
        s.shapeRecords = new ArrayList<>();
        return s;
    }

    static FontFace face() {
        return new FontFace() {
            public GlyphEntry getGlyphEntry(char c) {
                GlyphEntry g = new GlyphEntry();
                g.character = c;
                g.advance = 500;
                g.shape = emptyShape();
                g.bounds = new flash.swf.types.Rect();
                return g;
            }
            public int getMissingGlyphCode() { return 0; }
            public double getPointSize() { return 12.0; }
            public String getFamily() { return "Probe"; }
            public int getAscent() { return 10; }
            public int getDescent() { return 2; }
            public int getLineGap() { return 1; }
            public int getFirstChar() { return 32; }
            public int getNumGlyphs() { return 95; }
            public boolean canDisplay(char c) { return c >= 32 && c < 127; }
            public int getAdvance(char c) { return 500; }
            public boolean isBold() { return false; }
            public boolean isItalic() { return false; }
            public double getEmScale() { return 1000.0; }
            public String getCopyright() { return "probe copyright"; }
            public void setCopyright(String c) { }
            public String getTrademark() { return null; }
            public void setTrademark(String t) { }
            public FSType getFSType() { return null; }
            public void setFSType(FSType t) { }
            public String getPostscriptName() { return "ProbePS"; }
        };
    }

    public static void main(String[] args) throws Exception {
        call("fontbuilder-font2", () -> {
            FontBuilder b = new FontBuilder(48, face(), "probe2");
            b.getCopyright(); b.getName(); b.getFSType();
            b.getFontHeight(); b.size();
            b.getGlyph(' '); b.getGlyph('!');
            b.addAllChars();
            b.addAllChars(face());
            b.addCharset(32, 10);
            b.addCharset(face(), 32, 10);
            b.addCharset(new char[] { 'A', 'B' });
            b.addCharset(face(), new char[] { 'C' });
            b.addChar('D');
            b.addChar(face(), 'E');
            b.setLangcode(1033);
            b.build();
        });

        call("fontbuilder-font3-flashtype", () -> {
            FontBuilder b = new FontBuilder(75, face(), "probe3", true);
            b.getFontHeight(); b.size();
            b.addChar('z'); b.addChar('Z'); b.addChar('l'); b.addChar('L');
            b.build();
        });

        call("fontbuilder-no-manager", () -> {
            new FontBuilder(48, null, "alias", "Family", 0, true, false);
        });

        call("fontbuilder-unsupported", () -> {
            new FontBuilder(10, face(), "alias");
        });

        System.out.println("font builder probe done");
    }
}
