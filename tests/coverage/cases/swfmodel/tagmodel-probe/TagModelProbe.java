import flash.swf.*;
import flash.swf.tags.*;
import flash.swf.types.*;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;

/** Exercise the button/morph/style value-object model and its reference walkers. */
public class TagModelProbe {
    interface Op { void run() throws Exception; }
    static void safe(Op op) { try { op.run(); } catch (Throwable ignored) { } }

    public static void main(String[] args) {
        TagHandler handler = new TagHandler();
        DefineTag shape = new DefineShape(TagValues.stagDefineShape);

        // DefineButton: both codes, iterator skip/next/remove, equals arms.
        DefineButton b1 = new DefineButton(TagValues.stagDefineButton);
        DefineButton b2 = new DefineButton(TagValues.stagDefineButton2);
        b1.visit(handler); b2.visit(handler);
        b1.buttonRecords = new ButtonRecord[]{
                new ButtonRecord(),
                null
        };
        b1.buttonRecords[0].characterRef = shape;
        b1.buttonRecords[1] = new ButtonRecord(); // null characterRef -> skipped
        Iterator<Tag> refs = b1.getReferences();
        while (refs.hasNext()) refs.next();
        safe(() -> b1.getReferences().remove());
        safe(() -> b1.getReferences().next()); // exhausted -> NoSuchElementException
        b1.equals(b2); b1.equals(null); b1.equals(b1);
        b2.buttonRecords = new ButtonRecord[0];
        b2.getReferences();
        b2.sounds = new DefineButtonSound();
        b2.cxform = new DefineButtonCxform();
        b2.equals(b2);

        // DefineButtonSound: optional sound arms and iterator.
        DefineButtonSound s = new DefineButtonSound();
        s.button = b1;
        s.sound0 = shape;
        SoundInfo info0 = new SoundInfo();
        s.info0 = info0;
        s.sound1 = new DefineSound();
        s.info1 = new SoundInfo();
        s.sound2 = new DefineSound();
        s.info2 = new SoundInfo();
        s.sound3 = new DefineSound();
        s.info3 = new SoundInfo();
        s.visit(handler);
        Iterator<Tag> srefs = s.getReferences();
        while (srefs.hasNext()) srefs.next();
        DefineButtonSound twin = new DefineButtonSound();
        twin.button = b1;
        twin.sound0 = shape; twin.info0 = info0;
        twin.sound1 = s.sound1; twin.info1 = s.info1;
        twin.sound2 = s.sound2; twin.info2 = s.info2;
        twin.sound3 = s.sound3; twin.info3 = s.info3;
        s.equals(twin); s.equals(new DefineButtonSound()); s.equals(null); s.equals(s);

        // DefineMorphShape: both codes, edges/fill bitmap references, equals code-2 arms.
        DefineMorphShape ms1 = new DefineMorphShape(TagValues.stagDefineMorphShape);
        DefineMorphShape ms2 = new DefineMorphShape(TagValues.stagDefineMorphShape2);
        ms1.visit(handler); ms2.visit(handler);
        ms1.getReferences();
        Shape sh = new Shape();
        sh.shapeRecords = new ArrayList<ShapeRecord>();
        ms1.startEdges = sh; ms1.endEdges = sh;
        MorphFillStyle mfs = new MorphFillStyle();
        mfs.type = MorphFillStyle.FILL_BITS;
        mfs.bitmap = shape;
        ms1.fillStyles = new MorphFillStyle[]{null, mfs};
        Iterator<Tag> mrefs = ms1.getReferences();
        while (mrefs.hasNext()) mrefs.next();
        ms1.equals(ms1);
        ms2.startBounds = new Rect(1, 2); ms2.endBounds = new Rect(3, 4);
        ms2.startEdgeBounds = new Rect(0, 0, 5, 5);
        ms2.endEdgeBounds = new Rect(0, 0, 6, 6);
        ms2.usesNonScalingStrokes = true; ms2.usesScalingStrokes = true;
        ms2.equals(ms2); ms2.equals(ms1);

        // StyleChangeRecord: every constructor and setter, toString/equals/nMoveBits.
        new StyleChangeRecord();
        new StyleChangeRecord(3, 4);
        new StyleChangeRecord(1, 2, 3);
        new StyleChangeRecord(5, 6, 1, 2, 3);
        StyleChangeRecord scr = new StyleChangeRecord(7, 8);
        scr.setFillStyle0(1); scr.setFillStyle1(2); scr.setLinestyle(3);
        scr.setMove(9, 10); scr.addToDelta(1, -2);
        scr.nMoveBits(); scr.toString();
        scr.stateNewStyles = true;
        scr.equals(scr); scr.equals(new StyleChangeRecord()); scr.equals(null);
        scr.fillstyles = new ArrayList<FillStyle>();
        scr.linestyles = new ArrayList<LineStyle>();
        scr.equals(scr);
        scr.fillstyles.add(new FillStyle(FillStyle.FILL_BITS, new Matrix(), shape));
        List<Tag> collected = new ArrayList<Tag>();
        scr.getReferenceList(collected);
        new StyleChangeRecord(0, 0, 0).equals(new StyleChangeRecord(0, 0, 0));

        // ButtonRecord: flags and every equals arm.
        ButtonRecord br = new ButtonRecord();
        br.up = true; br.over = true; br.down = true; br.hitTest = true;
        br.blendMode = 1; br.getFlags();
        br.characterRef = shape; br.placeMatrix = new Matrix();
        br.colorTransform = new CXFormWithAlpha();
        br.filters = new ArrayList<Object>();
        br.equals(br); br.equals(new ButtonRecord()); br.equals(null);
        br.filters.add(shape);
        br.equals(br);
        ButtonRecord other = new ButtonRecord();
        other.filters = br.filters;
        br.equals(other);
        safe(() -> {
            java.lang.reflect.Method cmp = ButtonRecord.class.getDeclaredMethod(
                    "compareFilters", List.class, List.class);
            cmp.setAccessible(true);
            cmp.invoke(br, (Object) br.filters, (Object) new ArrayList<Object>());
            cmp.invoke(br, (Object) br.filters, (Object) null);
            cmp.invoke(br, (Object) br.filters, (Object) br.filters);
            List<Object> sameSize = new ArrayList<Object>();
            sameSize.add(new Object());
            cmp.invoke(br, (Object) br.filters, (Object) sameSize);
            List<Object> equalList = new ArrayList<Object>();
            equalList.add(br.filters.get(0));
            cmp.invoke(br, (Object) br.filters, (Object) equalList);
        });

        System.out.println("TagModelProbe done: refs=" + collected.size());
    }
}
