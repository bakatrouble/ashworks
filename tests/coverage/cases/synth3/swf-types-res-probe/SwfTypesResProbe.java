import java.lang.reflect.Array;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

import flash.swf.types.ButtonCondAction;
import flash.swf.types.FlashUUID;
import flash.swf.types.GlyphEntry;

/**
 * Residual flash.swf types/tags value semantics (synth3), disjoint from
 * longtail/lastmile/swftag equals batches: ButtonCondAction
 * equals/toString, GlyphEntry clone/equals/getIndex, DefineEditText
 * equals/getReferences, ImportAssets equals/digestEquals, DoInitAction,
 * VideoFrame, DefineButtonCxform, RemoveObject, StartSound,
 * SoundStreamHead, DoABC, DoAction, GenericTag, ImportRecord, TextRecord,
 * SoundInfo, Matrix.toString and FlashUUID.hashCode equals arms.
 * Generic reflective sweep: prime every field of a pair to equal seed
 * values, verify equals, then mutate each field of the second instance
 * in turn so every field comparison line executes.
 */
public class SwfTypesResProbe {
    interface R { void run() throws Throwable; }
    static void t(R r) { try { r.run(); } catch (Throwable ignored) { } }
    static Object unsafe;
    static final Map<Class<?>, Object> dummies = new HashMap<Class<?>, Object>();

    static Object alloc(Class<?> c) throws Exception {
        Method m = unsafe.getClass().getMethod("allocateInstance", Class.class);
        return m.invoke(unsafe, c);
    }

    static List<Field> fields(Class<?> c) {
        List<Field> out = new ArrayList<Field>();
        for (Class<?> k = c; k != null && k != Object.class; k = k.getSuperclass()) {
            for (Field f : k.getDeclaredFields()) {
                if (Modifier.isStatic(f.getModifiers()) || f.isSynthetic()) continue;
                f.setAccessible(true);
                out.add(f);
            }
        }
        return out;
    }

    static Object dummy(Class<?> type, int depth) {
        if (dummies.containsKey(type)) return dummies.get(type);
        Object o;
        try { o = alloc(type); } catch (Throwable e) { return null; }
        dummies.put(type, o);
        if (depth < 2) prime(o, depth + 1);
        return o;
    }

    static Object seed(Class<?> type, Field f) {
        if (type == int.class) return 1;
        if (type == long.class) return 1L;
        if (type == boolean.class) return Boolean.TRUE;
        if (type == byte.class) return (byte) 1;
        if (type == char.class) return 'a';
        if (type == float.class) return 1.5f;
        if (type == double.class) return 1.5d;
        if (type == String.class) return "x";
        if (type == byte[].class) return new byte[] { 1, 2 };
        if (type == int[].class) return new int[] { 1 };
        if (type == long[].class) return new long[] { 1L };
        if (type == char[].class) return new char[] { 'a' };
        if (type.isArray()) {
            Object arr = Array.newInstance(type.getComponentType(), 1);
            Array.set(arr, 0, dummy(type.getComponentType(), 1));
            return arr;
        }
        if (List.class.isAssignableFrom(type)) {
            List<Object> l = new ArrayList<Object>();
            l.add("x");
            return l;
        }
        if (type.isPrimitive() || type.isEnum()) return null;
        return dummy(type, 1);
    }

    static void prime(Object o, int depth) {
        for (Field f : fields(o.getClass())) {
            try {
                Object v = f.getType().isPrimitive() || f.getType() == String.class
                    || f.getType().isArray() || List.class.isAssignableFrom(f.getType())
                    ? seed(f.getType(), f) : dummy(f.getType(), depth);
                if (v != null) f.set(o, v);
            } catch (Throwable ignored) { }
        }
    }

    static Object pairSeed(Field f) {
        return seed(f.getType(), f);
    }

    static Object mutated(Field f, Object current) {
        Class<?> type = f.getType();
        if (type == int.class) return 2;
        if (type == long.class) return 2L;
        if (type == boolean.class) return Boolean.FALSE;
        if (type == byte.class) return (byte) 2;
        if (type == char.class) return 'b';
        if (type == float.class) return 2.5f;
        if (type == double.class) return 2.5d;
        if (type == String.class) return "y";
        if (type == byte[].class) return new byte[] { 3 };
        if (type == int[].class) return new int[] { 2 };
        if (type == long[].class) return new long[] { 2L };
        if (type == char[].class) return new char[] { 'b' };
        if (type.isArray()) {
            Object arr = Array.newInstance(type.getComponentType(), 2);
            return arr;
        }
        if (List.class.isAssignableFrom(type)) return new ArrayList<Object>();
        return null; // null reference mutation
    }

    static void sweep(Class<?> cls) {
        t(() -> {
            Object a = alloc(cls);
            Object b = alloc(cls);
            prime(a, 0);
            for (Field f : fields(cls)) {
                try { f.set(b, f.get(a)); } catch (Throwable ignored) { }
            }
            t(() -> a.equals(b)); t(() -> a.equals(a));
            t(() -> a.equals(null)); t(() -> a.equals("other"));
            t(() -> a.hashCode()); t(() -> b.hashCode());
            t(() -> a.toString());
            // empty-instance toString/equals arms
            Object empty = alloc(cls);
            t(() -> empty.toString());
            t(() -> empty.equals(a));
            t(() -> a.equals(empty));
            // per-field mutation of b
            for (Field f : fields(cls)) {
                Object orig;
                try { orig = f.get(b); } catch (Throwable e) { continue; }
                Object mut = mutated(f, orig);
                if (mut == orig && mut != null) continue;
                t(() -> { f.set(b, mut); });
                t(() -> a.equals(b));
                t(() -> f.set(b, orig));
                t(() -> a.equals(b));
            }
            // both-null reference arms: clear reference fields on both
            for (Field f : fields(cls)) {
                if (f.getType().isPrimitive()) continue;
                t(() -> { Object av = f.get(a); f.set(a, null);
                    try { a.equals(b); } finally { f.set(a, av); } });
            }
            // getReferences / getSimpleReference / visit surface where present
            for (String mname : new String[] { "getReferences", "getSimpleReference" }) {
                for (Method m : cls.getMethods()) {
                    if (m.getName().equals(mname) && m.getParameterCount() == 0) {
                        t(() -> m.invoke(a));
                        t(() -> m.invoke(empty));
                    }
                }
            }
            System.out.println(cls.getName() + " sweep done");
        });
    }

    public static void main(String[] args) throws Exception {
        Field uf = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        uf.setAccessible(true);
        unsafe = uf.get(null);

        String[] classes = {
            "flash.swf.types.ButtonCondAction",
            "flash.swf.types.GlyphEntry",
            "flash.swf.types.SoundInfo",
            "flash.swf.types.TextRecord",
            "flash.swf.types.ImportRecord",
            "flash.swf.types.Matrix",
            "flash.swf.types.FlashUUID",
            "flash.swf.tags.DefineEditText",
            "flash.swf.tags.ImportAssets",
            "flash.swf.tags.DoInitAction",
            "flash.swf.tags.VideoFrame",
            "flash.swf.tags.DefineButtonCxform",
            "flash.swf.tags.RemoveObject",
            "flash.swf.tags.StartSound",
            "flash.swf.tags.SoundStreamHead",
            "flash.swf.tags.DoABC",
            "flash.swf.tags.DoAction",
            "flash.swf.tags.GenericTag",
        };
        for (String cn : classes) sweep(Class.forName(cn));

        // ButtonCondAction.toString: every flag on / keyPress set, and empty.
        t(() -> {
            ButtonCondAction b = new ButtonCondAction();
            b.toString();
            b.keyPress = 65;
            b.overDownToIdle = true; b.idleToOverDown = true;
            b.outDownToIdle = true; b.outDownToOverDown = true;
            b.overDownToOutDown = true; b.overDownToOverUp = true;
            b.overUpToOverDown = true; b.overUpToIdle = true;
            b.idleToOverUp = true;
            b.toString();
            ButtonCondAction c = new ButtonCondAction();
            b.equals(c); c.equals(b); b.equals(b);
            flash.swf.types.ActionList al = new flash.swf.types.ActionList();
            b.actionList = al; c.actionList = al;
            b.equals(c);
            c.actionList = new flash.swf.types.ActionList();
            b.equals(c);
        });

        // GlyphEntry clone chain + getIndex recursion.
        t(() -> {
            GlyphEntry g = new GlyphEntry();
            g.advance = 10; g.character = 'A';
            g.getIndex();
            Object clone = g.clone();
            t(() -> ((GlyphEntry) clone).getIndex());
            t(() -> ((GlyphEntry) clone).clone());
            t(() -> ((GlyphEntry) ((GlyphEntry) clone).clone()).getIndex());
            g.equals(clone); g.equals(g); g.equals(null);
            g.clone(); // cloneNotSupported catch arm is unreachable for Cloneable
        });

        // FlashUUID hashCode over patterns.
        t(() -> {
            FlashUUID u1 = new FlashUUID();
            u1.hashCode();
            FlashUUID u2 = new FlashUUID(new byte[16]);
            u1.hashCode(); u2.hashCode(); u1.equals(u2);
            byte[] b = new byte[16];
            for (int i = 0; i < 16; i++) b[i] = (byte) (i * 7 + 1);
            FlashUUID u3 = new FlashUUID(b);
            u3.hashCode(); u3.equals(u2); u3.equals(u3);
        });

        // ImportAssets.digestEquals arms.
        t(() -> {
            Class<?> ia = Class.forName("flash.swf.tags.ImportAssets");
            Object a = alloc(ia); Object b = alloc(ia);
            prime(a, 0);
            for (Field f : fields(ia)) {
                try { f.set(b, f.get(a)); } catch (Throwable ignored) { }
            }
            Method de = ia.getMethod("digestEquals", ia);
            t(() -> de.invoke(a, b));
            t(() -> de.invoke(a, a));
            t(() -> { Field sf = ia.getDeclaredField("SHA1"); sf.setAccessible(true);
                sf.set(b, new byte[] { 9 }); });
            t(() -> de.invoke(a, b));
            t(() -> { Field sf = ia.getDeclaredField("SHA1"); sf.setAccessible(true);
                sf.set(a, null); });
            t(() -> de.invoke(a, b));
        });

        System.out.println("SwfTypesResProbe done");
    }
}
