import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.semantics.TypeValue;
import macromedia.asc.util.ByteList;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;
import macromedia.asc.util.Decimal128Context;
import macromedia.asc.util.DoubleNumberConstant;
import macromedia.asc.util.IntNumberConstant;
import macromedia.asc.util.Multinames;
import macromedia.asc.util.Names;
import macromedia.asc.util.Namespaces;
import macromedia.asc.util.UintNumberConstant;
import java.math.RoundingMode;

/** Residual macromedia.asc.util paths: Names, ByteList, number constants,
 *  Multinames delegate reads, ContextStatics namespace removal. */
public class AscresUtilProbe {
    interface Op { void run() throws Exception; }
    static void quiet(String name, Op op) {
        try { op.run(); } catch (Throwable t) { System.out.println("quiet skip " + name); }
    }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) throws Exception {
        // --- Names: entrySet/size/exist/get-hit paths the resid probe missed ---
        call("names-entryset", () -> {
            Names n = new Names();
            ObjectValue ns = new ObjectValue("pub", (TypeValue) null);
            ObjectValue ns2 = new ObjectValue("pub2", (TypeValue) null);
            n.put("alpha", ns, Names.GET_NAMES, 3);
            n.put("beta", ns, Names.GET_NAMES, 4);
            n.put("alpha", ns2, Names.GET_NAMES, 5);
            n.put("gamma", ns, Names.SET_NAMES, 6);
            System.out.println("size=" + n.size() + " empty=" + Names.EMPTY_NAMES.size());
            System.out.println("entrySet=" + n.entrySet(Names.GET_NAMES));
            System.out.println("entrySet-miss=" + n.entrySet(Names.METHOD_NAMES));
            System.out.println("exist hit=" + n.exist("alpha", Names.GET_NAMES)
                + " miss=" + n.exist("nope", Names.GET_NAMES));
            System.out.println("getQual hit=" + n.get("alpha", Names.GET_NAMES));
            System.out.println("getQual miss=" + n.get("nope", Names.GET_NAMES));
            System.out.println("getSlot hit=" + n.get("alpha", ns, Names.GET_NAMES)
                + " ns2=" + n.get("alpha", ns2, Names.GET_NAMES)
                + " miss=" + n.get("nope", ns, Names.GET_NAMES));
            System.out.println("contains ns=" + n.containsKey("alpha", ns, Names.GET_NAMES)
                + " no=" + n.containsKey("nope", ns, Names.GET_NAMES));
            System.out.println("contains ty hit=" + n.containsKey("alpha", Names.GET_NAMES)
                + " no=" + n.containsKey("nope", Names.GET_NAMES));
            Names other = new Names();
            other.put("delta", ns, Names.GET_NAMES, 7);
            n.putAll(other);
            System.out.println("after putAll size=" + n.size());
            // EMPTY_NAMES early-return lines (212/225/264/280).
            System.out.println("empty contains=" + Names.EMPTY_NAMES.containsKey("x", 0)
                + " get=" + Names.EMPTY_NAMES.get("x", 0)
                + " getns=" + Names.EMPTY_NAMES.get("x", ns, 0)
                + " exist=" + Names.EMPTY_NAMES.exist("x", 0)
                + " containsns=" + Names.EMPTY_NAMES.containsKey("x", ns, 0));
            n.putMask("eps", ns, Names.VAR_NAMES);
            System.out.println("hasNext=" + n.hasNext(0) + " end=" + n.hasNext(999));
        });

        // --- ByteList equals/at/get/set boundary paths ---
        call("bytelist", () -> {
            ByteList a = new ByteList();
            a.add((byte) 1); a.add((byte) 2); a.push_back((byte) 3);
            ByteList b = new ByteList();
            b.add((byte) 1); b.add((byte) 2); b.push_back((byte) 3);
            ByteList shorter = new ByteList();
            shorter.add((byte) 1);
            ByteList diff = new ByteList();
            diff.add((byte) 1); diff.add((byte) 9);
            System.out.println("eq self=" + a.equals(a) + " selfObj=" + a.equals((Object) a) + " obj=" + a.equals((Object) b)
                + " list=" + a.equals(b) + " nullObj=" + a.equals((Object) null)
                + " nullList=" + a.equals((ByteList) null) + " str=" + a.equals("x")
                + " short=" + a.equals(shorter) + " diff=" + diff.equals(a));
            System.out.println("at=" + a.at(1) + " get=" + a.get(2));
            a.set(5, (byte) 7);
            System.out.println("after set size=" + a.size() + " at5=" + a.at(5));
            a.set(0, (byte) 4);
            System.out.println("hash=" + a.hashCode() + " copyEq=" + new ByteList(a).equals(a));
        });
        call("bytelist-oob-at", () -> { new ByteList().at(0); });
        call("bytelist-oob-get", () -> { ByteList x = new ByteList(); x.add((byte) 1); x.get(3); });
        call("bytelist-oob-neg", () -> { ByteList x = new ByteList(); x.add((byte) 1); x.at(-1); });

        // --- Number constants: every accessor incl. NaN toString and decimalValue ---
        call("number-constants", () -> {
            DoubleNumberConstant d = new DoubleNumberConstant(1.5);
            DoubleNumberConstant nan = new DoubleNumberConstant(Double.NaN);
            System.out.println("d=" + d.toString() + " nan=" + nan.toString()
                + " uint=" + d.uintValue() + " int=" + d.intValue()
                + " dbl=" + d.doubleValue() + " type=" + d.number_type()
                + " dec=" + d.decimalValue());
            UintNumberConstant u = new UintNumberConstant(4294967295L);
            System.out.println("u=" + u.toString() + " uint=" + u.uintValue()
                + " int=" + u.intValue() + " dbl=" + u.doubleValue()
                + " type=" + u.number_type() + " dec=" + u.decimalValue());
            IntNumberConstant i = new IntNumberConstant(-7);
            System.out.println("i=" + i.toString() + " uint=" + i.uintValue()
                + " int=" + i.intValue() + " dbl=" + i.doubleValue()
                + " type=" + i.number_type() + " dec=" + i.decimalValue());
        });

        // --- Multinames: delegate reads before any put, then delegate promotion ---
        call("multinames-delegate", () -> {
            Namespaces ns = new Namespaces();
            Multinames src = new Multinames();
            src.put("a", ns); src.put("m", ns); src.put("z", ns);
            Multinames m = new Multinames();
            m.putAll(src); // empty + self-delegate: adopts delegate, returns
            // containsValue delegates to containsKey(arg): pass a String key.
            quiet("containsValue", () -> System.out.println("containsValue=" + m.containsValue("a")));
            try { System.out.println("firstKey=" + m.firstKey()); } catch (Throwable t) { System.out.println("firstKey throws"); }
            try { System.out.println("lastKey=" + m.lastKey()); } catch (Throwable t) { System.out.println("lastKey throws"); }
            System.out.println("head=" + m.headMap("m") + " tail=" + m.tailMap("m")
                + " sub=" + m.subMap("a", "z") + " keys=" + m.keySet() + " vals=" + m.values());
            m.put("b", ns); // promotes delegate via checkDelegate
            System.out.println("after put size=" + m.size() + " keys=" + m.keySet());
            System.out.println("remove=" + m.remove("a") + " remMiss=" + m.remove("nope"));
            m.clear();
            System.out.println("after clear=" + m.size());
            Multinames own = new Multinames();
            own.put("own", ns);
            own.putAll(src); // non-empty: checkDelegate + super.putAll path
            System.out.println("own size=" + own.size());
        });
        // checkDelegate mismatch throw (line 58): mutate the delegate after adoption.
        call("multinames-delegate-mutated", () -> {
            Namespaces ns = new Namespaces();
            Multinames src = new Multinames();
            src.put("a", ns);
            Multinames m = new Multinames();
            m.putAll(src);
            src.put("extra", ns);
            m.put("b", ns);
        });
        call("multinames-empty-firstkey", () -> { new Multinames().firstKey(); });
        call("multinames-empty-lastkey", () -> { new Multinames().lastKey(); });

        // --- ContextStatics: AVM1 abc version + namespace removal after maps exist ---
        call("context-statics", () -> {
            Context cx = new Context(new ContextStatics());
            cx.publicNamespace();
            cx.statics.setAbcVersion(0); // TARGET_AVM1
            System.out.println("avm1 numerics=" + cx.statics.es4_numerics + " vec=" + cx.statics.es4_vectors);
            cx.statics.setAbcVersion(1); // TARGET_AVM2
            System.out.println("avm2 numerics=" + cx.statics.es4_numerics + " vec=" + cx.statics.es4_vectors);
            cx.statics.getNamespace("probe.ns", Context.NS_PUBLIC);
            cx.statics.removeNamespace("probe.ns");
            System.out.println("removed ok");
            ContextStatics bare = new ContextStatics();
            bare.setAbcVersion(0);
            System.out.println("targetAVM8=" + bare.getTargetAVM(8) + " targetAVM10=" + bare.getTargetAVM(10));
            bare.setAbcVersion(99); // default assert branch (line 188)
        });

        // --- Decimal128Context no-arg constructor (missed lines 29-36) ---
        call("decimal-context", () -> {
            Decimal128Context c = new Decimal128Context();
            System.out.println("prec=" + c.getPrecision() + " mode=" + c.getRoundingMode());
            c.setPrecision(12); c.setRoundingMode(RoundingMode.UP);
            Decimal128Context.DECIMAL128.getPrecision();
            System.out.println("mathCtx=" + new Decimal128Context() {
                java.math.MathContext ctx() { return mathCtx(); }
            }.ctx());
        });
        // --- Namespaces.equals branches (51/56/69) ---
        call("namespaces-equals", () -> {
            Namespaces a = new Namespaces();
            ObjectValue ns1 = new ObjectValue("one", (TypeValue) null);
            ObjectValue ns2 = new ObjectValue("two", (TypeValue) null);
            a.push_back(ns1);
            Namespaces same = new Namespaces(a);
            Namespaces diff = new Namespaces();
            diff.push_back(ns2);
            Namespaces bigger = new Namespaces(a);
            bigger.push_back(ns2);
            System.out.println("nsEq self=" + a.equals(a) + " same=" + a.equals(same)
                + " str=" + a.equals("x") + " diff=" + a.equals(diff) + " size=" + a.equals(bigger));
        });
        call("decimal-context-bad-precision", () -> {
            new Decimal128Context().setPrecision(0); // line 66 throw
        });

        System.out.println("ascres util probe done");
    }
}
