import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

import flash.swf.Tag;
import flash.swf.TagHandler;
import flash.swf.TagValues;
import flash.swf.tags.DefineButton;
import flash.swf.tags.DefineFont2;
import flash.swf.tags.DefineFont3;
import flash.swf.tags.DefineFontName;
import flash.swf.tags.DefineScalingGrid;
import flash.swf.tags.DefineShape;
import flash.swf.tags.DefineSprite;
import flash.swf.tags.Metadata;
import flash.swf.tags.PlaceObject;
import flash.swf.tags.SetTabIndex;
import flash.swf.types.ArrayLists;
import flash.swf.types.CXForm;
import flash.swf.types.CXFormWithAlpha;
import flash.swf.types.CurvedEdgeRecord;
import flash.swf.types.FocalGradient;
import flash.swf.types.GradRecord;
import flash.swf.types.Gradient;
import flash.swf.types.Rect;
import flash.swf.types.StraightEdgeRecord;
import flash.swf.types.TagList;

/** Residual SWF tag/type value arms (fxgres): SetTabIndex and
 *  DefineScalingGrid equals, PlaceObject hashCode/setRef, DefineFont3 /
 *  DefineFontName / Metadata equals tails, gradient equals tails,
 *  ArrayLists.equals arms, TagList.visitTags, DefineShape.visit default,
 *  and the remaining type toString()s. */
public class SwfTagsResProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void refs(Tag tag) {
        t(() -> {
            java.util.Iterator<Tag> it = tag.getReferences();
            while (it.hasNext()) { it.next(); }
        });
    }

    static Object simpleRef(Tag tag) throws Exception {
        Method m = Tag.class.getDeclaredMethod("getSimpleReference");
        m.setAccessible(true);
        return m.invoke(tag);
    }

    public static void main(String[] args) throws Exception {
        TagHandler h = new TagHandler();

        // ---- SetTabIndex ----
        SetTabIndex a = new SetTabIndex(3, 7);
        SetTabIndex b = new SetTabIndex(3, 7);
        SetTabIndex c = new SetTabIndex(3, 8);
        SetTabIndex d = new SetTabIndex(4, 7);
        t(() -> a.equals(b));
        t(() -> a.equals(c));
        t(() -> a.equals(d));
        t(() -> a.equals(null));
        t(() -> a.equals("x"));
        t(() -> a.equals(a));
        t(() -> a.visit(h));
        t(() -> a.hashCode());

        // ---- DefineScalingGrid ----
        DefineScalingGrid g1 = new DefineScalingGrid();
        DefineScalingGrid g2 = new DefineScalingGrid();
        t(() -> g1.equals(g2));                       // same target(null) + equal rects
        t(() -> g1.equals(null));
        t(() -> g1.equals("x"));
        DefineSprite sprite = new DefineSprite();
        DefineScalingGrid g3 = new DefineScalingGrid(sprite);  // sets sprite.scalingGrid
        t(() -> {
            try { simpleRef(g3); } catch (Throwable ignored) { }
        });
        t(() -> g3.equals(g1));                       // differing target
        g2.scalingTarget = sprite;
        g3.scalingTarget = sprite;
        t(() -> g3.equals(g2));                       // same target + equal rects
        g2.rect = new Rect(0, 100, 0, 100);
        t(() -> g3.equals(g2));                       // differing rect
        t(() -> g1.visit(h));

        // ---- PlaceObject hashCode (name null / non-null) + setRef ----
        PlaceObject po1 = new PlaceObject(TagValues.stagPlaceObject2);
        t(po1::hashCode);                             // name==null arm
        po1.name = "inst";
        po1.flags = 2; po1.ratio = 5; po1.depth = 3;
        t(po1::hashCode);                             // name!=null arm
        t(() -> po1.setRef(null));                    // NPE arm
        DefineSprite refSprite = new DefineSprite();
        t(() -> po1.setRef(refSprite));               // valid arm sets HAS_CHARACTER
        t(po1::hasCharID);
        t(() -> { try { simpleRef(po1); } catch (Throwable ignored) { } });
        PlaceObject po2 = new PlaceObject(refSprite, 3);
        t(() -> po2.hashCode());
        t(() -> po1.equals(po2));

        // ---- DefineFont3 equals tail (default DefineFont2 fields) ----
        DefineFont3 f3a = new DefineFont3();
        DefineFont3 f3b = new DefineFont3();
        t(() -> f3a.equals(f3b));
        t(() -> f3a.equals(new DefineFont2()));
        t(() -> f3a.equals(null));
        t(() -> f3a.visit(h));

        // ---- DefineFontName equals (null font / names) ----
        DefineFontName fn1 = new DefineFontName();
        DefineFontName fn2 = new DefineFontName();
        t(() -> fn1.equals(fn2));                     // all-null fields true arm
        fn2.fontName = "Arial";
        t(() -> fn1.equals(fn2));
        fn1.fontName = "Arial"; fn1.copyright = "(c)"; fn2.copyright = "(c)";
        t(() -> fn1.equals(fn2));
        t(() -> fn1.equals(null));
        t(() -> fn1.visit(h));

        // ---- Metadata equals ----
        Metadata m1 = new Metadata(); m1.xml = "<x/>";
        Metadata m2 = new Metadata(); m2.xml = "<x/>";
        Metadata m3 = new Metadata(); m3.xml = "<y/>";
        t(() -> m1.equals(m2));
        t(() -> m1.equals(m3));
        t(() -> m1.equals(null));
        t(() -> m1.equals("x"));
        t(() -> m1.visit(h));

        // ---- Gradient / FocalGradient / GradRecord equals tails ----
        GradRecord gr1 = new GradRecord(0, 0xFF0000);
        GradRecord gr2 = new GradRecord(0, 0xFF0000);
        GradRecord gr3 = new GradRecord(128, 0xFF0000);
        t(() -> gr1.equals(gr2));
        t(() -> gr1.equals(gr3));
        t(() -> gr1.equals(null));
        t(gr1::toString);

        Gradient grad1 = new Gradient();
        grad1.spreadMode = 1; grad1.interpolationMode = 1;
        grad1.records = new GradRecord[]{gr1};
        Gradient grad2 = new Gradient();
        grad2.spreadMode = 1; grad2.interpolationMode = 1;
        grad2.records = new GradRecord[]{gr2};
        t(() -> grad1.equals(grad2));                 // Arrays.equals on records
        grad2.records = new GradRecord[]{gr3};
        t(() -> grad1.equals(grad2));
        t(() -> grad1.equals(null));
        grad2.records = null; grad1.records = null;
        t(() -> grad1.equals(grad2));

        FocalGradient fg1 = new FocalGradient();
        fg1.focalPoint = 0.5f; fg1.records = new GradRecord[]{gr1};
        FocalGradient fg2 = new FocalGradient();
        fg2.focalPoint = 0.5f; fg2.records = new GradRecord[]{gr2};
        FocalGradient fg3 = new FocalGradient();
        fg3.focalPoint = 0.9f; fg3.records = new GradRecord[]{gr1};
        t(() -> fg1.equals(fg2));
        t(() -> fg1.equals(fg3));
        t(() -> fg1.equals(grad1));                   // not FocalGradient arm
        t(() -> fg1.equals(null));

        // ---- ArrayLists.equals arms ----
        List<Object> l1 = Arrays.asList((Object) "a", (Object) null);
        List<Object> l2 = Arrays.asList((Object) "a", (Object) null);
        List<Object> l3 = Arrays.asList((Object) "a");
        List<Object> l4 = Arrays.asList((Object) "b", (Object) null);
        t(() -> ArrayLists.equals(l1, l1));           // same instance
        t(() -> ArrayLists.equals(l1, null));
        t(() -> ArrayLists.equals(null, l1));
        t(() -> ArrayLists.equals(l1, l3));           // differing size
        t(() -> ArrayLists.equals(l1, l4));           // differing element
        t(() -> ArrayLists.equals(l1, l2));           // equal incl. null element
        t(() -> { try { ArrayLists.class.getDeclaredConstructor().newInstance(); } catch (Throwable ignored) { } });

        // ---- TagList.visitTags loop ----
        TagList tl = new TagList();
        t(() -> tl.visitTags(h));                     // empty list
        t(() -> tl.setTabIndex(new SetTabIndex(1, 2)));
        t(() -> tl.visitTags(h));                     // one tag visit

        // ---- DefineShape.visit arms incl. default ----
        t(() -> new DefineShape(TagValues.stagDefineShape).visit(h));
        t(() -> new DefineShape(TagValues.stagDefineShape2).visit(h));
        t(() -> new DefineShape(TagValues.stagDefineShape3).visit(h));
        t(() -> new DefineShape(TagValues.stagDefineShape4).visit(h));
        t(() -> new DefineShape(999).visit(h));       // default arm

        // ---- DefineButton references iterator next() ----
        t(() -> {
            DefineButton btn = new DefineButton(7);
            java.util.Iterator<Tag> it = btn.getReferences();
            while (it.hasNext()) { it.next(); }
        });

        // ---- toString batch on remaining value types ----
        t(() -> new CXForm().toString());
        t(() -> new CXFormWithAlpha().toString());
        t(() -> new CurvedEdgeRecord().toString());
        t(() -> new StraightEdgeRecord().toString());
        t(() -> new StraightEdgeRecord(3, 4).toString());
        t(() -> new Rect().toString());
        t(() -> new Rect(0, 100, 0, 50).toString());
        t(() -> new GradRecord(10, 255).toString());

        // references on tags whose getSimpleReference/getReferences had tail lines
        refs(g3);
        refs(po1);

        System.out.println("SwfTagsResProbe done");
    }
}
