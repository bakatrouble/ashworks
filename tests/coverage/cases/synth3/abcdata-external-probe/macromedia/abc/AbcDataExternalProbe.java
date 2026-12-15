package macromedia.abc;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.ObjectInput;
import java.io.ObjectInputStream;
import java.io.ObjectOutput;
import java.io.ObjectOutputStream;
import java.lang.reflect.Array;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.util.HashMap;

import macromedia.asc.embedding.avmplus.ActionBlockConstants;
import macromedia.asc.util.Decimal128;

/**
 * AbcData Externalizable residuals (AbcData.java): AbcData and its inner
 * classes (Trait, NameData, Namespace, NamespaceSet, Method, Metadata,
 * InstanceInfo, ClassInfo, ScriptInfo, AbcDataCache) declare
 * readExternal/writeExternal but no usable no-arg constructor, so stock
 * ObjectInputStream deserialization rejects them ("no valid constructor",
 * reproduced here). The probe therefore round-trips writeExternal ->
 * readExternal directly: instances are allocated with Unsafe (outer
 * this$0 re-pointed at a real AbcData), real decoded instances supply the
 * write side, and crafted ObjectOutput streams (empty Trait[] etc.) supply
 * the read side in readExternal field order. Also crafts a decimal
 * (minor=17) ABC for AbcData.readAbc/scanCpool decimal + multiname-kind
 * arms, and a bad-multiname ABC for the scanCpool default throw.
 */
public class AbcDataExternalProbe {
    interface R { void run() throws Throwable; }
    static void t(R r) { try { r.run(); } catch (Throwable ignored) { } }

    static Object unsafe;
    static class UnsafeHolder {
        static volatile Object u;
        static {
            try {
                Field f = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
                f.setAccessible(true);
                u = f.get(null);
            } catch (Throwable ignored) { }
        }
    }

    static Object alloc(Class<?> c) throws Exception {
        java.lang.reflect.Method m = unsafe.getClass().getMethod("allocateInstance", Class.class);
        return m.invoke(unsafe, c);
    }

    static void setField(Object o, String name, Object v) throws Exception {
        Class<?> c = o.getClass();
        while (c != null) {
            try {
                Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                f.set(o, v);
                return;
            } catch (NoSuchFieldException e) {
                c = c.getSuperclass();
            }
        }
        throw new NoSuchFieldException(name);
    }

    static void setOuter(Object inner, Object outer) throws Exception {
        for (Field f : inner.getClass().getDeclaredFields()) {
            if (f.getName().equals("this$0")) {
                f.setAccessible(true);
                f.set(inner, outer);
                return;
            }
        }
    }

    static Object[] emptyArray(Class<?> elem) {
        return (Object[]) Array.newInstance(elem, 0);
    }

    static byte[] writeWith(ObjectOutputWriter w) throws Exception {
        ByteArrayOutputStream baos = new ByteArrayOutputStream();
        ObjectOutputStream oos = new ObjectOutputStream(baos);
        w.write(oos);
        oos.flush();
        return baos.toByteArray();
    }

    interface ObjectOutputWriter { void write(ObjectOutput out) throws Exception; }
    interface ObjectReader { void read(ObjectInput in) throws Exception; }

    static void roundTripLeaf(Class<?> cls, Object src, AbcData outer) {
        t(() -> {
            byte[] bytes = writeWith(oos -> {
                java.lang.reflect.Method m = cls.getMethod("writeExternal", ObjectOutput.class);
                m.invoke(src, oos);
            });
            Object dst = alloc(cls);
            setOuter(dst, outer);
            ObjectInputStream ois = new ObjectInputStream(new ByteArrayInputStream(bytes));
            java.lang.reflect.Method m = cls.getMethod("readExternal", ObjectInput.class);
            m.invoke(dst, ois);
        });
    }

    static void putStr(BytecodeBuffer b, String s) throws Exception {
        byte[] bytes = s.getBytes("UTF-8");
        b.writeU32(bytes.length);
        for (byte x : bytes) b.writeU8(x);
    }

    static byte[] craftedDecimalAbc(int badMultinameKind) {
        BytecodeBuffer b = new BytecodeBuffer(1024);
        b.writeU16(17); // minor: >= MINORwithDECIMAL (17) -> decimal table scanned
        b.writeU16(46);
        b.writeU32(2); b.writeU32(5);                       // ints
        b.writeU32(2); b.writeU32(7);                       // uints
        b.writeU32(2); b.writeDouble(2.5);                  // doubles
        b.writeU32(2);                                      // decimals
        for (byte x : new Decimal128("2.5").toIEEE()) b.writeU8(x);
        b.writeU32(2); putStrQuiet(b, "s1");                // strings
        b.writeU32(2); b.writeU8(0x16); b.writeU32(1);      // namespaces
        b.writeU32(2); b.writeU32(1); b.writeU32(1);        // namespace sets
        // multinames: 11 entries covering every scanCpool kind arm
        b.writeU32(badMultinameKind != 0 ? 2 : 12);
        if (badMultinameKind != 0) {
            b.writeU8(badMultinameKind); b.writeU32(1);
            return finishAbc(b);
        }
        b.writeU8(0x07); b.writeU32(1); b.writeU32(1);      // Qname
        b.writeU8(0x0D); b.writeU32(1); b.writeU32(1);      // QnameA
        b.writeU8(0x0F); b.writeU32(1);                     // RTQname
        b.writeU8(0x10); b.writeU32(1);                     // RTQnameA
        b.writeU8(0x09); b.writeU32(1); b.writeU32(1);      // Multiname
        b.writeU8(0x0E); b.writeU32(1); b.writeU32(1);      // MultinameA
        b.writeU8(0x1B); b.writeU32(1);                     // MultinameL
        b.writeU8(0x1C); b.writeU32(1);                     // MultinameLA
        b.writeU8(0x1D); b.writeU32(1); b.writeU32(1); b.writeU32(1); // TypeName
        b.writeU8(0x11);                                    // RTQnameL
        b.writeU8(0x12);                                    // RTQnameLA
        return finishAbc(b);
    }

    static void putStrQuiet(BytecodeBuffer b, String s) {
        try { putStr(b, s); } catch (Exception e) { throw new RuntimeException(e); }
    }

    static byte[] finishAbc(BytecodeBuffer b) {
        // methods: 1 method, 1 param, optional + param-names flags
        b.writeU32(1);
        b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU32(1);
        b.writeU8(ActionBlockConstants.METHOD_HasOptional
            | ActionBlockConstants.METHOD_HasParamNames);
        b.writeU32(1); b.writeU32(7); b.writeU8(0x01);      // optional value+kind
        b.writeU32(1);                                      // param name
        // metadata: 1 entry, 1 key/value
        b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU32(1);
        // classes: 1 instance + 1 class
        b.writeU32(1);
        b.writeU32(1); b.writeU32(1);
        b.writeU8(ActionBlockConstants.CLASS_FLAG_protected);
        b.writeU32(1);                                      // protected ns
        b.writeU32(1); b.writeU32(1);                       // interfaces
        b.writeU32(1);                                      // init
        traits(b, 3);
        b.writeU32(1);                                      // clinit
        traits(b, 1);
        // scripts: 1 script
        b.writeU32(1); b.writeU32(1);
        traits(b, 1);
        byte[] out = new byte[b.pos()];
        // BytecodeBuffer exposes its bytes only via writeTo; use that.
        try {
            ByteArrayOutputStream baos = new ByteArrayOutputStream();
            b.writeTo(baos);
            out = baos.toByteArray();
        } catch (Exception e) { throw new RuntimeException(e); }
        return out;
    }

    static void traits(BytecodeBuffer b, int variant) {
        if (variant == 3) {
            b.writeU32(3);
            // Var trait with metadata flag + value
            b.writeU32(1); b.writeU8(ActionBlockConstants.TRAIT_Var | 0x40);
            b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU8(0x01);
            b.writeU32(1); b.writeU32(1);                   // metadata count+entry
            // Method trait
            b.writeU32(1); b.writeU8(ActionBlockConstants.TRAIT_Method);
            b.writeU32(1); b.writeU32(0);
            // Function trait
            b.writeU32(1); b.writeU8(ActionBlockConstants.TRAIT_Function);
            b.writeU32(1); b.writeU32(0);
        } else {
            b.writeU32(1);
            // Const trait, value_index 0 (no value_kind byte)
            b.writeU32(1); b.writeU8(ActionBlockConstants.TRAIT_Const);
            b.writeU32(1); b.writeU32(1); b.writeU32(0);
        }
    }

    public static void main(String[] args) throws Exception {
        unsafe = UnsafeHolder.u;
        byte[] rich = Files.readAllBytes(new File(args[0]).toPath());
        AbcData real = new AbcData("rich");
        setField(real, "dirty", Boolean.TRUE); // isBuilding() == dirty; readAbc gates on it
        real.readAbc(rich);
        AbcData outer = new AbcData("outer");

        // AbcData.writeExternal over the real decoded data (nested inner
        // writeExternal calls happen via stream serialization of arrays).
        byte[] written = writeWith(oos -> real.writeExternal(oos));
        System.out.println("AbcData writeExternal bytes=" + written.length);
        // Stock deserialization of the same stream fails (no no-arg ctor);
        // record that by attempting it (exception is the observed behavior).
        t(() -> new ObjectInputStream(new ByteArrayInputStream(written)).readObject());

        // AbcData.readExternal over a crafted stream in field order, with
        // empty inner arrays so no inner instantiation is needed.
        t(() -> {
            byte[] bytes = writeWith(oos -> {
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$ClassInfo")));
                oos.writeObject(new double[] { 1.5 });
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$InstanceInfo")));
                oos.writeObject(new int[] { 3 });
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$Metadata")));
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$Method")));
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$Namespace")));
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$NamespaceSet")));
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$NameData")));
                oos.writeObject(emptyArray(Class.forName("macromedia.abc.AbcData$ScriptInfo")));
                oos.writeObject("script");
                oos.writeObject(new String[] { "", "x" });
                oos.writeObject(new long[] { 9L });
            });
            AbcData dst = (AbcData) alloc(AbcData.class);
            dst.readExternal(new ObjectInputStream(new ByteArrayInputStream(bytes)));
        });

        // Leaf inner classes: real instances from the decoded ABC where
        // reachable by package access, else reflected-field instances.
        t(() -> roundTripLeaf(AbcData.Trait.class, makeTrait(outer), outer));
        t(() -> {
            Object nd = alloc(AbcData.NameData.class); setOuter(nd, outer);
            setField(nd, "kind", (byte) 0x07); setField(nd, "params", new int[] { 1, 2 });
            roundTripLeaf(AbcData.NameData.class, nd, outer);
        });
        t(() -> {
            Object ns = alloc(AbcData.Namespace.class); setOuter(ns, outer);
            setField(ns, "nameOffset", 1); setField(ns, "nsKind", (byte) 0x16);
            roundTripLeaf(AbcData.Namespace.class, ns, outer);
        });
        t(() -> {
            Object nss = alloc(AbcData.NamespaceSet.class); setOuter(nss, outer);
            setField(nss, "namespaceIds", new int[] { 1 });
            roundTripLeaf(AbcData.NamespaceSet.class, nss, outer);
        });
        t(() -> {
            // Real Method instance from the decoded Rich ABC.
            Object m = real.getMethod(0);
            roundTripLeaf(AbcData.Method.class, m, outer);
        });
        t(() -> {
            Object md = alloc(AbcData.Metadata.class); setOuter(md, outer);
            setField(md, "nameIndex", 1);
            setField(md, "keys", new int[] { 1 }); setField(md, "values", new int[] { 2 });
            roundTripLeaf(AbcData.Metadata.class, md, outer);
        });

        // Container inners: write side with a 1-element Trait[] (stream
        // serialization invokes Trait.writeExternal), read side crafted
        // with an empty Trait[] in readExternal order.
        containerRoundTrip("macromedia.abc.AbcData$InstanceInfo", outer,
            new Object[][] { { "nameIndex", 1 }, { "superIndex", 1 }, { "flags", 0 },
                { "protectedNs", 1 }, { "interfaces", new int[] { 1 } }, { "initIndex", 1 } },
            oos -> { oos.writeInt(1); oos.writeInt(1); oos.writeInt(0); oos.writeInt(1);
                oos.writeObject(new int[] { 1 }); oos.writeInt(1);
                oos.writeObject(emptyArray(AbcData.Trait.class)); });
        containerRoundTrip("macromedia.abc.AbcData$ClassInfo", outer,
            new Object[][] { { "clinitIndex", 1 } },
            oos -> { oos.writeInt(1); oos.writeObject(emptyArray(AbcData.Trait.class)); });
        containerRoundTrip("macromedia.abc.AbcData$ScriptInfo", outer,
            new Object[][] { { "initIndex", 1 } },
            oos -> { oos.writeInt(1); oos.writeObject(emptyArray(AbcData.Trait.class)); });

        // AbcDataCache (private static inner): write + crafted read.
        t(() -> {
            Class<?> cacheCls = Class.forName("macromedia.abc.AbcData$AbcDataCache");
            Object cache = alloc(cacheCls);
            setField(cache, "cache", new HashMap<String, AbcData>());
            setField(cache, "dirty", Boolean.TRUE);
            setField(cache, "file", new File("."));
            byte[] bytes = writeWith(oos -> {
                cache.getClass().getMethod("writeExternal", ObjectOutput.class).invoke(cache, oos);
            });
            Object dst = alloc(cacheCls);
            byte[] crafted = writeWith(oos -> {
                oos.writeObject(new HashMap<String, AbcData>());
                oos.writeObject("/tmp/AbcDataCache.ser");
            });
            dst.getClass().getMethod("readExternal", ObjectInput.class)
                .invoke(dst, new ObjectInputStream(new ByteArrayInputStream(crafted)));
            // also feed the real written bytes to a fresh reader instance's
            // readExternal (map + path) - same shape, covers both lines.
            Object dst2 = alloc(cacheCls);
            dst2.getClass().getMethod("readExternal", ObjectInput.class)
                .invoke(dst2, new ObjectInputStream(new ByteArrayInputStream(bytes)));
        });

        // Crafted decimal ABC through AbcData.readAbc (scanCpool decimal
        // branch + multiname kinds + traits), and the bad-kind default.
        final AbcData[] decHolder = new AbcData[1];
        t(() -> { AbcData d = new AbcData("dec"); setField(d, "dirty", Boolean.TRUE);
            d.readAbc(craftedDecimalAbc(0)); decHolder[0] = d; });
        t(() -> { AbcData d = new AbcData("bad"); setField(d, "dirty", Boolean.TRUE);
            d.readAbc(craftedDecimalAbc(0x7F)); });
        // readAbc on a non-building instance returns immediately (1107-1108).
        t(() -> new AbcData("fresh").readAbc(rich));
        // Typed getters + inner-class accessors on the crafted instance.
        t(() -> {
            AbcData dec = decHolder[0];
            dec.getDecimal(1); dec.getUint(1); dec.getDouble(1);
            dec.getInt(1); dec.getString(1);
            Field ndF = AbcData.class.getDeclaredField("nameData");
            ndF.setAccessible(true);
            Object[] nds = (Object[]) ndF.get(dec);
            for (Object nd : nds) {
                if (nd == null) continue;
                t(() -> {
                    java.lang.reflect.Method m = nd.getClass().getDeclaredMethod("getKind");
                    m.setAccessible(true); m.invoke(nd);
                    java.lang.reflect.Method m2 = nd.getClass().getDeclaredMethod("getVersions");
                    m2.setAccessible(true); m2.invoke(nd);
                });
            }
            Field mdF = AbcData.class.getDeclaredField("raw_metadata");
            mdF.setAccessible(true);
            Object[] mds = (Object[]) mdF.get(dec);
            for (Object md : mds) {
                t(() -> md.getClass().getMethod("getName").invoke(md));
                t(() -> md.getClass().getMethod("getKey", int.class).invoke(md, 0));
                t(() -> md.getClass().getMethod("getValue", int.class).invoke(md, 0));
            }
        });

        System.out.println("AbcDataExternalProbe done");
    }

    static Object makeTrait(AbcData outer) throws Exception {
        Object tr = alloc(AbcData.Trait.class);
        setOuter(tr, outer);
        setField(tr, "nameIndex", 1);
        setField(tr, "kind", Integer.valueOf(ActionBlockConstants.TRAIT_Var));
        setField(tr, "data", new int[] { 1, 1, 0, 0 });
        setField(tr, "metadata", new int[] { 1 });
        return tr;
    }

    static void containerRoundTrip(String clsName, AbcData outer, Object[][] fields,
                                   ObjectOutputWriter craftedRead) {
        t(() -> {
            Class<?> cls = Class.forName(clsName);
            Object src = alloc(cls);
            setOuter(src, outer);
            for (Object[] f : fields) setField(src, (String) f[0], f[1]);
            String traitField = clsName.endsWith("InstanceInfo") ? "iTraits"
                : clsName.endsWith("ClassInfo") ? "cTraits" : "scriptTraits";
            Object tr = makeTrait(outer);
            Object traits = Array.newInstance(AbcData.Trait.class, 1);
            Array.set(traits, 0, tr);
            setField(src, traitField, traits);
            byte[] bytes = writeWith(oos -> cls.getMethod("writeExternal", ObjectOutput.class)
                .invoke(src, oos));
            // read side: crafted stream with empty Trait[]
            byte[] crafted = writeWith(craftedRead);
            Object dst = alloc(cls);
            setOuter(dst, outer);
            cls.getMethod("readExternal", ObjectInput.class)
                .invoke(dst, new ObjectInputStream(new ByteArrayInputStream(crafted)));
        });
    }
}
