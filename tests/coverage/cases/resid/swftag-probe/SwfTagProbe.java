import flash.swf.TagHandler;
import flash.swf.tags.DefineFont1;
import flash.swf.tags.DefineFont4;
import flash.swf.tags.DefineFontInfo;
import flash.swf.tags.DefineText;
import flash.swf.tags.PlaceObject;
import flash.swf.types.Matrix;
import flash.swf.types.Rect;
import flash.swf.types.Shape;
import flash.swf.types.TextRecord;
import java.util.ArrayList;

/** Residual SWF tag model paths. */
public class SwfTagProbe {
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

    public static void main(String[] args) throws Exception {
        final TagHandler handler = new TagHandler();

        call("definefont1", () -> {
            DefineFont1 f = new DefineFont1();
            f.getFontName(); f.isBold(); f.isItalic();
            DefineFontInfo info = new DefineFontInfo(10);
            info.name = "Probe"; info.bold = true; info.italic = true;
            f.fontInfo = info;
            f.getFontName(); f.isBold(); f.isItalic();
            f.glyphShapeTable = new Shape[] { emptyShape() };
            f.getReferences();
            f.visit(handler);
            DefineFont1 other = new DefineFont1();
            f.equals(other); f.equals(f); other.equals(f);
            f.hashCode();
        });

        call("definefont4", () -> {
            DefineFont4 f = new DefineFont4();
            f.fontName = "Probe4"; f.bold = true; f.italic = true;
            f.hasFontData = true; f.smallText = true; f.langCode = 1033;
            f.data = new byte[] { 1, 2, 3 };
            f.getFontName(); f.isBold(); f.isItalic();
            f.visit(handler);
            DefineFont4 copy = (DefineFont4) f.clone();
            f.equals(copy); f.equals(f); f.equals("no");
            f.hashCode();
        });

        call("definetext", () -> {
            DefineText t = new DefineText(11);
            t.visit(handler);
            new DefineText(33).visit(handler);
            t.bounds = new Rect();
            t.matrix = new Matrix();
            t.records = new ArrayList<>();
            t.records.add(new TextRecord());
            t.getReferences();
            DefineText other = new DefineText(11);
            t.equals(other); t.equals(t); t.equals("no");
            t.hashCode();
            other.bounds = new Rect();
            t.hashCode();
        });

        call("placeobject", () -> {
            PlaceObject p = new PlaceObject(1);
            PlaceObject q = new PlaceObject(new Matrix(), new DefineFont1(), 1, "inst");
            PlaceObject r = new PlaceObject(new DefineFont1(), 2);
            p.equals(q); p.equals(p); p.equals("no");
            p.hashCode();
            p.visit(handler); q.visit(handler); r.visit(handler);
            p.getSimpleReference();
            p.setRef(new DefineFont1());
            p.setMatrix(new Matrix());
            p.hasClipAction(); p.hasClipDepth(); p.setClipDepth(3);
            p.hasName(); p.hasRatio(); p.setRatio(4);
            p.hasCharID(); p.hasMove(); p.hasMatrix(); p.hasCxform();
            p.hasFilterList(); p.setFilterList(new ArrayList<>());
            p.hasBlendMode(); p.setBlendMode(1);
            p.hasCacheAsBitmap(); p.setCacheAsBitmap(true);
            p.setCxform(null); p.setName("n");
            p.setClipActions(null); p.setClassName("C"); p.hasClassName();
            p.setHasImage(true); p.hasImage();
        });

        System.out.println("swf tag probe done");
    }
}
